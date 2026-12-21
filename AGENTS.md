# Project: Pebble

Pebble is a task tracker that the operator maintains for their own repositories. Work on it comes in bursts, sometimes months apart. It is a command-line tool written in Rust, and it stores tasks as a graph of Markdown files.

## What is worth doing

A change is worth making if:

- the operator asked for it,
- it fixes something that went wrong in real use, here or in another repository, or
- it stops Pebble from silently losing or corrupting tasks in ordinary use.

Leave everything else alone, even if it is a real bug. Mention it in one line of your report, and don't file a task. If the specification promises otherwise, suggest loosening it. Full disks, broken symlinks and names that aren't UTF-8 are not ordinary use.

The operator may pick one such leftover to fix per session. If they pick more, remind them of this limit once, then do what they say.

The specification lists what users and scripts can rely on. Where it is silent, do whatever the simplest code does, as long as it doesn't lose tasks or report success after a failure. Unspecified behavior is not a bug, so don't file it, change it for its own sake, or write tests for it. If a test checks something unspecified and gets in the way, loosen or delete it.

Ask before you add an option, a special case or a promise in `docs/`.

## Returning after a break

1. Run `just gauntlet` and fix what broke. Time alone can break it, for example through a test with a hardcoded date.
2. Merge or close the open pull requests from bots.
3. Run `cargo pebble next`.

## Pebble is self hosting

Read @.pebble/AGENTS.md to understand tool usage.

## Project Goals & Immutable Invariants

1. **Markdown-Native Storage**: 
    - Task data is stored entirely in Markdown files with YAML frontmatter.
    - There is no JSONL database, no SQLite database, and no hidden Git worktrees.
    - The files themselves act as the directed graph.

2. **Strict Project Invariants**:
    - **The `id` field is immutable**: The CLI must never change an ID after generation.
    - **No Preemptive Cycle Prevention**: Do **NOT** write cycle-prevention or deadlock-handling logic in the storage/write layer. The read layer naturally handles cycles by refusing to consider a cyclical task as "ready".
    - **One True Edge (`needs`)**: Hierarchy and temporal ordering are entirely collapsed into a single edge: `needs`. Do not re-introduce `parent`/`child` relationships.
    - **Absolute Readiness**: A task is ready if and only if all of its `needs` exist and have a terminal status. Dangling pointers structurally block readiness forever without panicking.

