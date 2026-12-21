#![expect(clippy::expect_used, reason = "TODO: remove all calls to expect")]

use super::support::{TaskBuilder, TestEnv, pebble, setup_test_env};
use assert_cmd::prelude::*;
use predicates::prelude::*;

#[test]
fn test_next_stdout_is_clean_when_no_tasks() {
    let env = setup_test_env();

    let mut cmd = pebble();
    cmd.current_dir(&env.root)
        .arg("next")
        .assert()
        .success()
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("No ready tasks found."));
}

#[test]
fn test_next_limit_zero_does_not_claim_no_ready_tasks() {
    let env = setup_test_env();
    TaskBuilder::new("PROJ-1").write(&env.tasks_dir);

    env.pebble()
        .args(["next", "--limit", "0"])
        .assert()
        .success()
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::is_empty());

    env.pebble()
        .args(["next", "--limit", "0", "--json"])
        .assert()
        .success()
        .stdout("{\"tasks\":[]}\n")
        .stderr(predicate::str::is_empty());
}

#[test]
fn test_add_stdout_is_clean_non_json() {
    let env = setup_test_env();

    let mut cmd = pebble();
    cmd.current_dir(&env.root)
        .arg("add")
        .arg("Clean Task")
        .assert()
        .success()
        .stdout(predicate::str::is_empty())
        .stderr(predicate::str::contains("Created task"));
}

#[test]
fn test_global_help_descriptions() {
    let mut cmd = pebble();
    cmd.arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Change to the given directory"))
        .stdout(predicate::str::contains("Path to configuration file"))
        .stdout(predicate::str::contains("Output in JSON format"))
        .stdout(predicate::str::contains("Path to the tasks directory"));
}

/// One task for each combination that the text output tells apart.
fn write_browsing_tasks(env: &TestEnv) {
    let task = |id| TaskBuilder::new(id).title("Task");
    task("PROJ-A").priority(5).write(&env.tasks_dir);
    task("PROJ-B")
        .priority(10)
        .needs(&["PROJ-A"])
        .write(&env.tasks_dir);
    task("PROJ-C")
        .status("in_progress")
        .needs(&["PROJ-GONE"])
        .write(&env.tasks_dir);
    task("PROJ-D").write(&env.tasks_dir);
    // Closed tasks are never shown as blocked, whatever they need.
    task("PROJ-E")
        .status("done")
        .needs(&["PROJ-A"])
        .write(&env.tasks_dir);
}

#[test]
fn test_text_output_shows_priority_and_blocked_state() {
    let env = setup_test_env();
    write_browsing_tasks(&env);

    let all = "PROJ-A Task (todo, priority 5)\n\
               PROJ-B Task (todo, priority 10, blocked)\n\
               PROJ-C Task (in_progress, blocked)\n\
               PROJ-D Task (todo)\n\
               PROJ-E Task (done)\n";
    let open = all.replace("PROJ-E Task (done)\n", "");
    let ready = "PROJ-A Task (todo, priority 5)\nPROJ-D Task (todo)\n";

    for (args, expected) in [
        (vec!["list", "--all", "--sort", "title"], all),
        (vec!["list", "--sort", "title"], &open),
        (vec!["next", "--limit", "5"], ready),
    ] {
        env.pebble()
            .args(&args)
            .assert()
            .success()
            .stdout(expected.to_string());
    }

    // Search has no --sort, so compare without regard to order.
    let output = env
        .pebble()
        .args(["search", "task"])
        .output()
        .expect("pebble command should execute successfully");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut lines: Vec<&str> = stdout.lines().collect();
    lines.sort_unstable();
    assert_eq!(lines, open.lines().collect::<Vec<_>>());
}

#[test]
fn test_with_body_does_not_change_text_output() {
    let env = setup_test_env();
    write_browsing_tasks(&env);

    for args in [vec!["list"], vec!["search", "task"]] {
        let stdout = |args: &[&str]| {
            let output = env
                .pebble()
                .args(args)
                .output()
                .expect("pebble command should execute successfully");
            assert!(output.status.success(), "{args:?} should succeed");
            output.stdout
        };
        let with_body = [args.as_slice(), &["--with-body"]].concat();
        assert_eq!(stdout(&args), stdout(&with_body));
    }
}
