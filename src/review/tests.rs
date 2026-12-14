//! Unit tests for the review thread aggregate.

use std::collections::BTreeSet;

use rstest::rstest;

use super::{ReviewThread, aggregate_review_threads};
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

/// Returns the root-comment IDs of every thread, in output order.
fn thread_ids(threads: &[ReviewThread]) -> Vec<u64> {
    threads.iter().map(|thread| thread.id().as_u64()).collect()
}

/// Returns the comment IDs of the given thread, root first.
fn comment_ids(thread: &ReviewThread) -> Vec<u64> {
    thread.comments().iter().map(|comment| comment.id).collect()
}

#[rstest]
fn aggregate_of_empty_input_is_empty() {
    let threads = aggregate_review_threads(&[]);

    assert!(
        threads.is_empty(),
        "an empty slice must produce no threads, got {}",
        threads.len()
    );
}

#[rstest]
fn a_lone_root_forms_a_single_comment_thread() {
    let threads =
        aggregate_review_threads(&[comment(1, None, Some("2026-03-09T00:00:00Z"), "root")]);
    let thread = threads.first().expect("one root should yield one thread");

    assert_eq!(threads.len(), 1, "one root must yield exactly one thread");
    assert_eq!(thread.id().as_u64(), 1, "the thread id must be the root id");
    assert_eq!(
        comment_ids(thread),
        vec![1],
        "the root must be the only comment"
    );
    assert!(
        thread.replies().next().is_none(),
        "a lone root must expose no replies"
    );
}

#[rstest]
fn replies_are_ordered_and_the_root_is_always_first() {
    // The reply with the missing timestamp sorts before timestamped replies,
    // and the reply that predates the root still stays after it, because the
    // public contract stores the root at position 0 rather than interleaving.
    let threads = aggregate_review_threads(&[
        comment(2, Some(1), Some("2026-03-09T00:05:00Z"), "late reply"),
        comment(1, None, Some("2026-03-09T00:01:00Z"), "root"),
        comment(3, Some(1), None, "undated reply"),
        comment(4, Some(1), Some("2026-03-08T00:00:00Z"), "skewed reply"),
    ]);
    let thread = threads.first().expect("one root should yield one thread");
    let reply_order: Vec<u64> = thread.replies().map(|comment| comment.id).collect();

    assert_eq!(threads.len(), 1, "one root must yield exactly one thread");
    assert_eq!(thread.root().id, 1, "the root must be stored at position 0");
    assert_eq!(
        reply_order,
        vec![3, 4, 2],
        "replies must sort by (created_at, id) with absent timestamps first"
    );
}

#[rstest]
fn an_orphan_reply_becomes_its_own_observed_root() {
    let threads = aggregate_review_threads(&[comment(7, Some(999), None, "orphan")]);
    let thread = threads
        .first()
        .expect("an orphan should still yield a thread");

    assert_eq!(
        thread.id().as_u64(),
        7,
        "an orphan roots its own thread, not the missing parent"
    );
    assert_eq!(
        thread.root().in_reply_to_id,
        Some(999),
        "the orphan must keep its raw missing-parent metadata"
    );
}

#[rstest]
fn an_orphan_and_its_descendant_share_the_observed_root() {
    let threads = aggregate_review_threads(&[
        comment(7, Some(999), Some("2026-03-09T00:00:00Z"), "orphan"),
        comment(8, Some(7), Some("2026-03-09T00:01:00Z"), "descendant"),
    ]);
    let thread = threads
        .first()
        .expect("the observed root should form a thread");

    assert_eq!(threads.len(), 1, "orphan and descendant form one thread");
    assert_eq!(
        thread.id().as_u64(),
        7,
        "the observed root is the ingested orphan"
    );
    assert_eq!(
        comment_ids(thread),
        vec![7, 8],
        "the descendant must join the observed-root thread"
    );
}

