use crate::models::{Priority, TaskFrontmatter, TaskNode, TaskStatus};
use chrono::{DateTime, Utc};
use color_eyre::eyre::{Result, eyre};
use serde::Deserialize;
use serde_saphyr::granit_parser::{Event as YamlEvent, Parser as YamlEventParser};
use serde_saphyr::{DuplicateKeyPolicy, MergeKeyPolicy};
use std::collections::BTreeMap;
use std::error;
use std::fmt;
use std::path::Path;
use std::result::Result as StdResult;

/// Structured parse failure returned when a task file cannot be parsed or validated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ParseTaskError {
    /// 1-based line number in the task file, when known.
    pub line: Option<usize>,
    /// Machine-readable diagnostic error code.
    pub code: String,
    /// Human-readable description of the parse or schema failure.
    pub message: String,
}

impl fmt::Display for ParseTaskError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl error::Error for ParseTaskError {}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum RawPriority {
    // Match strings before integers so quoted numbers like `"5"` are rejected rather than coerced.
    Text(String),
    Int(Priority),
}

#[derive(Debug, Deserialize)]
struct RawTaskFrontmatter {
    id: String,
    title: String,
    status: TaskStatus,
    #[serde(default)]
    priority: Option<RawPriority>,
    created_at: Option<String>,
    modified_at: Option<String>,
    resolved_at: Option<String>,
    #[serde(default)]
    needs: Option<Vec<String>>,
    #[serde(default)]
    tags: Option<Vec<String>>,
    #[serde(flatten)]
    extra: BTreeMap<String, serde_json::Value>,
}

/// Converts a parsed raw priority, treating blank text as absent and rejecting non-blank strings.
fn parse_optional_priority(
    value: Option<RawPriority>,
) -> StdResult<Option<Priority>, ParseTaskError> {
    match value {
        None => Ok(None),
        Some(RawPriority::Int(priority)) => Ok(Some(priority)),
        Some(RawPriority::Text(raw)) if raw.trim().is_empty() => Ok(None),
        Some(RawPriority::Text(raw)) => Err(ParseTaskError {
            line: None,
            code: "invalid_frontmatter".to_string(),
            message: format!("Invalid 'priority' value '{raw}': expected an integer in 0..=99"),
        }),
    }
}

/// Parses an optional RFC 3339 timestamp, treating blank strings as absent.
fn parse_optional_datetime(
    value: Option<String>,
    field: &str,
) -> StdResult<Option<DateTime<Utc>>, ParseTaskError> {
    let Some(raw) = value else {
        return Ok(None);
    };
    if raw.trim().is_empty() {
        return Ok(None);
    }
    DateTime::parse_from_rfc3339(&raw)
        .map(|dt| Some(dt.with_timezone(&Utc)))
        .map_err(|err| ParseTaskError {
            line: None,
            code: "invalid_frontmatter".to_string(),
            message: format!("Invalid '{}' datetime '{}': {}", field, raw, err),
        })
}

/// Returns `true` when `line` starts at column 0 with `---` and optional trailing spaces/tabs.
fn is_frontmatter_delimiter(line: &str) -> bool {
    line.strip_prefix("---")
        .is_some_and(|rest| rest.bytes().all(|b| b == b' ' || b == b'\t'))
}

/// Rejects any explicit YAML tag (`!!str`, `!!int`, `!custom`, `!`, etc.) in frontmatter.
fn reject_explicit_yaml_tags(raw_yaml: &str) -> StdResult<(), ParseTaskError> {
    let parser = YamlEventParser::new_from_str(raw_yaml);
    let mut events_seen = 0usize;
    const MAX_PRESCAN_EVENTS: usize = 20_000;

    for item in parser {
        events_seen += 1;
        if events_seen > MAX_PRESCAN_EVENTS {
            return Err(ParseTaskError {
                line: None,
                code: "invalid_frontmatter".to_string(),
                message: "Frontmatter exceeds maximum YAML complexity budget".to_string(),
            });
        }
        let Ok((event, span)) = item else {
            // Defer syntax error formatting to serde-saphyr for consistent diagnostics.
            break;
        };
        let has_tag = match event {
            YamlEvent::Scalar(_, _, _, tag)
            | YamlEvent::SequenceStart(_, _, tag)
            | YamlEvent::MappingStart(_, _, tag) => tag.is_some(),
            _ => false,
        };
        if has_tag {
            return Err(ParseTaskError {
                line: Some(span.start.line() + 1),
                code: "invalid_frontmatter".to_string(),
                message: "Explicit YAML tags are not supported in task frontmatter".to_string(),
            });
        }
    }

    Ok(())
}

