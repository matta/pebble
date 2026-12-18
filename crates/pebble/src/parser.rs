use crate::models::{Priority, TaskFrontmatter, TaskNode, TaskStatus};
use chrono::{DateTime, Utc};
use color_eyre::eyre::{Result, eyre};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Deserialize)]
struct RawTaskFrontmatter {
    id: String,
    title: String,
    status: TaskStatus,
    priority: Option<Priority>,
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

fn parse_optional_datetime(value: Option<String>, field: &str) -> Result<Option<DateTime<Utc>>> {
    value
        .map(|raw| {
            DateTime::parse_from_rfc3339(&raw)
                .map(|dt| dt.with_timezone(&Utc))
                .map_err(|err| eyre!("Invalid '{}' datetime '{}': {}", field, raw, err))
        })
        .transpose()
}

/// Extracts the task body from the content following the frontmatter closing delimiter.
///
/// This function identifies the start of the body based on the `end_idx` line number
/// and returns a slice of the remaining content with all leading and trailing
/// whitespace removed.
fn extract_body_after_frontmatter(content: &str, end_idx: usize) -> &str {
    let mut offset = 0usize;

    for (i, segment) in content.split_inclusive('\n').enumerate() {
        offset += segment.len();
        if i == end_idx {
            return content[offset..].trim();
        }
    }

    ""
}

/// Parses a Markdown file with JSON (or legacy YAML) frontmatter into a [`TaskNode`].
///
/// The file must start with a frontmatter block delimited by `---` on the first
/// line and another `---` on a subsequent line. If the extracted payload begins
/// with `{` (ignoring leading whitespace), it is parsed strictly as JSON; otherwise
/// it is parsed as legacy YAML. The content after the second delimiter is treated
/// as the task body.
///
/// # Errors
///
/// Returns an error if:
/// * The file does not start with `---`.
/// * The closing `---` delimiter is missing.
/// * The JSON or YAML content cannot be parsed into [`TaskFrontmatter`].
///
/// # Examples
///
/// ```
/// # use std::path::Path;
/// # use pebble::parser::parse_task_file;
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let content = r#"---
/// {
///   "id": "issue-1",
///   "title": "Fix bug",
///   "status": "todo",
///   "created_at": "2023-01-01T00:00:00Z"
/// }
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
    let lines: Vec<&str> = content.lines().collect();

    // Frontmatter must start on the first line.
    if lines.is_empty() || lines[0].trim() != "---" {
        return Err(eyre!(
            "Missing or invalid frontmatter: file must start with '---'"
        ));
    }

    // Find the end of the frontmatter.
    let mut end_idx = None;
    for (i, line) in lines.iter().enumerate().skip(1) {
        if line.trim() == "---" {
            end_idx = Some(i);
            break;
        }
    }

    let end_idx = end_idx.ok_or_else(|| eyre!("Missing closing '---' for frontmatter"))?;

    // Extract frontmatter string and dispatch JSON vs legacy YAML.
    let raw_str = lines[1..end_idx].join("\n");
    let raw_frontmatter: RawTaskFrontmatter = if raw_str.trim_start().starts_with('{') {
        serde_json::from_str(&raw_str)
            .map_err(|e| eyre!("Failed to parse JSON frontmatter: {}", e))?
    } else {
        serde_saphyr::from_str(&raw_str)
            .map_err(|e| eyre!("Failed to parse YAML frontmatter: {}", e))?
    };

    let frontmatter = TaskFrontmatter {
        id: raw_frontmatter.id,
        title: raw_frontmatter.title,
        status: raw_frontmatter.status,
        priority: raw_frontmatter.priority,
        created_at: parse_optional_datetime(raw_frontmatter.created_at, "created_at")?,
        modified_at: parse_optional_datetime(raw_frontmatter.modified_at, "modified_at")?,
        resolved_at: parse_optional_datetime(raw_frontmatter.resolved_at, "resolved_at")?,
        needs: raw_frontmatter.needs.unwrap_or_default(),
        tags: raw_frontmatter.tags.unwrap_or_default(),
        extra: raw_frontmatter.extra,
    };

    let body = extract_body_after_frontmatter(content, end_idx);

