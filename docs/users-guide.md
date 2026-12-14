# User guide

This guide explains how to use Frankie for GitHub pull request workflows,
including loading individual pull requests and listing PRs for a repository.

## Prerequisites

- A GitHub personal access token (classic or fine-grained) with permission to
  read pull requests and comments in the target repository.
- Network access to the GitHub host referenced by the pull request or
  repository URL.

## Operation modes

Frankie supports eight operation modes:

1. **Interactive mode** — Auto-detect repository from local Git directory
2. **Single pull request mode** — Load a specific PR by URL using `--pr-url`
3. **Repository listing mode** — List PRs for a repository using `--owner` and
   `--repo`
4. **Review text user interface (TUI) mode** — Interactive terminal interface
   for navigating and filtering review comments using `--tui` with `--pr-url`
5. **Comment export mode** — Export review comments in structured formats using
   `--export` with `--pr-url`
6. **Automated resolution verification mode** — Verify whether referenced
   lines changed between the comment commit and local `HEAD` using
   `--verify-resolutions`
7. **Artificial intelligence (AI) rewrite mode** — Expand or reword draft text
   non-interactively using `--ai-rewrite-mode` and `--ai-rewrite-text`
8. **PR discussion summary mode** — Generate grouped PR-level discussion
   summaries using `--summarize-discussions`

## Interactive mode (local discovery)

When invoked without `--pr-url`, `--owner`, or `--repo`, Frankie automatically
discovers the GitHub repository from the current directory's Git configuration:

```bash
cd /path/to/the-repo
frankie --token ghp_example
```

Frankie reads the `origin` remote URL and extracts the owner/repository
information. Supported remote URL formats:

- SSH: `git@github.com:owner/repo.git`
- HTTPS: `https://github.com/owner/repo.git`
- GitHub Enterprise: `git@ghe.example.com:org/project.git`

### Discovery output

A successful call prints discovery information:

```text
Discovered repository from local Git: owner/repo
```

### Disabling local discovery

To skip local discovery and require explicit arguments, use
`--no-local-discovery`:

```bash
frankie --no-local-discovery --owner octocat --repo hello-world --token ghp_example
```

### Common discovery errors

- **Not inside a Git repository** — The current directory is not within a Git
  working tree.
- **Repository has no remotes configured** — The Git repository has no remote
  URLs configured.
- **Could not parse remote URL** — The `origin` remote URL is not a valid Git
  remote URL.

## Single pull request mode

Load a specific pull request to view its metadata and comments:

```bash
frankie --pr-url https://github.com/owner/repo/pull/123 --token ghp_example
```

- `--pr-url` (or `-u`) specifies the pull request URL. Trailing path segments
  such as `/files` are accepted but ignored during parsing.
- `--token` (or `-t`) is optional when the `FRANKIE_TOKEN` or `GITHUB_TOKEN`
  environment variable is set. An empty token fails fast with a user-readable
  error.
- Hosts other than `github.com` are treated as GitHub Enterprise servers by
  default; the API base is derived as `https://<host>/api/v3`.

### Expected output

A successful call prints a short summary:

```text
Loaded PR #123 by octocat: Add search
URL: https://github.com/owner/repo/pull/123
Comments: 2
```

## Repository listing mode

List pull requests for a repository with pagination support:

```bash
frankie --owner octocat --repo hello-world --token ghp_example
```

- `--owner` (or `-o`) specifies the repository owner (user or organization).
- `--repo` (or `-r`) specifies the repository name.
- Both `--owner` and `--repo` must be provided together.
- The listing displays up to 50 PRs per page with pagination controls.

### Listing output

A successful call prints a listing summary:

```text
Pull requests for octocat/hello-world:

  #42 [open] Add new feature (@alice)
  #41 [closed] Fix bug in parser (@bob)
  #40 [open] Update documentation (@alice)
  ...

Page 1 of 3 (50 PRs shown)
More pages available.
```

### Pagination

The repository listing displays 50 PRs per page by default. Pagination
information shows the current page, total pages, and whether more pages are
available.

### Rate limiting

Frankie handles GitHub API rate limits gracefully:

- Rate limit errors (HTTP 403 with rate limit message) are surfaced as clear
  error messages rather than panics.
- The error includes information about when the rate limit resets, if
  available.

## AI rewrite mode

Run non-interactive AI text rewriting with `expand` or `reword` mode:

```bash
frankie \
  --ai-rewrite-mode expand \
  --ai-rewrite-text "Thanks, this will be updated." \
  --ai-api-key sk_example
```

The command-line interface (CLI) output includes:

- An explicit `AI-originated` label on generated text.
- A side-by-side preview (`original || candidate`).
- Graceful fallback output when the AI call fails, while preserving original
  text.

If `--ai-rewrite-mode` and `--ai-rewrite-text` are not provided together,
Frankie returns a configuration error.

