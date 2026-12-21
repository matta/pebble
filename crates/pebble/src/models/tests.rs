use super::*;
use chrono::{DateTime, Utc};
use std::collections::BTreeMap;
use std::convert::TryFrom;
use std::mem;

#[test]
fn test_task_status_deserialization() {
    assert_eq!(
        serde_json::from_str::<TaskStatus>("\"todo\"").expect("Should deserialize todo"),
        TaskStatus::todo()
    );
    assert_eq!(
        serde_json::from_str::<TaskStatus>("\"in_progress\"")
            .expect("Should deserialize in_progress"),
        TaskStatus::in_progress()
    );
    assert_eq!(
        serde_json::from_str::<TaskStatus>("\"done\"").expect("Should deserialize done"),
        TaskStatus::done()
    );
    assert_eq!(
        serde_json::from_str::<TaskStatus>("\"canceled\"").expect("Should deserialize canceled"),
        TaskStatus::canceled()
    );

    let err = serde_json::from_str::<TaskStatus>("\"invalid_status\"")
        .expect_err("Should fail to deserialize invalid status");
    assert!(err.to_string().contains("invalid status"));
}

#[test]
fn test_task_status_helpers() {
    assert!(TaskStatus::todo().is_actionable());
    assert!(TaskStatus::in_progress().is_actionable());
    assert!(!TaskStatus::done().is_actionable());
    assert!(!TaskStatus::canceled().is_actionable());

    assert!(TaskStatus::done().is_closed());
    assert!(TaskStatus::canceled().is_closed());
    assert!(!TaskStatus::todo().is_closed());
    assert!(!TaskStatus::in_progress().is_closed());

    assert_eq!(TaskStatus::todo().as_live(), Some(LiveStatus::Todo));
    assert_eq!(
        TaskStatus::in_progress().as_live(),
        Some(LiveStatus::InProgress)
    );
    assert_eq!(TaskStatus::done().as_live(), None);
    assert_eq!(TaskStatus::canceled().as_live(), None);

    assert_eq!(TaskStatus::done().as_closed(), Some(ClosedStatus::Done));
    assert_eq!(
        TaskStatus::canceled().as_closed(),
        Some(ClosedStatus::Canceled)
    );
    assert_eq!(TaskStatus::todo().as_closed(), None);
    assert_eq!(TaskStatus::in_progress().as_closed(), None);
}

#[test]
fn test_task_frontmatter_deserialization() {
    let json_str = r#"{
        "id": "issue-123",
        "title": "Implement Task Node",
        "status": "todo",
        "priority": 1,
        "created_at": "2026-02-21T17:00:00Z",
        "needs": ["issue-122"]
    }"#;
    let fm: TaskFrontmatter = serde_json::from_str(json_str).expect("Valid JSON task frontmatter");
    assert_eq!(fm.id, "issue-123");
    assert_eq!(fm.title, "Implement Task Node");
    assert_eq!(fm.status, TaskStatus::todo());
    assert_eq!(
        fm.priority,
        Some(Priority::try_from(1).expect("Priority 1 is valid"))
    );
    assert_eq!(fm.needs, BTreeSet::from(["issue-122"].map(String::from)));
    assert!(
        fm.tags.is_empty(),
        "Tags should default to empty if omitted"
    );

    let yaml_str = r#"
id: issue-123
title: Implement Task Node
status: todo
priority: 1
created_at: "2026-02-21T17:00:00Z"
needs: ["issue-122"]
"#;
    let yaml_fm: TaskFrontmatter =
        serde_saphyr::from_str(yaml_str).expect("Valid legacy YAML task frontmatter");
    assert_eq!(yaml_fm, fm);
}

#[test]
fn test_priority_try_from_u8_enforces_range() {
    assert_eq!(
        Priority::try_from(0u8).expect("Priority 0 is valid").get(),
        0
    );
    assert_eq!(
        Priority::try_from(99u8)
            .expect("Priority 99 is valid")
            .get(),
        99
    );
    assert!(Priority::try_from(100u8).is_err());
}

#[test]
fn test_task_frontmatter_rejects_out_of_range_priority() {
    let yaml_str = r#"
id: issue-123
title: Implement Task Node
status: todo
priority: 100
created_at: "2026-02-21T17:00:00Z"
"#;

    let err = serde_saphyr::from_str::<TaskFrontmatter>(yaml_str)
        .expect_err("Should reject out-of-range priority");
    assert!(
        err.to_string().contains("priority"),
        "Expected priority validation error, got: {err}"
    );
}

