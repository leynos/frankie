//! Shared ordering-hazard fixture for AI summary prompt regression tests.
//!
//! Both the deterministic thread projection and the serialized prompt use this
//! input, so a change to comment or thread ordering breaks a single shared
//! fixture rather than two divergent ones.

use crate::github::ReviewComment;
use crate::github::models::test_support::minimal_review;

/// The later root whose numeric id contradicts its timestamp.
fn late_root() -> Vec<ReviewComment> {
    vec![ReviewComment {
        id: 20,
        file_path: Some("src/late.rs".to_owned()),
        created_at: Some("2026-03-09T00:09:00Z".to_owned()),
        ..minimal_review(20, "later root", "alice")
    }]
}

/// The earlier root with an undated reply, a reply predating the root, and a
/// reply sharing the root's timestamp.
fn early_thread() -> Vec<ReviewComment> {
    vec![
        ReviewComment {
            id: 10,
            file_path: Some("src/early.rs".to_owned()),
            created_at: Some("2026-03-09T00:01:00Z".to_owned()),
            ..minimal_review(10, "earlier root", "bob")
        },
        ReviewComment {
            id: 11,
            in_reply_to_id: Some(10),
            file_path: Some("src/early.rs".to_owned()),
            created_at: Some("2026-03-08T23:00:00Z".to_owned()),
            ..minimal_review(11, "reply predating root", "carol")
        },
        ReviewComment {
            id: 12,
            in_reply_to_id: Some(10),
            file_path: Some("src/early.rs".to_owned()),
            created_at: None,
            body: Some(String::new()),
            ..minimal_review(12, "", "dora")
        },
        ReviewComment {
            id: 13,
            in_reply_to_id: Some(10),
            file_path: Some("src/early.rs".to_owned()),
            created_at: Some("2026-03-09T00:01:00Z".to_owned()),
            ..minimal_review(13, "same timestamp as root", "erin")
        },
        ReviewComment {
            id: 6,
            in_reply_to_id: Some(10),
            file_path: Some("src/early.rs".to_owned()),
            created_at: Some("2026-03-09T00:01:00Z".to_owned()),
            ..minimal_review(6, "lower id, same timestamp", "finn")
        },
    ]
}

/// A nested chain where each reply points at an eventually ingested parent.
fn nested_thread() -> Vec<ReviewComment> {
    vec![
        ReviewComment {
            id: 5,
            in_reply_to_id: Some(4),
            created_at: Some("2026-03-09T00:02:00Z".to_owned()),
            ..minimal_review(5, "nested leaf", "frank")
        },
        ReviewComment {
            id: 4,
            in_reply_to_id: Some(3),
            created_at: Some("2026-03-09T00:02:30Z".to_owned()),
            ..minimal_review(4, "nested middle", "gina")
        },
        ReviewComment {
            id: 3,
            file_path: Some("src/nested.rs".to_owned()),
            created_at: Some("2026-03-09T00:03:00Z".to_owned()),
            ..minimal_review(3, "nested root", "hank")
        },
    ]
}

/// An orphan with a descendant plus a second orphan naming the same absent
/// parent, proving the two observed roots stay separate.
fn orphan_threads() -> Vec<ReviewComment> {
    vec![
        ReviewComment {
            id: 7,
            in_reply_to_id: Some(999),
            created_at: Some("2026-03-09T00:04:00Z".to_owned()),
            ..minimal_review(7, "orphan root", "ivy")
        },
        ReviewComment {
            id: 8,
            in_reply_to_id: Some(7),
            created_at: Some("2026-03-09T00:04:30Z".to_owned()),
            ..minimal_review(8, "orphan descendant", "jack")
        },
        ReviewComment {
            id: 9,
            in_reply_to_id: Some(999),
            created_at: Some("2026-03-09T00:05:00Z".to_owned()),
            ..minimal_review(9, "second orphan", "kate")
        },
    ]
}

/// Fixture that exercises every ordering hazard the prompt contract guards.
///
/// It pairs a numeric root order that disagrees with the earliest-timestamp
/// order (root 20 opens the conversation but root 10 sorts first by id), an
/// undated reply, replies sharing a timestamp, a reply that predates its root,
/// a nested chain, an orphan with a descendant, and a second orphan naming the
/// same absent parent.
pub(crate) fn ordering_hazard_fixture() -> Vec<ReviewComment> {
    late_root()
        .into_iter()
        .chain(early_thread())
        .chain(nested_thread())
        .chain(orphan_threads())
        .collect()
}