The same AI transport settings (`--ai-base-url`, `--ai-model`, `--ai-api-key`,
and `--ai-timeout-seconds`) are also used by PR discussion summary generation.

## PR discussion summary mode

Generate an AI-assisted summary of PR review discussions grouped by file and
severity:

```bash
frankie \
  --summarize-discussions \
  --pr-url https://github.com/owner/repo/pull/123 \
  --token ghp_example \
  --ai-api-key sk_example
```

The CLI output groups discussion threads by file and severity, and prints a
stable Frankie deep-link token for each host-neutral review-view reference:

```text
PR discussion summary for #123

File: src/main.rs
  Severity: high
    - Handle panic path
      Rationale: Root discussion flagged an unchecked failure path.
      Link: frankie://review-comment/1?view=detail
```

Summary generation works at the discussion-thread level. Replies are collapsed
into the root thread, so a reply does not create a second summary item with its
own reference.

If the selected pull request has no review comments, Frankie returns an
explicit error instead of printing an empty summary.

## Library API: time-travel state

Frankie also exposes a stable library-facing time-travel state API under
`frankie::time_travel`. Embedding hosts and alternative front ends can import
`TimeTravelInitParams` and `TimeTravelState` directly, construct state without
depending on `crate::tui`, and read the documented getter surface.

```rust
use chrono::Utc;
use frankie::local::{CommitMetadata, CommitSha, CommitSnapshot, RepoFilePath};
use frankie::time_travel::{TimeTravelInitParams, TimeTravelState};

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

assert_eq!(state.file_path().as_str(), "src/auth.rs");
assert_eq!(state.original_line(), Some(42));
assert_eq!(state.commit_count(), 1);
assert_eq!(state.snapshot().message(), "Fix login validation");
```

### `load_time_travel_state`

```rust
pub fn load_time_travel_state(
    git_ops: &dyn GitOperations,
    params: &TimeTravelParams,
    head_sha: Option<&CommitSha>,
    commit_history_limit: usize,
) -> Result<TimeTravelState, GitOperationError>
```

`load_time_travel_state` is the primary library entry point for constructing a
`TimeTravelState` from live Git data. Use it when an embedding host wants
Frankie to read the commit snapshot, enumerate parent commits, and prepare the
navigation state from a real repository; construct `TimeTravelState` directly
with `TimeTravelInitParams` only when you already have all of that data in
memory.

Table: Parameters for `load_time_travel_state`.

| Parameter              | Description                                                                                  |
| ---------------------- | -------------------------------------------------------------------------------------------- |
| `git_ops`              | Implementation of `GitOperations` that provides commit, snapshot, and parent-history access. |
| `params`               | `TimeTravelParams` carrying the review comment's file path and commit SHA.                   |
| `head_sha`             | Optional `HEAD` SHA used to verify whether the stored line mapping is still current.         |
| `commit_history_limit` | Maximum number of parent commits to load; values below `1` are clamped to `1`.               |

The function returns `GitOperationError` when the referenced commit cannot be
found in the local repository, the commit snapshot cannot be read, or parent
commit enumeration fails.

```rust
use frankie::local::{CommitSha, GitOperationError, GitOperations};
use frankie::time_travel::{TimeTravelParams, load_time_travel_state};

# struct StubGitOps;
# impl GitOperations for StubGitOps {
#     fn get_commit_snapshot<'a>(
#         &self,
#         _sha: &'a CommitSha,
#         _file_path: Option<&'a frankie::local::RepoFilePath>,
#     ) -> Result<frankie::local::CommitSnapshot, GitOperationError> {
#         unimplemented!()
#     }

#     fn get_file_at_commit(
#         &self,
#         _sha: &CommitSha,
#         _file_path: &frankie::local::RepoFilePath,
#     ) -> Result<String, GitOperationError> {
#         unimplemented!()
#     }

#     fn verify_line_mapping(
#         &self,
#         _request: &frankie::local::LineMappingRequest,
#     ) -> Result<frankie::local::LineMappingVerification, GitOperationError> {
#         unimplemented!()
#     }

#     fn get_parent_commits(
#         &self,
#         _sha: &CommitSha,
#         _limit: usize,
#     ) -> Result<Vec<CommitSha>, GitOperationError> {
#         unimplemented!()
#     }

#     fn commit_exists<'a>(&self, _sha: &'a CommitSha) -> bool {
#         true
#     }
#
# }
```

```rust
# fn example(git_ops: &dyn GitOperations) -> Result<(), GitOperationError> {
let params = TimeTravelParams::new(
    CommitSha::new("abc1234567890".to_owned()),
    "src/auth.rs".into(),
    Some(42),
);
let state = load_time_travel_state(git_ops, &params, None, 50)?;

assert_eq!(state.commit_count(), 1);
# Ok(())
# }
```