    Ok(TaskNode {
        path: path.to_path_buf(),
        frontmatter,
        body: body.to_string(),
    })
}

#[cfg(test)]
#[expect(clippy::expect_used, reason = "TODO: remove all calls to expect")]
mod tests {
    use super::*;
    use crate::models::TaskStatus;
    use std::path::PathBuf;

    #[test]
    fn test_parse_valid_yaml_task() {
        let content = r#"---
id: issue-1
title: Test
status: todo
created_at: "2026-02-21T17:00:00Z"
---

# Body
This is the body.
"#;
        let node = parse_task_file(Path::new("issue-1.md"), content)
            .expect("Should parse valid task file");
        assert_eq!(node.frontmatter.id, "issue-1");
        assert_eq!(node.frontmatter.title, "Test");
        assert_eq!(node.frontmatter.status, TaskStatus::todo());
        assert_eq!(node.body, "# Body\nThis is the body.");
    }

    #[test]
    fn test_parse_missing_frontmatter() {
        let content = "# Just a markdown file";
        let err = parse_task_file(Path::new("file.md"), content)
            .expect_err("Should fail when frontmatter is missing");
        assert!(err.to_string().contains("must start with '---'"));
    }

    #[test]
    fn test_parse_unclosed_yaml_frontmatter() {
        let content = r#"---
id: issue-1
title: Test
status: todo
created_at: "2026-02-21T17:00:00Z"
"#;
        let err = parse_task_file(Path::new("file.md"), content)
            .expect_err("Should fail when frontmatter is unclosed");
        assert!(err.to_string().contains("Missing closing '---'"));
    }

    #[test]
    fn test_parse_invalid_yaml_frontmatter() {
        let content = r#"---
id: issue-1
title: Test
status: invalid_status
created_at: "2026-02-21T17:00:00Z"
---"#;
        let err = parse_task_file(Path::new("file.md"), content)
            .expect_err("Should fail when frontmatter is invalid YAML");
        assert!(err.to_string().contains("Failed to parse YAML frontmatter"));
    }

    #[test]
    fn test_parse_legacy_toml_frontmatter_treated_as_missing_yaml() {
        let content = r#"+++
id = "issue-1"
title = "Test"
status = "todo"
created_at = 2026-02-21T17:00:00Z
+++"#;
        let err = parse_task_file(Path::new("file.md"), content)
            .expect_err("Legacy TOML frontmatter should be treated as missing YAML frontmatter");
        assert!(err.to_string().contains("must start with '---'"));
    }

    #[test]
    fn test_parse_yaml_delimiters_with_trailing_spaces() {
        let content = "---   \n\
id: issue-1\n\
title: Test\n\
status: todo\n\
created_at: \"2026-02-21T17:00:00Z\"\n\
---   \n\
\n\
# Body\n\
This is the body.\n";

        let node = parse_task_file(Path::new("issue-1.md"), content)
            .expect("Should parse valid YAML with trailing spaces on both delimiters");
        assert_eq!(node.frontmatter.id, "issue-1");
        assert_eq!(node.body, "# Body\nThis is the body.");
    }

    #[test]
    fn test_parse_valid_json_task() {
        let content = r#"---
{
  "id": "issue-json-1",
  "title": "JSON task",
  "status": "in_progress",
  "priority": 2,
  "created_at": "2026-03-01T00:00:00Z",
  "modified_at": "2026-03-02T00:00:00Z",
  "resolved_at": null,
  "needs": ["dep-1"],
  "tags": ["json", "rfc"],
  "custom_flag": "no",
  "custom_num": "0123"
}
---

# Body
This is the JSON body.
"#;
        let node = parse_task_file(Path::new("issue-json-1.md"), content)
            .expect("Should parse valid JSON frontmatter");
        assert_eq!(node.frontmatter.id, "issue-json-1");
        assert_eq!(node.frontmatter.title, "JSON task");
        assert_eq!(node.frontmatter.status, TaskStatus::in_progress());
        assert_eq!(node.frontmatter.priority.map(u32::from), Some(2));
        assert!(node.frontmatter.created_at.is_some());
        assert!(node.frontmatter.modified_at.is_some());
        assert!(node.frontmatter.resolved_at.is_none());
        assert_eq!(node.frontmatter.needs, vec!["dep-1"]);
        assert_eq!(node.frontmatter.tags, vec!["json", "rfc"]);
        assert_eq!(
            node.frontmatter.extra.get("custom_flag"),
            Some(&serde_json::json!("no"))
        );
        assert_eq!(
            node.frontmatter.extra.get("custom_num"),
            Some(&serde_json::json!("0123"))
        );
        assert_eq!(node.body, "# Body\nThis is the JSON body.");
    }