#[test]
fn test_priority_json_serializes_as_integer() {
    #[derive(Serialize)]
    struct Wrapper {
        priority: Priority,
    }

    let wrapper = Wrapper {
        priority: Priority::try_from(5).expect("Priority 5 is valid"),
    };
    let json = serde_json::to_value(&wrapper).expect("Should serialize Wrapper");
    assert_eq!(json["priority"].as_u64(), Some(5));
}

#[test]
fn test_priority_uses_u32_representation_size() {
    assert_eq!(
        mem::size_of::<Priority>(),
        mem::size_of::<u32>(),
        "Priority should use u32 representation"
    );
}

#[test]
fn test_priority_into_u32() {
    let p = Priority::new(42).expect("Priority 42 is valid");
    let v: u32 = p.into();
    assert_eq!(v, 42);
}

#[test]
fn test_task_node_disk_content_uses_yaml_frontmatter() {
    let node = TaskNode::new(
        PathBuf::from("docs/pebble/task.md"),
        TaskFrontmatter {
            id: "issue-123".to_string(),
            title: "YAML writer".to_string(),
            status: TaskStatus::todo(),
            priority: None,
            created_at: Some(
                DateTime::parse_from_rfc3339("2026-03-01T00:00:00Z")
                    .expect("created_at should parse")
                    .with_timezone(&Utc),
            ),
            modified_at: None,
            resolved_at: None,
            needs: BTreeSet::new(),
            tags: BTreeSet::new(),
            extra: BTreeMap::new(),
        },
        "Body\n",
    );

    let content = node
        .get_content_for_disk()
        .expect("task content should render");
    assert_eq!(
        content,
        "---\nid: issue-123\ntitle: YAML writer\nstatus: todo\ncreated_at: 2026-03-01T00:00:00+00:00\n---\n\nBody\n"
    );
}

#[test]
fn test_task_node_disk_content_elides_empty_collections() {
    let node = TaskNode::new(
        PathBuf::from("docs/pebble/task.md"),
        TaskFrontmatter {
            id: "issue-123".to_string(),
            title: "YAML writer".to_string(),
            status: TaskStatus::todo(),
            priority: None,
            created_at: Some(
                DateTime::parse_from_rfc3339("2026-03-01T00:00:00Z")
                    .expect("created_at should parse")
                    .with_timezone(&Utc),
            ),
            modified_at: None,
            resolved_at: None,
            needs: BTreeSet::new(),
            tags: BTreeSet::new(),
            extra: BTreeMap::new(),
        },
        "Body\n",
    );

    let content = node
        .get_content_for_disk()
        .expect("task content should render");

    assert!(
        !content.contains("needs:"),
        "Key 'needs' should be absent from frontmatter, but found:\n{content}"
    );
    assert!(
        !content.contains("tags:"),
        "Key 'tags' should be absent from frontmatter, but found:\n{content}"
    );
    assert!(
        !content.contains("priority:"),
        "Key 'priority' should be absent from frontmatter, but found:\n{content}"
    );
}

#[test]
fn test_task_node_disk_content_separates_body_with_blank_line() {
    let node = TaskNode::new(
        PathBuf::from("docs/pebble/task.md"),
        TaskFrontmatter {
            id: "issue-123".to_string(),
            title: "YAML writer".to_string(),
            status: TaskStatus::todo(),
            priority: None,
            created_at: Some(
                DateTime::parse_from_rfc3339("2026-03-01T00:00:00Z")
                    .expect("created_at should parse")
                    .with_timezone(&Utc),
            ),
            modified_at: None,
            resolved_at: None,
            needs: BTreeSet::new(),
            tags: BTreeSet::new(),
            extra: BTreeMap::new(),
        },
        "Body content",
    );

    let content = node
        .get_content_for_disk()
        .expect("task content should render");

    assert!(
        content.contains("\n---\n\nBody content\n"),
        "body should be separated from closing delimiter by a blank line, but got:\n{content}"
    );
}