/// Builds strict YAML 1.2 deserialization options for task frontmatter.
fn yaml_parse_options() -> serde_saphyr::Options {
    serde_saphyr::options! {
        duplicate_keys: DuplicateKeyPolicy::Error,
        strict_booleans: true,
        leading_zero_numbers_as_strings: true,
        underscored_numbers_as_strings: true,
        merge_keys: MergeKeyPolicy::Error,
        reject_unsupported_tags: true,
        with_snippet: false,
        emit_comments: false,
        budget: serde_saphyr::budget! {
            max_documents: 1,
            max_anchors: 0,
            max_aliases: 0,
            max_merge_keys: 0,
            max_depth: 32,
            flow_nesting_limit: 32,
            max_nodes: 10_000,
            max_events: 20_000,
            max_total_scalar_bytes: 1_048_576,
        },
        alias_limits: serde_saphyr::alias_limits! {
            max_total_replayed_events: 0,
            max_replay_stack_depth: 0,
            max_alias_expansions_per_anchor: 0,
        },
    }
}

/// Validates required string fields and list entries after deserialization.
fn validate_frontmatter_fields(
    id: &str,
    title: &str,
    needs: &[String],
    tags: &[String],
) -> StdResult<(), ParseTaskError> {
    if id.trim().is_empty() {
        return Err(ParseTaskError {
            line: None,
            code: "invalid_frontmatter".to_string(),
            message: "Frontmatter field 'id' must not be blank".to_string(),
        });
    }
    if id.trim() != id {
        return Err(ParseTaskError {
            line: None,
            code: "invalid_frontmatter".to_string(),
            message: format!("Frontmatter field 'id' must not have surrounding whitespace: '{id}'"),
        });
    }
    if title.trim().is_empty() {
        return Err(ParseTaskError {
            line: None,
            code: "invalid_frontmatter".to_string(),
            message: "Frontmatter field 'title' must not be blank".to_string(),
        });
    }
    if needs.iter().any(|item| item.trim().is_empty()) {
        return Err(ParseTaskError {
            line: None,
            code: "invalid_frontmatter".to_string(),
            message: "Frontmatter field 'needs' must not contain blank entries".to_string(),
        });
    }
    if tags.iter().any(|item| item.trim().is_empty()) {
        return Err(ParseTaskError {
            line: None,
            code: "invalid_frontmatter".to_string(),
            message: "Frontmatter field 'tags' must not contain blank entries".to_string(),
        });
    }
    Ok(())
}

/// Extracts the trimmed task body and the exact raw byte suffix starting immediately after the
/// closing `---` token.
fn extract_body_and_suffix(content: &str, end_idx: usize) -> (&str, &str) {
    let mut offset = 0usize;

    for (i, segment) in content.split_inclusive('\n').enumerate() {
        let line_start = offset;
        offset += segment.len();
        if i == end_idx {
            let trimmed_body = content[offset..].trim();
            let raw_suffix = &content[line_start + 3..];
            return (trimmed_body, raw_suffix);
        }
    }

    ("", "")
}