3. **Test-Driven Development (TDD) Mandated**:
    - **Test-Driven Development (TDD)** is strictly mandatory.
    - Agents must write failing unit tests *before* implementing any graph traversal or business logic defined in `docs/graph-semantics.md`.
    - Test each behavior once, at the level where it would break. Don't test unspecified behavior, or cases that aren't [worth fixing](#what-is-worth-doing).

4. **Configuration**:
    - TOML configuration in `.pebble/config.toml` dictates `tasks-dir`. 
    - `tasks-dir` must always be a path relative to the project root.

## Architecture Documentation Requirements

Read the one that covers what you are changing. Together they are the specification:

- [`cli-contract.md`](docs/cli-contract.md): commands, flags, JSON output, exit codes, configuration and paths.
- [`schema.md`](docs/schema.md): the task file format, including fields, dates, priorities, IDs and tags.
- [`graph-semantics.md`](docs/graph-semantics.md): `needs`, when a task is ready, and starvation prevention.

A new design goes in a Pebble task, with the choices under `## Decisions`. The old RFCs are closed tasks with the tag `rfc`. They are history, not part of the specification.

## Constraints

- Strictly adhere to TDD.
- **Style Guide**: Adhere to the [.gemini/styleguide.md](.gemini/styleguide.md).
- **Docs Discoverability**: Any new documentation added to the repository must be linked from this file. Exception: files under `docs/pebble/` (active tasks in `docs/pebble/active/` and archived tasks in `docs/pebble/archive/`) are Pebble task files managed by the tool and do not require individual index entries.
- **Clippy Changes Require Approval**: Any modifications to clippy configuration or suppression of clippy warnings must be explicitly discussed and approved by the operator before applying.
- **New Dependencies Require Approval**: Ask the operator before adding a crate to any `Cargo.toml`, including as a dev-dependency. Say what it would replace and what the standard library or an existing dependency could do instead. Updating a crate that is already there needs no approval, even if that changes the transitive dependencies in `Cargo.lock`.
- **Rust Language Baseline**: Before flagging Rust syntax compatibility concerns, check `edition` and `rust-version` in `Cargo.toml`. This repository treats Rust 2024 syntax as canonical.

## Workflows

### Self-Hosted Planning Protocol
Pebble's own development is tracked in Pebble tasks. The task files are canonical for status.

1. **Task execution**:
    - Default graph shape is root task + phase tasks.
    - Implement phase details as markdown checklists in phase task bodies.
    - Promote checklist items to child Pebble tasks only when Adaptive Task Decomposition criteria are met.
    - Use `needs` to model sequencing between phases and any promoted child tasks.
2. **Sync discipline**:
    - Task state travels with the code: the commit that finishes a task also marks it `done`. See [.pebble/AGENTS.md](.pebble/AGENTS.md).
    - When building or reviewing turns up a bug that the branch won't fix, file it as a task on that branch, with the evidence, but only if it is [worth fixing](#what-is-worth-doing).
3. **Policy vs graph**:
    - Process requirements (TDD, gauntlets, push gates) are policy gates and must be followed even when not represented as `needs`.

### Adaptive Task Decomposition Policy
Agents must avoid unnecessary task explosion while still exposing meaningful graph structure.

1. **Default**:
    - Keep sub-steps as markdown checklist items in the parent task body.
2. **Promote checklist item to child Pebble task when**:
    - `MUST`: it has independent `needs` or blocks other work.
    - `MUST`: it requires independent status tracking for planning value.
    - `MUST`: it likely spans multiple sessions or PRs.
    - `SHOULD`: it touches multiple subsystems or high-risk surfaces.
    - `SHOULD`: it requires design/spike/uncertainty reduction.
    - `SHOULD`: it exceeds one focused implementation session.
    - Rule: promote on any `MUST`, or at least two `SHOULD` conditions.
3. **Do not split by default**:
    - Do not create Pebble tasks merely to mirror every checklist line.
    - Never auto-expand a full phase checklist into one-task-per-checkmark.
4. **Recursive decomposition**:
    - Re-assess remaining checklist items after each child completion.
    - Further split only where criteria are still met.
5. **Parent traceability**:
    - When decomposition occurs, keep a `Child Tasks` mapping in the parent task body.

### Just Gauntlet
This workflow prepares the codebase for a push (`just gauntlet` runs `check` and `test`):
1. `just fix` -- optional, fixes formatting and some clippy warnings.
2. `just check` -- required, ensures code is free of errors.
3. `just test` -- required, ensures tests pass.

### Landing Changes on Main
This repository uses a **no-rebase** workflow. Preserve commit history; do not rebase branches to land them. Pull requests are optional and used only when the operator asks for one.

Where to work:

- Commit to a short-lived branch (or `git worktree`), never directly on `main`. This includes task filings, doc tweaks and one-line fixes: put them on the current branch, or on a small branch of their own.
- Give each line of work its own branch, before the first commit.
- Commit to the branch in targeted steps, without waiting for review. The operator says when to land it.
- Offer to land when the work is done.

Syncing a long-lived branch:
- Back-merge `main` (`git merge main`) only when the branch actually needs changes from `main`, or to resolve conflicts when landing.
- Prefer finishing a review pass before a back-merge; review the whole branch with `git diff main...HEAD` and audit conflict resolutions with `git show --remerge-diff <merge>`.

Landing onto `main`:
- Run `just land` on the branch you want to land (works on `main`, on a feature branch, or inside a secondary `git worktree`).
- `just land` fast-forwards `main` to the current branch, or makes a merge commit if `main` has moved or was merged into the branch. It runs `just gauntlet` on the result and pushes it. Local `main` moves only after the push succeeds. If anything fails, nothing has landed: fix the cause and run `just land` again.
- After landing, it deletes the branch, both locally and on `origin`. A branch stays if it has commits that did not land, or if you land from a second worktree while `main` is checked out elsewhere.
- It stops if there is uncommitted work, or if local `main` has unpushed commits. Land those first by running `just land` on `main`.
- Never fast-forward `main` onto a branch that back-merged `main`, and never push `HEAD:main` directly from a feature branch (both invert `git log --first-parent main`).
- If the merge conflicts, run `git merge origin/main` on the branch, resolve and commit, then run `just land` again.
- If you modify `scripts/land.py` or `scripts/test_land.py`, run `just test-land` (needs `uv`). Neither `just test` nor CI runs these tests.

Agents merge into `main`, push to `origin/main`, or run `just land` only when the operator asks them to.

## Gates

### Push Gate
- **Requirement**: `just check` must pass cleanly.
- **Enforcement**: Agents must run `just check` and ensure it exits with code 0 before pushing any code to the repository.
- **Pushes to `origin/main`**: `just test` must pass too. GitHub does not block a direct push by the operator, or by an agent using the operator's login, so nothing else checks the code first.

### Process Gate Enforcement
Before marking a Pebble task complete for implementation work, agents must verify:
1. A failing test was written first (TDD) when behavior changed.
2. `just check` and `just test` pass locally.
3. The status change is in the same branch as the work.

## Documentation Index
- .agents/README.md
- .agents/skills/decide-pebbles/SKILL.md
- .agents/skills/next-pebble/SKILL.md
- .claude/skills/decide-pebbles/SKILL.md
- .claude/skills/next-pebble/SKILL.md
- .agents/checks/gemini-styleguide.md
- .agents/checks/rust-language-baseline.md
- .agents/checks/rust-api-docs.md
- .agents/checks/specifications.md
- .agents/checks/docs-discoverability.md
- .agents/checks/rust-module-structure.md
- .agents/checks/warning-suppression-review.md
- .agents/checks/test-module-placement.md
- docs/agent-setup.md
- docs/rust-api-docs.md
- fuzz/README.md
- docs/pebble/ (Pebble task files under `active/` and `archive/`; exempt from individual index entries)
