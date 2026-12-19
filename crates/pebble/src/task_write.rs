//! Writes task files in two steps, so that a command which fails partway leaves them alone.
//!
//! Staging puts the new content in a temporary file and reports anything that would stop the write.
//! Committing renames that file into place. A command that edits several files stages them all
//! before it commits the first. Staged files that are never committed delete themselves.

use crate::models::TaskNode;
use color_eyre::eyre::{Result, WrapErr, eyre};
use std::fs::{self, OpenOptions, Permissions};
use std::io::{ErrorKind, Write};
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use tempfile::{Builder, PathPersistError, TempPath};

/// New content for a task file that already exists.
pub(crate) struct StagedEdit {
    temp: TempPath,
    dest: PathBuf,
}

impl StagedEdit {
    /// Stages the content of `node` to replace the file at `node.path`.
    ///
    /// A symlink stays a symlink: the file it points to is the one replaced.
    ///
    /// # Errors
    ///
    /// Returns an error if the file is missing or read-only, or its directory isn't writable.
    pub(crate) fn new(node: &TaskNode) -> Result<Self> {
        let path = &node.path;
        let stage = || -> Result<Self> {
            let dest = if fs::symlink_metadata(path)?.is_symlink() {
                fs::canonicalize(path)?
            } else {
                path.clone()
            };
            // A rename would replace even a read-only file, so ask for write access here.
            let permissions = OpenOptions::new()
                .write(true)
                .open(&dest)?
                .metadata()?
                .permissions();
            let temp = write_temp_file(parent_dir(&dest), node, Some(permissions))?;
            Ok(Self { temp, dest })
        };
        stage().wrap_err_with(|| format!("Cannot write task file {}", path.display()))
    }

    /// Moves the existing file from `from` to `to`, then replaces its content.
    ///
    /// In that order, a crash in between leaves one valid file with the old content.
    pub(crate) fn commit_with_move(mut self, from: &Path, to: &Path) -> Result<()> {
        fs::rename(from, to).wrap_err_with(|| {
            format!(
                "Cannot move task file {} to {}",
                from.display(),
                to.display()
            )
        })?;
        if self.dest == from {
            self.dest = to.to_path_buf();
        }
        self.commit()
    }

    /// Replaces the existing file.
    pub(crate) fn commit(self) -> Result<()> {
        let Self { temp, dest } = self;
        temp.persist(&dest)
            .wrap_err_with(|| format!("Cannot replace task file {}", dest.display()))
    }
}

/// Commits `edits` in order, stopping at the first failure.
pub(crate) fn commit_all(edits: Vec<StagedEdit>) -> Result<()> {
    edits.into_iter().try_for_each(StagedEdit::commit)
}

/// Content for a task file that doesn't exist yet.
pub(crate) struct StagedNewTask {
    temp: TempPath,
}

impl StagedNewTask {
    /// Stages the content of `node` in `dir`. The file gets its name when it is committed.
    pub(crate) fn new(dir: &Path, node: &TaskNode) -> Result<Self> {
        let temp = write_temp_file(dir, node, None)
            .wrap_err_with(|| format!("Cannot write a task file in {}", dir.display()))?;
        Ok(Self { temp })
    }

    /// Creates the file at the first of `candidates` that isn't taken, and returns that path.
    pub(crate) fn commit(self, candidates: impl Iterator<Item = PathBuf>) -> Result<PathBuf> {
        let mut temp = self.temp;
        for path in candidates {
            match rename_to_new(temp, &path) {
                Ok(()) => return Ok(path),
                Err(err) if err.error.kind() == ErrorKind::AlreadyExists => temp = err.path,
                Err(err) => {
                    return Err(err)
                        .wrap_err_with(|| format!("Cannot create task file {}", path.display()));
                }
            }
        }
        Err(eyre!("No free filename found for the new task"))
    }
}

/// Renames `temp` to `path`, failing with `AlreadyExists` if `path` is taken.
fn rename_to_new(temp: TempPath, path: &Path) -> Result<(), PathPersistError> {
    match temp.persist_noclobber(path) {
        // Some filesystems, such as exFAT, can't rename without the risk of overwriting.
        Err(err)
            if matches!(
                err.error.kind(),
                ErrorKind::Unsupported | ErrorKind::PermissionDenied
            ) =>
        {
            reserve_and_rename(err.path, path)
        }
        result => result,
    }
}

/// Does the same as [`rename_to_new`] on any filesystem, but `path` is briefly an empty file.
fn reserve_and_rename(temp: TempPath, path: &Path) -> Result<(), PathPersistError> {
    if let Err(error) = OpenOptions::new().write(true).create_new(true).open(path) {
        return Err(PathPersistError { error, path: temp });
    }
    temp.persist(path).inspect_err(|_| {
        let _ = fs::remove_file(path);
    })
}

/// Returns the directory that holds `path`.
fn parent_dir(path: &Path) -> &Path {
    match path.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir,
        _ => Path::new("."),
    }
}

