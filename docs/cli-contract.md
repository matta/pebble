# Pebble CLI Contract & Interface Layer

This document defines the strict specification for the Pebble Command Line Interface, detailing input arguments, flags, expected JSON output shapes, and configuration validation. This functions as the Interface Layer contract.

## Streams

- `stdout`: Primary command output only. Human-readable by default, machine-readable with `--json`, except `pebble init` in human mode (see [`pebble init`](#pebble-init)).
- `stderr`: Diagnostics, warnings, progress logs, and error messages. Never emit JSON data to `stderr`.
- If the reader closes the stream early, as in `pebble show <id> | head`, the command stops without a message, with exit code `1`.

### Text Output

Task files can hold anything, so text output never passes on characters that control a terminal. This covers both streams, and also applies when the output is piped.

* Control characters appear as symbols, such as `␛` for the escape character. Bidirectional controls, and control characters that have no symbol, appear as `�`. The lists in `show`, and some parse errors, use escapes such as `\u{1b}` instead.
* Newlines and tabs stay, for example in a body, and so do CRLF line endings. Outside of errors, an ID, title or file name shows them as symbols too, and so does a `check` finding, so a task line or a finding is always one line. [Errors](#errors) indent the extra lines instead.
* There are three exceptions:
    * JSON has the real values. It writes these characters as escapes, such as `\u009b`, which a parser turns back into the same character.
    * `show --path-only` prints the real path, so that scripts can open it.
    * Help and errors about the arguments themselves come from the argument parser. The only outside text in them is the command line.
* Color appears only on a terminal, and not if `NO_COLOR` is set. `CLICOLOR_FORCE=1` turns it on for piped output.

### Errors

A runtime error starts with `Error:`. Each underlying cause follows on a line that starts with `Caused by:`, and further lines of a message are indented. With `RUST_BACKTRACE=1`, the error also has the line in pebble's source and a backtrace.

## Exit Codes

- `0`: Success.
- `1`: Runtime error (I/O failure, config error, missing data).
- `2`: Usage error (invalid arguments or unsupported options).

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
        * `issue-prefix` (string): prefix for new IDs (default: `issue`).
        * `tasks-dir` (string): path to task files (default: `docs/pebble/`).
        * `archive-threshold-days` (integer): how many days ago a closed task must have been resolved before `pebble archive` moves it (default: `30`).
    * Commands ignore unknown keys, so that an older pebble can use a config file with newer keys. `pebble check` reports them and fails, which catches misspelled keys.
    * If the file doesn't exist, the defaults apply. If it exists but can't be read or isn't valid, the error names it.
    * `--config <PATH>`, or the `PEBBLE_CONFIG` environment variable, names another file. If that file can't be read, for example because it is missing or a directory, commands that read the config fail with a usage error.
* **`tasks-dir` Resolution**: The `tasks-dir` defined in `.pebble/config.toml` **MUST** be a relative path and is always resolved relative to the **project root**. If an absolute path is found in the config file, the CLI fails with a clear error.
* **`--dir` Flag Resolution**: The `--dir <PATH>` flag can be used on any command to override `tasks-dir`.
    * If an absolute path is provided, it is used as-is.
    * If a relative path is provided, it is strictly resolved relative to the **user's current working directory (cwd)**.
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

A task file path in command output is relative to the current directory, with `..` components where needed, so it opens from there as it is. This covers `path` in a `TaskObject`, `moved_to` in `archive --json`, and the human output of `add` and `show`.

* `-C <PATH>` runs pebble as if it was started in `<PATH>`, so paths are relative to that directory, as with `git -C`.
* In the example above, the paths start with `../notes/`.

## File Scanning & Error Handling

* The CLI **recursively** treats every `*.md` file under `tasks-dir` (case-insensitive `.md` extension, with no exempt filenames; other extensions are ignored) as a task file, loading both active and archived tasks into the task graph.
* Within `tasks-dir`, active tasks live in the `active/` peer subdirectory and archived tasks live in the `archive/` peer subdirectory. Both subdirectories are created lazily on first write (`pebble add`, reopening via `pebble update`, or `pebble archive`), while `pebble init` creates only `tasks-dir`.
* If `tasks-dir` does not exist, commands fail with guidance to run `pebble init`. An existing empty `tasks-dir` succeeds with zero tasks.
* Commands fail closed on any unreadable/non-UTF-8/unparseable `*.md` file, bad known-field data, or duplicate task `id` in files they load.
* Any symlink under `tasks-dir` is an error that names its path, whatever it points to and whatever its extension. `tasks-dir` itself, and the directories above it, may be symlinks.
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

`pebble --version` prints `pebble 0.2.0 (62b12ac0369e)`. The part in parentheses is the first 12 digits of the commit that was checked out at build time. It doesn't show whether there were uncommitted changes, and it is left out when the source has no git metadata.

* **When to raise the version**: while the version is 0.x, a change to the on-disk format, the JSON contract or the task ranking raises the minor version, in the same branch as the change. Adding a command or a JSON field doesn't count, because existing scripts keep working.
* **Use one revision per project**: CI and local installs should use the same revision. Otherwise `pebble check` in CI can reject a task file that a newer local build wrote. Pin both with `cargo install --locked --git https://github.com/matta/pebble --rev <REVISION> pebble`, and compare `pebble --version` when results differ.

## JSON Mode

* `--json` outputs **valid JSON to stdout and nothing else**.
* JSON output for operational commands is stable and contract-backed by this document.
* `pebble help-json` is for discovery and may change over time; consumers should parse it defensively.
* When `--json` is set, suppress color/formatting and any extra decorations.

## Help and Discoverability

* `--help` **must describe every option** for the command, including defaults, not just list the argument name.
* `--help` must include concrete usage examples for the common path.
* `pebble help-json` gives a machine-readable overview of commands and options.
* Command-level help text is a normative interface contract and must be kept in sync with behavior.
* Unrecognized subcommands `ready`, `done [<id>]`, and `fix` exit with status code `2` and suggest `pebble list --is-ready`, `pebble update <id> --status done`, and `pebble check --fix` on `stderr`.

### Required `--help` Content (Must-Have)

For every command, `--help` output **MUST** include all of the following:

* A one-line purpose statement that explains what the command does at a high level.
* A default behavior summary (for example, what is included/excluded when no flags are supplied).
* A complete argument/flag table where each entry includes:
    * semantic behavior (not just type/name),
    * repeatability and combination semantics (OR/AND/replace),
    * default values or omission behavior,
    * valid ranges/enums and validation rules when applicable.
* Interaction semantics for commonly combined flags (for example, how explicit filters interact with default omission behavior).
* At least one concrete usage example for the default path and one example that combines non-trivial flags.

If any of the required content above is missing for a command, that command's help is incomplete and non-conformant with this contract.

### Command-Specific Help Minimums (All Commands)

In addition to the general requirements above, each command's `--help` **MUST** include the following command-specific semantics:

* `pebble init`
    * What project initialization creates (`.pebble/`, config, `tasks-dir` root, `AGENTS.md`; `active/` and `archive/` are created lazily).
    * `--dir` relative-path requirement and failure behavior for absolute paths.
    * `--issue-prefix` meaning and default behavior.
* `pebble guide`
    * What the guide covers, and that it starts with the key rules that `init` writes.
    * That it works outside a project, changes no file, and may suggest updating `.pebble/AGENTS.md` or pebble itself.
* `pebble config get <key>`
    * Supported keys and behavior for unknown keys.
    * Output semantics in human mode vs `--json`.
* `pebble help-json`
    * Gives a machine-readable overview of commands, flags, and output metadata.
    * Writes valid JSON to `stdout` only, with no diagnostics mixed into `stdout`.
* `pebble list` / `pebble ls`
    * Full filter semantics and combined-flag behavior as defined below in `pebble list --help` must-haves.
* `pebble next`
    * That it returns one highest-ranked ready task.
    * Ranking tuple and equivalence to `pebble list --is-ready --limit 1`.
    * Behavior when no ready tasks exist.
* `pebble show <id>`
    * Full-object vs `--path-only` behavior.
    * Not-found behavior and stream/exit semantics.
* `pebble search <query>`
    * Search surface (title + body), case-insensitive substring semantics, and non-regex behavior.
    * Result ordering (default list ordering).
    * That JSON output leaves out bodies unless `--with-body` is passed.
* `pebble add <title>` / `pebble new` / `pebble create`
    * Generated fields and defaults (`id`, timestamps, status defaults).
    * Repeatable flags (`--need`, `--tag`, `--blocks`) and semantics.
    * Priority validation range (`0..99`).
    * That `--body -` reads stdin, with a quoted heredoc example.
* `pebble update <id>`
    * Mutability surface (what can be changed and what cannot, especially immutable `id`).
    * Incremental list operations semantics (`--add-*`, `--remove-*`, and any clear/set behavior).
    * Reverse-link operations semantics (`--blocks`, `--remove-blocks`) and target-ID behavior.
    * Timestamp transition semantics (`modified_at`, `resolved_at` transitions).
    * That `--body -` and `--append-body -` read stdin, with a quoted heredoc example.
    * In-place editing for archived tasks and automatic move to `active/` on reopen (`todo`/`in_progress`).
* `pebble archive`
    * Selection criteria (non-archived, terminal status + age threshold).
    * Destination path behavior (`<tasks-dir>/archive/`), idempotency, and filename collision handling.
* `pebble check`
    * Read-only diagnostics scope and non-mutating behavior.
    * Strict fail-closed behavior (non-zero exit on any parse error, schema violation, duplicate ID, graph issue, or layout finding).
    * `--fix` behavior: what repairs are allowed, what is explicitly not rewritten (including not moving files or mutating unparseable files), and that findings are reported to `stderr`.
    * `--fix` exit behavior: non-zero if any findings remain after attempted repairs.

If any command omits its command-specific semantics above, its `--help` output is incomplete.

## JSON Shape: `TaskObject`

Most commands emitting JSON will return either a single `TaskObject` or a list of them.
A `TaskObject` includes:
* **Basic Fields**: `id`, `title`, `status`, `priority` (optional), `created_at`, `modified_at` (optional), `resolved_at` (optional), `needs` (array), `tags` (array).
* **Computed Fields**: `is_ready` (boolean), `blocked_by` (array of ID strings), `blocking` (array of ID strings — direct non-terminal dependents whose `needs` include this task).
* **Content & Location**: `body` (raw Markdown content string; see [Bodies in JSON](#bodies-in-json)), `path` (file path; see [Output Paths](#output-paths)).

### Bodies in JSON

Commands for browsing leave bodies out, and commands for working on a task include them:

* `list` and `search` leave out the `body` key, unless `--with-body` is passed. The key is absent rather than `null` or empty, so it can't be mistaken for an empty body.
* `next`, `show`, `add` and `update` always include `body`.

## Task Lines

Without `--json`, `list`, `next` and `search` print one line per task:

```
proj-1ab Fix login timeout (Todo, priority 5)
proj-2cd Add rate limiting (Todo, priority 10, blocked)
proj-3ef Deploy staging environment (InProgress)
```

* `priority` is left out when the task has none.
* `blocked` means that the task is `todo` or `in_progress` but not ready. Closed tasks are never shown as blocked.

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
* `modified_at` is automatically set to the current UTC time on every `pebble update` invocation.
* `resolved_at` is automatically set to the current UTC time when `pebble update` transitions a task's status to `done` or `canceled` (if not already set).
* `resolved_at` is automatically cleared when `pebble update` transitions a task's status away from `done` or `canceled`.
* `pebble check --fix` backfills a missing `created_at` with the current UTC time.

## Repository Management

### `pebble init`
Bootstraps the project environment.
* **Inputs**:
    * `--issue-prefix <PREFIX>` (sets initial prefix)
    * `--dir <PATH>` (sets initial tasks-dir; must be a relative path, otherwise fails)
* **Outputs**:
    * **Human**: Success message to `stderr`.
    * **JSON (`--json`)**: `{"status": "success", "project_root": "...", "tasks_dir": "...", "issue_prefix": "..."}` to `stdout`.
* **`.pebble/AGENTS.md`**: names the task directories and holds the key rules, which end with a revision marker such as `<!-- pebble-guidance: 1 -->`. Pebble never edits the file after `init`.

### `pebble guide`
Prints the workflow guide for agents as Markdown: the key rules from `.pebble/AGENTS.md`, then how to file, split, hand off and close tasks. The guide is part of the binary, so it always matches the installed version.
* **Inputs**: None. It works outside a project and doesn't read `config.toml`.
* **Suggestion**: if the project's `.pebble/AGENTS.md` has no revision marker, or a lower number than the binary's, the guide ends with a section that suggests updating it. If the number is higher, the section suggests updating pebble instead, and says to follow the project's file where the two disagree. The exit code is still `0`. There is no suggestion if the file doesn't exist.
* **Raising the revision**: only when the meaning of the key rules changes. Projects keep their old copy until someone updates it, so rules that may change often belong in the rest of the guide.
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

#### `pebble list --help` Must-Have Semantics

The `pebble list --help` output **MUST** explicitly document:

* What `list` does in general (scan, graph build, and task listing behavior).
* The default omission rule for `done`/`canceled`.
* `--status` OR semantics, including that explicit closed statuses include closed tasks even without `--all`.
* `--tag` AND semantics.
* `--need` OR semantics.
* `--priority` OR semantics and valid range `0..99`.
* `--is-ready` absolute readiness criteria summary.
* `--all` interaction with default omission behavior.
* `--limit` semantics (applied after ordering/filtering).
* `--sort` field set and tie-breaker behavior.
* That JSON output leaves out bodies unless `--with-body` is passed.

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

`pebble add` and `pebble update` reject blank (empty or whitespace-only) values for the title and for every body, tag and task ID flag, with a usage error (exit code `2`) and without writing any file. This includes text read from stdin with `-`, so an empty pipe does not erase a body. Other titles, tags and task IDs are stored as given, without trimming; whitespace around a body is trimmed. To clear a body, edit the task file.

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
    * If the filename already exists, append `-2`, `-3`, etc.
* **Output (`--json`)**: A single unwrapped `<TaskObject>` representing the newly created task.

### `pebble update <id>`
Safely modifies existing frontmatter properties or appends body content. Archived tasks under `<tasks-dir>/archive/` are edited in place unless the command explicitly changes `status` to an actionable state (`todo` or `in_progress`), in which case the file is automatically moved into `<tasks-dir>/active/` (creating `active/` lazily if needed and appending `-2`, `-3`, etc. on filename collision).
* **Inputs**: `<id>` (string).
    * Flags: `--title <text>`, `--status <status>`, `--priority <N>` (valid range: `0..99`), `--clear-priority`, `--body <text>` (replaces entire body; `-` reads stdin), `--append-body <text>` (appends to body; `-` reads stdin), `--add-tag <tag>`, `--remove-tag <tag>`, `--add-need <id>`, `--remove-need <id>`, `--blocks <id>`, `--remove-blocks <id>`.
    * `--body -` and `--append-body -` read stdin until end of file, as in `pebble add`. If both are `-`, `--body` gets all of stdin and nothing is appended.
    * `--blocks <id>` semantics: add this task's ID to `needs` of each referenced task ID.
    * `--remove-blocks <id>` semantics: remove this task's ID from `needs` of each referenced task ID.
    * Reverse-link flag behavior: referenced IDs are deduplicated; missing or duplicate target IDs cause failure.
    * If a value is passed both to add and to remove (`--add-tag` and `--remove-tag`, `--add-need` and `--remove-need`, `--blocks` and `--remove-blocks`), the removal wins.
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
* **Fail-closed two-stage behavior**: exits with status code `1` if any `*.md` file under `tasks-dir` fails to load or parse (`detected != parsed`) or if any contract finding exists. Stage 1 validates every `*.md` file and duplicate IDs; if anything under `tasks-dir` fails to load in Stage 1, including a symlink, Stage 2 (dangling `needs` and cycles) is skipped to avoid cascading false reports.
* **Checks Performed**:
    * **File & Frontmatter Loading**: every `*.md` file (case-insensitive, no exempt filenames) must be readable UTF-8 with valid frontmatter and non-blank required fields.
    * **Symlinks** (`symlink`): reports every symlink under `tasks-dir` (report-only).
    * **Unknown Config Keys** (`unknown_config_key`): reports keys in the config file that pebble doesn't know, with their line. If `tasks-dir` doesn't exist, the error on `stderr` lists them after `Note:`, because a misspelled `tasks-dir` is a likely cause.
    * **Missing Required Keys**: reports tasks missing required schema keys such as `created_at`.
    * **Unknown Frontmatter Keys**: reports keys not recognized by the schema.
    * **Duplicate Task IDs**: reports every file declaring a duplicated `id` without hiding other findings in those files or triggering false dangling-need findings in dependents.
    * **Dangling References**: reports when a task lists a `needs` ID that does not exist in the graph.
    * **Dependency Cycles**: reports circular dependencies (for example, A needs B, B needs A).
    * **Actionable Tasks in Archive** (`actionable_in_archive`): reports `todo` or `in_progress` tasks located under `<tasks-dir>/archive/` (report-only; `--fix` does not move files).
    * **Misplaced Task Files** (`misplaced_task`): reports task files located under `<tasks-dir>/` outside both `active/` and `archive/` (report-only; `--fix` repairs frontmatter in place without moving files).
* **Output**:
    * Human success: `Checked <N> task files. No problems found.`
    * `pebble check --json`: `{"ok": bool, "detected": N, "parsed": M, "errors": [{"file": "...", "line": N|null, "message": "...", "code": "<string>"?}]}`
    * `pebble check --fix --json`: `{"ok": bool, "detected": N, "parsed": M, "fixed_tasks": ["<id>", ...], "errors": [{"file": "...", "line": N|null, "message": "...", "code": "<string>"?}]}`
* **`--fix` semantics**:
    * Refuses to mutate unparseable files or ambiguous duplicate-ID copies.
    * Repairs currently include backfilling missing `created_at`.
    * Unknown keys are reported as findings and preserved.
    * Dependency edges are never rewritten.
    * Human mode writes repair summary to `stdout` and findings to `stderr`.
    * Exit code is `0` only if no findings remain after repairs.

## Output Semantics

* Human output should be readable and may emit diagnostics to `stderr`.
* Structured output must never be mixed with diagnostics.
* Commands that return structured data:
    * `list`, `next`, `search` => `{"tasks": [<TaskObject>, ...]}`
    * `show`, `add`, `update` => single unwrapped `<TaskObject>`
    * `config get`, `init`, `guide`, `archive` => structured JSON response

## Idempotency and Safety

* Commands should be safe to re-run; `archive` is expected to be idempotent.
* `add`, `update` and `check --fix` write each task file to a temporary file in the same directory, then rename it into place, so a reader never sees a half-written task. (On a filesystem that cannot rename without the risk of overwriting, such as exFAT, a new task's file is briefly empty.)
* These commands prepare every file they will change before renaming the first one. If a file cannot be written, for example because it is read-only, the command fails and changes no task.
* There is no rollback. If a command is interrupted between two renames, some files have the new content and the others have the old.
* When failing due to invalid usage, return exit code `2` with a clear error message on `stderr`.
