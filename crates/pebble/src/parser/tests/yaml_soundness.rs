use super::super::*;
use crate::models::TaskStatus;
use anyhow::Result;
use std::path::{Path, PathBuf};

#[test]
fn test_yaml_rejects_duplicate_known_and_unknown_keys() {
    let cases = [
        // Duplicate known key in block YAML
        "---\nid: dup-1\ntitle: First\ntitle: Second\nstatus: todo\n---\n",
        // Duplicate known key in JSON/flow style
        "---\n{\"id\": \"dup-2\", \"title\": \"A\", \"title\": \"B\", \"status\": \"todo\"}\n---\n",
        // Duplicate unknown key in block YAML (with #[serde(flatten)] extra)
        "---\nid: dup-3\ntitle: T\nstatus: todo\nextra_k: 1\nextra_k: 2\n---\n",
        // Duplicate unknown key in JSON (with #[serde(flatten)] extra)
        "---\n{\"id\": \"dup-4\", \"title\": \"T\", \"status\": \"todo\", \"foo\": 1, \"foo\": 2}\n---\n",
        // Quoted vs unquoted duplicate key
        "---\nid: dup-5\n\"id\": dup-5b\ntitle: T\nstatus: todo\n---\n",
    ];

    for case in cases {
        assert!(
            parse_task_file(Path::new("dup.md"), case).is_err(),
            "Duplicate keys must fail closed:\n{case}"
        );
    }
}

#[test]
fn test_yaml_reads_known_scalars_as_strings_and_handles_unicode_surrogates() -> Result<()> {
    let content = "---\nid: 0123\ntitle: no\nstatus: todo\ncreated_at: 2026-03-01T00:00:00+00:00\nneeds:\n  - 3e8\ntags:\n  - \"true\"\n  - \"\\uD83D\\uDE80\"\n---\n";
    let node = parse_task_file(Path::new("scalars.md"), content)?;
    assert_eq!(node.frontmatter.id, "0123");
    assert_eq!(node.frontmatter.title, "no");
    assert_eq!(
        node.frontmatter.needs,
        BTreeSet::from(["3e8"].map(String::from))
    );
    assert_eq!(
        node.frontmatter.tags,
        BTreeSet::from(["true", "🚀"].map(String::from))
    );

    let numeric_title = "---\nid: 3e8\ntitle: 123\nstatus: todo\n---\n";
    let n2 = parse_task_file(Path::new("num.md"), numeric_title)?;
    assert_eq!(n2.frontmatter.id, "3e8");
    assert_eq!(n2.frontmatter.title, "123");

    let bool_title = "---\nid: pebl-bool\ntitle: true\nstatus: todo\n---\n";
    let n_bool = parse_task_file(Path::new("bool.md"), bool_title)?;
    assert_eq!(n_bool.frontmatter.title, "true");

    let special_title =
        "---\nid: pebl-349\ntitle: \"Fix #349: colons & quotes\"\nstatus: todo\n---\n";
    let n3 = parse_task_file(Path::new("special.md"), special_title)?;
    assert_eq!(n3.frontmatter.title, "Fix #349: colons & quotes");
    Ok(())
}

#[test]
fn test_yaml_preserves_extra_types_without_coercion_across_round_trip() -> Result<()> {
    let content = "---\nid: extra-rt\ntitle: Extra round trip\nstatus: todo\ncreated_at: 2026-03-01T00:00:00+00:00\nflag_no: no\ncode_zero: 0123\nnum_under: 1_000\nnested:\n  inner: [no, 0123, 1_000]\n---\n\nBody\n";
    let parsed = parse_task_file(Path::new("extra.md"), content)?;
    assert_eq!(
        parsed.frontmatter.extra.get("flag_no"),
        Some(&serde_json::json!("no"))
    );
    assert_eq!(
        parsed.frontmatter.extra.get("code_zero"),
        Some(&serde_json::json!("0123"))
    );
    assert_eq!(
        parsed.frontmatter.extra.get("num_under"),
        Some(&serde_json::json!("1_000"))
    );

    let disk = parsed.get_content_for_disk()?;
    assert!(
        !disk.starts_with("---\n{"),
        "Serialized output should be block YAML, not JSON:\n{disk}"
    );
    let reparsed = parse_task_file(Path::new("extra.md"), &disk)?;
    assert_eq!(reparsed.frontmatter, parsed.frontmatter);
    Ok(())
}