/// Writes the content of `node` to a temporary file in `dir`, whose name Pebble doesn't load as a task.
///
/// Without `permissions`, the file gets those of any newly created file.
fn write_temp_file(
    dir: &Path,
    node: &TaskNode,
    permissions: Option<Permissions>,
) -> Result<TempPath> {
    let content = node.get_content_for_disk()?;
    let mut builder = Builder::new();
    builder.prefix(".pebble-").suffix(".tmp");
    // The default is readable by the owner only. The umask still applies to this.
    #[cfg(unix)]
    builder.permissions(Permissions::from_mode(0o666));

    let mut file = builder.tempfile_in(dir)?;
    file.write_all(content.as_bytes())?;
    if let Some(permissions) = permissions {
        file.as_file().set_permissions(permissions)?;
    }
    // Otherwise a power failure could keep the rename but lose the content.
    file.as_file().sync_all()?;
    // Closes the file, since a command may stage more files than it may hold open.
    Ok(file.into_temp_path())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_task_file;
    #[cfg(unix)]
    use std::os::unix::fs::symlink;

    const OLD: &str = "---\nid: T-1\ntitle: Old\nstatus: todo\n---\n";

    /// Writes a task file at `path` and returns the task with a new title.
    fn edited_task(path: &Path) -> Result<TaskNode> {
        fs::write(path, OLD)?;
        let mut node = parse_task_file(path, OLD)?;
        node.frontmatter.title = "New".to_string();
        Ok(node)
    }

    fn file_names(dir: &Path) -> Result<Vec<String>> {
        let mut names = fs::read_dir(dir)?
            .map(|entry| Ok(entry?.file_name().to_string_lossy().into_owned()))
            .collect::<Result<Vec<_>>>()?;
        names.sort();
        Ok(names)
    }

    #[test]
    fn edit_is_invisible_until_committed() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("a.md");
        let staged = StagedEdit::new(&edited_task(&path)?)?;
        assert_eq!(fs::read_to_string(&path)?, OLD);

        staged.commit()?;
        assert!(fs::read_to_string(&path)?.contains("title: New"));
        assert_eq!(file_names(dir.path())?, ["a.md"]);
        Ok(())
    }

    #[test]
    fn dropped_edit_leaves_nothing_behind() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("a.md");
        drop(StagedEdit::new(&edited_task(&path)?)?);
        assert_eq!(fs::read_to_string(&path)?, OLD);
        assert_eq!(file_names(dir.path())?, ["a.md"]);
        Ok(())
    }

    #[test]
    fn new_task_skips_names_that_are_taken() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let taken = dir.path().join("a.md");
        let free = dir.path().join("b.md");
        let node = edited_task(&taken)?;

        let staged = StagedNewTask::new(dir.path(), &node)?;
        let path = staged.commit([taken.clone(), free.clone()].into_iter())?;
        assert_eq!(path, free);
        assert_eq!(fs::read_to_string(&taken)?, OLD);

        let staged = StagedNewTask::new(dir.path(), &node)?;
        assert!(staged.commit([taken, free].into_iter()).is_err());
        assert_eq!(file_names(dir.path())?, ["a.md", "b.md"]);
        Ok(())
    }

    #[test]
    fn reserving_a_name_does_not_overwrite() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let taken = dir.path().join("a.md");
        let free = dir.path().join("b.md");
        let node = edited_task(&taken)?;

        let staged = StagedNewTask::new(dir.path(), &node)?;
        let Err(err) = reserve_and_rename(staged.temp, &taken) else {
            panic!("should not overwrite an existing file");
        };
        assert_eq!(err.error.kind(), ErrorKind::AlreadyExists);
        assert_eq!(fs::read_to_string(&taken)?, OLD);

        reserve_and_rename(err.path, &free)?;
        assert!(fs::read_to_string(&free)?.contains("title: New"));
        assert_eq!(file_names(dir.path())?, ["a.md", "b.md"]);
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn edit_keeps_permissions_and_new_task_gets_the_usual_ones() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("a.md");
        let node = edited_task(&path)?;
        let usual = fs::metadata(&path)?.permissions();

        let new_path = dir.path().join("b.md");
        StagedNewTask::new(dir.path(), &node)?.commit([new_path.clone()].into_iter())?;
        assert_eq!(fs::metadata(&new_path)?.permissions(), usual);

        fs::set_permissions(&path, Permissions::from_mode(0o640))?;
        StagedEdit::new(&node)?.commit()?;
        assert_eq!(fs::metadata(&path)?.permissions().mode() & 0o777, 0o640);
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn edit_through_a_symlink_replaces_the_file_it_points_to() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let target = dir.path().join("target.md");
        let link = dir.path().join("link.md");
        let moved = dir.path().join("moved.md");
        let mut node = edited_task(&target)?;
        symlink(&target, &link)?;
        node.path = link.clone();

        StagedEdit::new(&node)?.commit_with_move(&link, &moved)?;
        assert!(fs::symlink_metadata(&moved)?.is_symlink());
        assert!(fs::read_to_string(&target)?.contains("title: New"));
        Ok(())
    }
}
