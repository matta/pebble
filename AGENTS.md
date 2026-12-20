# Project: Pebble

This project is a CLI task tracker written in Rust, built upon a Markdown-native graph design.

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
    - Extensive test coverage is required for all new logic.

4. **Configuration**:
    - TOML configuration in `.pebble/config.toml` dictates `tasks-dir`. 
    - `tasks-dir` must always be a path relative to the project root.

## Architecture Documentation Requirements

When implementing, strictly rely on the specifications extracted from the RFC:
- [Data Layer (`schema.md`)](docs/schema.md) - Contains the strict Rust struct mappings and details dropped audit fields.
- [Interface Layer (`cli-contract.md`)](docs/cli-contract.md) - Command, flag, and JSON output specifications.
- [Logic Layer (`graph-semantics.md`)](docs/graph-semantics.md) - Definition of traversal rules, absolute readiness, and dynamic starvation prevention scoring.
- [Historical RFCs](docs/rfcs/) - Frozen design proposals preserved as historical records. These are expected to diverge from current code and normative specs. Never use for active implementation details or to flag code inconsistencies.

## Constraints

- Strictly adhere to TDD.
- **Style Guide**: Adhere to the [.gemini/styleguide.md](.gemini/styleguide.md).
- **Docs Discoverability**: Any new documentation added to the repository must be linked from this file. Exception: files under `docs/pebble/` (active tasks in `docs/pebble/active/` and archived tasks in `docs/pebble/archive/`) are Pebble task files managed by the tool and do not require individual index entries.
- **Clippy Changes Require Approval**: Any modifications to clippy configuration or suppression of clippy warnings must be explicitly discussed and approved by the operator before applying.
- **Rust Language Baseline**: Before flagging Rust syntax compatibility concerns, check `edition` and `rust-version` in `Cargo.toml`. This repository treats Rust 2024 syntax as canonical.

## Workflows

### Self-Hosted Planning Protocol
Pebble task tracking is the execution mechanism for Pebble's own development, with `implementation_plan.md` as the governance driver.

1. **Driver authority**:
    - `implementation_plan.md` is canonical for process Rules. The task files are canonical for status.
2. **Task execution**:
    - Default graph shape is root task + phase tasks.
    - Implement phase details as markdown checklists in phase task bodies.
    - Promote checklist items to child Pebble tasks only when Adaptive Task Decomposition criteria are met.
    - Use `needs` to model sequencing between phases and any promoted child tasks.
3. **Sync discipline**:
    - Task state travels with the code: the commit that finishes a task also marks it `done`. See [.pebble/AGENTS.md](.pebble/AGENTS.md).
    - Do not track task status in `implementation_plan.md`.
    - When building or reviewing turns up a bug that the branch won't fix, file it as a task on that branch, with the evidence.
4. **Policy vs graph**:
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
- **Directly on `main`**: default for small, obvious changes (task filings, doc tweaks, single-commit fixes).
- **Short-lived branch (or `git worktree`)**: for multi-commit work or anything to review as a unit before it touches `main`. Keep branches short-lived, since Pebble task state (`docs/pebble/`) stays invisible to `main` until merged.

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
- implementation_plan.md
- docs/pebble/ (Pebble task files under `active/` and `archive/`; exempt from individual index entries)
