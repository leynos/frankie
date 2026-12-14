//! Unit and golden-output tests for the `threads` module.

use std::collections::HashMap;

use rstest::rstest;

use super::build_discussion_threads;
use crate::ai::pr_discussion_summary::PrDiscussionSummaryRequest;
use crate::ai::pr_discussion_summary::ordering_fixture::ordering_hazard_fixture;
use crate::github::ReviewComment;
use crate::github::models::test_support::minimal_review;
use crate::verification::{
    CommentVerificationEvidence, CommentVerificationEvidenceKind, CommentVerificationResult,
    CommentVerificationStatus, GithubCommentId,
};

fn thread_comments() -> Vec<ReviewComment> {
    vec![
        ReviewComment {
            id: 2,
            in_reply_to_id: Some(1),
            body: Some("reply".to_owned()),
            created_at: Some("2026-03-09T00:01:00Z".to_owned()),
            ..minimal_review(2, "reply", "bob")
        },
        ReviewComment {
            id: 1,
            file_path: Some("src/main.rs".to_owned()),
            created_at: Some("2026-03-09T00:00:00Z".to_owned()),
            ..minimal_review(1, "root", "alice")
        },
    ]
}

#[rstest]
fn build_discussion_threads_collapses_replies_into_one_root_thread() {
    let request = PrDiscussionSummaryRequest::new(42, None, thread_comments());

    let threads = build_discussion_threads(&request);
    let first_thread = threads.first().expect("thread root should be present");
    let first_comment = first_thread
        .comments
        .first()
        .expect("root comment should be the first item");
    let second_comment = first_thread
        .comments
        .get(1)
        .expect("reply comment should be the second item");

    assert_eq!(threads.len(), 1, "one root must yield exactly one thread");
    assert_eq!(
        first_thread.root_comment.id, 1,
        "the thread root must be comment 1"
    );
    assert_eq!(
        first_thread.related_comment_ids.len(),
        2,
        "the root must relate the root and its reply"
    );
    assert_eq!(
        first_comment.comment_id.as_u64(),
        1,
        "the root comment must sort first"
    );
    assert_eq!(
        second_comment.comment_id.as_u64(),
        2,
        "the reply comment must sort second"
    );
}

#[rstest]
fn build_discussion_threads_uses_general_discussion_fallback_for_missing_file() {
    let request = PrDiscussionSummaryRequest::new(
        42,
        None,
        vec![ReviewComment {
            file_path: None,
            ..minimal_review(1, "general", "alice")
        }],
    );

    let threads = build_discussion_threads(&request);
    let first_thread = threads
        .first()
        .expect("general discussion thread should exist");

    assert_eq!(
        first_thread.file_path, "(general discussion)",
        "a root without a file path must use the general-discussion fallback"
    );
}

#[rstest]
fn build_discussion_threads_attaches_verification_status_when_available() {
    let verification = CommentVerificationResult::new(
        GithubCommentId::new(1),
        "head".to_owned(),
        CommentVerificationStatus::Verified,
        CommentVerificationEvidence {
            kind: CommentVerificationEvidenceKind::LineChanged,
            message: None,
        },
    );
    let request =
        PrDiscussionSummaryRequest::new(42, None, vec![minimal_review(1, "root", "alice")])
            .with_verification_results(HashMap::from([(GithubCommentId::new(1), verification)]));

    let threads = build_discussion_threads(&request);
    let first_thread = threads.first().expect("verified thread should exist");
    let first_comment = first_thread
        .comments
        .first()
        .expect("verified thread should keep the root comment");

    assert_eq!(
        first_comment.verification_status,
        Some(CommentVerificationStatus::Verified),
        "the cached verification status must be attached to the comment"
    );
}

#[rstest]
fn build_discussion_threads_treats_orphan_reply_as_its_own_root() {
    let request = PrDiscussionSummaryRequest::new(
        42,
        None,
        vec![ReviewComment {
            id: 7,
            in_reply_to_id: Some(999),
            ..minimal_review(7, "orphan", "alice")
        }],
    );

    let threads = build_discussion_threads(&request);
    let first_thread = threads.first().expect("orphan reply thread should exist");

    assert_eq!(
        threads.len(),
        1,
        "an orphan reply must not create extra threads"
    );
    assert_eq!(
        first_thread.root_comment.id, 7,
        "an orphan reply must root its own thread"
    );
}

/// Captures the exact prompt-visible projection of one thread.
#[derive(Debug, PartialEq, Eq)]
struct GoldenThread {
    root_id: u64,
    file_path: String,
    related_comment_ids: Vec<u64>,
    comments: Vec<GoldenComment>,
}

/// Captures the per-comment prompt-visible fields.
#[derive(Debug, PartialEq, Eq)]
struct GoldenComment {
    comment_id: u64,
    is_root: bool,
    author: Option<String>,
    body: String,
    created_at: Option<String>,
    verification: Option<CommentVerificationStatus>,
}

fn golden_comments(comments: &[super::DiscussionThreadComment]) -> Vec<GoldenComment> {
    comments
        .iter()
        .map(|comment| GoldenComment {
            comment_id: comment.comment_id.as_u64(),
            is_root: comment.is_root,
            author: comment.author.clone(),
            body: comment.body.clone(),
            created_at: comment.created_at.clone(),
            verification: comment.verification_status,
        })
        .collect()
}

