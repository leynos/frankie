# Developers guide

This guide indexes internal API and architecture notes for contributors. The
user-facing manual remains in [docs/users-guide.md](users-guide.md), while the
system design source of truth remains in
[docs/frankie-design.md](frankie-design.md).

## Time-travel service boundary

Time-travel orchestration lives in the shared library layer under
`src/time_travel/service.rs`. The TUI adapter starts asynchronous commands and
renders state, but it does not own the Git-backed navigation rules.

The public service surface is:

- `load_time_travel_state`, which materializes a `TimeTravelState` from
  `TimeTravelParams`, `GitOperations`, an optional head SHA, and a commit
  history limit.
- `navigate_time_travel_state`, which moves an already loaded
  `TimeTravelState` to the next newer or previous older commit.
- `TimeTravelNavigationDirection`, which names the navigation direction as
  `Next` or `Previous`.

`load_time_travel_state` clamps the commit history limit to at least one before
calling `GitOperations::get_parent_commits`. `navigate_time_travel_state`
returns `Ok(None)` when navigation is unavailable at a history boundary or
while the state is loading; it returns
`Result<Option<TimeTravelState>, GitOperationError>` so Git failures stay typed
at the library boundary.

TUI handlers in `src/tui/app/time_travel_handlers` delegate to these shared
functions from command closures, then translate successful or failed results
back into application messages. This keeps Bubble Tea, Tokio, and view-mode
state out of the service module.

Further detail:

- The library API overview is in
  [docs/users-guide.md](users-guide.md#library-api-time-travel-state).
- The architectural rationale and TUI adapter boundary are in
  [docs/frankie-design.md](frankie-design.md#227-extract-time-travel-orchestration-into-a-pure-library-service).

## Review thread aggregate boundary

Host-neutral review aggregation lives in `src/review/mod.rs` and is exported as
`frankie::review`. The module owns `ReviewThread`, `ReviewThreadId`, and
`aggregate_review_threads`. It depends only on `frankie::github::ReviewComment`
and the standard library, so an embedding host can build threads with only
`frankie::review` and `frankie::github` in scope.

`aggregate_review_threads` derives the stable root by walking each
`in_reply_to_id` chain to a fix-point, stopping at an absent parent, a `None`
parent, or a first revisit. The public storage contract differs from the AI
prompt contract: `ReviewThread` stores the root at position `0` and orders only
the replies, while the PR-discussion summary keeps its own numeric root order
and chronological full-comment order on top of the aggregate.

Consumers consume these types rather than re-deriving thread topology:

- `frankie::ai::pr_discussion_summary` builds its prompt projection over the
  aggregate and keeps prompt-only concerns (`related_comment_ids`, normalized
  bodies, verification status, general-discussion path fallback) in the AI
  module.
- `frankie::tui` still renders a flat `Vec<ReviewComment>` in this slice; its
  migration to the aggregate belongs to a later roadmap item.
- A future persistence projection (`ReviewThreadProjectionRow`) may read the
  aggregate but must not move its fields into the public contract.

An observed orphan reply re-roots the conversation when a later sync ingests
its missing parent: the thread id changes from the observed reply's id to the
parent's id. Any cache keyed on `ReviewThreadId` (TUI selection state, summary
caches, verification shortcuts) must therefore treat a stored id as a snapshot
of the thread as last observed, not a permanent key. Roadmap item 2.1.4 will
surface the re-keying explicitly through `ReviewSyncDelta`.

When extending this boundary:

- keep the public surface within `ReviewThread`, `ReviewThreadId`, and the
  aggregation entry point; widen it deliberately and by ADR;
- do not add a numeric accessor to `ReviewThreadId`; the AI module converts
  `thread.root().id` instead;
- do not leak resolution status, anchor fields, or sync deltas into
  `ReviewThread` until their roadmap items introduce them.

No standalone CLI mode exists for this aggregate. Per
[ADR 0005](adrs/adr-0005-cross-surface-library-first-delivery.md), a CLI
surface is required only for features with their own non-interactive workflow;
thread aggregation is a library building block consumed by existing commands.

## Reply-template defaults

The canonical built-in reply templates live in `src/reply_template/defaults.rs`.
`DEFAULT_REPLY_TEMPLATES` is the source of truth and
`default_reply_templates()` derives its owned `Vec<String>` from that constant
so borrowed and owned callers cannot drift.

Configuration and TUI code consume `crate::reply_template` for these defaults.
Do not reintroduce copies under `src/config/` or `src/tui/`; those modules are
adapters that should depend inward on the reply-template domain module.

## Host-neutral summary references

Shared summary and navigation data transfer objects (DTOs) must use
host-neutral value objects. They must not expose CLI, TUI, Bubble Tea, or URI
rendering concerns in their core model fields or trait implementations.

PR-discussion summaries follow this convention through `ReviewViewRef` and
`ReviewView`. `DiscussionSummaryItem` stores the reference as structured data,
while `FrankieDeepLink` renders the current
`frankie://review-comment/<id>?view=detail` token for adapter surfaces that
need text output.

When adding a new summary or navigation target:

- put stable identity and logical destination data in the shared DTO;
- keep `Display` implementations that produce adapter text on presentation
  wrappers, not on the DTO itself;
- add serialization tests for the shared wire shape before changing CLI or TUI
  rendering.

## Python docstring coverage

`make lint` first runs `make interrogate`. The target needs `uv` (the `UV`
variable names the executable) and runs interrogate 1.7.0 through `uv tool run`
at `--fail-under 100` with `-vv` over `tests`; add a new Python directory to
`INTERROGATE_TARGETS` in the `Makefile`. It fails on any undocumented
definition and on any `MISSED` row, because interrogate rounds its percentage
to one decimal. `tests/workflow_contracts/interrogate_gate_test.py` asserts the
wiring and runs the target against a stub tool; `make workflow-contracts` runs
it.

## Spelling policy

Run `make spelling` to enforce en-GB-oxendict prose spelling. The generated
`typos.toml` starts from the shared estate dictionary, refreshes its untracked
local cache only when the authority is newer, and then applies the narrow
repository policy in `typos.local.toml`. Edit the local policy and regenerate
the configuration rather than changing generated entries by hand.

## Coverage ownership

The trunk owns both persistent coverage outputs. On a push to `main`,
`.github/workflows/coverage-main.yml` measures coverage, writes the ratchet
baseline, and uploads the report to CodeScene. Pull-request CI measures the
same selection only to compare it with that baseline: it archives no report,
never calls CodeScene, and never receives `CS_ACCESS_TOKEN`. The call is what
moves to the trunk, not the archive: the uploader pins the `cs-coverage`
archive by digest, but the client refuses to run whenever CodeScene's API
changes shape, and on the trunk such a change no longer fails every pull
request.

The publisher never binds the token in an `env` block, because the uploader is
a composite action that would pass a step's environment on to its nested steps.
A check step writes whether the secret is set, the upload runs only when it is
and only for `refs/heads/main`, and the token reaches the uploader solely as its
`access-token` input. Runs share one concurrency group per ref and are never
cancelled, so they never overlap, and a newer trigger replaces any run still
pending. GitHub does not promise to start runs in trigger order, so no commit
order is promised. A manual re-run keeps its `run_id`, so it republishes that
commit's coverage but replaces no baseline unless the original run saved none.

Two gaps are known and accepted. Merges made by the Dependabot automerge
workflow with `GITHUB_TOKEN` fire no push, so they reach the publisher only
through a dispatch or the next ordinary push. A dispatch that replaces a
pending push uploads the same or a newer commit, but the shared action writes
the baseline only on a push, so the baseline stays one push behind until the
next one.

`make workflow-contracts`, which pull-request CI runs, holds this shape by
running `cv005-contracts check`, the shared contract library in
`leynos/shared-actions` (`packages/cv005-contracts`), from a full commit named
by `CV005_CONTRACTS_REF` in the Makefile. A fix to the rules is therefore a pin
bump. The target needs `uv`, which fetches the Python 3.13 the library runs
under. The repository's parameters are in `.github/cv005.toml`: its
`repository` name and the `[selection]` inputs the baseline measures, which the
publisher's generator must carry and every pull-request lane must match. The
library's own suite proves each rule refuses the shape it exists to refuse, so
this repository keeps no copy of the readers or the refusal cases. It reads
every workflow strictly (a repeated key is an error) and follows local
reusable-workflow calls transitively, so a called workflow cannot reach
CodeScene on a pull request's behalf.

## Markdown formatting

Markdown follows the estate's `markdown-formatting-baseline` rule.

- `make fmt` rewrites Markdown with
  `mdtablefix --in-place --git --include-untracked --wrap --renumber --breaks
  --ellipsis --fences`,
  then runs `markdownlint-cli2 --fix "**/*.md"`.
- `make check-fmt` runs the same mdtablefix command with `--check` in place of
  `--in-place`, and fails when any file would change.
- `--git --include-untracked` selects the Markdown files Git tracks plus the
  untracked files Git does not ignore, so a new document is checked before it
  is staged.
- `.markdownlint-cli2.jsonc` carries the canonical markdownlint configuration.
  Keep its `config` entries and `ignores` globs; add repository-specific rules
  or globs beside them.
- CI installs mdtablefix 0.6.1 with the shared `install-mdtablefix` action
  before `make check-fmt`, and lints Markdown with
  `DavidAnson/markdownlint-cli2-action` over `**/*.md`.

Install mdtablefix 0.6.0 or later locally with
`cargo binstall --no-confirm mdtablefix@0.6.1`, or
`cargo install --locked mdtablefix@0.6.1`. Install markdownlint-cli2 with
`bun add --global markdownlint-cli2` or
`npm install --global markdownlint-cli2`.

## The build standard

Development, test, lint, and typecheck builds use the parallel `rustc` frontend
(`-Zthreads=8`) and, on Linux, the `mold` linker (`-Clink-arg=-fuse-ld=mold`).
These are defaults in `.cargo/config.toml`, which Cargo discovers on its own,
so a bare `cargo build` gets them. `mold` ships for Linux only, so the linker
flag lives in a Linux-only table and macOS and Windows keep their platform
linker. Cargo selects one `rustflags` source rather than merging them, so every
source repeats the same flags apart from the linker.

An assigned `RUSTFLAGS` replaces the configuration's flags, so the Makefile
recipes that set it compose the standard's flags onto any inherited value (CI's
`setup-rust` exports one). Two builds are deliberately excluded: coverage
assigns `RUSTFLAGS` without the fast flags, because a measurement should not
depend on them, and the release recipe and workflow keep the platform linker,
because they assign `RUSTFLAGS` (even an empty value displaces the
configuration). Cargo has no per-profile `rustflags`, so a direct
`cargo build --release` takes the configuration's flags unless `RUSTFLAGS` is
assigned too.

