use chrono::{DateTime, Utc};
use std::path::{Component, Path, PathBuf};

/// Directory name under `tasks-dir` that holds active task files.
pub const ACTIVE_DIR_NAME: &str = "active";

/// Directory name under `tasks-dir` that holds archived task files.
pub const ARCHIVE_DIR_NAME: &str = "archive";

/// Classifies where a task file resides relative to `tasks-dir`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskLocation {
    /// Inside `<tasks-dir>/active/`.
    Active,
    /// Inside `<tasks-dir>/archive/`.
    Archive,
    /// Outside both `active/` and `archive/` (for example directly under `<tasks-dir>/` or in another directory).
    Outside,
}

/// Returns the current UTC timestamp used for task metadata fields.
pub fn current_task_time() -> DateTime<Utc> {
    Utc::now()
}

/// Returns the path to the active tasks subdirectory (`<tasks-dir>/active`).
pub fn active_dir(tasks_dir: &Path) -> PathBuf {
    tasks_dir.join(ACTIVE_DIR_NAME)
}

/// Returns the path to the archive tasks subdirectory (`<tasks-dir>/archive`).
pub fn archive_dir(tasks_dir: &Path) -> PathBuf {
    tasks_dir.join(ARCHIVE_DIR_NAME)
}

/// Classifies a task file path relative to `tasks_dir` based on its first path component.
///
/// Only the immediate subdirectory under `tasks_dir` determines the location, so nested
/// directories such as `<tasks-dir>/active/archive/foo.md` classify as [`TaskLocation::Active`].
pub fn classify_task_location(tasks_dir: &Path, task_path: &Path) -> TaskLocation {
    let Ok(rel) = task_path.strip_prefix(tasks_dir) else {
        return TaskLocation::Outside;
    };

    let mut comps = rel.components().filter(|c| !matches!(c, Component::CurDir));
    match (comps.next(), comps.next()) {
        (Some(Component::Normal(dir)), Some(_)) if dir == ACTIVE_DIR_NAME => TaskLocation::Active,
        (Some(Component::Normal(dir)), Some(_)) if dir == ARCHIVE_DIR_NAME => TaskLocation::Archive,
        _ => TaskLocation::Outside,
    }
}

/// Returns `true` if `task_path` resides under `<tasks-dir>/archive/`.
pub fn is_archived_path(tasks_dir: &Path, task_path: &Path) -> bool {
    classify_task_location(tasks_dir, task_path) == TaskLocation::Archive
}

/// Yields `path`, then the same path with `-2`, `-3` and so on before the extension.
pub(crate) fn numbered_paths(path: &Path) -> impl Iterator<Item = PathBuf> {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let extension = path
        .extension()
        .map(|extension| format!(".{}", extension.to_string_lossy()))
        .unwrap_or_default();
    (1..=u32::MAX).map(move |n| match n {
        1 => path.to_path_buf(),
        _ => path.with_file_name(format!("{stem}-{n}{extension}")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_classify_task_location() {
        let tasks_dir = Path::new("tasks");

        assert_eq!(
            classify_task_location(tasks_dir, Path::new("tasks/active/foo.md")),
            TaskLocation::Active
        );
        assert_eq!(
            classify_task_location(tasks_dir, Path::new("tasks/active/sub/foo.md")),
            TaskLocation::Active
        );
        assert_eq!(
            classify_task_location(tasks_dir, Path::new("tasks/active/archive/foo.md")),
            TaskLocation::Active
        );
        assert_eq!(
            classify_task_location(tasks_dir, Path::new("tasks/archive/foo.md")),
            TaskLocation::Archive
        );
        assert_eq!(
            classify_task_location(tasks_dir, Path::new("tasks/archive/sub/foo.md")),
            TaskLocation::Archive
        );
        assert_eq!(
            classify_task_location(tasks_dir, Path::new("tasks/foo.md")),
            TaskLocation::Outside
        );
        assert_eq!(
            classify_task_location(tasks_dir, Path::new("tasks/other/foo.md")),
            TaskLocation::Outside
        );
        assert_eq!(
            classify_task_location(tasks_dir, Path::new("tasks/archive.md")),
            TaskLocation::Outside
        );
        assert_eq!(
            classify_task_location(tasks_dir, Path::new("other/active/foo.md")),
            TaskLocation::Outside
        );
    }

    #[test]
    fn test_is_archived_path() {
        let tasks_dir = Path::new("tasks");
        assert!(is_archived_path(
            tasks_dir,
            Path::new("tasks/archive/foo.md")
        ));
        assert!(is_archived_path(
            tasks_dir,
            Path::new("tasks/archive/sub/foo.md")
        ));
        assert!(!is_archived_path(
            tasks_dir,
            Path::new("tasks/active/foo.md")
        ));
        assert!(!is_archived_path(
            tasks_dir,
            Path::new("tasks/active/archive/foo.md")
        ));
        assert!(!is_archived_path(tasks_dir, Path::new("tasks/foo.md")));
    }

    #[test]
    fn test_numbered_paths() {
        let first_three =
            |path: &str| -> Vec<PathBuf> { numbered_paths(Path::new(path)).take(3).collect() };
        assert_eq!(
            first_three("archive/PROJ-1.md"),
            [
                "archive/PROJ-1.md",
                "archive/PROJ-1-2.md",
                "archive/PROJ-1-3.md"
            ]
            .map(PathBuf::from)
        );
        assert_eq!(
            first_three("archive/PROJ-2"),
            ["archive/PROJ-2", "archive/PROJ-2-2", "archive/PROJ-2-3"].map(PathBuf::from)
        );
    }
}
