use super::super::*;
use super::{BufferErr, FailingOut, render_pair};
use serde_json::json;
use std::io;

#[test]
fn render_archived_tasks_human_and_json() {
    let output = CommandOutput::ArchivedTasks(vec![ArchivedTask {
        id: "PROJ-1".to_string(),
        moved_to: "docs/pebble/archive/PROJ-1.md".to_string(),
    }]);

    let (out, err) = render_pair(output.clone(), OutputFormat::Human);
    assert_eq!(out.text(), "");
    assert_eq!(err.text(), "Archived PROJ-1\n");

    let (out, err) = render_pair(output, OutputFormat::Json);
    assert_eq!(err.text(), "");
    assert_eq!(
        out.json(),
        json!({
            "archived": [{
                "id": "PROJ-1",
                "moved_to": "docs/pebble/archive/PROJ-1.md"
            }]
        })
    );
}

#[test]
fn render_check_healthy_and_unhealthy_human_and_json() {
    let healthy = CommandOutput::Check(DiagnosticsOutput {
        ok: true,
        detected: 3,
        parsed: 3,
        errors: vec![],
    });
    let (out, err) = render_pair(healthy.clone(), OutputFormat::Human);
    assert_eq!(out.text(), "Checked 3 task files. No problems found.\n");
    assert_eq!(err.text(), "");
    let (out, err) = render_pair(healthy, OutputFormat::Json);
    assert_eq!(err.text(), "");
    assert_eq!(
        out.json(),
        json!({ "ok": true, "detected": 3, "parsed": 3, "errors": [] })
    );

    let unhealthy = CommandOutput::Check(DiagnosticsOutput {
        ok: false,
        detected: 1,
        parsed: 1,
        errors: vec![DiagnosticError {
            file: "docs/pebble/active/a.md".to_string(),
            line: Some(4),
            message: "Unknown frontmatter key: 'foo'".to_string(),
            code: Some("unknown_key".to_string()),
        }],
    });
    let (out, err) = render_pair(unhealthy.clone(), OutputFormat::Human);
    assert_eq!(out.text(), "");
    assert_eq!(
        err.text(),
        concat!(
            "Graph is unhealthy.\n",
            "docs/pebble/active/a.md:4: Unknown frontmatter key: 'foo'\n",
            "\n",
            "Found 1 issue(s).\n",
        )
    );
    let (out, err) = render_pair(unhealthy, OutputFormat::Json);
    assert_eq!(err.text(), "");
    assert_eq!(out.json()["ok"], false);
    assert_eq!(out.json()["errors"][0]["code"], "unknown_key");
}

#[test]
fn render_check_fix_human_and_json() {
    let repaired = CommandOutput::CheckFix(CheckFixOutput {
        ok: true,
        detected: 2,
        parsed: 2,
        fixed_tasks: vec!["PROJ-1".to_string()],
        errors: vec![],
    });
    let (out, err) = render_pair(repaired.clone(), OutputFormat::Human);
    assert_eq!(out.text(), "Fixed 1 task(s).\n");
    assert_eq!(err.text(), "");
    let (out, err) = render_pair(repaired, OutputFormat::Json);
    assert_eq!(err.text(), "");
    assert_eq!(
        out.json(),
        json!({
            "ok": true,
            "detected": 2,
            "parsed": 2,
            "fixed_tasks": ["PROJ-1"],
            "errors": []
        })
    );

    let clean = CommandOutput::CheckFix(CheckFixOutput {
        ok: true,
        detected: 2,
        parsed: 2,
        fixed_tasks: vec![],
        errors: vec![],
    });
    let (out, err) = render_pair(clean, OutputFormat::Human);
    assert_eq!(out.text(), "No repairs needed.\n");
    assert_eq!(err.text(), "");

    let partial = CommandOutput::CheckFix(CheckFixOutput {
        ok: false,
        detected: 2,
        parsed: 2,
        fixed_tasks: vec!["PROJ-1".to_string()],
        errors: vec![DiagnosticError {
            file: "docs/pebble/active/b.md".to_string(),
            line: None,
            message: "Unknown frontmatter key: 'weird'".to_string(),
            code: Some("unknown_key".to_string()),
        }],
    });
    let (out, err) = render_pair(partial, OutputFormat::Human);
    assert_eq!(out.text(), "Fixed 1 task(s).\n");
    assert!(err.text().contains("Graph is unhealthy."));
    assert!(err.text().contains("Unknown frontmatter key: 'weird'"));
    assert!(err.text().contains("Found 1 issue(s)."));

    let unresolved = CommandOutput::CheckFix(CheckFixOutput {
        ok: false,
        detected: 1,
        parsed: 1,
        fixed_tasks: vec![],
        errors: vec![DiagnosticError {
            file: "docs/pebble/active/a.md".to_string(),
            line: None,
            message: "Unknown frontmatter key: 'weird'".to_string(),
            code: Some("unknown_key".to_string()),
        }],
    });
    let (out, err) = render_pair(unresolved.clone(), OutputFormat::Human);
    assert_eq!(out.text(), "");
    assert!(err.text().contains("Graph is unhealthy."));
    assert!(err.text().contains("Unknown frontmatter key: 'weird'"));
    assert!(err.text().contains("Found 1 issue(s)."));

    let (out, err) = render_pair(unresolved, OutputFormat::Json);
    assert_eq!(out.json()["ok"], false);
    assert_eq!(out.json()["fixed_tasks"], json!([]));
    assert!(err.text().contains("Unknown frontmatter key: 'weird'"));
}