On Linux, install `mold` before building: the configuration names it, so a
build without it fails at link time. CI installs it through `setup-rust`'s
`install-mold` input. `tests/build_standard_contract.rs` holds the standard. It
reads the configuration sources, the commands `make -n` prints for each
development target on a Linux host and a macOS host (each keeping the caller's
own `RUSTFLAGS`) and for the release target (the coverage exclusion is checked
in the workflow steps) on a Linux host, and the `setup-rust` steps of the CI
workflows (each must pass `install-mold`), so a flag lost through a recipe or
workflow edit fails there. The decision is recorded in
[ADR 0011](adrs/adr-0011-adopt-the-rust-build-standard-for-development-builds.md).
The contract runs `make -n`, so a direct `cargo test` needs GNU make on the
`PATH`. It fails when `make` is missing instead of skipping, so a missing tool
cannot read as a pass.

### Development build footprint

The development profile sets `incremental = false` and `debug = 0` in
`[profile.dev]` of `.cargo/config.toml`, so a dev build keeps no incremental
state or debug information. To debug, set `CARGO_PROFILE_DEV_DEBUG=true`; to
rebuild incrementally, set `CARGO_INCREMENTAL=1` (unset any `sccache` wrapper
first, which refuses incremental builds). `.cargo/config.toml` also sets
`[unstable] embed-metadata = false`, the native Cargo key for nightlies from
2026-07-31, so Cargo coordinates metadata output itself. No raw rustc metadata
flags are used, and the pin is not moved to suit the key.
`tests/build_footprint_contract.rs` holds all three settings and reads them by
parsing the repository's own configuration. It starts no Cargo process.

