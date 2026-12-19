use serde_json::Value;
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::{PermissionsExt, symlink};
use std::process::Output;

use super::support::{TestEnv, setup_test_env};

fn valid_json_task(id: &str, title: &str) -> String {
    format!(
        "---\n{{\n  \"id\": \"{id}\",\n  \"title\": \"{title}\",\n  \"status\": \"todo\",\n  \"created_at\": \"2026-03-01T00:00:00+00:00\"\n}}\n---\n"
    )
}

fn write_active(env: &TestEnv, name: &str, content: &str) {
    let dir = env.tasks_dir.join("active");
    assert!(fs::create_dir_all(&dir).is_ok());
    assert!(fs::write(dir.join(name), content).is_ok());
}

fn run_cmd(env: &TestEnv, args: &[&str]) -> Output {
    match env.pebble().args(args).output() {
        Ok(out) => out,
        Err(err) => panic!("failed to run pebble {:?}: {err}", args),
    }
}

fn parse_json(output: &Output) -> Value {
    match serde_json::from_slice(&output.stdout) {
        Ok(val) => val,
        Err(err) => panic!(
            "stdout was not valid JSON ({err}):\nstdout: {}\nstderr: {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ),
    }
}

#[test]
fn test_fail_closed_across_commands_when_every_file_breaks() {
    let env = setup_test_env();
    // Simulate a whole repo whose files fail to parse (e.g. legacy TOML +++ files like commit 015b3c9).
    for i in 1..=5 {
        write_active(
            &env,
            &format!("task-{i}.md"),
            &format!(
                "+++\nid = \"PEBL-{i}\"\ntitle = \"Task {i}\"\nstatus = \"todo\"\n+++\nBody\n"
            ),
        );
    }

    let check_json = run_cmd(&env, &["check", "--json"]);
    assert_eq!(check_json.status.code(), Some(1));
    let val = parse_json(&check_json);
    assert_eq!(val["ok"], Value::Bool(false));
    assert_eq!(val["detected"], serde_json::json!(5));
    assert_eq!(val["parsed"], serde_json::json!(0));

    let fix_json = run_cmd(&env, &["check", "--fix", "--json"]);
    assert_eq!(fix_json.status.code(), Some(1));
    let fix_val = parse_json(&fix_json);
    assert_eq!(fix_val["ok"], Value::Bool(false));
    assert_eq!(fix_val["detected"], serde_json::json!(5));
    assert_eq!(fix_val["parsed"], serde_json::json!(0));
    assert_eq!(fix_val["fixed_tasks"], serde_json::json!([]));

    // Every read/write command must fail closed with empty stdout on --json.
    for args in [
        &["list", "--json"][..],
        &["next", "--json"][..],
        &["show", "PEBL-1", "--json"][..],
        &["update", "PEBL-1", "--status", "done", "--json"][..],
    ] {
        let out = run_cmd(&env, args);
        assert_eq!(
            out.status.code(),
            Some(1),
            "command {args:?} must fail closed"
        );
        assert!(
            out.stdout.is_empty(),
            "command {args:?} must emit nothing to stdout on load error"
        );
    }
}

#[test]
fn test_fail_closed_on_bad_known_fields_and_unreadable_files() {
    let env = setup_test_env();
    write_active(
        &env,
        "bad-priority.md",
        "---\n{\"id\":\"P1\",\"title\":\"Bad\",\"status\":\"todo\",\"priority\":\"high\"}\n---\n",
    );
    write_active(
        &env,
        "scalar-needs.md",
        "---\n{\"id\":\"P2\",\"title\":\"Bad\",\"status\":\"todo\",\"needs\":\"P1\"}\n---\n",
    );
    write_active(
        &env,
        "blank-title.md",
        "---\n{\"id\":\"P3\",\"title\":\"   \",\"status\":\"todo\"}\n---\n",
    );
    let non_utf8_path = env.tasks_dir.join("active/non-utf8.md");
    assert!(fs::write(&non_utf8_path, [0xff, 0xfe, 0xfd]).is_ok());

    let out = run_cmd(&env, &["check", "--json"]);
    assert_eq!(out.status.code(), Some(1));
    let val = parse_json(&out);
    assert_eq!(val["detected"], serde_json::json!(4));
    assert_eq!(val["parsed"], serde_json::json!(0));
    let Some(errors) = val["errors"].as_array() else {
        panic!("errors should be array");
    };
    assert_eq!(errors.len(), 4);
    assert!(errors.iter().any(|e| {
        e["file"]
            .as_str()
            .is_some_and(|f| f.ends_with("non-utf8.md"))
    }));

    assert_eq!(run_cmd(&env, &["list"]).status.code(), Some(1));
    assert_eq!(run_cmd(&env, &["next"]).status.code(), Some(1));
}

#[cfg(unix)]
#[test]
fn test_check_reports_broken_symlink_and_unreadable_file_with_filename_in_json() {
    let env = setup_test_env();
    let active = env.tasks_dir.join("active");
    assert!(fs::create_dir_all(&active).is_ok());

    assert!(symlink(env.root.join("missing.md"), active.join("dangling.md")).is_ok());

    let unreadable = active.join("no-read.md");
    assert!(fs::write(&unreadable, valid_json_task("NR-1", "Secret")).is_ok());
    assert!(fs::set_permissions(&unreadable, fs::Permissions::from_mode(0o000)).is_ok());

    let out = run_cmd(&env, &["check", "--json"]);

    // Restore permissions before asserting so tempdir cleanup always succeeds.
    let _ = fs::set_permissions(&unreadable, fs::Permissions::from_mode(0o644));

    assert_eq!(out.status.code(), Some(1));
    let val = parse_json(&out);
    assert_eq!(val["detected"], serde_json::json!(2));
    assert_eq!(val["parsed"], serde_json::json!(0));
    let Some(errors) = val["errors"].as_array() else {
        panic!("errors should be array");
    };
    assert!(errors.iter().any(|e| {
        e["file"]
            .as_str()
            .is_some_and(|f| f.ends_with("dangling.md"))
    }));
    assert!(errors.iter().any(|e| {
        e["file"]
            .as_str()
            .is_some_and(|f| f.ends_with("no-read.md"))
    }));
}

#[cfg(unix)]
#[test]
fn test_symlink_loop_is_reported_by_path() {
    let env = setup_test_env();
    write_active(&env, "ok.md", &valid_json_task("OK-1", "Regular"));
    assert!(symlink("..", env.tasks_dir.join("active/loop")).is_ok());

    let out = run_cmd(&env, &["check", "--json"]);
    assert_eq!(out.status.code(), Some(1));
    let val = parse_json(&out);
    let Some([error]) = val["errors"].as_array().map(Vec::as_slice) else {
        panic!("expected one error, got {val}");
    };
    assert_eq!(error["code"], "symlink");
    assert!(
        error["file"]
            .as_str()
            .is_some_and(|f| f.ends_with("active/loop"))
    );

    let out = run_cmd(&env, &["list"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("active/loop"));
}

#[test]
fn test_check_fix_repairs_valid_task_without_mutating_unparseable_or_duplicate_files() {
    let env = setup_test_env();
    let broken_original = "---\nid: BROKEN\ntitle: [unclosed\nstatus: todo\n---\n";
    let dup_original = "---\nid: DUP-FIX\ntitle: Dup without created_at\nstatus: todo\n---\n";

    write_active(&env, "broken.md", broken_original);
    write_active(
        &env,
        "fixable.md",
        "---\nid: FIX-ME\ntitle: Missing created_at\nstatus: todo\n---\n\nBody\n",
    );
    write_active(&env, "dup-a.md", dup_original);
    write_active(&env, "dup-b.md", dup_original);

    let out = run_cmd(&env, &["check", "--fix", "--json"]);
    assert_eq!(out.status.code(), Some(1));
    let val = parse_json(&out);
    assert_eq!(val["ok"], Value::Bool(false));
    assert_eq!(val["detected"], serde_json::json!(4));
    assert_eq!(val["parsed"], serde_json::json!(3));
    assert_eq!(val["fixed_tasks"], serde_json::json!(["FIX-ME"]));

    // Unparseable and ambiguous duplicate files must remain untouched.
    assert_eq!(
        fs::read_to_string(env.tasks_dir.join("active/broken.md"))
            .ok()
            .as_deref(),
        Some(broken_original)
    );
    assert_eq!(
        fs::read_to_string(env.tasks_dir.join("active/dup-a.md"))
            .ok()
            .as_deref(),
        Some(dup_original)
    );
    assert_eq!(
        fs::read_to_string(env.tasks_dir.join("active/dup-b.md"))
            .ok()
            .as_deref(),
        Some(dup_original)
    );
    // Valid task was repaired.
    let repaired = fs::read_to_string(env.tasks_dir.join("active/fixable.md")).unwrap_or_default();
    assert!(repaired.contains("created_at: "));
}