### `navigate_time_travel_state`

```rust
pub fn navigate_time_travel_state(
    git_ops: &dyn GitOperations,
    state: &TimeTravelState,
    direction: TimeTravelNavigationDirection,
    head_sha: Option<&CommitSha>,
) -> Result<Option<TimeTravelState>, GitOperationError>
```

Use `navigate_time_travel_state` when a `TimeTravelState` is already loaded and
Frankie should move to the next newer or previous older commit without
depending on the TUI adapter. The function preserves the loaded
`TimeTravelState`, recalculates the target index in shared library code, and
returns `Ok(None)` when navigation is unavailable at the current history
boundary.

Table: Parameters for `navigate_time_travel_state`.

| Parameter   | Description                                                                |
| ----------- | -------------------------------------------------------------------------- |
| `git_ops`   | Implementation of `GitOperations` used to load the target commit snapshot. |
| `state`     | Existing public `TimeTravelState` to navigate from.                        |
| `direction` | `TimeTravelNavigationDirection::Next` or `::Previous`.                     |
| `head_sha`  | Optional `HEAD` SHA used to refresh line mapping for the target snapshot.  |

No new standalone CLI mode is added for this library-first extraction. The
interactive TUI keeps the existing `t`, `h`, `l`, and `Esc` workflow while
delegating the underlying load-and-navigate orchestration to the shared API.

## Review thread aggregate

Frankie exposes a host-neutral review thread aggregate under `frankie::review`.
Embedding hosts can group raw `ReviewComment` payloads into deterministic
threads without importing `frankie::tui`, `frankie::ai`, or
`frankie::persistence`.

```rust
use frankie::{ReviewComment, aggregate_review_threads};

let root = ReviewComment {
    id: 1,
    created_at: Some("2026-03-09T00:00:00Z".to_owned()),
    ..ReviewComment::default()
};
let reply = ReviewComment {
    id: 2,
    in_reply_to_id: Some(1),
    created_at: Some("2026-03-09T00:01:00Z".to_owned()),
    ..ReviewComment::default()
};

let threads = aggregate_review_threads(&[reply, root]);
assert_eq!(threads.len(), 1);
assert_eq!(threads[0].root().id, 1);
assert_eq!(threads[0].comments()[1].id, 2);
```

`ReviewThread` stores its root at position `0` and orders the remaining replies
by `(created_at, id)`. Threads are returned in `(earliest created_at, root id)`
order, so for input with unique comment ids (GitHub guarantees this) the result
is identical for any permutation of the input. Raw `ReviewComment` values are
preserved losslessly and reached through `root()`, `comments()`, and
`replies()`. `ReviewThreadId` is opaque: it has no `u64` constructor or
accessor, so treat it as a value to compare, hash, or display rather than to
reinterpret.

Roots are derived by walking each `in_reply_to_id` chain to a fix-point. For
complete, one-level REST data this matches the roadmap shortcut
`in_reply_to_id.unwrap_or(id)`. A reply whose parent is absent becomes its own
"observed root", and any ingested descendants join that thread.

> **Re-rooting hazard.** A thread keyed `7` today may be keyed `999` after a
> later sync ingests the missing parent comment. If you cache by
> `ReviewThreadId`, treat a stored id as a snapshot of the thread as last
> observed, not a permanent key. Roadmap item 2.1.4 will surface this
> explicitly through `ReviewSyncDelta`.

This slice deliberately omits resolution status. Frankie has no sync source
that produces a meaningful resolved or open value today, so adding
`ReviewThreadStatus` would advertise unreachable variants. Resolution status is
deferred to later native thread metadata work, such as GitHub GraphQL
`PullRequestReviewThread.isResolved`; no specific roadmap item is committed to
deliver it here.

No standalone command-line mode is added for this aggregate. It is a library
building block consumed by existing export, verification, and summary commands
as they migrate at their own pace, which is the ADR-0005 exception recorded in
the developers' guide.

## Review TUI mode

Launch an interactive terminal interface for navigating and filtering review
comments on a pull request:

```bash
frankie --tui --pr-url https://github.com/owner/repo/pull/123 --token ghp_example
```

The TUI uses bubbletea-rs to provide a keyboard-driven experience for reviewing
comments.

### Keyboard shortcuts

Table: Review list keyboard shortcuts.

| Key         | Action                         |
| ----------- | ------------------------------ |
| `j`, `↓`    | Move cursor down               |
| `k`, `↑`    | Move cursor up                 |
| `PgDn`      | Page down                      |
| `PgUp`      | Page up                        |
| `Home`, `g` | Go to first item               |
| `End`, `G`  | Go to last item                |
| `f`         | Cycle filter (All/Unresolved)  |
| `Esc`       | Clear filter or exit context   |
| `c`         | Open full-screen diff context  |
| `[`         | Previous diff hunk             |
| `]`         | Next diff hunk                 |
| `t`         | Enter time-travel mode         |
| `s`         | Generate PR discussion summary |
| `a`         | Start inline reply drafting    |
| `v`         | Verify selected comment        |
| `V`         | Verify filtered comments       |
| `x`         | Run Codex on filtered comments |
| `r`         | Refresh from GitHub            |
| `?`         | Toggle help overlay            |
| `q`         | Quit                           |