### Whitaker isolation

`make lint` runs Whitaker with the literal `RUSTFLAGS="-D warnings"`, after
clearing an inherited `CARGO_ENCODED_RUSTFLAGS`, which Cargo ranks above
`RUSTFLAGS`. Whitaker runs under the toolchain its installer manages, so it
takes none of the development standard (no parallel frontend, no `mold` linker
flag and no inherited `RUSTFLAGS`). The build-standard contract reads that
isolated command as exempt from the restatement clauses, and ADR 0011 records
the exception. The command also selects the LLVM backend
(`CARGO_PROFILE_DEV_CODEGEN_BACKEND=llvm`), because the installer-managed
toolchain does not take a Cranelift opt-in, and puts `~/.local/bin` first on
`PATH` so the installed `whitaker` is the one that runs.

Whitaker also gates cognitive complexity. Clippy's `cognitive_complexity`
scores code after macro expansion, so it counts branching a macro generated,
and neither `Cargo.toml` nor `clippy.toml` enables it. Whitaker's experimental
`macro_aware_cognitive_complexity` gates it at `max_complexity = 9`,
CodeScene's ceiling. `dylint.toml` opts in with
`[whitaker] experimental = ["macro_aware_cognitive_complexity"]`. Fix a finding
by extracting named helpers, never by raising the threshold.

### Cranelift

