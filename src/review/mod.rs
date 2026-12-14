//! Host-neutral review-thread aggregation.
//!
//! Frankie's GitHub adapter returns raw [`ReviewComment`] payloads with an
//! `in_reply_to_id` link, but no derived thread structure. This module turns
//! that flat slice into deterministic [`ReviewThread`] aggregates: a stable
//! root identity, the root comment, and chronologically ordered replies, while
//! preserving every raw payload losslessly.
//!
//! The aggregate depends only on [`frankie::github::ReviewComment`] and the
//! standard library, so embedding hosts can consume it without importing
//! `frankie::tui`, `frankie::ai`, or `frankie::persistence`. It is the home for
//! forthcoming `ReviewAnchor` and `ReviewSyncDelta` contracts.
//!
//! # Orphan re-rooting
//!
//! A reply whose parent is absent from the input becomes its own observed root.
//! If a later sync ingests that missing parent, the same conversation re-roots
//! under the parent's id. Consumers that cache by [`ReviewThreadId`] across
//! syncs must treat a stored id as a snapshot, not a permanent key.
//!
//! [`frankie::github::ReviewComment`]: crate::github::ReviewComment

use std::collections::BTreeMap;
use std::fmt;

use crate::github::ReviewComment;

#[cfg(test)]
#[path = "property_tests.rs"]
mod property_tests;
#[cfg(test)]
#[path = "tests.rs"]
mod tests;

/// Stable identity of a review thread.
///
/// `ReviewThreadId` is intentionally opaque: it has no public `u64`
/// constructor and no `u64` accessor. Only [`aggregate_review_threads`]
/// produces instances, so an id always names a real root comment in the input
/// slice. Consumers compare ids by equality, hash them into caches through
/// [`std::hash::Hash`], and render them for logs through [`std::fmt::Display`].
///
/// Today the underlying value equals the GitHub comment id of the thread-root
/// comment. That representation is an implementation detail: when GitHub
/// GraphQL `PullRequestReviewThread.id` is integrated in a later roadmap item,
/// `ReviewThreadId` will continue to mean "stable key for the thread root".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ReviewThreadId(u64);

impl ReviewThreadId {
    /// Wraps a comment id that the aggregate has already validated as a root.
    const fn from_comment_id(comment_id: u64) -> Self {
        Self(comment_id)
    }

    /// Returns the underlying comment id for crate-internal tests.
    #[cfg(test)]
    #[must_use]
    pub(crate) const fn as_u64(self) -> u64 {
        self.0
    }
}

impl fmt::Display for ReviewThreadId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0)
    }
}

/// Host-neutral aggregate of one review conversation.
///
/// Fields are private and values are built only by [`aggregate_review_threads`],
/// which guarantees that the stored [`root`](Self::root) equals
/// [`comments`](Self::comments)`[0]`, that the conversation is non-empty, and
/// that the replies sort by `(created_at, id)`. Raw [`ReviewComment`] payloads
/// are stored verbatim, so no field is lost during aggregation.
///
/// Resolution status is deliberately absent: Frankie has no sync source that
/// produces a meaningful value yet, and advertising unreachable states would
/// force a contract reshape when native thread metadata lands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewThread {
    id: ReviewThreadId,
    root: ReviewComment,
    comments: Vec<ReviewComment>,
}

impl ReviewThread {
    /// Builds a thread from an observed root and its replies.
    ///
    /// The CLI sort key matches the reply contract: absent timestamps sort
    /// first, then the remaining replies order by timestamp and numeric id.
    fn new(root: &ReviewComment, mut replies: Vec<ReviewComment>) -> Self {
        replies.sort_by(|left, right| {
            (left.created_at.as_deref(), left.id).cmp(&(right.created_at.as_deref(), right.id))
        });
        let mut comments = Vec::with_capacity(replies.len().saturating_add(1));
        comments.push(root.clone());
        comments.extend(replies);
        Self {
            id: ReviewThreadId::from_comment_id(root.id),
            root: root.clone(),
            comments,
        }
    }

