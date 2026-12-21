# Pebble Data Schema

Pebble uses a Markdown-native storage model. Each task is represented as a single Markdown file located within the configured tasks directory. 

The file consists of two parts:
1. **YAML Frontmatter**: Contains all structured metadata and graph edges as a YAML 1.2 mapping delimited by column-0 `---` lines (which naturally reads legacy JSON frontmatter and Prettier-formatted YAML). CLI writes emit clean block-style YAML while preserving the Markdown body byte-for-byte.
2. **Markdown Body**: Contains free-form description, notes, conversational elements, and checklists, separated from the frontmatter.

## Rust Schema Definitions

The data layer is strictly defined by the following Rust structures. AI agents and CLI tooling must adhere to these definitions when parsing or generating task files.

```rust
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Debug, Deserialize, Serialize, PartialEq, Eq, Hash, Clone)]
#[serde(rename_all = "snake_case")] // Ensures serialized values match exactly "todo", "in_progress", "done", "canceled".
pub enum TaskStatus {
    Todo,
    InProgress,
    Done,
    Canceled,
}

bounded_integer::bounded_integer! {
    /// Newtype enforcing valid priority range at the type level.
    #[repr(u32)]
    pub struct Priority(0, 99);
}

/// Represents the exact structure of the YAML 1.2 frontmatter (block YAML on write; JSON is valid on read).
#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct TaskFrontmatter {
    pub id: String,
    pub title: String,
    // Status strictly validated against the enum.
    pub status: TaskStatus,
    // Valid range: 0..99. Lower number = higher priority.
    pub priority: Option<Priority>,
    // Parsed as optional so repair workflows can load malformed files.
    // `pebble check` enforces requiredness.
    pub created_at: Option<DateTime<Utc>>,
    pub modified_at: Option<DateTime<Utc>>,
    pub resolved_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub needs: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(flatten)]
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub extra: BTreeMap<String, serde_json::Value>,
}

/// The in-memory representation.
/// This is what the CLI stores in its graph topology.
#[derive(Debug, Clone)]
pub struct TaskNode {
    pub path: PathBuf,
    pub frontmatter: TaskFrontmatter,
    /// Markdown content after the frontmatter delimiter, without leading blank lines or trailing
    /// whitespace. Free-form; no structural requirements.
    pub body: String,
}
```

## Omitted Audit Fields

Pebble intentionally omits traditional issue tracker audit fields from the schema:
* `owner`
* `created_by`
* `updated_at` (replaced by strict `modified_at`)
* `closed_at` (replaced by strict `resolved_at`)
* `close_reason`

**Rationale**: Audit trails are delegated to the underlying Git history. This minimizes write contention, metadata bloat, and manual synchronization effort. 

## Strict Timestamp Management

Instead of vague update markers, Pebble relies on specific timestamps for operations:
* **`created_at`**: Required for a valid task. Missing values are reported by `pebble check` and can be backfilled by `pebble check --fix`, which uses the earlier of `modified_at` and `resolved_at` if either is set, and the current UTC time otherwise.
* **`modified_at`**: When `pebble update` last ran on the task, even if it changed nothing else, or when `--blocks` or `--remove-blocks` on another task last changed its `needs`. Unset until then, which means that the task was last modified when it was created: commands use `created_at` instead. Other changes to the file don't set it, such as editing it by hand, so it can be older than the file's last commit.
* **`resolved_at`**: Used purely for archival purposes. Tasks in a terminal state (`done`, `canceled`) whose `resolved_at` passes a certain age threshold can be easily archived. Relying on an explicit frontmatter field rather than file system `mtime` makes archiving deterministic and independent of Git cloning behavior.

Timestamps are RFC 3339 and are written back in UTC.

## Priority Range

Valid values for `priority` are `0..99` (lower number = higher priority). Values outside this range are rejected as schema errors by the CLI. Tasks with no `priority` sort after all prioritized tasks in sort operations.

## Task IDs

A task `id` is immutable and non-blank. A valid `id` starts with an ASCII letter or digit (`A-Z`, `a-z`, `0-9`) and contains only ASCII letters, digits, `-`, and `_`. `PROJ-123` and `pebl-fFdi_z` are valid IDs; `-bad`, `a b`, and IDs with non-ASCII or invisible characters are not.

## Tags

A tag is one or more words joined by single hyphens, where a word is lowercase ASCII letters and digits (`a-z`, `0-9`). `agent-ux`, `rfc006` and `2026` are tags. `Agent UX`, `agent_ux` and `-agent` are not. Each tag has one spelling, so tags are compared exactly.

* **`pebble check`** reports any other tag as a finding and exits non-zero.
* **Commands that add a tag** reject any other tag with a usage error, and write nothing. The error suggests a valid spelling if there is one.
* **Other commands** still read a task with an invalid tag, so that it can be found and fixed. A blank tag is the exception: it makes the file invalid.

## Unknown Frontmatter Fields

Unknown frontmatter keys are **not** fatal for normal reads and are never removed by `pebble check --fix`:

* **Read commands** ignore unknown keys without warning.
* **`pebble check`** reports unknown fields as findings and exits non-zero.
* **`pebble check --fix`** reports unknown fields as findings, does **not** remove them, and exits non-zero while any findings remain.