/// Parses a Markdown file with YAML 1.2 frontmatter (including JSON) into a [`TaskNode`],
/// returning structured line and code diagnostics on failure.
pub(crate) fn parse_task_file_detailed(
    path: &Path,
    content: &str,
) -> StdResult<TaskNode, ParseTaskError> {
    if content.starts_with('\u{FEFF}') {
        return Err(ParseTaskError {
            line: Some(1),
            code: "invalid_frontmatter".to_string(),
            message:
                "Missing or invalid frontmatter: file must not start with a UTF-8 byte-order mark"
                    .to_string(),
        });
    }

    let lines: Vec<&str> = content.lines().collect();

    if lines.is_empty() || !is_frontmatter_delimiter(lines[0]) {
        return Err(ParseTaskError {
            line: Some(1),
            code: "invalid_frontmatter".to_string(),
            message: "Missing or invalid frontmatter: file must start with '---'".to_string(),
        });
    }

    let mut end_idx = None;
    for (i, line) in lines.iter().enumerate().skip(1) {
        if is_frontmatter_delimiter(line) {
            end_idx = Some(i);
            break;
        }
    }

    let end_idx = end_idx.ok_or_else(|| ParseTaskError {
        line: Some(1),
        code: "invalid_frontmatter".to_string(),
        message: "Missing closing '---' for frontmatter".to_string(),
    })?;

    let raw_str = lines[1..end_idx].join("\n");
    reject_explicit_yaml_tags(&raw_str)?;

    let raw_frontmatter: RawTaskFrontmatter =
        serde_saphyr::from_str_with_options(&raw_str, yaml_parse_options()).map_err(|e| {
            ParseTaskError {
                line: e
                    .location()
                    .and_then(|loc| usize::try_from(loc.line()).ok())
                    .filter(|&line| line > 0)
                    .map(|line| line + 1),
                code: "invalid_frontmatter".to_string(),
                message: format!("Failed to parse YAML frontmatter: {e}"),
            }
        })?;

    let needs = raw_frontmatter.needs.unwrap_or_default();
    let tags = raw_frontmatter.tags.unwrap_or_default();
    validate_frontmatter_fields(&raw_frontmatter.id, &raw_frontmatter.title, &needs, &tags)?;

    let frontmatter = TaskFrontmatter {
        id: raw_frontmatter.id,
        title: raw_frontmatter.title,
        status: raw_frontmatter.status,
        priority: parse_optional_priority(raw_frontmatter.priority)?,
        created_at: parse_optional_datetime(raw_frontmatter.created_at, "created_at")?,
        modified_at: parse_optional_datetime(raw_frontmatter.modified_at, "modified_at")?,
        resolved_at: parse_optional_datetime(raw_frontmatter.resolved_at, "resolved_at")?,
        needs,
        tags,
        extra: raw_frontmatter.extra,
    };

    let (body, raw_suffix) = extract_body_and_suffix(content, end_idx);

    Ok(TaskNode {
        path: path.to_path_buf(),
        frontmatter,
        body: body.to_string(),
        raw_body_suffix: Some(raw_suffix.to_string()),
    })
}

/// Parses a Markdown file with YAML 1.2 frontmatter (including JSON) into a [`TaskNode`].
///
/// The file must start with a frontmatter block delimited by `---` on the first
/// line and another `---` on a subsequent line, both starting at column 0. All
/// frontmatter is parsed through `serde-saphyr` as strict YAML 1.2. The content
/// after the second delimiter is treated as the task body.
///
/// # Errors
///
/// Returns an error if:
/// * The file does not start with `---` at column 0 (including leading BOM or blank line).
/// * The closing `---` delimiter at column 0 is missing.
/// * The YAML content cannot be parsed, contains duplicate keys or unsupported constructs
///   (anchors, aliases, merge keys, explicit tags), or fails required field validation.
///
/// # Examples
///
/// ```
/// # use std::path::Path;
/// # use pebble::parser::parse_task_file;
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let content = r#"---
/// id: issue-1
/// title: Fix bug
/// status: todo
/// created_at: 2023-01-01T00:00:00Z
/// ---
///
/// Description of the bug."#;
///
/// let node = parse_task_file(Path::new("issue-1.md"), content)?;
/// assert_eq!(node.frontmatter.title, "Fix bug");
/// assert_eq!(node.body.trim(), "Description of the bug.");
/// # Ok(())
/// # }
/// ```
pub fn parse_task_file(path: &Path, content: &str) -> Result<TaskNode> {
    parse_task_file_detailed(path, content).map_err(|err| eyre!("{err}"))
}

#[cfg(test)]
mod tests;
