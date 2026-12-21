use anyhow::{Context, Result, anyhow};
use chrono::{DateTime, Utc};
use std::fs;
use std::io::{self, ErrorKind};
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

/// Returns whether nothing exists at `path`, not even a dangling symlink.
///
/// A path that can't be looked up, for example for lack of permission, doesn't count as missing.
pub(crate) fn is_missing(path: &Path) -> bool {
    // With a trailing slash, a file or a dangling symlink would look missing.
    let path: PathBuf = path.components().collect();
    fs::symlink_metadata(path).is_err_and(|err| err.kind() == ErrorKind::NotFound)
}

/// Returns whether `path` is a directory or a symlink to one.
///
/// A path where nothing exists and a dangling symlink are not directories.
///
/// # Errors
///
/// Returns an error if `path` can't be looked up, for example for lack of permission, because it
/// may well be a directory then.
pub(crate) fn is_directory(path: &Path) -> io::Result<bool> {
    match fs::metadata(path) {
        Ok(metadata) => Ok(metadata.is_dir()),
        // A file with a trailing slash gives `NotADirectory`.
        Err(err) if matches!(err.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {
            Ok(false)
        }
        Err(err) => Err(err),
    }
}

/// Creates `dir`, the `active/` or `archive/` directory, unless it exists.
///
/// # Errors
///
/// Returns an error if `dir` is a symlink. Scans don't follow those, so a task written there would
/// be lost.
pub(crate) fn create_task_dir(dir: &Path) -> Result<()> {
    if dir.is_symlink() {
        return Err(anyhow!(
            "Cannot write tasks to {}, because it is a symlink and pebble doesn't follow those",
            dir.display()
        ));
    }
    fs::create_dir_all(dir).with_context(|| format!("Cannot create {}", dir.display()))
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

/// Formats `path` relative to `dir`, with `..` where needed, so that it opens from `dir`.
///
/// Both must be absolute, and `dir` free of symlinks, as [`std::env::current_dir`] returns it.
/// A `..` in `path` is kept, because the directory before it may be a symlink.
pub fn display_path_from(dir: &Path, path: &Path) -> String {
    let common = dir
        .components()
        .zip(path.components())
        .take_while(|(a, b)| a == b)
        .count();
    let up = dir.components().skip(common).map(|_| Component::ParentDir);
    let relative: PathBuf = up.chain(path.components().skip(common)).collect();
    relative.display().to_string()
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
    use tempfile::tempdir;

    #[test]
    fn test_is_directory() -> Result<()> {
        let temp = tempdir()?;
        let file = temp.path().join("file");
        fs::write(&file, "")?;

        assert!(is_directory(temp.path())?);
        assert!(!is_directory(&file)?);
        assert!(!is_directory(&file.join(""))?);
        assert!(!is_directory(&temp.path().join("missing"))?);
        // Looking up a path with a NUL byte fails on every platform.
        assert!(is_directory(&temp.path().join("nul\0byte")).is_err());
        Ok(())
    }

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

    #[cfg(unix)]
    #[test]
    fn test_display_path_from() {
        let from = |dir: &str, path: &str| display_path_from(Path::new(dir), Path::new(path));

        assert_eq!(from("/p", "/p/tasks/a.md"), "tasks/a.md");
        assert_eq!(from("/p/src/deep", "/p/tasks/a.md"), "../../tasks/a.md");
        assert_eq!(from("/p/tasks/active", "/p/tasks/a.md"), "../a.md");
        assert_eq!(from("/p", "/q/a.md"), "../q/a.md");
        assert_eq!(from("/", "/p/a.md"), "p/a.md");
        // Only whole components count as common.
        assert_eq!(from("/p/task", "/p/tasks/a.md"), "../tasks/a.md");
        assert_eq!(from("/p", "/p/./tasks//a.md"), "tasks/a.md");
        assert_eq!(from("/p/src", "/p/src/../tasks/a.md"), "../tasks/a.md");
        assert_eq!(from("/p", "/p/link/../a.md"), "link/../a.md");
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