#[test]
fn test_yaml_null_tilde_and_blank_optional_fields() -> Result<()> {
    let content = "---\nid: opt-1\ntitle: Optional YAML blanks\nstatus: todo\npriority:\ncreated_at: ~\nmodified_at: null\nresolved_at:\nneeds:\ntags: ~\n---\n";
    let node = parse_task_file(Path::new("opt.md"), content)?;
    assert_eq!(node.frontmatter.priority, None);
    assert_eq!(node.frontmatter.created_at, None);
    assert_eq!(node.frontmatter.modified_at, None);
    assert_eq!(node.frontmatter.resolved_at, None);
    assert!(node.frontmatter.needs.is_empty());
    assert!(node.frontmatter.tags.is_empty());
    Ok(())
}

#[test]
fn test_yaml_rejects_anchors_aliases_merge_keys_explicit_tags_and_multidoc() {
    let cases = [
        // Anchor definition (even unreferenced)
        "---\nid: &a pebl-1\ntitle: Anchored\nstatus: todo\n---\n",
        // Cyclic anchor / alias
        "---\nid: pebl-1\ntitle: Cyclic\nstatus: todo\nneeds: &a [*a]\n---\n",
        // Billion laughs style alias expansion
        "---\nid: pebl-1\ntitle: Bomb\nstatus: todo\na: &a [x, x, x]\nb: &b [*a, *a, *a]\nc: [*b, *b, *b]\n---\n",
        // Merge key
        "---\nid: pebl-1\ntitle: Merge\nstatus: todo\n<<: {priority: 1}\n---\n",
        // Standard explicit YAML tag !!str
        "---\nid: !!str pebl-1\ntitle: Tagged\nstatus: todo\n---\n",
        // Custom local tag
        "---\nid: pebl-1\ntitle: !custom Tagged\nstatus: todo\n---\n",
        // Non-specific tag !
        "---\nid: pebl-1\ntitle: ! Tagged\nstatus: todo\n---\n",
        // Explicit tag on mapping or sequence
        "---\n!!map\nid: pebl-1\ntitle: MapTag\nstatus: todo\n---\n",
        // Multi-document YAML stream inside frontmatter fences
        "---\nid: pebl-1\ntitle: One\nstatus: todo\n...\nid: pebl-2\ntitle: Two\nstatus: todo\n---\n",
    ];

    for case in cases {
        assert!(
            parse_task_file(Path::new("bad-yaml.md"), case).is_err(),
            "Unsupported/pathological YAML must be rejected:\n{case}"
        );
    }
}

#[test]
fn test_yaml_preserves_markdown_body_bytes_on_frontmatter_rewrite() -> Result<()> {
    let original = "---\r\n{\r\n  \"id\": \"body-1\",\r\n  \"title\": \"Keep Body\",\r\n  \"status\": \"todo\",\r\n  \"created_at\": \"2026-03-01T00:00:00+00:00\"\r\n}\r\n---\r\n\r\n\r\nLine 1 with trailing spaces   \r\n```markdown\r\n---\r\nnot a fence\r\n---\r\n```\r\nNo trailing newline";
    let mut node = parse_task_file(Path::new("body.md"), original)?;
    assert!(node.body.starts_with("Line 1 with trailing spaces"));

    node.frontmatter.status = TaskStatus::in_progress();
    let rewritten = node.get_content_for_disk()?;

    let expected_suffix = "\r\n\r\n\r\nLine 1 with trailing spaces   \r\n```markdown\r\n---\r\nnot a fence\r\n---\r\n```\r\nNo trailing newline";
    assert!(
        rewritten.ends_with(expected_suffix),
        "Markdown body bytes were modified!\nRewritten:\n{rewritten:?}"
    );
    assert!(
        rewritten.contains("status: in_progress\n"),
        "Frontmatter should be updated block YAML:\n{rewritten}"
    );

    let reparsed = parse_task_file(Path::new("body.md"), &rewritten)?;
    assert_eq!(reparsed.frontmatter.status, TaskStatus::in_progress());
    assert_eq!(reparsed.body, node.body);
    Ok(())
}

