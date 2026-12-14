//! Deterministic discussion-thread construction for PR summaries.

use crate::github::ReviewComment;
use crate::verification::{CommentVerificationResult, CommentVerificationStatus, GithubCommentId};

use super::model::{GENERAL_DISCUSSION_FILE_PATH, PrDiscussionSummaryRequest};

/// Prompt-ready thread representation built from review comments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DiscussionThread {
    /// Root comment anchoring the thread.
    pub root_comment: ReviewComment,
    /// Stable file-path grouping key.
    pub file_path: String,
    /// Comments belonging to the thread in deterministic order.
    pub comments: Vec<DiscussionThreadComment>,
    /// Stable list of related comment IDs.
    pub related_comment_ids: Vec<GithubCommentId>,
}

/// Prompt-ready comment record within a discussion thread.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DiscussionThreadComment {
    /// GitHub review-comment identifier.
    pub comment_id: GithubCommentId,
    /// Whether this comment is the thread root.
    pub is_root: bool,
    /// Reviewer login if available.
    pub author: Option<String>,
    /// Normalized comment body text.
    pub body: String,
    /// Creation timestamp used for deterministic ordering.
    pub created_at: Option<String>,
    /// Cached verification status, if available.
    pub verification_status: Option<CommentVerificationStatus>,
}

/// Builds deterministic discussion threads from review comments.
///
/// Root reconstruction is delegated to the host-neutral
/// [`crate::review::aggregate_review_threads`]. The AI projection then restores
/// its own prompt contract: threads sort by numeric root id, and every comment
/// (root included) sorts by `(created_at, id)`.
#[must_use]
pub(crate) fn build_discussion_threads(
    request: &PrDiscussionSummaryRequest,
) -> Vec<DiscussionThread> {
    let mut threads: Vec<DiscussionThread> =
        crate::review::aggregate_review_threads(request.review_comments())
            .iter()
            .map(|thread| project_thread(thread, request))
            .collect();
    threads.sort_by_key(|thread| thread.root_comment.id);
    threads
}

/// Projects one host-neutral thread into its prompt-ready representation.
fn project_thread(
    thread: &crate::review::ReviewThread,
    request: &PrDiscussionSummaryRequest,
) -> DiscussionThread {
    let root_comment = thread.root().clone();
    // The aggregate stores the root first; the prompt interleaves the whole
    // conversation chronologically, so a reply can precede its root here.
    let mut ordered: Vec<&ReviewComment> = thread.comments().iter().collect();
    ordered.sort_by_key(|comment| (comment.created_at.as_deref(), comment.id));

    let comments: Vec<DiscussionThreadComment> = ordered
        .into_iter()
        .map(|comment| DiscussionThreadComment {
            comment_id: comment.id.into(),
            is_root: comment.id == root_comment.id,
            author: comment.author.clone(),
            body: normalized_body(comment),
            created_at: comment.created_at.clone(),
            verification_status: request
                .verification_results()
                .get(&GithubCommentId::from(comment.id))
                .map(CommentVerificationResult::status),
        })
        .collect();
    let related_comment_ids = comments.iter().map(|comment| comment.comment_id).collect();

    DiscussionThread {
        file_path: root_comment
            .file_path
            .clone()
            .unwrap_or_else(|| GENERAL_DISCUSSION_FILE_PATH.to_owned()),
        root_comment,
        comments,
        related_comment_ids,
    }
}

fn normalized_body(comment: &ReviewComment) -> String {
    let body = comment
        .body
        .as_deref()
        .unwrap_or("(no comment text)")
        .trim();
    if body.is_empty() {
        "(no comment text)".to_owned()
    } else {
        body.to_owned()
    }
}

#[cfg(test)]
#[path = "threads/tests.rs"]
mod tests;
