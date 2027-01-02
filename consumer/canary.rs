//! Fresh-consumer canary: build a time-travel state as an embedding host would.
//!
//! The `fresh-consumer` check builds this program in a new workspace, against the
//! packaged crate, at the declared `rust-version` and with freshly resolved
//! dependencies, so it may use only the public API. It needs no network,
//! credential or fixture, and fails by not compiling or by a failed assertion.
//!
//! A canary is a small program that uses the library as a new dependant would.
//! This one is declared in `[package.metadata.df12.consumer]` in `Cargo.toml` and
//! run by `.github/workflows/fresh-consumer.yml`; see "Consumer check" in
//! `docs/developers-guide.md`.

use chrono::Utc;
use frankie::local::{CommitMetadata, CommitSha, CommitSnapshot, RepoFilePath};
use frankie::time_travel::{TimeTravelInitParams, TimeTravelState};

fn main() {
    let metadata = CommitMetadata::new(
        "abc1234567890".to_owned(),
        "Fix login validation".to_owned(),
        "Alice".to_owned(),
        Utc::now(),
    );
    let snapshot = CommitSnapshot::with_file_content(
        metadata,
        "src/auth.rs".to_owned(),
        "fn login() {}".to_owned(),
    );
    let state = TimeTravelState::new(TimeTravelInitParams {
        snapshot,
        file_path: RepoFilePath::new("src/auth.rs".to_owned()),
        original_line: Some(42),
        line_mapping: None,
        commit_history: vec![CommitSha::new("abc1234567890".to_owned())],
        current_index: 0,
    });
    assert_eq!(
        state.commit_count(),
        1,
        "the history must hold the one commit given"
    );
}
