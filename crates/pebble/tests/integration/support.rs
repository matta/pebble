#![expect(clippy::expect_used, reason = "TODO: remove all calls to expect")]
//! Shared test helpers for CLI integration tests.

use assert_cmd::{Command, cargo_bin};
use std::fs;
use std::path::{Path, PathBuf};
use std::process;
use tempfile::TempDir;

/// Returns a command that runs pebble, with [`remove_env_vars_that_change_output`] applied.
pub fn pebble() -> process::Command {
    let mut cmd = process::Command::new(cargo_bin!());
    remove_env_vars_that_change_output(&mut cmd);
    cmd
}

/// Removes the environment variables that change what pebble prints (color, backtraces and the
/// config file) from `cmd`, so that the caller's environment can't change test results.
pub fn remove_env_vars_that_change_output(cmd: &mut process::Command) -> &mut process::Command {
    for name in [
        "CLICOLOR_FORCE",
        "NO_COLOR",
        "PEBBLE_CONFIG",
        "RUST_BACKTRACE",
        "RUST_LIB_BACKTRACE",
    ] {
        cmd.env_remove(name);
    }
    cmd
}

/// Temp Pebble workspace with an initialized config and tasks directory.
pub struct TestEnv {
    _temp_dir: TempDir,
    /// Root directory of the temporary test workspace.
    pub root: PathBuf,
    /// Tasks directory within the temporary workspace.
    pub tasks_dir: PathBuf,
}

impl TestEnv {
    /// Returns [`pebble()`] in the workspace.
    pub fn pebble(&self) -> Command {
        let mut cmd = pebble();
        cmd.current_dir(&self.root);
        Command::from_std(cmd)
    }
}

/// Create a temp Pebble project with a config and empty tasks dir.
pub fn setup_test_env() -> TestEnv {
    let dir = tempfile::tempdir().expect("temp directory should be created");
    let root = dir.path().to_path_buf();

    let config_dir = root.join(".pebble");
    fs::create_dir(&config_dir).expect("config directory should be created");
    fs::write(
        config_dir.join("config.toml"),
        r#"
        issue-prefix = "PROJ"
        tasks-dir = "tasks"
        "#,
    )
    .expect("config file should be written");

    let tasks_dir = root.join("tasks");
    fs::create_dir(&tasks_dir).expect("tasks directory should be created");

    TestEnv {
        _temp_dir: dir,
        root,
        tasks_dir,
    }
}

/// Write a simple task file into the tasks directory.
pub fn write_task(tasks_dir: &Path, id: &str, title: &str, status: &str) {
    TaskBuilder::new(id)
        .title(title)
        .status(status)
        .write(tasks_dir);
}

/// Write a simple task file with title equal to the id.
pub fn write_task_with_id(tasks_dir: &Path, id: &str) {
    write_task(tasks_dir, id, id, "todo");
}

/// A builder for creating task files in tests.
#[derive(Default)]
pub struct TaskBuilder<'a> {
    id: &'a str,
    title: Option<&'a str>,
    status: Option<&'a str>,
    created_at: Option<&'a str>,
    modified_at: Option<&'a str>,
    priority: Option<u8>,
    needs: Vec<&'a str>,
    tags: Vec<&'a str>,
    body: Option<&'a str>,
}

impl<'a> TaskBuilder<'a> {
    pub fn new(id: &'a str) -> Self {
        Self {
            id,
            ..Default::default()
        }
    }

    pub fn title(mut self, title: &'a str) -> Self {
        self.title = Some(title);
        self
    }

    pub fn status(mut self, status: &'a str) -> Self {
        self.status = Some(status);
        self
    }

    pub fn created_at(mut self, created_at: &'a str) -> Self {
        self.created_at = Some(created_at);
        self
    }

    pub fn modified_at(mut self, modified_at: &'a str) -> Self {
        self.modified_at = Some(modified_at);
        self
    }

    pub fn priority(mut self, priority: u8) -> Self {
        self.priority = Some(priority);
        self
    }

    pub fn needs(mut self, needs: &[&'a str]) -> Self {
        self.needs = needs.to_vec();
        self
    }

    pub fn tags(mut self, tags: &[&'a str]) -> Self {
        self.tags = tags.to_vec();
        self
    }

    pub fn body(mut self, body: &'a str) -> Self {
        self.body = Some(body);
        self
    }

    pub fn write(self, tasks_dir: &Path) {
        let mut frontmatter = serde_json::Map::new();
        frontmatter.insert("id".to_string(), serde_json::json!(self.id));
        frontmatter.insert(
            "title".to_string(),
            serde_json::json!(self.title.unwrap_or(self.id)),
        );
        frontmatter.insert(
            "status".to_string(),
            serde_json::json!(self.status.unwrap_or("todo")),
        );
        if let Some(p) = self.priority {
            frontmatter.insert("priority".to_string(), serde_json::json!(p));
        }
        frontmatter.insert(
            "created_at".to_string(),
            serde_json::json!(self.created_at.unwrap_or("2024-01-01T00:00:00+00:00")),
        );
        if let Some(modified_at) = self.modified_at {
            frontmatter.insert("modified_at".to_string(), serde_json::json!(modified_at));
        }
        if !self.needs.is_empty() {
            frontmatter.insert("needs".to_string(), serde_json::json!(self.needs));
        }
        if !self.tags.is_empty() {
            frontmatter.insert("tags".to_string(), serde_json::json!(self.tags));
        }

        let json_payload = serde_json::to_string_pretty(&serde_json::Value::Object(frontmatter))
            .expect("frontmatter should serialize to JSON");
        let body = self.body.unwrap_or("Body").trim();
        let content = if body.is_empty() {
            format!("---\n{json_payload}\n---\n")
        } else {
            format!("---\n{json_payload}\n---\n\n{body}\n")
        };
        fs::write(tasks_dir.join(format!("{}.md", self.id)), content)
            .expect("task file should be written");
    }
}

#[test]
fn test_pebble_removes_env_vars_that_change_output() {
    let cmd = pebble();
    let removed: Vec<_> = cmd
        .get_envs()
        .filter(|(_, value)| value.is_none())
        .map(|(name, _)| name)
        .collect();
    for name in [
        "CLICOLOR_FORCE",
        "NO_COLOR",
        "PEBBLE_CONFIG",
        "RUST_BACKTRACE",
        "RUST_LIB_BACKTRACE",
    ] {
        assert!(removed.contains(&name.as_ref()), "{name} should be cleared");
    }
}
