# Pebble CLI Contract

This document lists what users and scripts can rely on: commands, flags, JSON output and configuration. Anything it doesn't mention is unspecified, can change at any time, and isn't a bug.

[Task files](schema.md) and [readiness and order](graph-semantics.md) have their own documents.

## Output

- With `--json`, `stdout` holds one JSON value and nothing else.
- Warnings and errors go to `stderr`. A warning doesn't change the exit code.
- `--json` changes only the output format, never what a command does or its exit code.
- Without `--json`, `pebble show` prints YAML, and the other commands print text. Both are for people and agents, and their format may change.
- JSON output is for scripts and agents. New fields may appear, but existing ones are renamed or removed only for a good reason.
- Text and YAML never show anything that the `--json` output of the same command lacks.
- Control characters in task data show as symbols in text, and as escapes in YAML, so a task can't send escape sequences to the terminal. There is no other protection against hostile text.
- Pebble never prompts.

## Exit Codes

`0` means success, and anything else means failure. An empty list is a success.

If a command can't write its output to `stdout`, it fails. Writes to `stderr` are best effort and do not affect the exit code.

## Configuration and Paths

- **Project root**: the nearest directory that contains `.pebble/`, starting from the current directory and going up. It doesn't have to be the root of a Git repository.
- **Config file**: `.pebble/config.toml`, unless `--config <PATH>` or the `PEBBLE_CONFIG` environment variable names another one. Without a config file, the defaults apply.
- **`tasks-dir`**: relative to the project root. An absolute path is an error.
- **`--dir <PATH>`**: overrides `tasks-dir` for commands that use tasks. A relative path is relative to the current directory. The directory must exist, except for `pebble init`.
- **`-C <PATH>`**: runs pebble as if it was started in `<PATH>`, like `git -C`.

| Key | Meaning | Default |
| --- | --- | --- |
| `issue-prefix` | Prefix for new IDs. ASCII letters, digits and `-`, starting with a letter or digit. | `issue` |
| `tasks-dir` | Where the task files are. | `docs/pebble/` |
| `archive-threshold-days` | How many days after it was closed `pebble archive` moves a task, from `0` to `36500`. | `30` |

Commands ignore unknown keys, so that an older pebble can use a newer config file. `pebble check` reports them.

File paths in command output are relative to the current directory, so they open from there as they are.

## Task Files

- Every `*.md` file under `tasks-dir`, at any depth, is a task file. Files and directories whose name starts with a dot are ignored.
- New tasks go into `active/`, and `pebble archive` moves closed ones to `archive/`.
- A task is identified by the `id` in its frontmatter, which pebble never changes. Renaming or moving a file within `tasks-dir` doesn't break references to it.
- Commands that load tasks fail if a task file can't be read or parsed, or if two files have the same `id`. A missing `created_at` is not an error, except in `pebble check`.
- Pebble keeps frontmatter keys that it doesn't know. Only `pebble check` reports them.
- If the configured `tasks-dir` doesn't exist, it holds no tasks, because Git doesn't keep empty directories. Commands warn and carry on, `pebble add` creates it, and `pebble check` fails.
- Each task file is replaced in one step, so readers never see a half-written task. Nothing else is atomic: a command that fails or is interrupted may leave some of its changes in place, and doesn't have to clean up.

## JSON Shape: `TaskObject`