#### Time-travel mode keyboard shortcuts

Table: Time-travel mode keyboard shortcuts.

| Key   | Action                              |
| ----- | ----------------------------------- |
| `h`   | Navigate to previous (older) commit |
| `l`   | Navigate to next (newer) commit     |
| `Esc` | Exit time-travel mode               |
| `q`   | Quit                                |

#### PR discussion summary keyboard shortcuts

Table: PR discussion summary mode keyboard shortcuts.

| Key         | Action                                      |
| ----------- | ------------------------------------------- |
| `j`, `↓`    | Move to the next summary item               |
| `k`, `↑`    | Move to the previous summary item           |
| `PgDn`      | Page down through summary items             |
| `PgUp`      | Page up through summary items               |
| `Home`, `g` | Jump to the first summary item              |
| `End`, `G`  | Jump to the final summary item              |
| `Enter`     | Jump back to the linked comment detail view |
| `Esc`       | Return to the review list                   |
| `?`         | Toggle help overlay                         |
| `q`         | Quit                                        |

### Background sync

The TUI automatically refreshes review comments from GitHub every 30 seconds.
During a background sync:

- New comments are added to the list
- Updated comments are refreshed
- Deleted comments are removed
- The current selection is preserved (unless the selected comment was deleted)

A `[Loading…]` indicator appears in the header during sync. Manual refresh with
`r` uses the same incremental sync logic.

### Codex execution from the TUI

Press `x` in the review list to run `codex app-server` using the currently
filtered comments as input. Frankie serializes the filtered comments as JSONL,
starts Codex, and polls the process stream via the app-server JSON-RPC protocol.

During execution, the status bar switches from key hints to live Codex status
updates. Each update is derived from streamed JSONL events (or from malformed
line warnings when an event cannot be parsed).

Each run writes a transcript to:

- `${XDG_STATE_HOME:-$HOME/.local/state}/frankie/codex-transcripts/`

Transcript filenames follow this pattern:

- `<owner>-<repo>-pr-<number>-<utc-yyyymmddThhmmssZ>.jsonl`

If Codex exits with a non-zero status, Frankie shows an explicit TUI error that
includes the exit code (when available) and transcript path to aid diagnosis.

#### Session resumption

When the `x` key is used to start a Codex run, Frankie checks for an
interrupted session from a previous run against the same pull request. If one
is found, the status bar shows a prompt:

```text
Interrupted session from 2026-02-15 10:00 UTC. Resume? [y/n]
```

- Pressing `y` resumes the interrupted session. Frankie reconnects to the prior
  Codex server-side thread using the `thread/resume` JSON Remote Procedure Call
  (JSON-RPC) method. This preserves any approvals and conversation state from
  the interrupted run. New content is appended to the existing transcript file
  after a `--- session resumed ---` separator.
- Pressing `n` or `Esc` declines the prompt and starts a fresh Codex run.

Session state is stored in JSON sidecar files alongside each transcript
(`<transcript-name>.session.json`). These files record the thread ID, PR
context, status, and timestamps. Interrupted sessions with a valid thread ID
are eligible for resumption.

### Inline reply drafting

Press `a` in the review list to start drafting a reply for the currently
selected comment. The draft appears inline in the comment detail pane and is
edited entirely from the keyboard.

In reply-draft mode:

- Use keys `1` to `9` to insert template slots 1 to 9.
- Use `E` to request AI expansion and `W` to request AI rewording.
- Use `Y` to apply the current AI preview, or `N` to discard it.
- Type any printable key to edit the draft text.
- Use `Backspace` to delete one character.
- Mark the draft as ready to send with `Enter`.
- Discard the draft and return to the review list with `Esc`.

Draft length is enforced while typing and during template insertion. Frankie
counts Unicode scalar values, not bytes. If a template or edit would exceed the
configured maximum, the change is rejected and an inline error is shown.

`Enter` only marks the draft as ready to send in this phase. It does not post
the reply to GitHub yet.

When AI rewrite succeeds, Frankie shows a side-by-side preview and labels the
candidate as `AI-originated` before applying it. If the AI call fails, Frankie
keeps the original draft and surfaces a fallback error.

Reply drafting can be configured through the same config layering as other
Frankie settings:

- `--reply-max-length <COUNT>` / `FRANKIE_REPLY_MAX_LENGTH`
- `--reply-templates '<json-array>'` / `FRANKIE_REPLY_TEMPLATES`
- `reply_max_length` and `reply_templates` in `.frankie.toml`