The estate standard is LLVM, so LLVM is the default backend here. The Cranelift
selection in `.cargo/config.toml` is commented out; the
`[unstable] codegen-backend` key and the `rustc-codegen-cranelift-preview`
component stay for an opt-in; a persistent opt-in also needs `SELECTED` set to
`true` in `tests/build_standard_support/cranelift.rs`. See the
[concordat decision record](https://github.com/leynos/concordat/blob/main/docs/adrs/adr-0004-cranelift-is-not-part-of-the-rust-build-standard.md),
with review due 14 May 2027. An inherited `CARGO_PROFILE_*_CODEGEN_BACKEND`
variable can still select Cranelift, and Cranelift does not run destructors
while unwinding, so under an opt-in no test may rely on a caught panic
releasing a guard. The release workflow builds on the pinned nightly, and the
coverage action keeps LLVM, since Cranelift cannot instrument coverage.

### Minimum supported Rust version

`Cargo.toml` declares `rust-version = "1.97"`, the lowest stable toolchain on
which a new dependant, resolving without this lockfile, can build the library:
`octocrab` builds with `cargo_metadata`, whose `cargo-platform` 0.3.5 requires
Rust 1.97. `fresh-consumer.yml` checks that claim, by resolving afresh and
building the packaged library from a canary crate.

The `msrv` job in `ci.yml` is a separate, narrower check: it runs
`cargo check --all-targets --locked` against the checkout on the declared
toolchain. It neither resolves dependencies afresh nor builds the packaged
canary, so a passing `msrv` job does not show that a new dependant can build.
It runs from outside the checkout (`cd "$RUNNER_TEMP"` with `--manifest-path`),
because stable Cargo refuses the nightly-only keys in `.cargo/config.toml`
(`-Zthreads` and the backend selection) and discovers that file only from the
working directory upward. Raise `rust-version` only when a dependency requires
it, and never run the check from inside the checkout.

## Testing configuration loading

No test changes the process environment or working directory, so the cases run
concurrently and `clippy.toml` disallows `std::env::set_var`, `remove_var` and
`set_current_dir`.

- `FrankieConfig::load_from_iter_with_env` takes one injected `ortho_config`
  environment that backs file discovery, the working directory and the
  `FRANKIE_*` variable layer; `load_from_iter` passes
  `ortho_config::ProcessEnv`. Tests use `load_config_in_isolated_env` in
  `src/config/tests/helpers.rs`, which builds a closed `MapEnv` that pins the
  working directory to a fresh temporary directory and names `HOME`,
  `XDG_CONFIG_HOME` and `XDG_CONFIG_DIRS` as that same empty directory, because
  an unset `HOME` falls back to the host and an empty `XDG_CONFIG_DIRS` selects
  `/etc/xdg`.
- `FrankieConfig::resolve_token_with` and `resolve_ai_api_key_with` read the
  legacy `GITHUB_TOKEN` and `OPENAI_API_KEY` variables through a lookup closure;
  `resolve_token` and `resolve_ai_api_key` pass the process environment
  (`src/config/credentials.rs`).
- A case that must observe the live process environment re-runs the test binary
  as a child with `Command::env` or `env_remove`, as
  `propagates_token_error_when_missing` does for an absent `GITHUB_TOKEN`; the
  child inherits the rest of the parent's environment, which keeps
  `LLVM_PROFILE_FILE` for coverage runs.

## Consumer check

`[package.metadata.df12.consumer]` in `Cargo.toml` declares how the crate is
checked as a new dependant would use it: built from its packaged archive, at
`rust-version`, with freshly resolved dependencies. `consumer/canary.rs` is the
program the check builds and runs. It must use the public API and need no
network, credential or fixture.

The check is the `fresh-consumer` action in `leynos/shared-actions`; its README
describes every key. CI runs it in `.github/workflows/fresh-consumer.yml`, on
every pull request that changes more than documentation, and weekly, because a
dependency's release can break a consumer with no change here. A failed weekly
run raises an issue. The check is not required for merging.

## YAML lint

`make lint` runs `make yamllint` and `make actionlint` as prerequisites.
`make yamllint` runs `yamllint --strict` over every tracked `.yml` and `.yaml`
file, reading `.yamllint.yml`, which extends the estate base
`.yamllint-estate.yml` (a verbatim copy of the concordat canon; do not edit
it). The base ignores Helm chart templates (`**/charts/**/templates/`), so a
tracked file there is passed to yamllint but not checked, and a local `ignore`
in `.yamllint.yml` replaces that entry rather than adding to it. Run it from
the repository root, because yamllint resolves `extends` against the current
directory. `make actionlint` checks the GitHub Actions workflows, accepting the
runner labels in `.github/actionlint.yaml`, and runs ShellCheck over their Bash
and `sh` `run:` scripts when it is on `PATH` (it skips PowerShell steps).

Install the tools locally at the versions CI uses:
`uv tool install yamllint==1.38.0`, and the `actionlint` 1.7.12 and
`shellcheck` 0.11.0 release binaries (a package manager's builds can differ and
change what the lint reports). CI installs the same pinned versions with the
`install-yaml-lint` action of `leynos/shared-actions` before it runs
`make lint`. The `YAMLLINT` and `ACTIONLINT` variables name the commands when
they are not on `PATH`.

## Mutation testing

`.github/workflows/mutation-testing.yml` runs cargo-mutants daily over what
changed, and over everything when started by hand, through the shared
`shared-actions` workflow. It is informational: a surviving mutant points at a
test gap and blocks nothing.

## Running uv through the helper

Every `uv` call in the Makefile goes through `scripts/uv_gate.py`, a copy of
the helper in
[shared-actions](https://github.com/leynos/shared-actions/tree/main/uv_gate),
with one exception: the spelling baseline requires typos-config-builder at a
release tag to be called directly, so that call does not use the helper. It
cleans the environment, uses the global uv cache, runs offline first, and goes
online at most once, only when uv proves a cache entry, a managed Python or a
Git source is missing. The copy is vendored byte for byte and is never edited
in place: the concordat `uv-gate-baseline` rule audits its digest, so the
repository's file-length and scripting-stack conventions do not apply to it,
and Ruff excludes it. A caller's `UV=/path/to/uv` is honoured by putting that
uv's directory on `PATH`, so the executable must be named `uv`. A Git-sourced
tool that is not cached yet needs uv 0.11.28 or newer; with an older uv,
running the tool once with `uvx` warms the cache.