    #[test]
    fn test_parse_json_with_leading_whitespace_before_brace() {
        let content = "---\n\n   {\n  \"id\": \"issue-ws\",\n  \"title\": \"Whitespace JSON\",\n  \"status\": \"todo\",\n  \"created_at\": \"2026-03-01T00:00:00Z\"\n}\n---\n";
        let node = parse_task_file(Path::new("issue-ws.md"), content)
            .expect("Leading whitespace before '{' should dispatch to JSON");
        assert_eq!(node.frontmatter.id, "issue-ws");
        assert_eq!(node.body, "");
    }

    #[test]
    fn test_parse_json_null_collections() {
        let content = r#"---
{
  "id": "issue-null-cols",
  "title": "Null collections",
  "status": "todo",
  "created_at": "2026-03-01T00:00:00Z",
  "needs": null,
  "tags": null
}
---
"#;
        let node = parse_task_file(Path::new("issue-null-cols.md"), content)
            .expect("JSON null collections should deserialize as empty vectors");
        assert!(node.frontmatter.needs.is_empty());
        assert!(node.frontmatter.tags.is_empty());
    }

    #[test]
    fn test_parse_invalid_json_frontmatter_does_not_fallback_to_yaml() {
        // Valid YAML flow-like syntax (`{id: issue-1}`) or trailing-comma JSON
        // starting with `{` must fail as JSON and never fall back to YAML.
        for content in [
            "---\n{\"id\": \"issue-1\",}\n---\n",
            "---\n{id: issue-1, title: Flow, status: todo}\n---\n",
        ] {
            let err = parse_task_file(Path::new("file.md"), content)
                .expect_err("Malformed JSON starting with '{' should fail strictly");
            assert!(
                err.to_string().contains("Failed to parse JSON frontmatter"),
                "Expected JSON error without YAML fallback, got: {err}"
            );
        }
    }

    #[test]
    fn test_parse_json_delimiters_with_trailing_spaces() {
        let content = "---   \n{\"id\":\"issue-1\",\"title\":\"Test\",\"status\":\"todo\",\"created_at\":\"2026-02-21T17:00:00Z\"}\n---   \n\nBody\n";
        let node = parse_task_file(Path::new("issue-1.md"), content)
            .expect("Should parse valid JSON with trailing spaces on both delimiters");
        assert_eq!(node.frontmatter.id, "issue-1");
        assert_eq!(node.body, "Body");
    }

    #[test]
    fn test_parse_round_trips_canonical_json_with_extra_values() {
        let mut extra = BTreeMap::new();
        extra.insert("z_flag".to_string(), serde_json::json!("no"));
        extra.insert("a_code".to_string(), serde_json::json!("0123"));
        let node = TaskNode {
            path: PathBuf::from("docs/pebble/task.md"),
            frontmatter: TaskFrontmatter {
                id: "issue-rt".to_string(),
                title: "Round trip".to_string(),
                status: TaskStatus::todo(),
                priority: Some(Priority::new(5).expect("priority 5 is valid")),
                created_at: Some(
                    DateTime::parse_from_rfc3339("2026-03-01T00:00:00Z")
                        .expect("created_at should parse")
                        .with_timezone(&Utc),
                ),
                modified_at: None,
                resolved_at: None,
                needs: vec!["dep-1".to_string()],
                tags: vec!["tag-1".to_string()],
                extra,
            },
            body: "Body line".to_string(),
        };
        let disk = node
            .get_content_for_disk()
            .expect("task content should serialize");
        let parsed = parse_task_file(&node.path, &disk)
            .expect("canonical JSON disk content should round-trip");
        assert_eq!(parsed, node);
    }
}