### Filters

The TUI supports filtering review comments by several criteria:

- **All** — Show all review comments
- **Unresolved** — Show only comments that are not replies (root comments)
- **By file** — Show comments on a specific file path
- **By reviewer** — Show comments from a specific author
- **By commit range** — Show comments within a commit range

Filters execute locally without requiring a full reload from GitHub. The cursor
position is preserved when changing filters (clamped to valid range if the
filtered list is shorter).

### TUI display

The TUI displays:

- **Header** — Application name with loading indicator when refreshing
- **Filter bar** — Active filter with count of filtered vs total comments
- **Review list** — Scrollable list with cursor indicator showing author, file,
  line number, and a preview of the comment body
- **Comment detail pane** — Displays the selected comment with full body text
  and inline code context
- **Full-screen diff context** — Dedicated view for navigating between diff
  hunks for the current review list selection
- **Status bar** — Keyboard shortcut hints or error message if present

### Comment detail view

When a comment is selected in the review list, the detail pane displays:

- **Comment header** — Author name, file path, and line number
- **Comment body** — Full text of the review comment
- **Code context** — The diff hunk showing the code being reviewed, with syntax
  highlighting when available

Code context is extracted from the GitHub review comment's `diff_hunk` field
and rendered with syntax highlighting based on the file extension. If the file
type is not recognized or highlighting fails, the code is displayed as plain
text.

Long code lines are wrapped to a maximum of 80 columns (or the terminal width
if narrower) to ensure readability without horizontal scrolling.

### Full-screen diff context

Pressing `c` in the review list opens a full-screen diff context view. The view
shows the current diff hunk with file metadata and allows jumping between hunks
using `[` (previous) and `]` (next). Pressing `Esc` returns to the review list
without losing the current selection.

### Time-travel mode

Time-travel mode displays the exact code state when a review comment was made.
This is useful for understanding what was observed at the time a comment was
left, especially when the code has changed significantly since then.

To enter time-travel mode:

1. Select a review comment in the list
2. Press `t` to enter time-travel mode

Frankie loads the commit snapshot associated with the comment and displays:

- **Commit information** — SHA, message, author, and timestamp
- **File content** — The file as it appeared at that commit
- **Line mapping status** — Whether the commented line still exists and where

Line mapping verification shows one of these statuses:

- `✓` **Exact match** — The line is at the same position in both commits
- `→` **Moved** — The line has moved to a different position (shows offset)
- `✗` **Deleted** — The line no longer exists in the current commit
- `?` **Not found** — Unable to locate the line in the commit

#### Navigating commits

While in time-travel mode, the `h` and `l` keys navigate through the commit
history:

- `h` moves to the previous (older) commit
- `l` moves to the next (newer) commit