/// Regression test for YAML document-end marker (`...`) stripping in `get_content_for_disk`.
///
/// YAML allows a standalone `...` line to mark the end of a document, and `get_content_for_disk`
/// strips that marker if a serializer emits one. However, `serde-saphyr` emits strings ending in
/// `...` as unquoted plain scalars—for example, a final frontmatter line of:
///
/// ```yaml
/// z_note: pending...
/// ```
///
/// A naive `strip_suffix("...\n")` matches the trailing `...` on that value line and silently
/// truncates `"pending..."` to `"pending"`. Only a standalone `\n...\n` marker line may be
/// stripped.
#[test]
fn test_yaml_serializer_does_not_truncate_trailing_ellipsis_values() -> Result<()> {
    let mut extra = BTreeMap::new();
    extra.insert("z_note".to_string(), serde_json::json!("pending..."));

    let node = TaskNode::new(
        PathBuf::from("ellipsis.md"),
        TaskFrontmatter {
            id: "pebl-ell-1".to_string(),
            title: "Work in progress...".to_string(),
            status: TaskStatus::todo(),
            priority: None,
            created_at: None,
            modified_at: None,
            resolved_at: None,
            needs: BTreeSet::new(),
            tags: BTreeSet::new(),
            extra,
        },
        "",
    );
    let disk = node.get_content_for_disk()?;

    // Confirm the bug precondition is actually triggered: the last line of the YAML payload
    // before the closing `---` is an unquoted plain scalar ending in `...\n`.
    assert!(
        disk.ends_with("z_note: pending...\n---\n"),
        "expected unquoted trailing-ellipsis scalar on the last frontmatter line, got:\n{disk}"
    );
    assert!(
        disk.contains("title: Work in progress...\n"),
        "expected unquoted trailing-ellipsis title, got:\n{disk}"
    );

    let reparsed = parse_task_file(&node.path, &disk)?;
    assert_eq!(reparsed.frontmatter.title, "Work in progress...");
    assert_eq!(
        reparsed.frontmatter.extra.get("z_note"),
        Some(&serde_json::json!("pending..."))
    );
    Ok(())
}

#[test]
fn test_yaml_reads_last_field_block_scalar_like_any_other_field() -> Result<()> {
    for value in ["|\n  hi\n", "|+\n  hi\n\n", "|+\n  hi\n\n\n", "|+\n\n"] {
        let last = format!("---\nid: a\ntitle: t\nstatus: todo\nnote: {value}---\n");
        let middle = format!("---\nid: a\ntitle: t\nnote: {value}status: todo\n---\n");
        assert_eq!(
            parse_task_file(Path::new("t.md"), &last)?.frontmatter,
            parse_task_file(Path::new("t.md"), &middle)?.frontmatter,
            "field position changed the value of {value:?}"
        );
    }
    Ok(())
}

#[test]
fn test_timestamp_whose_utc_year_cannot_be_written_back_is_rejected() {
    for (raw, accepted) in [
        ("9999-12-31T23:59:59Z", true),
        ("9999-12-31T23:59:59-01:00", false),
        ("0000-01-01T00:00:00Z", true),
        ("0000-01-01T00:00:00+01:00", false),
    ] {
        let content = format!("---\nid: a\ntitle: t\nstatus: todo\ncreated_at: {raw}\n---\n");
        let parsed = parse_task_file(Path::new("t.md"), &content);
        assert_eq!(parsed.is_ok(), accepted, "{raw}: {parsed:?}");
    }
}
