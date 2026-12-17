use chrono::{DateTime, Utc};
use color_eyre::eyre::{Result, eyre};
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

/// Computes a non-colliding destination path inside `dest_dir` for `original_path`.
///
/// Preserves the original filename and extension when available, appending `-2`, `-3`, etc.
/// before the extension until `exists` returns `false`.
///
/// # Errors
///
/// Returns an error if `original_path` does not have a valid file stem.
pub fn next_available_destination_path(
    dest_dir: &Path,
    original_path: &Path,
    mut exists: impl FnMut(&Path) -> bool,
) -> Result<PathBuf> {
    let stem = original_path
        .file_stem()
        .ok_or_else(|| eyre!("Invalid task path: {}", original_path.display()))?
        .to_string_lossy();
    let extension = original_path
        .extension()
        .map(|e| e.to_string_lossy())
        .unwrap_or_default();

    let mut filename = if extension.is_empty() {
        stem.to_string()
    } else {
        format!("{stem}.{extension}")
    };
    let mut new_path = dest_dir.join(&filename);
    let mut counter = 2;

    while exists(&new_path) {
        filename = if extension.is_empty() {
            format!("{stem}-{counter}")
        } else {
            format!("{stem}-{counter}.{extension}")
        };
        new_path = dest_dir.join(&filename);
        counter += 1;
    }

    Ok(new_path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use color_eyre::eyre::Result;
    use std::collections::HashSet;
    use std::path::PathBuf;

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
    fn test_next_available_destination_path() -> Result<()> {
        let dest_dir = PathBuf::from("archive");
        let mut mock_fs = HashSet::new();

        // 1. With extension, no collision
        let p1 = PathBuf::from("PROJ-1.md");
        assert_eq!(
            next_available_destination_path(&dest_dir, &p1, |p| mock_fs.contains(p))?,
            dest_dir.join("PROJ-1.md")
        );

        // 2. Without extension, no collision
        let p2 = PathBuf::from("PROJ-2");
        assert_eq!(
            next_available_destination_path(&dest_dir, &p2, |p| mock_fs.contains(p))?,
            dest_dir.join("PROJ-2")
        );

        // 3. With extension, with collision
        mock_fs.insert(dest_dir.join("PROJ-1.md"));
        assert_eq!(
            next_available_destination_path(&dest_dir, &p1, |p| mock_fs.contains(p))?,
            dest_dir.join("PROJ-1-2.md")
        );

        // 3b. Multiple collisions increment counter (-3)
        mock_fs.insert(dest_dir.join("PROJ-1-2.md"));
        assert_eq!(
            next_available_destination_path(&dest_dir, &p1, |p| mock_fs.contains(p))?,
            dest_dir.join("PROJ-1-3.md")
        );

        // 4. Without extension, with collision
        mock_fs.insert(dest_dir.join("PROJ-2"));
        assert_eq!(
            next_available_destination_path(&dest_dir, &p2, |p| mock_fs.contains(p))?,
            dest_dir.join("PROJ-2-2")
        );

        Ok(())
    }
}
