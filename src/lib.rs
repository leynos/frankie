//! Frankie library crate providing GitHub pull request intake.
//!
//! The library wraps Octocrab to parse pull request URLs, validate tokens,
//! retrieve pull request metadata, and surface friendly errors that can be
//! displayed in the CLI.

pub mod ai;
pub mod config;
pub mod export;
pub mod github;
pub mod local;
pub mod persistence;
pub mod reply_template;
pub mod review;
pub mod telemetry;
pub mod time;
pub mod time_travel;
pub mod tui;
pub mod verification;

pub use config::{DEFAULT_COMMIT_HISTORY_LIMIT, FrankieConfig, OperationMode};
pub use export::{
    ExportFormat, ExportedComment, PrUrl, sort_comments, write_jsonl, write_markdown,
    write_template,
};
pub use github::{
    IntakeError, ListPullRequestsParams, OctocrabCachingGateway, OctocrabGateway,
    OctocrabRepositoryGateway, OctocrabReviewCommentGateway, PageInfo, PaginatedPullRequests,
    PersonalAccessToken, PullRequestDetails, PullRequestIntake, PullRequestLocator,
    PullRequestState, PullRequestSummary, RateLimitInfo, RepositoryIntake, RepositoryLocator,
    ReviewComment, ReviewCommentGateway,
};
pub use local::{GitHubOrigin, LocalDiscoveryError, LocalRepository, discover_repository};
pub use reply_template::{
    DEFAULT_REPLY_TEMPLATES, ReplyTemplateContext, ReplyTemplateError, default_reply_templates,
    render_reply_template,
};
pub use review::{ReviewThread, ReviewThreadId, aggregate_review_threads};