#[test]
fn test_task_node_disk_content_formats_block_yaml_lists_and_round_trips() {
    let mut extra = BTreeMap::new();
    extra.insert("z_flag".to_string(), serde_json::json!("no"));
    extra.insert("a_code".to_string(), serde_json::json!("0123"));

    let node = TaskNode::new(
        PathBuf::from("docs/pebble/task.md"),
        TaskFrontmatter {
            id: "issue-123".to_string(),
            title: "YAML writer".to_string(),
            status: TaskStatus::todo(),
            priority: Some(Priority::new(5).expect("priority 5 is valid")),
            created_at: Some(
                DateTime::parse_from_rfc3339("2026-03-01T00:00:00Z")
                    .expect("created_at should parse")
                    .with_timezone(&Utc),
            ),
            modified_at: None,
            resolved_at: None,
            needs: BTreeSet::from(["dep-1".to_string()]),
            tags: BTreeSet::from(["tag-1".to_string()]),
            extra,
        },
        String::new(),
    );

    let content = node
        .get_content_for_disk()
        .expect("task content should render");

    assert_eq!(
        content,
        "---\nid: issue-123\ntitle: YAML writer\nstatus: todo\npriority: 5\ncreated_at: 2026-03-01T00:00:00+00:00\nneeds:\n  - dep-1\ntags:\n  - tag-1\na_code: \"0123\"\nz_flag: no\n---\n"
    );
}

#[test]
fn test_trim_body_keeps_only_the_indentation_of_the_first_line() {
    for (text, expected) in [
        ("", ""),
        (" \n\t\n ", ""),
        ("text", "text"),
        ("  text  ", "  text"),
        ("\n \n\ttext\n\n  more\n\n", "\ttext\n\n  more"),
        ("\r\n    text\r\n", "    text"),
    ] {
        assert_eq!(trim_body(text), expected, "{text:?}");
    }
}

#[test]
fn test_is_valid_id() {
    for valid in [
        "a",
        "Z",
        "0",
        "PROJ-123",
        "pebl-fFdi_z",
        "pebl--yb8d4",
        "A_B-1",
    ] {
        assert!(is_valid_id(valid), "expected valid id: {valid:?}");
    }

    for invalid in [
        "",
        " ",
        "-",
        "_",
        "-abc",
        "_abc",
        "a b",
        "a/b",
        "a/../b",
        "a.b",
        "demo-r2s\u{009b}",
        "demo\u{200b}r2s",
        "demo\u{00a0}r2s",
        "pebl-\u{0430}bc",
        "a\nb",
    ] {
        assert!(!is_valid_id(invalid), "expected invalid id: {invalid:?}");
    }
}

#[test]
fn test_is_valid_tag() {
    for valid in ["a", "0", "agent-ux", "rfc006", "2026", "a-1-b", "x-y-z"] {
        assert!(is_valid_tag(valid), "expected valid tag: {valid:?}");
    }

    for invalid in [
        "",
        " ",
        "-",
        "Agent UX",
        "Agent",
        "agent_ux",
        "-agent",
        "agent-",
        "agent--ux",
        "agent/ux",
        " tag ",
        "café",
        "!!!",
        "a\nb",
    ] {
        assert!(!is_valid_tag(invalid), "expected invalid tag: {invalid:?}");
    }
}

#[test]
fn test_suggest_tag() {
    for (raw, expected) in [
        ("Agent UX", Some("agent-ux")),
        ("agent_ux", Some("agent-ux")),
        ("self_hosted", Some("self-hosted")),
        ("review_followup", Some("review-followup")),
        (" tag ", Some("tag")),
        ("-agent", Some("agent")),
        ("agent-", Some("agent")),
        ("agent--ux", Some("agent-ux")),
        ("agent/ux", Some("agent-ux")),
        ("RFC 006", Some("rfc-006")),
        ("café", Some("cafe")),
        ("über cool", Some("uber-cool")),
        ("!!!", None),
        ("---", None),
        ("___", None),
        ("   ", None),
        ("", None),
        ("\u{0378}\u{0379}", None),
    ] {
        let got = suggest_tag(raw);
        assert_eq!(got.as_deref(), expected, "raw={raw:?}");
        if let Some(ref suggested) = got {
            assert!(
                is_valid_tag(suggested),
                "suggestion for {raw:?} must be valid: {suggested:?}"
            );
        }
    }
}
