//! Property tests for the review thread aggregate.

use proptest::prelude::*;

use super::aggregate_review_threads;
use crate::github::ReviewComment;
use crate::github::models::test_support::minimal_review;

/// Builds a review comment with an explicit parent and timestamp.
fn comment(id: u64, parent: Option<u64>, created_at: Option<&str>, body: &str) -> ReviewComment {
    ReviewComment {
        id,
        in_reply_to_id: parent,
        created_at: created_at.map(str::to_owned),
        body: Some(body.to_owned()),
        ..minimal_review(id, body, "alice")
    }
}

/// A generated comment: its id, chosen parent, and optional timestamp.
#[derive(Debug, Clone)]
struct CommentSpec {
    id: u64,
    parent: Option<u64>,
    created_at: Option<String>,
}

/// How a generated comment names its parent.
#[derive(Debug, Clone, Copy)]
enum ParentSpec {
    /// The comment is a thread root.
    None,
    /// The comment replies to an id outside the bundle, making it an orphan.
    Orphan,
    /// The comment replies to an earlier comment in the bundle.
    Earlier(u8),
}

fn parent_spec_strategy() -> impl Strategy<Value = ParentSpec> {
    prop_oneof![
        Just(ParentSpec::None),
        Just(ParentSpec::Orphan),
        (0u8..16).prop_map(ParentSpec::Earlier),
    ]
}

fn timestamps_strategy() -> impl Strategy<Value = Option<String>> {
    prop_oneof![
        Just(None),
        Just(Some("2026-03-09T00:00:00Z".to_owned())),
        Just(Some("2026-03-09T00:01:00Z".to_owned())),
        Just(Some("2026-03-09T00:02:00Z".to_owned())),
    ]
}

/// Resolves a relative parent specification against the comment's position.
fn resolve_parent(spec: ParentSpec, index: usize, ids: &[u64]) -> Option<u64> {
    match spec {
        ParentSpec::None => None,
        ParentSpec::Orphan => Some(1000),
        ParentSpec::Earlier(offset) => {
            let earlier = ids.get(..index).unwrap_or(&[]);
            let slot = usize::from(offset).checked_rem(earlier.len())?;
            earlier.get(slot).copied()
        }
    }
}

/// Generates uniquely identified, acyclically linked comments.
///
/// Each comment's chosen parent is either absent, an earlier comment (a nested
/// chain), or an id outside the bundle (an orphan), so the input domain
/// excludes duplicate ids and cycles by construction.
fn comment_bundle() -> impl Strategy<Value = Vec<CommentSpec>> {
    prop::collection::vec((parent_spec_strategy(), timestamps_strategy()), 0..16).prop_map(
        |entries| {
            let ids: Vec<u64> = (0..entries.len())
                .scan(2u64, |next, _| {
                    let id = *next;
                    *next = next.saturating_add(2);
                    Some(id)
                })
                .collect();
            ids.iter()
                .copied()
                .zip(entries)
                .enumerate()
                .map(|(index, (id, (parent_spec, created_at)))| CommentSpec {
                    id,
                    parent: resolve_parent(parent_spec, index, &ids),
                    created_at,
                })
                .collect()
        },
    )
}

fn materialise(specs: &[CommentSpec]) -> Vec<ReviewComment> {
    specs
        .iter()
        .map(|spec| {
            comment(
                spec.id,
                spec.parent,
                spec.created_at.as_deref(),
                "generated body",
            )
        })
        .collect()
}

/// Shuffles a slice with a deterministic Fisher-Yates pass driven by `seed`.
///
/// A shuffle (not just a rotation) exercises arbitrary reorderings, so the
/// property covers every relative ordering the input can take, matching the
/// "generated shuffle" the plan's Stage C requires.
fn shuffled(comments: &[ReviewComment], seed: u64) -> Vec<ReviewComment> {
    let mut out = comments.to_vec();
    let len = out.len();
    let mut state = seed;
    for index in (1..len).rev() {
        // xorshift64* keeps the shuffle reproducible from the generated seed
        // without pulling in an RNG crate.
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        let choice = state.wrapping_mul(0x2545_f491_4f6c_dd1d);
        let upper = u64::try_from(index).unwrap_or(u64::MAX).saturating_add(1);
        let swap_index = choice
            .checked_rem(upper)
            .and_then(|remainder| usize::try_from(remainder).ok())
            .unwrap_or(index);
        out.swap(index, swap_index);
    }
    out
}

proptest! {
    #[test]
    fn aggregation_is_invariant_under_input_permutation(
        specs in comment_bundle(),
        seed in any::<u64>(),
    ) {
        let comments = materialise(&specs);
        let permuted = shuffled(&comments, seed);

        let expected = aggregate_review_threads(&comments);
        let actual = aggregate_review_threads(&permuted);

        prop_assert_eq!(
            actual,
            expected,
            "aggregation must be invariant under input permutation"
        );
    }
}
