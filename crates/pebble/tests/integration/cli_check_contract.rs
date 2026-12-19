use serde_json::Value;
use std::fs;
use std::process::Output;

use super::support::{TestEnv, setup_test_env};

fn valid_json_task(id: &str, title: &str, needs: &[&str]) -> String {
    let needs_block = if needs.is_empty() {
        String::new()
    } else {
        let items: Vec<String> = needs.iter().map(|n| format!("    \"{n}\"")).collect();
        format!(",\n  \"needs\": [\n{}\n  ]", items.join(",\n"))
    };
    format!(
        "---\n{{\n  \"id\": \"{id}\",\n  \"title\": \"{title}\",\n  \"status\": \"todo\",\n  \"created_at\": \"2026-03-01T00:00:00+00:00\"{needs_block}\n}}\n---\n"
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
fn test_check_empty_tasks_dir_passes_with_zero_counts() {
    let env = setup_test_env();

    let human = run_cmd(&env, &["check"]);
    assert!(human.status.success());
    assert_eq!(
        String::from_utf8_lossy(&human.stdout),
        "Checked 0 task files. No problems found.\n"
    );

    let json_out = run_cmd(&env, &["check", "--json"]);
    assert!(json_out.status.success());
    let val = parse_json(&json_out);
    assert_eq!(val["ok"], Value::Bool(true));
    assert_eq!(val["detected"], serde_json::json!(0));
    assert_eq!(val["parsed"], serde_json::json!(0));
    assert_eq!(val["errors"], serde_json::json!([]));

    let list_out = run_cmd(&env, &["list", "--json"]);
    assert!(list_out.status.success());
    assert_eq!(parse_json(&list_out)["tasks"], serde_json::json!([]));
}

#[test]
fn test_check_missing_tasks_dir_and_file_dir_fail_with_guidance() {
    let env = setup_test_env();
    assert!(fs::remove_dir_all(&env.tasks_dir).is_ok());

    let out = run_cmd(&env, &["check"]);
    assert_eq!(out.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("pebble init"),
        "expected pebble init guidance, got: {stderr}"
    );

    let list_out = run_cmd(&env, &["list"]);
    assert_eq!(list_out.status.code(), Some(1));

    // --dir pointing to a regular file must also fail.
    let file_path = env.root.join("not-a-dir.txt");
    assert!(fs::write(&file_path, "hello").is_ok());
    let file_dir_out = run_cmd(&env, &["--dir", "not-a-dir.txt", "check"]);
    assert_eq!(file_dir_out.status.code(), Some(1));
}

#[test]
fn test_warn_only_flag_is_removed() {
    let env = setup_test_env();
    let out = run_cmd(&env, &["check", "--warn-only"]);
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("unexpected argument '--warn-only'"),
        "expected clap error for removed flag, got: {stderr}"
    );
}

#[test]
fn test_c1_stray_md_agents_md_uppercase_md_and_ignored_extensions() {
    let env = setup_test_env();
    write_active(&env, "ok.md", &valid_json_task("OK-1", "Valid", &[]));
    write_active(&env, "UPPER.MD", &valid_json_task("OK-2", "Upper", &[]));
    // Non-.md files must be ignored.
    write_active(&env, "note.txt", "ignored");
    write_active(&env, "readme.markdown", "# ignored");
    write_active(&env, "doc.mdx", "# ignored");
    write_active(&env, ".gitkeep", "");

    let ok_json = run_cmd(&env, &["check", "--json"]);
    assert!(ok_json.status.success());
    let val = parse_json(&ok_json);
    assert_eq!(val["detected"], serde_json::json!(2));
    assert_eq!(val["parsed"], serde_json::json!(2));

    // Stray README.md and AGENTS.md inside tasks-dir must fail closed.
    write_active(&env, "README.md", "# Not a task\n");
    write_active(&env, "AGENTS.md", "# Agent docs\n");

    let bad_json = run_cmd(&env, &["check", "--json"]);
    assert_eq!(bad_json.status.code(), Some(1));
    let val = parse_json(&bad_json);
    assert_eq!(val["ok"], Value::Bool(false));
    assert_eq!(val["detected"], serde_json::json!(4));
    assert_eq!(val["parsed"], serde_json::json!(2));
}

#[test]
fn test_two_stage_check_skips_dangling_needs_when_parse_fails() {
    let env = setup_test_env();
    // Valid task depends on BROKEN-1, whose file fails to parse.
    write_active(
        &env,
        "dependent.md",
        &valid_json_task("DEP-1", "Dependent", &["BROKEN-1"]),
    );
    write_active(
        &env,
        "broken.md",
        "---\nid: BROKEN-1\ntitle: [unclosed\nstatus: todo\n---\n",
    );

    let out = run_cmd(&env, &["check", "--json"]);
    assert_eq!(out.status.code(), Some(1));
    let val = parse_json(&out);
    assert_eq!(val["ok"], Value::Bool(false));
    assert_eq!(val["detected"], serde_json::json!(2));
    assert_eq!(val["parsed"], serde_json::json!(1));
    let Some(errors) = val["errors"].as_array() else {
        panic!("errors should be array");
    };
    assert_eq!(errors.len(), 1);
    assert!(
        errors.iter().all(|e| e["code"] != "dangling_need"),
        "Stage 2 dangling_need must be skipped when Stage 1 has parse errors: {errors:?}"
    );
    assert!(errors[0]["line"].as_u64().is_some());
}

#[test]
fn test_duplicate_ids_report_every_copy_preserve_copy_faults_and_avoid_false_dangling() {
    let env = setup_test_env();
    // Copy 1 has an unknown key; copy 2 is missing created_at; DEP-1 depends on DUP-1.
    write_active(
        &env,
        "dup-a.md",
        "---\n{\n  \"id\": \"DUP-1\",\n  \"title\": \"First\",\n  \"status\": \"todo\",\n  \"created_at\": \"2026-03-01T00:00:00+00:00\",\n  \"extra_bad\": 1\n}\n---\n",
    );
    write_active(
        &env,
        "dup-b.md",
        "---\n{\n  \"id\": \"DUP-1\",\n  \"title\": \"Second\",\n  \"status\": \"todo\"\n}\n---\n",
    );
    write_active(
        &env,
        "dep.md",
        &valid_json_task("DEP-1", "Depends on dup", &["DUP-1"]),
    );

    let out = run_cmd(&env, &["check", "--json"]);
    assert_eq!(out.status.code(), Some(1));
    let val = parse_json(&out);
    assert_eq!(val["detected"], serde_json::json!(3));
    assert_eq!(val["parsed"], serde_json::json!(3));
    let Some(errors) = val["errors"].as_array() else {
        panic!("errors should be array");
    };

    let dup_errors: Vec<&Value> = errors
        .iter()
        .filter(|e| e["code"] == "duplicate_id")
        .collect();
    assert_eq!(dup_errors.len(), 2, "must report both duplicate copies");
    assert!(
        dup_errors
            .iter()
            .any(|e| { e["file"].as_str().is_some_and(|f| f.ends_with("dup-a.md")) })
    );
    assert!(
        dup_errors
            .iter()
            .any(|e| { e["file"].as_str().is_some_and(|f| f.ends_with("dup-b.md")) })
    );

    // Faults inside duplicate copies must not be hidden.
    assert!(
        errors.iter().any(|e| e["code"] == "unknown_key"),
        "duplicate copy's unknown_key should still be reported: {errors:?}"
    );
    assert!(
        errors.iter().any(|e| e["code"] == "missing_created_at"),
        "duplicate copy's missing_created_at should still be reported: {errors:?}"
    );
    // Dependent of DUP-1 must NOT get a false dangling_need finding.
    assert!(
        errors.iter().all(|e| e["code"] != "dangling_need"),
        "dependent of duplicate ID must not trigger false dangling_need: {errors:?}"
    );
}

#[test]
fn test_duplicate_ids_do_not_hide_cycles_or_dangling_needs() {
    let env = setup_test_env();
    // Copy 1 of DUP-1 depends on OTHER and a missing task; OTHER depends back on DUP-1.
    write_active(
        &env,
        "dup-1a.md",
        &valid_json_task("DUP-1", "Dup A", &["OTHER", "NO-SUCH-TASK"]),
    );
    write_active(&env, "dup-1b.md", &valid_json_task("DUP-1", "Dup B", &[]));
    write_active(
        &env,
        "other.md",
        &valid_json_task("OTHER", "Other", &["DUP-1"]),
    );

    let out = run_cmd(&env, &["check", "--json"]);
    assert_eq!(out.status.code(), Some(1));
    let val = parse_json(&out);
    let Some(errors) = val["errors"].as_array() else {
        panic!("errors should be array");
    };

    assert!(
        errors.iter().any(|e| {
            e["code"] == "dangling_need"
                && e["file"].as_str().is_some_and(|f| f.ends_with("dup-1a.md"))
        }),
        "duplicate copy's own dangling_need must be reported: {errors:?}"
    );
    assert!(
        errors.iter().any(|e| {
            e["code"] == "dependency_cycle"
                && e["file"].as_str().is_some_and(|f| f.ends_with("other.md"))
        }),
        "cycle involving duplicate ID must be reported on OTHER: {errors:?}"
    );
    assert!(
        errors.iter().any(|e| {
            e["code"] == "dependency_cycle"
                && e["file"].as_str().is_some_and(|f| f.ends_with("dup-1a.md"))
        }),
        "cycle involving duplicate ID must be reported on duplicate copies: {errors:?}"
    );
}