The header shows the current position in the commit history (e.g., "Commit 2 of
5").

#### Requirements

Time-travel mode requires:

- The selected review comment must carry both a **commit SHA** and a **file
  path**. Comments without these fields cannot be used for time travel.
- A local Git repository (Frankie must be run from within the repository or
  the repository must be discoverable).
- The commit SHA referenced by the comment must exist in the local
  repository.

The number of commits loaded into the history is controlled by the
`commit_history_limit` configuration option (default `50`). It can be set via
`.frankie.toml`, the `FRANKIE_COMMIT_HISTORY_LIMIT` environment variable, or the
`--commit-history-limit` CLI flag. Lower values speed up loading in
repositories with long histories; higher values provide more navigation depth.

If these requirements are not met, Frankie displays a clear error message
explaining what is missing.

#### Time-travel errors

- **No local repository** — Displays "No local repository available. Clone the
  repository to use time-travel mode."
- **Commit not found** — Displays "Commit not found in local repository. The
  commit may have been force-pushed away."

## Automated resolution verification

Frankie can verify whether a review comment has likely been addressed by
checking whether the referenced line was removed or changed between the
comment's commit and the local repository `HEAD`.

Verification results are persisted in the local SQLite cache, so future runs
can annotate comments without recomputing.

### Verification requirements

- A local Git repository (run Frankie from within the repository or provide
  `--repo-path`).
- A migrated SQLite database (run `--migrate-db` once and reuse the same
  `--database-url`).

### CLI usage

First, initialize or upgrade the database schema:

```bash
frankie --migrate-db --database-url frankie.sqlite
```

Then run verification:

```bash
frankie \
  --verify-resolutions \
  --pr-url https://github.com/owner/repo/pull/123 \
  --token ghp_example \
  --database-url frankie.sqlite \
  --repo-path /path/to/repo
```

The CLI prints a summary and per-comment results (for example
`✓ verified comment 123 (line_changed)`), and records them in the local cache.

### TUI usage

In the review list:

- Press `v` to verify the selected comment.
- Press `V` to verify all comments matching the current filter.

Verified/unverified markers (`✓` / `✗`) appear in the review list, and the
comment detail pane shows the latest verification status and evidence.

## Comment export mode

Export review comments in structured formats for downstream processing by
artificial intelligence (AI) tools or human review:

```bash
frankie --pr-url https://github.com/owner/repo/pull/123 --export markdown
```

### Export formats

Frankie supports three export formats:

- **Markdown** (`--export markdown`) — Human-readable format with code blocks
  and syntax highlighting hints
- **JSONL** (`--export jsonl`) — Machine-readable format with one JSON object
  per line
- **Template** (`--export template --template <file>`) — Custom
  Jinja2-compatible template format; requires `--template` with the path to a
  Jinja2 template file

### Output destination

By default, exported content is written to stdout. Use `--output` to write to a
file instead:

```bash
# Export to stdout
frankie --pr-url https://github.com/owner/repo/pull/123 --export markdown

# Export to file
frankie --pr-url https://github.com/owner/repo/pull/123 --export jsonl --output comments.jsonl
```

### Stable ordering

Comments are sorted in a stable, deterministic order:

1. By file path (alphabetically, missing paths sorted last)
2. By line number (ascending, missing line numbers sorted last)
3. By comment ID (ascending, for tie-breaking)

This ensures consistent output across runs for the same PR state.

### Markdown format example

The output includes a header, then each comment with location, reviewer, body,
and code context (if available):

````markdown
# Review Comments Export

PR: https://github.com/owner/repo/pull/123

---

## src/auth.rs:42

**Reviewer:** alice
**Created:** 2025-01-15T10:30:00Z

Consider using a constant here instead of a magic number.

```rust
@@ -40,3 +40,5 @@ fn validate_token(token: &str) -> bool {
-    token.len() > 0
+    token.len() > 8
 }
```
````

### JSONL format example

<!-- markdownlint-disable MD013 -- a JSONL record is one line by definition -->

```jsonl
{"id":456,"author":"alice","file_path":"src/auth.rs","line_number":42,"body":"Consider using a constant here.","diff_hunk":"@@ -40,3 +40,5 @@...","commit_sha":"abc123","created_at":"2025-01-15T10:30:00Z"}
{"id":457,"author":"bob","file_path":"src/auth.rs","line_number":50,"body":"Add error handling.","diff_hunk":"@@ -48,3 +48,5 @@...","commit_sha":"abc123","created_at":"2025-01-15T11:00:00Z"}
```

<!-- markdownlint-enable MD013 -->

### Custom template format

For maximum flexibility, use a Jinja2-compatible template with the `template`
format:

```bash
frankie --pr-url https://github.com/owner/repo/pull/123 --export template \
        --template my-template.j2 --output comments.txt
```

#### Template syntax

Templates use Jinja2 syntax (via the `minijinja` engine):

- `{{ variable }}` — variable interpolation
- `{% for item in list %}...{% endfor %}` — loops
- `{{ list | length }}` — filters

#### Available variables

**Document-level** (available anywhere in the template):

Table: Document-level variables.

| Variable       | Description                 |
| -------------- | --------------------------- |
| `pr_url`       | Pull request URL            |
| `generated_at` | Export timestamp (ISO 8601) |
| `comments`     | List of comment objects     |

**Comment-level** (inside `{% for c in comments %}`):

Table: Comment-level variables.

| Variable      | Description                  |
| ------------- | ---------------------------- |
| `c.id`        | Comment ID                   |
| `c.file`      | File path                    |
| `c.line`      | Line number                  |
| `c.reviewer`  | Comment author               |
| `c.status`    | "reply" or "comment"         |
| `c.body`      | Comment text                 |
| `c.context`   | Diff hunk (code context)     |
| `c.commit`    | Commit SHA                   |
| `c.timestamp` | Creation timestamp           |
| `c.reply_to`  | Parent comment ID (if reply) |

#### Example template

```jinja2
# Comments for {{ pr_url }}
Generated: {{ generated_at }}

{% for c in comments %}
## {{ c.file }}:{{ c.line }} ({{ c.status }})

**By:** {{ c.reviewer }} at {{ c.timestamp }}

{{ c.body }}

---
{% endfor %}

Total: {{ comments | length }} comments
```

#### Template errors

- **Missing template file** — The `--template` flag is required when using
  `--export template`.
- **Invalid template syntax** — Verify the Jinja2 syntax (unclosed blocks,
  invalid expressions).

### Export errors

- **Missing PR URL** — The `--pr-url` flag is required when using `--export`.
- **Invalid format** — Use `markdown`, `jsonl`, or `template` as the export
  format value.
- **File write error** — Check that the output path is writable.

## Configuration

Frankie supports configuration through multiple sources with the following
precedence (lowest to highest):

1. **Defaults** — Built-in application defaults
2. **Configuration file** — `.frankie.toml` in current directory, home
   directory, or XDG config directory
3. **Environment variables** — `FRANKIE_*` variables or legacy `GITHUB_TOKEN`
4. **Command-line arguments** — command-line interface (CLI) flags take the
   highest precedence

Higher precedence sources override lower ones. For example, a CLI flag always
takes precedence over an environment variable or configuration file value.

### Configuration file

Create a `.frankie.toml` file in the current directory, home directory, or XDG
config directory (typically `~/.config/frankie/frankie.toml`):

```toml
# For single PR mode
pr_url = "https://github.com/owner/repo/pull/123"

# For repository listing mode
owner = "octocat"
repo = "hello-world"

# Authentication
token = "ghp_example"

# Local persistence (optional)
database_url = "frankie.sqlite"

# Pull request metadata cache time-to-live (TTL) (optional, seconds)
pr_metadata_cache_ttl_seconds = 86400

# Time-travel commit history depth (optional, default 50)
commit_history_limit = 50

# Reply drafting options (optional)
reply_max_length = 500
reply_templates = [
  "Thanks {{ reviewer }}. I will update {{ file }}:{{ line }}.",
  "Good catch, {{ reviewer }}. I'll address this now."
]

# Database migrations (set to true to run migrations and exit)
migrate_db = true
```

When `reply_templates` is not configured, Frankie uses its built-in starter
reply templates. Library consumers can read the same defaults with
`frankie::DEFAULT_REPLY_TEMPLATES` or take an owned copy with
`frankie::default_reply_templates()`.

Frankie searches for configuration files in this order:

1. `.frankie.toml` in the current working directory
2. `.frankie.toml` in the home directory
3. `frankie.toml` in `$XDG_CONFIG_HOME/frankie/` (typically
   `~/.config/frankie/`)

### Environment variables

Table: Supported environment variables.

| Variable                                | Description                                           |
| --------------------------------------- | ----------------------------------------------------- |
| `FRANKIE_PR_URL`                        | Pull request URL (for single PR mode)                 |
| `FRANKIE_OWNER`                         | Repository owner (for listing mode)                   |
| `FRANKIE_REPO`                          | Repository name (for listing mode)                    |
| `FRANKIE_TOKEN`                         | GitHub personal access token                          |
| `FRANKIE_DATABASE_URL`                  | Local SQLite database path for persistence            |
| `FRANKIE_PR_METADATA_CACHE_TTL_SECONDS` | PR metadata cache TTL (seconds)                       |
| `FRANKIE_TEMPLATE`                      | Template file path for custom export format           |
| `FRANKIE_REPLY_MAX_LENGTH`              | Maximum character count for inline reply drafts       |
| `FRANKIE_REPLY_TEMPLATES`               | JSON array of reply template strings for TUI insert   |
| `FRANKIE_AI_REWRITE_MODE`               | AI rewrite mode (`expand` or `reword`)                |
| `FRANKIE_AI_REWRITE_TEXT`               | Source text for non-interactive AI rewrite            |
| `FRANKIE_AI_BASE_URL`                   | OpenAI-compatible API base URL                        |
| `FRANKIE_AI_MODEL`                      | Model name for AI rewrite and summary requests        |
| `FRANKIE_AI_API_KEY`                    | API key for AI rewrite and summary requests           |
| `OPENAI_API_KEY`                        | Fallback API key for AI rewrite and summary requests  |
| `FRANKIE_COMMIT_HISTORY_LIMIT`          | Maximum commits to load in time-travel history        |
| `FRANKIE_AI_TIMEOUT_SECONDS`            | Timeout for AI rewrite and summary requests (seconds) |
| `GITHUB_TOKEN`                          | Legacy token variable (lower precedence than above)   |

The `GITHUB_TOKEN` environment variable is supported for backward
compatibility. If both `FRANKIE_TOKEN` and `GITHUB_TOKEN` are set,
`FRANKIE_TOKEN` takes precedence.

### Command-line flags

| Flag                                        | Short | Description                                       |
| ------------------------------------------- | ----- | ------------------------------------------------- |
| `--pr-url <URL>`                            | `-u`  | GitHub pull request URL                           |
| `--owner <OWNER>`                           | `-o`  | Repository owner (user or organization)           |
| `--repo <REPO>`                             | `-r`  | Repository name                                   |
| `--token <TOKEN>`                           | `-t`  | Personal access token                             |
| `--database-url <PATH>`                     | —     | Local SQLite database path                        |
| `--migrate-db`                              | —     | Run database migrations and exit                  |
| `--pr-metadata-cache-ttl-seconds <SECONDS>` | —     | PR metadata cache TTL (seconds)                   |
| `--no-local-discovery`                      | `-n`  | Disable automatic local Git discovery             |
| `--tui`                                     | `-T`  | Launch interactive TUI for review comments        |
| `--export <FORMAT>`                         | `-e`  | Export comments (`markdown`, `jsonl`, `template`) |
| `--verify-resolutions`                      | —     | Verify comment resolutions and exit               |
| `--summarize-discussions`                   | —     | Generate grouped PR discussion summaries and exit |
| `--output <PATH>`                           | —     | Output file for export (default: stdout)          |
| `--template <PATH>`                         | —     | Template file for custom export format            |
| `--reply-max-length <COUNT>`                | —     | Maximum characters allowed in TUI reply drafts    |
| `--reply-templates <JSON_ARRAY>`            | —     | Reply template list for keyboard insertion in TUI |
| `--ai-rewrite-mode <MODE>`                  | —     | AI rewrite mode (`expand`, `reword`)              |
| `--ai-rewrite-text <TEXT>`                  | —     | Source text for non-interactive AI rewrite        |
| `--ai-base-url <URL>`                       | —     | OpenAI-compatible API base URL                    |
| `--ai-model <MODEL>`                        | —     | Model name for AI rewrite and summary requests    |
| `--ai-api-key <KEY>`                        | —     | API key for AI rewrite and summary requests       |
| `--commit-history-limit <COUNT>`            | —     | Maximum commits to load in time-travel history    |
| `--ai-timeout-seconds <SECONDS>`            | —     | Timeout for AI rewrite and summary requests       |
| `--help`                                    | `-h`  | Show help information                             |

Run `frankie --help` to see all available options and their descriptions.

## Database migrations

Frankie ships Diesel migrations for its local SQLite schema. To apply any
pending migrations to a database file and record the resulting schema version
in telemetry, run:

```bash
frankie --migrate-db --database-url frankie.sqlite
```

This command does not contact GitHub. On success, Frankie records a telemetry
event as a JSON line on stderr.

For testing or ephemeral usage, SQLite supports an in-memory database using the
special `:memory:` URL:

```bash
frankie --migrate-db --database-url :memory:
```

## Local caching

When `--database-url` is set, Frankie caches pull request metadata in the
SQLite database and reuses it across sessions. Cached metadata is treated as
fresh until the configured TTL expires (default: 24 hours). Once expired,
Frankie revalidates the cache using conditional requests based on `ETag` and
`Last-Modified` headers when GitHub provides them.

To enable caching:

1. Run migrations once:

   ```bash
   frankie --migrate-db --database-url frankie.sqlite
   ```

2. Use the same database path when loading a pull request:

   ```bash
   frankie --pr-url https://github.com/owner/repo/pull/123 --database-url frankie.sqlite
   ```

To change the TTL, set `--pr-metadata-cache-ttl-seconds` (or
`FRANKIE_PR_METADATA_CACHE_TTL_SECONDS`).

## Error handling

Authentication or network failures set the process exit code to a non-zero
value and emit a clear error message describing the failing step (e.g. "GitHub
rejected the token: Bad credentials").

Common error scenarios:

- **Missing required arguments** — Either `--pr-url` or both `--owner` and
  `--repo` must be provided.
- **Authentication failure** — Token is missing, empty, or rejected by GitHub.
- **Rate limit exceeded** — API rate limit reached; wait for reset time.
- **Network errors** — Cannot reach the GitHub API endpoint.

## Build standard

`make lint` first runs `make interrogate`, which needs `uv` and requires a
docstring on every Python definition under `tests`.

Development builds (`make test`, `make lint`, `make typecheck` and the debug
build) use the parallel `rustc` frontend (`-Zthreads=8`) and, on Linux, the
`mold` linker. Install `mold` before building on Linux: the configuration names
it, so a build without it fails at link time (on Debian or Ubuntu, install the
`mold` package with `apt-get`). macOS keeps its platform linker, because `mold`
ships for Linux only.

The flags live in `.cargo/config.toml`, but Cargo applies exactly one
`rustflags` source and an assigned `RUSTFLAGS` replaces every configuration
source. The Makefile therefore restates the flags in each recipe and keeps any
`RUSTFLAGS` already in the environment, appending the standard flags after it.
Two builds are held out deliberately. The coverage build assigns its own flags,
because a measurement should not depend on the fast flags. `make release` keeps
the environment's `RUSTFLAGS` and names neither fast flag, so a shipped
artefact links with the platform linker. A bare `cargo build --release` takes
the configuration's flags unless `RUSTFLAGS` is assigned, for example
`RUSTFLAGS="" cargo build --release`.

LLVM is the default backend for development builds; the developers' guide
explains the Cranelift opt-in and how coverage keeps LLVM. See
[ADR 0011](adrs/adr-0011-adopt-the-rust-build-standard-for-development-builds.md)
for the reasoning.
