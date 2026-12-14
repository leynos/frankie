//! Behavioural boundary witness for host-neutral review thread aggregation.
//!
//! The scenario imports only `frankie::review` and `frankie::github`. That
//! import surface is the structural proof that the aggregate needs no TUI, AI,
//! persistence, or verification types to be useful to an embedding host.

use frankie::github::ReviewComment;
use frankie::review::{ReviewThread, aggregate_review_threads};
use rstest::fixture;
use rstest_bdd::Slot;
use rstest_bdd_macros::{ScenarioState, given, scenario, then, when};

type StepResult = Result<(), Box<dyn std::error::Error>>;

#[derive(ScenarioState, Default)]
struct AggregateState {
    comments: Slot<Vec<ReviewComment>>,
    threads: Slot<Vec<ReviewThread>>,
}

#[fixture]
fn aggregate_state() -> AggregateState {
    AggregateState::default()
}

fn comment(id: u64, parent: Option<u64>) -> ReviewComment {
    ReviewComment {
        id,
        in_reply_to_id: parent,
        body: Some(format!("comment {id}")),
        author: Some("reviewer".to_owned()),
        ..ReviewComment::default()
    }
}

#[given("a root 1, its reply 2, and orphan 7 replying to missing 999")]
fn given_mixed_conversations(aggregate_state: &AggregateState) {
    aggregate_state.comments.set(vec![
        comment(2, Some(1)),
        comment(1, None),
        comment(7, Some(999)),
    ]);
}

#[when("the host aggregates the raw comments through the public review API")]
fn when_host_aggregates(aggregate_state: &AggregateState) -> StepResult {
    let comments = aggregate_state
        .comments
        .get()
        .ok_or("review comments should be seeded before aggregation")?;
    aggregate_state
        .threads
        .set(aggregate_review_threads(&comments));
    Ok(())
}

fn thread_ids(threads: &[ReviewThread]) -> Vec<String> {
    threads
        .iter()
        .map(|thread| thread.id().to_string())
        .collect()
}

#[then("the observed roots are 1 and 7")]
fn then_observed_roots(aggregate_state: &AggregateState) -> StepResult {
    let threads = aggregate_state
        .threads
        .get()
        .ok_or("threads should be aggregated before assertions")?;
    let roots = thread_ids(&threads);
    if roots != ["1", "7"] {
        return Err(format!("expected observed roots 1 and 7, got {roots:?}").into());
    }
    Ok(())
}

#[then("root 1 precedes reply 2 in its lossless conversation")]
fn then_root_precedes_reply(aggregate_state: &AggregateState) -> StepResult {
    let threads = aggregate_state
        .threads
        .get()
        .ok_or("threads should be aggregated before assertions")?;
    let thread = threads
        .iter()
        .find(|thread| thread.id().to_string() == "1")
        .ok_or("thread 1 should be present")?;
    let ids: Vec<u64> = thread.comments().iter().map(|comment| comment.id).collect();
    if ids != [1, 2] {
        return Err(format!("expected root 1 then reply 2, got {ids:?}").into());
    }
    Ok(())
}

#[then("orphan 7 retains its raw missing-parent metadata")]
fn then_orphan_metadata(aggregate_state: &AggregateState) -> StepResult {
    let threads = aggregate_state
        .threads
        .get()
        .ok_or("threads should be aggregated before assertions")?;
    let thread = threads
        .iter()
        .find(|thread| thread.id().to_string() == "7")
        .ok_or("orphan thread 7 should be present")?;
    if thread.root().in_reply_to_id != Some(999) {
        return Err("orphan root should retain its raw in_reply_to_id of 999".into());
    }
    Ok(())
}

#[scenario(path = "tests/features/review_thread_aggregate.feature", index = 0)]
fn host_neutral_aggregate_groups_conversations(aggregate_state: AggregateState) {
    let _ = aggregate_state;
}