#[rstest]
fn separate_orphans_naming_the_same_parent_stay_separate() {
    let threads = aggregate_review_threads(&[
        comment(7, Some(999), None, "first orphan"),
        comment(8, Some(999), None, "second orphan"),
    ]);

    assert_eq!(
        thread_ids(&threads),
        vec![7, 8],
        "orphans naming the same absent parent must not merge"
    );
}

#[rstest]
fn a_late_parent_re_roots_the_conversation() {
    let before = aggregate_review_threads(&[comment(7, Some(999), None, "orphan")]);
    let after = aggregate_review_threads(&[
        comment(999, None, Some("2026-03-09T00:00:00Z"), "arriving parent"),
        comment(7, Some(999), None, "orphan"),
    ]);
    let after_thread = after
        .first()
        .expect("the parent and reply should form one thread");

    assert_eq!(
        thread_ids(&before),
        vec![7],
        "the observed root is the reply before its parent arrives"
    );
    assert_eq!(
        thread_ids(&after),
        vec![999],
        "the same conversation re-roots once the parent is ingested"
    );
    assert_eq!(
        comment_ids(after_thread),
        vec![999, 7],
        "the conversation keeps both comments after re-rooting"
    );
}

#[rstest]
fn a_nested_chain_collapses_to_the_top_most_root() {
    let threads = aggregate_review_threads(&[
        comment(1, Some(2), None, "deepest reply"),
        comment(2, Some(3), None, "middle reply"),
        comment(3, None, None, "top root"),
    ]);
    let thread = threads.first().expect("the chain should form one thread");

    assert_eq!(
        threads.len(),
        1,
        "the nested chain must collapse to one thread"
    );
    assert_eq!(
        thread.id().as_u64(),
        3,
        "the stable key is the top-most root, not the immediate parent"
    );
    assert_eq!(
        comment_ids(thread),
        vec![3, 1, 2],
        "all three comments belong to the root thread, replies sorted by id"
    );
}

#[rstest]
fn thread_order_follows_earliest_timestamp_then_root_id() {
    let threads = aggregate_review_threads(&[
        comment(10, None, Some("2026-03-09T00:05:00Z"), "later thread"),
        comment(20, None, Some("2026-03-09T00:01:00Z"), "earliest thread"),
        comment(30, None, Some("2026-03-09T00:03:00Z"), "middle thread"),
    ]);

    assert_eq!(
        thread_ids(&threads),
        vec![20, 30, 10],
        "threads must order by earliest created_at across the thread"
    );
}

/// A reply predating another thread's root drives its own thread's earliest
/// timestamp, so ordering by the root alone would sort incorrectly.
#[rstest]
fn thread_order_uses_the_earliest_comment_not_the_root() {
    // Thread 10's root is later than thread 20's, but its reply makes the
    // thread start earlier. A root-only sort would place 20 first.
    let threads = aggregate_review_threads(&[
        comment(10, None, Some("2026-03-09T00:05:00Z"), "late root"),
        comment(11, Some(10), Some("2026-03-09T00:00:00Z"), "early reply"),
        comment(20, None, Some("2026-03-09T00:02:00Z"), "middle root"),
    ]);

    assert_eq!(
        thread_ids(&threads),
        vec![10, 20],
        "the earliest comment must drive the thread order, not the root timestamp"
    );
}

/// An undated thread sorts ahead of a dated one, even when only the dated
/// thread has a reply.
#[rstest]
fn undated_thread_sorts_before_dated_threads() {
    let threads = aggregate_review_threads(&[
        comment(40, None, Some("2026-03-09T00:00:00Z"), "dated root"),
        comment(41, Some(40), Some("2026-03-09T00:01:00Z"), "dated reply"),
        comment(30, None, None, "undated root"),
    ]);

    assert_eq!(
        thread_ids(&threads),
        vec![30, 40],
        "an undated thread must sort before a dated thread"
    );
}

