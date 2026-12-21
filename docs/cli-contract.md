# Pebble CLI Contract & Interface Layer

This document specifies the Pebble command-line interface: commands, arguments, JSON output and configuration. It covers what scripts, CI and stored data depend on. Where it is silent, the implementation may choose.

## Streams

- `stdout`: Primary command output only. Human-readable by default, machine-readable with `--json`, except `pebble init` in human mode (see [`pebble init`](#pebble-init)).
- `stderr`: Diagnostics, warnings, progress logs, and error messages. Never emit JSON data to `stderr`.

### Text Output

Task files can hold anything, so text output shows their values safely:

* Task data can't control the terminal, for example with escape sequences. Control characters show as symbols, such as `␛`, or as `�` where there is no symbol. Other characters show as they are, including the marks that order right-to-left text, such as U+200F.
* A task line or a `check` finding is always one line.
* `show --path-only` prints the real path, so that scripts can open it.
* JSON has the exact values. Text never shows anything that the `--json` output of the same command lacks.

## Exit Codes

- `0`: Success. Finding no matching tasks in `list`, `next`, `search`, or `archive` is not an error.
- `1`: Runtime error (I/O failure, config or task-file error, `check` findings, or a named task ID that doesn't exist).
- `2`: Usage error (invalid arguments, invalid option values, or unsupported options).

`--json` changes only the output format, never the exit code.

What a command prints on `stdout` is part of its result. If it can't be written, the command exits non-zero, and any change that it has already made stays. What a command prints on `stderr` is best effort: a failure to write it never changes the exit code.

In situations where it is not clear whether an error is a runtime error or a usage error, favor whichever is more natural to implement. For example, `--body` must not be empty, but when read from stdin the command won't know its size until runtime. In such situations, valid implementations return either code, and tests must be written to accept either.

## Command Surface Principles

- Every command has a **clear, distinct purpose**. Avoid redundant commands that do the same thing.
- All commands that produce output **must** support `--json`.
- No interactive prompts. If confirmation is needed, require `--yes` / `--force` or fail with a usage error.
- Use ubiquitous language: **one concept, one word** for both nouns and verbs. Do not abbreviate. Use the same term consistently (e.g., always `need`, never `needs` or `dep`; pick one verb such as `remove` or `delete` and use it everywhere).
- For list/set fields, the `update` command must use **consistent incremental flags** across all such fields:
    - Add items with `--add-<field> <value>` (repeatable).
    - Remove items with `--remove-<field> <value>` (repeatable).
    - If whole-list replacement is supported, it must be explicit via `--set-<field> <value>` (repeatable) and must not share flags with incremental operations.

## Configuration & Path Resolution

Pebble locates its configuration and task files using strict path resolution rules:
* **Project Root**: Defined by the directory containing the `.pebble/` configuration folder. The CLI locates it by walking up from the current working directory to the nearest parent containing `.pebble/`. It is not required to be the Git repository root.
* **Configuration File**: Lives at `.pebble/config.toml` (relative to the project root).
    * Supported keys:
        * `issue-prefix` (string): prefix for new IDs (default: `issue`). Must start with an ASCII letter or digit and contain only ASCII letters, digits, and `-` (`A-Z`, `a-z`, `0-9`, `-`). `pebble init --issue-prefix` rejects an invalid value with a usage error (exit code `2`); `pebble add` (and `pebble init` when creating a first task from an existing config) refuses it; `pebble check` reports it as a finding; read commands still work.
        * `tasks-dir` (string): path to task files (default: `docs/pebble/`).
        * `archive-threshold-days` (integer): how many days ago a closed task must have been resolved before `pebble archive` moves it (default: `30`). It runs from `0`, which archives closed tasks right away, to `36500`, which is 100 years. A value outside that range makes the config file invalid.
    * Commands ignore unknown keys, so that an older pebble can use a config file with newer keys. `pebble check` reports them and fails, which catches misspelled keys.
    * If the file doesn't exist, the defaults apply. If it exists but can't be read or isn't valid, the error names it.
    * `--config <PATH>`, or the `PEBBLE_CONFIG` environment variable, names another file. If that file can't be read, commands that read the config fail with a runtime error.
* **`tasks-dir` Resolution**: The `tasks-dir` defined in `.pebble/config.toml` **MUST** be a relative path and is always resolved relative to the **project root**. If an absolute path is found in the config file, the CLI fails with a clear error.
* **`--dir` Flag Resolution**: The `--dir <PATH>` flag can be used on any command to override `tasks-dir`.
    * If an absolute path is provided, it is used as-is.
    * If a relative path is provided, it is strictly resolved relative to the **user's current working directory (cwd)**.
    * If nothing exists at the path, or the path is not a directory or can't be looked up, commands that use tasks fail with a runtime error. For `pebble init`, the flag sets `tasks-dir` instead.
* **Precedence**: `--dir` flag > `tasks-dir` in config > default `docs/pebble/`.

> [!WARNING]
> **Path-resolution example.** Suppose the project root is `/home/user/myproject` and the config sets `tasks-dir = "docs/pebble/"`. A user in `/home/user/myproject/src` runs:
> ```
> pebble list --dir ../notes
> ```
> * `tasks-dir` resolves to `/home/user/myproject/docs/pebble/` (relative to project root).
> * `--dir ../notes` resolves to `/home/user/myproject/notes` (relative to cwd `/home/user/myproject/src`).
> * Because `--dir` takes precedence, the CLI scans `/home/user/myproject/notes`.

### Output Paths

A file path in command output is relative to the current directory, with `..` components where needed, so it opens from there as it is. This covers `path` in a `TaskObject`, `moved_to` in `archive --json`, `created` in `init --json`, `file` in `check --json`, and the human output of `init`, `add`, `show` and `check`.

* `-C <PATH>` runs pebble as if it was started in `<PATH>`, so paths are relative to that directory, as with `git -C`. If `<PATH>` can't be entered, pebble fails with a runtime error.
* In the example above, the paths start with `../notes/`.

## File Scanning & Error Handling

* Every `*.md` file under `tasks-dir`, at any depth, is a task file and must load. Everything else is ignored, including files and directories whose name starts with a dot.
* Symlinks under `tasks-dir` are never followed, so one named `*.md` is a task file that fails to load. `tasks-dir` itself, and the directories above it, may be symlinks.
* Within `tasks-dir`, active tasks live in the `active/` peer subdirectory and archived tasks live in the `archive/` peer subdirectory. Both subdirectories are created lazily on first write (`pebble init`, `pebble add`, reopening via `pebble update`, or `pebble archive`).
* If `tasks-dir` from the config does not exist, it holds no tasks, because Git doesn't keep empty directories. Commands that use tasks warn and carry on, `pebble add` creates it, and `pebble check` fails. Anything else at that path, such as a file or a dangling symlink, is an error.
* Commands fail closed on any unreadable/non-UTF-8/unparseable `*.md` file, bad known-field data, or duplicate task `id` in files they load.
* Tasks missing `created_at` remain loadable for normal commands and repair workflows; `pebble check` reports them as schema issues and `pebble check --fix` backfills `created_at`.
* Unknown frontmatter keys are ignored and preserved by non-`check` commands (no warnings). `pebble check` reports them as findings and exits non-zero. `pebble check --fix` reports them as findings without removing them.
* Renaming or moving a file within `tasks-dir` does not change the `id` and does not break references — the frontmatter `id` is canonical; filenames are advisory.
* The CLI never rewrites the frontmatter `id` for an existing task file.

## Global Options

* `--json`: Outputs a single JSON value to `stdout` per invocation for commands with structured output. For diagnostic commands (`pebble check`, including `pebble check --fix`), JSON is still emitted when findings are present even if the command exits non-zero.
* `--config <PATH>`: Use this config file instead of `.pebble/config.toml`.
* `--dir <PATH>`: Override the configured `tasks-dir`.
* `--version`: Print the version and the git revision it was built from. See [Versions](#versions).

## Versions

`pebble --version` shows the version and, if known, the git revision it was built from.

CI and local installs should use the same revision. Otherwise `pebble check` in CI can reject a task file that a newer local build wrote. Pin both with `cargo install --locked --git https://github.com/matta/pebble --rev <REVISION> pebble`, and compare `pebble --version` when results differ.

## JSON Mode

* `--json` outputs **valid JSON to stdout and nothing else**.
* JSON output for operational commands is stable and contract-backed by this document.
* `pebble help-json` is for discovery and may change over time; consumers should parse it defensively.
* When `--json` is set, suppress color/formatting and any extra decorations.

## Help and Discoverability

* `--help` **must describe every option** for the command, including defaults, not just list the argument name.
* `--help` must include concrete usage examples for the common path.
* `pebble help-json` gives a machine-readable overview of commands and options.
* Help text must match the behavior. It doesn't need to cover edge cases.

## JSON Shape: `TaskObject`

Most commands emitting JSON will return either a single `TaskObject` or a list of them.
A `TaskObject` includes:
* **Basic Fields**: `id`, `title`, `status`, `priority`, `created_at`, `modified_at`, `resolved_at`, `needs` (array), `tags` (array). A priority or date that isn't set is `null`.
* **Computed Fields**: `is_ready` (boolean), `blocked_by` (array of ID strings), `blocking` (array of ID strings — direct non-terminal dependents whose `needs` include this task).
* **Content & Location**: `body` (raw Markdown content string; see [Bodies in JSON](#bodies-in-json)), `path` (file path; see [Output Paths](#output-paths)).

### Bodies in JSON

Commands for browsing leave bodies out, and commands for working on a task include them:

* `list` and `search` leave out the `body` key, unless `--with-body` is passed. The key is absent rather than `null` or empty, so it can't be mistaken for an empty body.
* `next`, `show`, `add` and `update` always include `body`.

`body` leaves out blank lines at the start and whitespace at the end, but keeps the indentation of the first line, which can make it a code block. `add` and `update` write a new body to the file in the same form.

## Task Lines

Without `--json`, `list`, `next` and `search` print one line per task, with its ID, title, status and priority, and whether it is blocked. `list --sort created_at` and `list --sort modified_at` add the date, if the task has one. A task is blocked if it is `todo` or `in_progress` but not ready. Text output spells a status the way `--status` accepts it.

Dates in text output are days in UTC, such as `2026-03-02`.

The exact format may change, so scripts should use `--json`.

## `help-json` Output (Guidance, Not Contract)

The `pebble help-json` command returns machine-readable CLI metadata intended for **AI-agent discovery and tool integration**, not for strict schema validation or programmatic logic.

### What it returns

When this document discusses `help-json` fields, it uses exact emitted key names (for example, `global_options`, not paraphrases like "global flags list"). These names improve discoverability, but the output remains guidance rather than a versioned contract.

The output is a JSON object that generally includes:
* Root keys:
    * `name` — the CLI binary name.
    * `global_options` — a list of global option objects.
    * `commands` — a list of command objects.
* Option object keys:
    * `name` — option identifier (for example, `--json`).
    * `description` — one-line option help text.
* Command object keys:
    * `name` — canonical command name.
    * `description` — one-line purpose statement.
    * `options` — list of option objects (`name`, `description`).
    * `output` — hint for `--json` output shape on leaf commands (for example, `TaskObject`, `{"tasks": ["TaskObject"]}`).
    * `subcommands` — list of nested command objects for command groups (for example, `config get`).

### How AI agents should use it

* Use `help-json` to **discover what commands exist** and what flags they accept, especially before composing a `pebble` invocation for the first time.
* Use `output` hints to understand what JSON structure to expect before parsing `--json` output.
* **Do not** embed `help-json` structure in hard-coded logic that will break if fields are renamed or reorganized. Always parse defensively.
* For any field that matters to downstream logic, prefer the contract-backed `--json` output from the actual command over `help-json` metadata.

### Stability disclaimer

Field shape, presence, ordering, and naming in `help-json` output **may change between Pebble versions**. New fields may be added; existing fields may be renamed or removed. Consumers must not assume that all fields will be present.

## Timestamp Rules

* `created_at` is set to the current UTC time on `pebble add`.
* Missing `created_at` is a schema issue reported by `pebble check`.
* `pebble update <id>` sets the task's `modified_at` to the current UTC time, even if nothing else changes. `--status in_progress` on a task that is already `in_progress` marks it as resumed, and `pebble update <id>` alone works like `touch`.
* `--blocks` and `--remove-blocks` set the `modified_at` of each other task whose `needs` they change. Without other flags, they leave the task itself alone.
* A task without `modified_at` was never updated. Sorting and JSON output use its `created_at` instead.
* `resolved_at` is automatically set to the current UTC time when `pebble update` transitions a task's status to `done` or `canceled` (if not already set).
* `resolved_at` is automatically cleared when `pebble update` transitions a task's status away from `done` or `canceled`.
* `pebble check --fix` backfills a missing `created_at` with the earlier of `modified_at` and `resolved_at` if the task has either, and the current UTC time otherwise.

## Repository Management

### `pebble init`
Creates a project in the current directory, or whatever an existing project there is missing: the config file, `.pebble/AGENTS.md` and a first task. It never changes what is there, so it is safe to run again.
* **Inputs**:
    * `--issue-prefix <PREFIX>` (sets initial prefix)
    * `--dir <PATH>` (sets initial tasks-dir; must be a relative path, otherwise fails)
    * If the project already has a config file, `init` uses its settings and ignores these flags with a warning. The same goes for a file named with `--config` or `PEBBLE_CONFIG`, in which case `init` doesn't create `.pebble/config.toml`.
* **First task**: if the project has no tasks yet, `init` adds one titled "Initialize pebble" that is already `done`, so that `tasks-dir` isn't empty and Git keeps it.
* **Outputs**:
    * **Human**: What happened and each created file, to `stderr`.
    * **JSON (`--json`)**: `{"status": "success", "project_root": "...", "tasks_dir": "...", "issue_prefix": "...", "created": ["<path>", ...]}` to `stdout`. See [Output Paths](#output-paths).
* **`.pebble/AGENTS.md`**: holds the key rules for agents. Pebble never edits the file after `init`.

### `pebble guide`
Prints the workflow guide for agents as Markdown: the key rules from `.pebble/AGENTS.md`, then how to file, split, hand off and close tasks. The guide is part of the binary, so it always matches the installed version.
* **Inputs**: None. It works outside a project and doesn't read `config.toml`.
* **Suggestion**: if the key rules in `.pebble/AGENTS.md` are older or newer than the binary's, the guide suggests updating the older one.
* **Output (`--json`)**: `{"guide": "<markdown>"}`, with the same text.

See [Agent setup](agent-setup.md) for how a project points its agents to these.

### `pebble config get <key>`
Reads an active configuration value.
* **Inputs**: `<key>` (`issue-prefix`, `tasks-dir` or `archive-threshold-days`).
* **Output (`--json`)**: `{"key": "<key>", "value": "<value>"}`

### `pebble help-json`
Returns machine-readable CLI metadata for AI-agent discovery, including commands, flags, and output metadata. This output is **guidance, not a versioned contract** — see the [`help-json` Output section](#help-json-output-guidance-not-contract) for full semantics and stability caveats.
* **Inputs**: None.
* **Output**: JSON object on `stdout` only. No diagnostics are mixed into `stdout`.

## Query Commands

### `pebble list` (alias: `ls`)
Parses the directory, builds the DAG, and lists tasks. Defaults to omitting `done` and `canceled` statuses.
* **Inputs**:
    * `--status <status>`: Filters by status (OR'ed).
    * `--tag <tag>`: Filters by tag (AND'ed).
    * `--need <id>`: Filters by need (OR'ed).
    * `--priority <N>`: Filters by priority (OR'ed). Valid range: `0..99` (lower number = higher priority).
    * `--is-ready`: Filters to tasks whose status is actionable (`todo` or `in_progress`), whose `needs` all exist, and whose `needs` are all `done` or `canceled`.
    * `--all`: Disables default omission of `done` and `canceled` tasks. (Note: explicitly requesting `--status done` or `--status canceled` also includes those tasks, even without `--all`.)
    * `--sort <field>`: Sort by a specific field. Valid fields: `priority`, `blocking`, `created_at`, `modified_at`, `status`, `title`. Defaults to ascending; prefix with `-` for descending (e.g., `--sort -created_at`). When sorting by `status`, the canonical order is: `todo`, `in_progress`, `done`, `canceled`. When sorting by `priority`, tasks with no `priority` sort after all prioritized tasks. When sorting by `blocking`, the key is the **transitive blocking count** (not `len(blocking)`).
    * `--limit <N>`: Limits returned rows.
    * `--with-body`: Includes `body` in JSON output. No effect on text output.
* **Default sort order**: Deterministic and dependency-aware:
    1. **Topological order** (respecting `needs`): if B depends on A, A appears before B. Missing needs are ignored for ordering (only existing tasks participate). Cycles are grouped together; tasks inside a cycle are ordered by `created_at` then `id`.
    2. **Effective priority** ascending: `min(base_priority, downstream_min_priority)`, where `base_priority` is the task's own priority (with unset values sorted after all explicit priorities) and `downstream_min_priority` is the minimum base priority among actionable transitive downstream dependents.
    3. **Base priority** ascending (lower number = higher priority). Tasks with no `priority` sort after all prioritized tasks.
    4. **Transitive blocking count** descending: the number of non-terminal tasks recursively reachable by traversing **reverse** `needs` edges (tasks that depend on this task, directly or indirectly), using unique task IDs and excluding self. Traversal stops at terminal tasks (`done`/`canceled`) so completed work does not propagate blocking. Tasks blocking more downstream work appear first.
    5. **`created_at`** ascending (oldest first).
    6. **`id`** ascending (lexicographic) as the absolute tiebreaker, guaranteeing determinism.
* When `--sort` is specified, topological ordering is NOT applied — the results are sorted purely by the requested field. Ties are broken by `created_at` ascending, then `id` ascending.
* When `--is-ready` is active, all returned tasks are at the dependency frontier, so topological ordering has no practical effect and the order is effectively: effective priority → base priority → blocking count → created_at → id.
* **Output**: See [Task Lines](#task-lines).
* **Output (`--json`)**: `{"tasks": [<TaskObject>, ...]}`, without `body` by default. See [Bodies in JSON](#bodies-in-json).

### `pebble next`
Returns the highest-scoring ready tasks. Since `--is-ready` places all results at the dependency frontier, the effective sort is: `(effective_priority ASC, base_priority ASC, transitive_blocking_count DESC, created_at ASC, id ASC)`, where `effective_priority = min(base_priority, downstream_min_priority)`. Equivalent to `pebble list --is-ready --limit N` under the default sort order.
* **Inputs**:
    * `--limit <N>`: Limits returned rows (default: 1).
* **Output**: See [Task Lines](#task-lines).
* **Output (`--json`)**: `{"tasks": [<TaskObject>, ...]}`. (Always returns a wrapped list for consistency with `pebble list`).

### `pebble show <id>`
Outputs full details of a specific task.
* **Inputs**:
    * `<id>`: The ID of the task to view.
    * `--path-only`: Strips all object data, returning only the file path. (Without `--json`, prints a raw string filepath. With `--json`, prints `{"path": "..."}`). See [Output Paths](#output-paths).
* **Output**: The task's details and body. A priority or date that isn't set is left out.
* **Output (`--json`)**: A single unwrapped `<TaskObject>`.

### `pebble search <query>`
Case-insensitive substring search against task `title` (frontmatter) and raw Markdown `body` (frontmatter excluded). No regex, stemming, or tokenization.
* **Inputs**:
    * `<query>` (string).
    * `--with-body`: Includes `body` in JSON output. No effect on text output.
* **Results order**: Default list order (see `pebble list` default sort).
* **Output**: See [Task Lines](#task-lines).
* **Output (`--json`)**: `{"tasks": [<TaskObject>, ...]}`, without `body` by default. See [Bodies in JSON](#bodies-in-json).

## Mutation Commands

`pebble add` and `pebble update` reject blank (empty or whitespace-only) values for the title and for every body, tag and task ID flag, with a usage error (exit code `2`) and without writing any file. Text read from stdin with `-` is also rejected if blank (exit code `1` or `2`), so an empty pipe does not erase a body. To clear a body, edit the task file.

`pebble add --tag` and `pebble update --add-tag` reject invalid tags (see [Tags](schema.md#tags)) with a usage error (exit code `2`) that suggests a valid spelling if there is one, without writing any file, and store each tag once. `pebble list --tag` and `pebble update --remove-tag` accept invalid tags so that existing tasks can be found and repaired.

### `pebble add <title>` (aliases: `new`, `create`)
Creates a new task file with generated boilerplate under `<tasks-dir>/active/` (creating `active/` lazily if needed).
* **Inputs**: `<title>` (string).
    * Flags: `--status <status>`, `--priority <N>` (valid range: `0..99`), `--body <text>` (`-` reads stdin), `--need <id>` (repeatable), `--tag <tag>` (repeatable), `--blocks <id>` (repeatable).
    * `--body -` reads the body from stdin until end of file. With a quoted heredoc (`--body - <<'EOF'`), the shell leaves backticks and `$` in the body alone.
    * `--blocks <id>` semantics: after creating the new task, append the new task ID to `needs` of each referenced task ID (deduplicated). Missing or duplicate target IDs cause the command to fail.
* **ID Generation**: The generated ID follows the pattern `<issue-prefix>-<suffix>`, where `issue-prefix` comes from the `issue-prefix` config key (default: `issue`). The suffix uses the alphabet `a-z0-9` (36 characters). The suffix length is computed from the current issue count to keep collision probability under 1e-12 (birthday paradox sizing).
* **Filename Generation**: The filename is derived from the `<title>` using a deterministic slug. To ensure maximum reach and cross-platform safety, slugs are strictly restricted to lowercase alphanumeric characters, dashes, and underscores:
    * lowercase
    * ASCII only (strictly `a-z`, `0-9`, `-`, `_`)
    * whitespace and other non-alphanumeric characters → `-`
    * collapse repeated `-`
    * trim leading/trailing `-`
    * truncate to 80 characters (then trim trailing `-` again)
    * If the result is empty, use `task`.
    * If the result is a Windows reserved device name (`con`, `prn`, `aux`, `nul`, `com0`–`com9`, or `lpt0`–`lpt9`), append `-task` (for example, `con-task`).
    * If the filename already exists, append `-2`, `-3`, etc.
* **Output (`--json`)**: A single unwrapped `<TaskObject>` representing the newly created task.

### `pebble update <id>`
Safely modifies existing frontmatter properties or appends body content. Archived tasks under `<tasks-dir>/archive/` are edited in place unless the command explicitly changes `status` to an actionable state (`todo` or `in_progress`), in which case the file is automatically moved into `<tasks-dir>/active/` (creating `active/` lazily if needed and appending `-2`, `-3`, etc. on filename collision).
* **Inputs**: `<id>` (string).
    * Flags: `--title <text>`, `--status <status>`, `--priority <N>` (valid range: `0..99`), `--clear-priority`, `--body <text>` (replaces entire body; `-` reads stdin), `--append-body <text>` (appends to body; `-` reads stdin), `--add-tag <tag>`, `--remove-tag <tag>`, `--add-need <id>`, `--remove-need <id>`, `--blocks <id>`, `--remove-blocks <id>`.
    * `--body -` and `--append-body -` read stdin until end of file, as in `pebble add`.
    * `--blocks <id>` semantics: add this task's ID to `needs` of each referenced task ID.
    * `--remove-blocks <id>` semantics: remove this task's ID from `needs` of each referenced task ID.
    * Reverse-link flag behavior: referenced IDs are deduplicated; missing or duplicate target IDs cause failure.
* **Output (`--json`)**: A single unwrapped `<TaskObject>` representing the modified task.

### `pebble archive`
Automated lifecycle manager that sweeps non-archived completed (`done`, `canceled`) tasks whose `resolved_at` timestamp is older than a configurable threshold (e.g., 30 days) into the peer `<tasks-dir>/archive/` directory (created lazily when at least one task is archived). Tasks already under `archive/` are skipped, making the command idempotent. If a filename collision occurs, a numeric suffix (`-2`, `-3`, etc.) is appended.
* **Inputs**: None (thresholds are configurable).
* **Output (`--json`)**: `{"archived": [{"id": "...", "moved_to": "..."}]}`. `moved_to` is the new file path; see [Output Paths](#output-paths).

## Validation & Diagnostics

### `pebble check`
Read-only strict verification tool by default. With `--fix`, applies safe deterministic repairs before reporting remaining findings.
* **Inputs**:
    * `--fix`: apply safe deterministic repairs (for example, backfilling `created_at`) before reporting remaining findings.
* **Exit code**: `1` if there is any finding, including a file that can't be loaded. While some files can't be loaded, findings about dependencies may be missing.
* **Checks Performed**:
    * **File & Frontmatter Loading**: every task file must be readable UTF-8 with valid frontmatter and non-blank required fields.
    * **Unknown Config Keys**: reports keys in the config file that pebble doesn't know.
    * **Invalid `issue-prefix`**: reports an invalid `issue-prefix` in the config file.
    * **Missing Tasks Directory**: reports that `tasks-dir` does not exist. `--fix` doesn't create it.
    * **Invalid Task IDs**: reports each task whose `id` violates [Task IDs](schema.md#task-ids); other commands still load these tasks (a blank `id` remains a load error).
    * **Missing Required Keys**: reports tasks missing required schema keys such as `created_at`.
    * **Invalid Tags**: reports each tag that isn't valid per [Tags](schema.md#tags), suggesting a valid spelling if there is one.
    * **Unknown Frontmatter Keys**: reports keys not recognized by the schema.
    * **Duplicate Task IDs**: reports every file declaring a duplicated `id` without hiding other findings in those files or triggering false dangling-need findings in dependents.
    * **Dangling References**: reports when a task lists a `needs` ID that does not exist in the graph.
    * **Dependency Cycles**: reports circular dependencies (for example, A needs B, B needs A).
    * **Actionable Tasks in Archive**: reports `todo` or `in_progress` tasks located under `<tasks-dir>/archive/` (report-only; `--fix` does not move files).
    * **Misplaced Task Files**: reports task files located under `<tasks-dir>/` outside both `active/` and `archive/` (report-only; `--fix` repairs frontmatter in place without moving files).
* **Output**: `file` is the task file, config file or directory that the finding is about; see [Output Paths](#output-paths).
    * `pebble check --json`: `{"ok": bool, "detected": N, "parsed": M, "errors": [{"file": "...", "line": N|null, "message": "...", "code": "<string>"?}]}`
    * `pebble check --fix --json`: `{"ok": bool, "detected": N, "parsed": M, "fixed_tasks": ["<id>", ...], "errors": [{"file": "...", "line": N|null, "message": "...", "code": "<string>"?}]}`
* **`--fix` semantics**:
    * Refuses to mutate unparseable files or ambiguous duplicate-ID copies.
    * Repairs currently include backfilling missing `created_at`.
    * Unknown keys, invalid tags, invalid task IDs, and an invalid `issue-prefix` are reported as findings and preserved.
    * Dependency edges are never rewritten.
    * Human mode writes repair summary to `stdout` and findings to `stderr`.
    * Exit code is `0` only if no findings remain after repairs.

## Output Semantics

* Human output should be readable and may emit diagnostics to `stderr`.
* A warning goes to `stderr`, also with `--json`, and doesn't change the exit code. Problems that CI should notice are `pebble check` findings, with or without a warning.
* Structured output must never be mixed with diagnostics.
* Commands that return structured data:
    * `list`, `next`, `search` => `{"tasks": [<TaskObject>, ...]}`
    * `show`, `add`, `update` => single unwrapped `<TaskObject>`
    * `config get`, `init`, `guide`, `archive` => structured JSON response

## Idempotency and Safety

* Commands should be safe to re-run; `archive` is expected to be idempotent.
* Readers never see a half-written task. If a command that changes several tasks is interrupted, only some of them may have changed.
* When failing due to invalid usage, return exit code `2` with a clear error message on `stderr`.