    /// The thread's stable identity.
    ///
    /// # Examples
    ///
    /// ```
    /// use frankie::github::ReviewComment;
    /// use frankie::review::aggregate_review_threads;
    ///
    /// let threads = aggregate_review_threads(&[ReviewComment { id: 42, ..ReviewComment::default() }]);
    /// assert_eq!(threads[0].id().to_string(), "42", "the thread id must render the root id");
    /// ```
    #[must_use]
    pub const fn id(&self) -> ReviewThreadId {
        self.id
    }

    /// The root comment, which is always also `comments()[0]`.
    ///
    /// The root is stored directly, so this accessor cannot panic and needs no
    /// slice lookup.
    ///
    /// # Examples
    ///
    /// ```
    /// use frankie::github::ReviewComment;
    /// use frankie::review::aggregate_review_threads;
    ///
    /// let root = ReviewComment { id: 1, ..ReviewComment::default() };
    /// let threads = aggregate_review_threads(&[root]);
    /// assert_eq!(threads[0].root().id, 1, "the root comment must be the single input");
    /// ```
    #[must_use]
    pub const fn root(&self) -> &ReviewComment {
        &self.root
    }

    /// The full ordered conversation, root first.
    ///
    /// # Examples
    ///
    /// ```
    /// use frankie::github::ReviewComment;
    /// use frankie::review::aggregate_review_threads;
    ///
    /// let root = ReviewComment { id: 1, ..ReviewComment::default() };
    /// let reply = ReviewComment {
    ///     id: 2,
    ///     in_reply_to_id: Some(1),
    ///     ..ReviewComment::default()
    /// };
    /// let threads = aggregate_review_threads(&[reply, root]);
    /// assert_eq!(threads[0].comments().len(), 2, "root and reply must form one thread");
    /// assert_eq!(
    ///     threads[0].comments()[0].id,
    ///     1,
    ///     "the root must be stored at position 0"
    /// );
    /// ```
    #[must_use]
    pub const fn comments(&self) -> &[ReviewComment] {
        self.comments.as_slice()
    }

    /// Replies only, in `(created_at, id)` order.
    ///
    /// # Examples
    ///
    /// ```
    /// use frankie::github::ReviewComment;
    /// use frankie::review::aggregate_review_threads;
    ///
    /// let root = ReviewComment { id: 1, ..ReviewComment::default() };
    /// let reply = ReviewComment {
    ///     id: 2,
    ///     in_reply_to_id: Some(1),
    ///     ..ReviewComment::default()
    /// };
    /// let threads = aggregate_review_threads(&[root, reply]);
    /// let reply_ids: Vec<u64> = threads[0].replies().map(|comment| comment.id).collect();
    /// assert_eq!(reply_ids, vec![2], "the reply must be exposed without the root");
    /// ```
    pub fn replies(&self) -> impl Iterator<Item = &ReviewComment> {
        self.comments.iter().skip(1)
    }

    /// Earliest timestamp across the thread, or `None` when any comment lacks
    /// one, so undated conversations sort ahead of dated ones.
    fn earliest_created_at(&self) -> Option<&str> {
        if self
            .comments
            .iter()
            .any(|comment| comment.created_at.is_none())
        {
            return None;
        }
        self.comments
            .iter()
            .filter_map(|comment| comment.created_at.as_deref())
            .min()
    }
}

/// Walks the parent chain to its fix-point, breaking cycles on first revisit.
///
/// The walk stops when a comment has no parent, when its parent is absent from
/// the input (an orphan), or when it would revisit a comment already seen. On a
/// cycle, the observed root is the lowest id in the cycle segment, which keeps
/// the result deterministic for any input permutation.
fn observed_root(comment_id: u64, index: &BTreeMap<u64, &ReviewComment>) -> u64 {
    let mut visited = vec![comment_id];
    let mut current = comment_id;

    loop {
        let Some(parent_id) = index
            .get(&current)
            .and_then(|comment| comment.in_reply_to_id)
        else {
            return current;
        };
        if !index.contains_key(&parent_id) {
            return current;
        }
        if let Some(position) = visited.iter().position(|seen| *seen == parent_id) {
            let (_, cycle) = visited.split_at(position);
            return cycle.iter().copied().min().unwrap_or(parent_id);
        }
        visited.push(parent_id);
        current = parent_id;
    }
}

