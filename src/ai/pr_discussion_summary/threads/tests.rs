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

    assert_eq!(threads.len(), 1);
    assert_eq!(first_thread.root_comment.id, 1);
    assert_eq!(first_thread.related_comment_ids.len(), 2);
    assert_eq!(first_comment.comment_id.as_u64(), 1);
    assert_eq!(second_comment.comment_id.as_u64(), 2);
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

    assert_eq!(first_thread.file_path, "(general discussion)");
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
        Some(CommentVerificationStatus::Verified)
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

    assert_eq!(threads.len(), 1);
    assert_eq!(first_thread.root_comment.id, 7);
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
    is_verified: bool,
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
            is_verified: comment.verification_status == Some(CommentVerificationStatus::Verified),
        })
        .collect()
}

fn gc(
    comment_id: u64,
    is_root: bool,
    author: &str,
    body: &str,
    created_at: Option<&str>,
    is_verified: bool,
) -> GoldenComment {
    GoldenComment {
        comment_id,
        is_root,
        author: Some(author.to_owned()),
        body: body.to_owned(),
        created_at: created_at.map(str::to_owned),
        is_verified,
    }
}

fn expected_nested_thread() -> GoldenThread {
    GoldenThread {
        root_id: 3,
        file_path: "src/nested.rs".to_owned(),
        related_comment_ids: vec![5, 4, 3],
        comments: vec![
            gc(
                5,
                false,
                "frank",
                "nested leaf",
                Some("2026-03-09T00:02:00Z"),
                false,
            ),
            gc(
                4,
                false,
                "gina",
                "nested middle",
                Some("2026-03-09T00:02:30Z"),
                false,
            ),
            gc(
                3,
                true,
                "hank",
                "nested root",
                Some("2026-03-09T00:03:00Z"),
                false,
            ),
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
                gc(
                    7,
                    true,
                    "ivy",
                    "orphan root",
                    Some("2026-03-09T00:04:00Z"),
                    false,
                ),
                gc(
                    8,
                    false,
                    "jack",
                    "orphan descendant",
                    Some("2026-03-09T00:04:30Z"),
                    false,
                ),
            ],
        },
        GoldenThread {
            root_id: 9,
            file_path: "(general discussion)".to_owned(),
            related_comment_ids: vec![9],
            comments: vec![gc(
                9,
                true,
                "kate",
                "second orphan",
                Some("2026-03-09T00:05:00Z"),
                false,
            )],
        },
    ]
}

fn expected_early_thread() -> GoldenThread {
    GoldenThread {
        root_id: 10,
        file_path: "src/early.rs".to_owned(),
        related_comment_ids: vec![12, 11, 10, 13],
        comments: vec![
            gc(12, false, "dora", "(no comment text)", None, false),
            gc(
                11,
                false,
                "carol",
                "reply predating root",
                Some("2026-03-08T23:00:00Z"),
                true,
            ),
            gc(
                10,
                true,
                "bob",
                "earlier root",
                Some("2026-03-09T00:01:00Z"),
                false,
            ),
            gc(
                13,
                false,
                "erin",
                "same timestamp as root",
                Some("2026-03-09T00:01:00Z"),
                false,
            ),
        ],
    }
}

fn expected_late_thread() -> GoldenThread {
    GoldenThread {
        root_id: 20,
        file_path: "src/late.rs".to_owned(),
        related_comment_ids: vec![20],
        comments: vec![gc(
            20,
            true,
            "alice",
            "later root",
            Some("2026-03-09T00:09:00Z"),
            false,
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