#[test]
fn render_init_human_and_json() {
    let new_project = CommandOutput::Init(InitOutput {
        is_new_project: true,
        project_root: "/tmp/proj".to_string(),
        tasks_dir: "docs/pebble/".to_string(),
        issue_prefix: "pebl".to_string(),
        created: vec![
            ".pebble/config.toml".to_string(),
            ".pebble/AGENTS.md".to_string(),
        ],
    });
    let (out, err) = render_pair(new_project.clone(), OutputFormat::Human);
    assert_eq!(out.text(), "");
    assert_eq!(
        err.text(),
        concat!(
            "Initialized pebble project in /tmp/proj\n",
            "Created .pebble/config.toml\n",
            "Created .pebble/AGENTS.md\n",
        )
    );
    let (out, err) = render_pair(new_project, OutputFormat::Json);
    assert_eq!(err.text(), "");
    assert_eq!(
        out.json(),
        json!({
            "status": "success",
            "project_root": "/tmp/proj",
            "tasks_dir": "docs/pebble/",
            "issue_prefix": "pebl",
            "created": [".pebble/config.toml", ".pebble/AGENTS.md"]
        })
    );

    let existing_project = CommandOutput::Init(InitOutput {
        is_new_project: false,
        project_root: "/tmp/proj".to_string(),
        tasks_dir: "docs/pebble/".to_string(),
        issue_prefix: "pebl".to_string(),
        created: vec![],
    });
    let (out, err) = render_pair(existing_project, OutputFormat::Human);
    assert_eq!(out.text(), "");
    assert_eq!(err.text(), "Pebble project already exists in /tmp/proj\n");
}

#[test]
fn render_config_value_human_and_json() {
    let output = CommandOutput::ConfigValue {
        key: ConfigKey::IssuePrefix,
        value: "pebl".to_string(),
    };
    let (out, err) = render_pair(output.clone(), OutputFormat::Human);
    assert_eq!(out.text(), "pebl\n");
    assert_eq!(err.text(), "");

    let (out, err) = render_pair(output, OutputFormat::Json);
    assert_eq!(err.text(), "");
    assert_eq!(
        out.json(),
        json!({ "key": "issue-prefix", "value": "pebl" })
    );
}

#[test]
fn render_guide_human_and_json() {
    let output = CommandOutput::Guide("# Guide\n\nBody.\n".to_string());
    let (out, err) = render_pair(output.clone(), OutputFormat::Human);
    assert_eq!(out.text(), "# Guide\n\nBody.\n");
    assert_eq!(err.text(), "");

    let (out, err) = render_pair(output, OutputFormat::Json);
    assert_eq!(err.text(), "");
    assert_eq!(out.json(), json!({ "guide": "# Guide\n\nBody.\n" }));
}

#[test]
fn render_help_json_always_emits_json() {
    let schema = json!({ "name": "pebble", "commands": [] });
    let output = CommandOutput::HelpJson(schema.clone());

    for format in [OutputFormat::Human, OutputFormat::Json] {
        let (out, err) = render_pair(output.clone(), format);
        assert_eq!(out.json(), schema);
        assert_eq!(err.text(), "");
    }
}

#[test]
fn render_propagates_stdout_error() {
    let mut out = FailingOut(io::ErrorKind::BrokenPipe);
    let mut err = BufferErr::new();
    let result = render_to(
        CommandOutput::ConfigValue {
            key: ConfigKey::TasksDir,
            value: "docs/pebble/".to_string(),
        },
        OutputFormat::Human,
        &mut out,
        &mut err,
    );
    assert!(result.err().is_some_and(|e| e.is_broken_pipe()));
}