/// A thread is undated when any member lacks a timestamp, even if its root is
/// dated and only a reply is missing one.
#[rstest]
fn thread_with_an_undated_reply_sorts_before_dated_threads() {
    // Thread 50's root is later than thread 60's, but its undated reply makes
    // the whole thread undated. A root-only sort would place 60 first.
    let threads = aggregate_review_threads(&[
        comment(50, None, Some("2026-03-09T00:05:00Z"), "later dated root"),
        comment(51, Some(50), None, "undated reply"),
        comment(60, None, Some("2026-03-09T00:00:00Z"), "earlier dated root"),
    ]);

    assert_eq!(
        thread_ids(&threads),
        vec![50, 60],
        "an undated reply must make its whole thread sort ahead of dated threads"
    );
}

#[rstest]
fn threads_with_equal_timestamps_break_ties_on_root_id() {
    let threads = aggregate_review_threads(&[
        comment(9, None, Some("2026-03-09T00:00:00Z"), "same time"),
        comment(4, None, Some("2026-03-09T00:00:00Z"), "same time"),
    ]);

    assert_eq!(
        thread_ids(&threads),
        vec![4, 9],
        "equal timestamps must break ties on the root id"
    );
}

#[rstest]
fn equal_timestamp_replies_break_ties_on_id() {
    let threads = aggregate_review_threads(&[
        comment(1, None, Some("2026-03-09T00:00:00Z"), "root"),
        comment(6, Some(1), Some("2026-03-09T00:00:00Z"), "reply six"),
        comment(3, Some(1), Some("2026-03-09T00:00:00Z"), "reply three"),
    ]);
    let thread = threads.first().expect("one root should yield one thread");

    assert_eq!(
        comment_ids(thread),
        vec![1, 3, 6],
        "equal-timestamp replies must break ties on id"
    );
}

#[rstest]
fn a_cycle_terminates_and_emits_each_comment_once() {
    // Neither comment is reachable as a root, so the first-revisit rule roots
    // the cycle at the lowest id it returns to.
    let threads = aggregate_review_threads(&[
        comment(5, Some(6), Some("2026-03-09T00:00:00Z"), "first"),
        comment(6, Some(5), Some("2026-03-09T00:01:00Z"), "second"),
    ]);
    let thread = threads.first().expect("the cycle should yield a thread");

    assert_eq!(threads.len(), 1, "a two-node cycle must not hang or split");
    assert_eq!(
        thread.id().as_u64(),
        5,
        "the cycle roots at its first revisit"
    );
    assert_eq!(
        comment_ids(thread),
        vec![5, 6],
        "every comment in the cycle must be emitted exactly once"
    );
}

#[rstest]
fn duplicate_ids_collapse_to_the_last_occurrence() {
    let threads = aggregate_review_threads(&[
        comment(1, None, Some("2026-03-09T00:00:00Z"), "original"),
        comment(2, Some(1), Some("2026-03-09T00:01:00Z"), "reply"),
        comment(1, None, Some("2026-03-09T00:02:00Z"), "replacement"),
    ]);

    assert_eq!(
        threads.len(),
        1,
        "a duplicate id must not create a second thread"
    );
    assert_eq!(
        threads
            .first()
            .expect("the surviving thread")
            .root()
            .body
            .as_deref(),
        Some("replacement"),
        "the last occurrence of a duplicate id must win"
    );
}

#[rstest]
fn output_is_a_permutation_of_the_input_with_root_at_zero() {
    let input = vec![
        comment(1, None, Some("2026-03-09T00:00:00Z"), "root"),
        comment(2, Some(1), Some("2026-03-09T00:01:00Z"), "reply"),
        comment(7, Some(999), None, "orphan"),
        comment(999, None, Some("2026-03-09T00:02:00Z"), "separate root"),
    ];
    let expected: BTreeSet<u64> = input.iter().map(|comment| comment.id).collect();
    let threads = aggregate_review_threads(&input);
    let actual: BTreeSet<u64> = threads
        .iter()
        .flat_map(|thread| thread.comments().iter().map(|comment| comment.id))
        .collect();

    assert_eq!(
        actual, expected,
        "every input comment must appear exactly once in the output"
    );
    assert!(
        threads
            .iter()
            .all(|thread| thread.comments().first().map(|comment| comment.id)
                == Some(thread.root().id)),
        "every thread must store its root at position 0"
    );
}