- **Stored fields**: `id`, `title`, `status`, `priority`, `created_at`, `modified_at`, `resolved_at`, `needs` (array) and `tags` (array). A priority or date that isn't set is `null`, except that `modified_at` is then the same as `created_at`.
- **Computed fields**: `is_ready` (boolean), `blocked_by` and `blocking` (arrays of IDs). See [Computed Graph Fields](graph-semantics.md#computed-graph-fields).
- **`path`**: the task file.
- **`body`**: the Markdown body, without blank lines at the start and whitespace at the end. `list` and `search` leave out the key unless `--with-body` is passed. `next`, `show`, `add` and `update` always include it.

## Project Commands

### `pebble init`

Creates a project in the current directory, or whatever an existing project there is missing: the config file, `.pebble/AGENTS.md` and a first task that is already `done`. It never changes what is there, so it is safe to run again.

- `--issue-prefix <PREFIX>` and `--dir <PATH>` set `issue-prefix` and `tasks-dir` in a new config file. If there is a config file already, `init` ignores them with a warning.
- JSON: `{"status": "success", "project_root": "...", "tasks_dir": "...", "issue_prefix": "...", "created": ["<path>", ...]}`

### `pebble guide`

Prints the workflow guide for agents as Markdown. It works outside a project. If the key rules in `.pebble/AGENTS.md` are older or newer than the binary's, it suggests updating the older one. See [Agent setup](agent-setup.md).

- JSON: `{"guide": "<markdown>"}`

### `pebble config get <key>`

Prints a value from the config file, or its default.

- JSON: `{"key": "<key>", "value": "<value>"}`

### `pebble help-json`

Prints an overview of commands and options as JSON, to help agents discover them.

### `pebble --version`

Prints the version and, if known, the Git revision that it was built from.

## Query Commands

### `pebble list` (alias: `ls`)

Lists tasks, without `done` and `canceled` ones unless `--all` or `--status` asks for them.

- `--status <status>`, `--need <id>`, `--priority <N>`: tasks that match any of the given values.
- `--tag <tag>`: tasks that have all of the given tags.
- `--is-ready`: tasks that are [ready](graph-semantics.md#absolute-readiness-rule).
- `--sort <field>`: `priority`, `blocking`, `created_at`, `modified_at`, `status` or `title`. A leading `-` reverses it. Without this flag, see [Starvation Prevention](graph-semantics.md#starvation-prevention).
- `--limit <N>`: at most this many tasks.
- `--with-body`: includes `body` in JSON output.
- JSON: `{"tasks": [<TaskObject>, ...]}`

### `pebble next`

Lists the ready tasks to work on first. See [Starvation Prevention](graph-semantics.md#starvation-prevention).

- `--limit <N>`: at most this many tasks (default: 1).
- JSON: `{"tasks": [<TaskObject>, ...]}`

### `pebble show <id>`

Shows one task, as a YAML document.

- `--path-only`: prints only the file path. JSON: `{"path": "..."}`
- JSON: a `<TaskObject>`

### `pebble search <query>`

Lists tasks whose title or body contains the text, ignoring case.

- `--with-body`: includes `body` in JSON output.
- JSON: `{"tasks": [<TaskObject>, ...]}`

## Mutation Commands

These commands reject blank values, and [invalid tags](schema.md#tags) in the flags that add a tag, without writing anything. `--body -` and `--append-body -` read the text from `stdin`.

### `pebble add <title>` (aliases: `new`, `create`)

Creates a task with a new ID, `<issue-prefix>-<suffix>`.

- `--status <status>`, `--priority <N>`, `--body <text>`
- `--need <id>`, `--tag <tag>` (repeatable)
- `--blocks <id>` (repeatable): adds the new task to the `needs` of that task, which must exist.
- JSON: a `<TaskObject>`

### `pebble update <id>`

Changes a task. Reopening an archived task moves it back to `active/`.

- `--title <text>`, `--status <status>`, `--priority <N>`, `--clear-priority`
- `--body <text>` replaces the body, and `--append-body <text>` adds to it.
- `--add-tag <tag>`, `--remove-tag <tag>`, `--add-need <id>`, `--remove-need <id>` (repeatable)
- `--blocks <id>`, `--remove-blocks <id>` (repeatable): adds this task to the `needs` of that task, which must exist, or removes it.
- JSON: a `<TaskObject>`

See [Timestamps](schema.md#strict-timestamp-management) for the dates that it sets.

### `pebble archive`

Moves tasks that were closed at least `archive-threshold-days` ago to `archive/`.

- JSON: `{"archived": [{"id": "...", "moved_to": "<path>"}]}`

## `pebble check`

Checks the project, and fails if it finds any problem. It changes nothing without `--fix`. It reports:

- task files that can't be read or parsed, or that lack a required key
- unknown keys in the config file or in frontmatter
- an invalid `issue-prefix`, [task ID](schema.md#task-ids) or [tag](schema.md#tags)
- a missing `tasks-dir`
- duplicate task IDs
- `needs` that refer to a task that doesn't exist, or that form a cycle
- open tasks in `archive/`, and task files outside `active/` and `archive/`

`--fix` first repairs what it safely can, which is a missing `created_at`. It never changes `needs`, removes unknown keys or moves files. It fails if any problem remains.

JSON: `{"ok": bool, "detected": N, "parsed": M, "errors": [{"file": "<path>", "line": N|null, "message": "...", "code": "..."}]}`. `code` may be missing. `--fix` adds `"fixed_tasks": ["<id>", ...]`.

## Command and Flag Conventions

- One command for each purpose, and one word for each concept: always `need`, never `needs` or `dep`.
- Every command with output supports `--json`.
- To change a list field, use `--add-<field>` and `--remove-<field>`.
- `--help` describes every option with its default, and shows examples.
