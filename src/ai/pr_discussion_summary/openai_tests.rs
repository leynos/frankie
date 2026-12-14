//! Unit tests for the OpenAI-compatible PR-discussion summary adapter.

use std::time::Duration;

use rstest::rstest;

use crate::ai::pr_discussion_summary::ordering_fixture::ordering_hazard_fixture;
use crate::ai::pr_discussion_summary::{
    OpenAiPrDiscussionSummaryConfig, OpenAiPrDiscussionSummaryService, PrDiscussionSummaryRequest,
    PrDiscussionSummaryService,
};
use crate::github::IntakeError;
use crate::github::models::test_support::minimal_review;

use super::protocol::{ChatContent, build_prompt, parse_content_value};

#[test]
fn parse_content_value_supports_string_and_array() {
    let as_string: ChatContent =
        serde_json::from_value(serde_json::json!("hello")).expect("string content should decode");
    let as_array: ChatContent =
        serde_json::from_value(serde_json::json!([{"text":"first"}, {"content":"second"}]))
            .expect("array content should decode");

    assert_eq!(
        parse_content_value(&as_string),
        Some("hello".to_owned()),
        "plain string content must decode unchanged"
    );
    assert_eq!(
        parse_content_value(&as_array),
        Some("firstsecond".to_owned()),
        "structured parts must concatenate in order"
    );
}

#[rstest]
fn summarize_requires_api_key() {
    let service = OpenAiPrDiscussionSummaryService::default();
    let request = PrDiscussionSummaryRequest::new(
        42,
        Some("Title".to_owned()),
        vec![minimal_review(1, "body", "alice")],
    );

    let error = service
        .summarize(&request)
        .expect_err("missing key should be rejected");

    assert!(
        matches!(error, IntakeError::Configuration { .. }),
        "expected missing API key to map to Configuration error, got {error:?}"
    );
}

#[test]
fn build_prompt_serializes_thread_context() {
    let service = OpenAiPrDiscussionSummaryService::new(OpenAiPrDiscussionSummaryConfig::new(
        "http://localhost:8100/v1",
        "gpt-4",
        Some("sk-test".to_owned()),
        Duration::from_secs(1),
    ));
    let request = PrDiscussionSummaryRequest::new(
        42,
        Some("Title".to_owned()),
        vec![minimal_review(1, "body", "alice")],
    );
    crate::ai::pr_discussion_summary::service::summarize_with_provider(&service, &request)
        .expect_err("without server this path should still build a prompt before transport");
    let prompt = build_prompt(
        &crate::ai::pr_discussion_summary::service::ThreadSummaryProviderRequest {
            pr_number: 42,
            pr_title: Some("Title"),
            threads: &crate::ai::pr_discussion_summary::threads::build_discussion_threads(&request),
        },
    )
    .expect("prompt should serialize");

    assert!(
        prompt.contains("\"pr_number\": 42"),
        "serialized prompt must include the PR number"
    );
    assert!(
        prompt.contains("\"root_comment_id\": 1"),
        "serialized prompt must include the thread root id"
    );
}

#[test]
fn build_prompt_preserves_thread_and_comment_order() {
    let request =
        PrDiscussionSummaryRequest::new(42, Some("Ordering".to_owned()), ordering_hazard_fixture());
    let threads = crate::ai::pr_discussion_summary::threads::build_discussion_threads(&request);
    let provider_request =
        crate::ai::pr_discussion_summary::service::ThreadSummaryProviderRequest {
            pr_number: 42,
            pr_title: Some("Ordering"),
            threads: &threads,
        };

    let prompt = build_prompt(&provider_request).expect("prompt should serialize");
    let payload: serde_json::Value =
        serde_json::from_str(&prompt).expect("prompt should be valid JSON");
    let serialized_threads = payload
        .get("threads")
        .and_then(serde_json::Value::as_array)
        .expect("prompt should carry a threads array");

    let thread_roots: Vec<u64> = serialized_threads
        .iter()
        .map(|thread| {
            thread
                .get("root_comment_id")
                .and_then(serde_json::Value::as_u64)
                .expect("every serialized thread should carry a numeric root id")
        })
        .collect();
    assert_eq!(
        thread_roots,
        vec![3, 7, 9, 10, 20],
        "serialized prompt must keep numeric root order, not the public aggregate order"
    );

    let root_ten = serialized_threads
        .iter()
        .find(|thread| {
            thread
                .get("root_comment_id")
                .and_then(serde_json::Value::as_u64)
                == Some(10)
        })
        .expect("root 10 thread should be present");
    let root_ten_comments: Vec<u64> = root_ten
        .get("comments")
        .and_then(serde_json::Value::as_array)
        .expect("the root 10 thread should carry a comments array")
        .iter()
        .map(|comment| {
            comment
                .get("comment_id")
                .and_then(serde_json::Value::as_u64)
                .expect("every serialized comment should carry a numeric id")
        })
        .collect();
    assert_eq!(
        root_ten_comments,
        vec![12, 11, 6, 10, 13],
        "serialized prompt must keep chronological comment order with the root in place"
    );
}