/// Builds deterministic review-thread aggregates from a slice of raw comments.
///
/// The stable root key comes from walking each `in_reply_to_id` chain to a
/// fix-point. For complete, one-level REST data this agrees with the roadmap
/// shortcut `in_reply_to_id.unwrap_or(id)`. Orphan replies whose root is absent
/// become observed roots, and any ingested descendants join their thread.
/// Separate orphans naming the same absent parent remain separate threads.
/// Cycles terminate deterministically, and duplicate ids collapse to the last
/// occurrence in input order, so the function never panics or hangs.
///
/// Each thread stores its root at position `0` and sorts only the replies by
/// `(created_at, id)`. Threads are returned in `(earliest created_at, root id)`
/// order, so for input with unique comment ids (the GitHub guarantee) the
/// result is identical for any permutation of the input. With duplicate ids the
/// last occurrence in input order wins, so permutation invariance does not hold
/// for that malformed input.
///
/// # Orphan re-rooting hazard
///
/// A thread keyed `N` today may be keyed `M` after a future sync brings in the
/// missing parent. Embedders that cache by [`ReviewThreadId`] across syncs must
/// be prepared for the id to change for the same conversation. The 2.1.4
/// `ReviewSyncDelta` contract will surface this explicitly; until then, treat
/// any persisted [`ReviewThreadId`] as a snapshot of "the thread as last
/// observed".
///
/// # Examples
///
/// A root-only comment yields a single-comment thread:
///
/// ```
/// use frankie::ReviewComment;
/// use frankie::review::aggregate_review_threads;
///
/// let threads = aggregate_review_threads(&[ReviewComment { id: 1, ..ReviewComment::default() }]);
/// assert_eq!(threads.len(), 1, "one root must yield one thread");
/// assert_eq!(
///     threads[0].comments().len(),
///     1,
///     "a root-only comment must yield a single-comment thread"
/// );
/// ```
///
/// A reply joins its root, so the conversation is one thread:
///
/// ```
/// use frankie::github::ReviewComment;
/// use frankie::review::aggregate_review_threads;
///
/// let root = ReviewComment { id: 1, ..ReviewComment::default() };
/// let reply = ReviewComment {
///     id: 2,
///     in_reply_to_id: Some(1),
///     ..ReviewComment::default()
/// };
/// let threads = aggregate_review_threads(&[reply, root]);
/// assert_eq!(threads.len(), 1, "a root and its reply must form one thread");
/// assert_eq!(
///     threads[0].id().to_string(),
///     "1",
///     "the thread id must be the root comment id"
/// );
/// ```
///
/// An orphan reply roots its own thread rather than the absent parent:
///
/// ```
/// use frankie::github::ReviewComment;
/// use frankie::review::aggregate_review_threads;
///
/// let orphan = ReviewComment {
///     id: 7,
///     in_reply_to_id: Some(999),
///     ..ReviewComment::default()
/// };
/// let threads = aggregate_review_threads(&[orphan]);
/// assert_eq!(
///     threads[0].id().to_string(),
///     "7",
///     "an orphan must root its own thread, not the missing parent"
/// );
/// assert_eq!(
///     threads[0].root().in_reply_to_id,
///     Some(999),
///     "the orphan must keep its raw missing-parent metadata"
/// );
/// ```
#[must_use]
pub fn aggregate_review_threads(comments: &[ReviewComment]) -> Vec<ReviewThread> {
    let index: BTreeMap<u64, &ReviewComment> = comments
        .iter()
        .map(|comment| (comment.id, comment))
        .collect();

    let mut grouped: BTreeMap<u64, Vec<&ReviewComment>> = BTreeMap::new();
    for comment in index.values().copied() {
        grouped
            .entry(observed_root(comment.id, &index))
            .or_default()
            .push(comment);
    }

    let mut threads: Vec<ReviewThread> = grouped
        .into_iter()
        .filter_map(|(root_id, members)| {
            let root = index.get(&root_id).copied()?;
            let replies = members
                .into_iter()
                .filter(|member| member.id != root_id)
                .cloned()
                .collect();
            Some(ReviewThread::new(root, replies))
        })
        .collect();

    threads.sort_by(|left, right| {
        left.earliest_created_at()
            .cmp(&right.earliest_created_at())
            .then(left.id.cmp(&right.id))
    });
    threads
}