/// A golden comment with the given root flag, author, and body.
///
/// Timestamps vary per fixture case, so callers use the `gc_*` builders
/// below; this core constructor keeps the argument count within the lint
/// threshold.
fn gc(comment_id: u64, is_root: bool, author: &str, body: &str) -> GoldenComment {
    GoldenComment {
        comment_id,
        is_root,
        author: Some(author.to_owned()),
        body: body.to_owned(),
        created_at: None,
        verification: None,
    }
}

/// A non-root golden comment the thread builder dates explicitly.
fn gc_at(created_at: &str, comment: GoldenComment) -> GoldenComment {
    GoldenComment {
        created_at: Some(created_at.to_owned()),
        ..comment
    }
}

/// A golden comment carrying a verified status.
fn gc_verified(comment_id: u64, author: &str, created_at: &str, body: &str) -> GoldenComment {
    GoldenComment {
        verification: Some(CommentVerificationStatus::Verified),
        ..gc_at(created_at, gc(comment_id, false, author, body))
    }
}

fn expected_nested_thread() -> GoldenThread {
    GoldenThread {
        root_id: 3,
        file_path: "src/nested.rs".to_owned(),
        related_comment_ids: vec![5, 4, 3],
        comments: vec![
            gc_at("2026-03-09T00:02:00Z", gc(5, false, "frank", "nested leaf")),
            gc_at(
                "2026-03-09T00:02:30Z",
                gc(4, false, "gina", "nested middle"),
            ),
            gc_at("2026-03-09T00:03:00Z", gc(3, true, "hank", "nested root")),
        ],
    }
}

fn expected_orphan_threads() -> Vec<GoldenThread> {
    vec![
        GoldenThread {
            root_id: 7,
            file_path: "(general discussion)".to_owned(),
            related_comment_ids: vec![7, 8],
            comments: vec![
                gc_at("2026-03-09T00:04:00Z", gc(7, true, "ivy", "orphan root")),
                gc_at(
                    "2026-03-09T00:04:30Z",
                    gc(8, false, "jack", "orphan descendant"),
                ),
            ],
        },
        GoldenThread {
            root_id: 9,
            file_path: "(general discussion)".to_owned(),
            related_comment_ids: vec![9],
            comments: vec![gc_at(
                "2026-03-09T00:05:00Z",
                gc(9, true, "kate", "second orphan"),
            )],
        },
    ]
}

fn expected_early_thread() -> GoldenThread {
    GoldenThread {
        root_id: 10,
        file_path: "src/early.rs".to_owned(),
        related_comment_ids: vec![12, 11, 6, 10, 13],
        comments: vec![
            gc(12, false, "dora", "(no comment text)"),
            gc_verified(11, "carol", "2026-03-08T23:00:00Z", "reply predating root"),
            gc_at(
                "2026-03-09T00:01:00Z",
                gc(6, false, "finn", "lower id, same timestamp"),
            ),
            gc_at("2026-03-09T00:01:00Z", gc(10, true, "bob", "earlier root")),
            gc_at(
                "2026-03-09T00:01:00Z",
                gc(13, false, "erin", "same timestamp as root"),
            ),
        ],
    }
}

fn expected_late_thread() -> GoldenThread {
    GoldenThread {
        root_id: 20,
        file_path: "src/late.rs".to_owned(),
        related_comment_ids: vec![20],
        comments: vec![gc_at(
            "2026-03-09T00:09:00Z",
            gc(20, true, "alice", "later root"),
        )],
    }
}

fn expected_golden() -> Vec<GoldenThread> {
    let mut expected = vec![expected_nested_thread()];
    expected.extend(expected_orphan_threads());
    expected.push(expected_early_thread());
    expected.push(expected_late_thread());
    expected
}

#[rstest]
fn build_discussion_threads_preserves_ordering_golden() {
    let verification = CommentVerificationResult::new(
        GithubCommentId::new(11),
        "head".to_owned(),
        CommentVerificationStatus::Verified,
        CommentVerificationEvidence {
            kind: CommentVerificationEvidenceKind::LineChanged,
            message: None,
        },
    );
    let request =
        PrDiscussionSummaryRequest::new(42, Some("Ordering".to_owned()), ordering_hazard_fixture())
            .with_verification_results(HashMap::from([(GithubCommentId::new(11), verification)]));

    let threads = build_discussion_threads(&request);
    // The projection must carry each fixture root payload verbatim (lossless),
    // not merely its id, so a representative field is compared to the input.
    for thread in &threads {
        let source = ordering_hazard_fixture()
            .into_iter()
            .find(|comment| comment.id == thread.root_comment.id)
            .expect("every projected root must exist in the fixture");
        assert_eq!(
            thread.root_comment, source,
            "root {} must be preserved losslessly",
            thread.root_comment.id
        );
    }
    let golden: Vec<GoldenThread> = threads
        .iter()
        .map(|thread| GoldenThread {
            root_id: thread.root_comment.id,
            file_path: thread.file_path.clone(),
            related_comment_ids: thread
                .related_comment_ids
                .iter()
                .map(|id| id.as_u64())
                .collect(),
            comments: golden_comments(&thread.comments),
        })
        .collect();

    // Threads follow numeric root order, not earliest-timestamp order, and all
    // comments (including the root) are chronological by (created_at, id).
    assert_eq!(
        golden,
        expected_golden(),
        "the AI projection must keep numeric root order and chronological comments"
    );
}
