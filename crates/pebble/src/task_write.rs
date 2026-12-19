//! Writes task files. Commands describe their changes as [`TaskEdit`]s, and [`apply`] carries them out.

use crate::models::TaskNode;
use crate::task_io::numbered_paths;
use color_eyre::eyre::{Report, Result, WrapErr, eyre};
use std::collections::HashSet;
use std::fs::{self, OpenOptions, Permissions};
use std::io::{ErrorKind, Write};
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use tempfile::{Builder, PathPersistError, TempPath};

/// One task file to write, with the content it should end up with.
#[derive(Debug, PartialEq)]
pub(crate) enum TaskEdit {
    /// Creates a file at `node.path`, or at the next numbered name if that one is taken.
    Create { node: TaskNode },
    /// Replaces the file at `node.path`.
    Replace { node: TaskNode },
    /// Moves the file at `node.path` into `to_dir`, under a numbered name if its own is taken, and
    /// replaces its content.
    Move { node: TaskNode, to_dir: PathBuf },
}

impl TaskEdit {
    /// Edits are committed from the lowest rank to the highest, so that stopping partway does the
    /// least harm.
    fn commit_rank(&self) -> u8 {
        match self {
            // Other edits may add a need for the new task, so it has to exist first.
            Self::Create { .. } => 0,
            // Staging doesn't check that `to_dir` is writable, so find out before replacing files.
            Self::Move { .. } => 1,
            Self::Replace { .. } => 2,
        }
    }

    /// The existing file that this edit changes, if any.
    fn existing_path(&self) -> Option<&Path> {
        match self {
            Self::Create { .. } => None,
            Self::Move { node, .. } | Self::Replace { node } => Some(&node.path),
        }
    }
}

/// Writes `edits`, and returns the tasks with their final paths.
///
/// `edits` may be in any order. This picks the order to write them in, which is also the order of
/// the returned tasks.
///
/// Nothing changes unless every edit can be prepared: each is first written to a temporary file,
/// and only then are they renamed into place. A rename that fails leaves the earlier ones done.
///
/// # Errors
///
/// Returns an error if a file to replace is missing or read-only, or if a directory isn't writable.
///
/// # Panics
///
/// Panics if two edits change the same file, since the second would undo the first.
pub(crate) fn apply(mut edits: Vec<TaskEdit>) -> Result<Vec<TaskNode>> {
    let mut seen = HashSet::new();
    for path in edits.iter().filter_map(TaskEdit::existing_path) {
        assert!(
            seen.insert(path),
            "BUG: more than one edit to {}",
            path.display()
        );
    }

    edits.sort_by_key(TaskEdit::commit_rank);
    let staged = edits
        .into_iter()
        .map(StagedEdit::new)
        .collect::<Result<Vec<_>>>()?;
    staged.into_iter().map(StagedEdit::commit).collect()
}

/// An edit whose content is in a temporary file, which deletes itself if it is never committed.
struct StagedEdit {
    edit: TaskEdit,
    temp: TempPath,
    /// The file to replace, if the task file is a symlink. The symlink itself stays.
    link_target: Option<PathBuf>,
}

impl StagedEdit {
    /// Writes the temporary file, and checks for anything that would stop the commit.
    fn new(edit: TaskEdit) -> Result<Self> {
        let (temp, link_target) = match &edit {
            TaskEdit::Create { node } => (stage_new(node)?, None),
            TaskEdit::Replace { node } => stage_existing(node)?,
            TaskEdit::Move { node, to_dir } => {
                fs::create_dir_all(to_dir)?;
                stage_existing(node)?
            }
        };
        Ok(Self {
            edit,
            temp,
            link_target,
        })
    }

    /// Renames the temporary file into place, and returns the task with its final path.
    fn commit(self) -> Result<TaskNode> {
        let Self {
            edit,
            temp,
            link_target,
        } = self;
        let node = match edit {
            TaskEdit::Create { mut node } => {
                node.path = commit_new(temp, &node.path)?;
                return Ok(node);
            }
            TaskEdit::Replace { node } => node,
            // Moving first means that a crash in between leaves one valid file, with the old content.
            TaskEdit::Move { mut node, to_dir } => {
                node.path = move_file(&node.path, &to_dir)?;
                node
            }
        };
        let dest = link_target.as_ref().unwrap_or(&node.path);
        temp.persist(dest)
            .wrap_err_with(|| format!("Cannot replace task file {}", dest.display()))?;
        Ok(node)
    }
}

/// Stages a file that doesn't exist yet, creating its directory if needed.
fn stage_new(node: &TaskNode) -> Result<TempPath> {
    let dir = parent_dir(&node.path);
    fs::create_dir_all(dir)?;
    write_temp_file(dir, node, None)
        .wrap_err_with(|| format!("Cannot write a task file in {}", dir.display()))
}

/// Stages new content for an existing file. Also returns the file it points to if it is a symlink.
fn stage_existing(node: &TaskNode) -> Result<(TempPath, Option<PathBuf>)> {
    let path = &node.path;
    let stage = || -> Result<_> {
        let link_target = if fs::symlink_metadata(path)?.is_symlink() {
            Some(fs::canonicalize(path)?)
        } else {
            None
        };
        let dest = link_target.as_ref().unwrap_or(path);
        // A rename would replace even a read-only file, so ask for write access here.
        let permissions = OpenOptions::new()
            .write(true)
            .open(dest)?
            .metadata()?
            .permissions();
        let temp = write_temp_file(parent_dir(dest), node, Some(permissions))?;
        Ok((temp, link_target))
    };
    stage().wrap_err_with(|| format!("Cannot write task file {}", path.display()))
}

/// Renames `temp` to `path`, or to the next numbered name that isn't taken. Returns the path used.
fn commit_new(mut temp: TempPath, path: &Path) -> Result<PathBuf> {
    for candidate in numbered_paths(path) {
        match rename_to_new(temp, &candidate) {
            Ok(()) => return Ok(candidate),
            Err(err) if err.error.kind() == ErrorKind::AlreadyExists => temp = err.path,
            Err(err) => {
                return Err(err)
                    .wrap_err_with(|| format!("Cannot create task file {}", candidate.display()));
            }
        }
    }
    Err(no_free_name(path))
}

/// Moves the file at `from` into `to_dir`, and returns its new path.
fn move_file(from: &Path, to_dir: &Path) -> Result<PathBuf> {
    let wanted = to_dir.join(from.file_name().unwrap_or_default());
    let to = numbered_paths(&wanted)
        .find(|path| !path.exists())
        .ok_or_else(|| no_free_name(&wanted))?;
    fs::rename(from, &to).wrap_err_with(|| {
        format!(
            "Cannot move task file {} to {}",
            from.display(),
            to.display()
        )
    })?;
    Ok(to)
}

fn no_free_name(path: &Path) -> Report {
    eyre!("No free filename found for {}", path.display())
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
mod tests;
