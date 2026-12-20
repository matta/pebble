use crate::commands::{RunContext, emit_json};
use crate::graph::TaskGraph;
use crate::models::TaskNode;
use crate::output::{one_line, stderr};
use crate::task_io::{archive_dir, create_task_dir, display_path_from, is_archived_path};
use eyre::{Result, eyre};
use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

/// Moves non-archived completed or canceled tasks older than the configured threshold into `<tasks-dir>/archive/`.
///
/// Reads the graph from the configured tasks directory, skips tasks already under `archive/`,
/// and moves any eligible task whose `resolved_at` timestamp is at least the configured threshold
/// in the past. Creates `<tasks-dir>/archive/` lazily only when at least one task is archived,
/// making repeated invocations idempotent.
///
/// Outputs a JSON object `{ "archived": [...] }` when `ctx.json` is set; otherwise prints each
/// archived task ID to `stderr`.
pub fn run_archive(ctx: &RunContext) -> Result<()> {
    let graph = TaskGraph::load_from_dir(&ctx.tasks_dir)?;
    let archive_dir = archive_dir(&ctx.tasks_dir);

    let now = chrono::Utc::now();
    let threshold_days = chrono::Duration::days(ctx.config.archive_threshold_days);

    let mut eligible: Vec<&TaskNode> = graph
        .nodes
        .values()
        .filter(|node| {
            !is_archived_path(&ctx.tasks_dir, &node.path)
                && node.frontmatter.status.is_closed()
                && node.frontmatter.resolved_at.is_some_and(|resolved_at| {
                    now.signed_duration_since(resolved_at) >= threshold_days
                })
        })
        .collect();
    eligible.sort_by(|a, b| a.frontmatter.id.cmp(&b.frontmatter.id));

    let mut archived = vec![];
    let mut created_archive_dir = false;

    for node in eligible {
        if !created_archive_dir {
            create_task_dir(&archive_dir)?;
            created_archive_dir = true;
        }

        let new_path = archive_file(&archive_dir, &node.path)?;

        if ctx.json {
            archived.push(serde_json::json!({
                "id": node.frontmatter.id,
                "moved_to": display_path_from(&ctx.current_dir, &new_path)
            }));
        } else {
            writeln!(stderr(), "Archived {}", one_line(&node.frontmatter.id))?;
        }
    }

    if ctx.json {
        emit_json(&serde_json::json!({ "archived": archived }))?;
    }

    Ok(())
}

/// Generates successive candidate destination paths in `archive_dir` without checking existence up front.
struct ArchiveCandidates<'a> {
    archive_dir: &'a Path,
    stem: String,
    extension: String,
    suffix: u64,
}

impl<'a> ArchiveCandidates<'a> {
    /// Extracts the stem and extension from `original_path` and starts at the unsuffixed candidate.
    fn new(archive_dir: &'a Path, original_path: &Path) -> Result<Self> {
        let stem = original_path
            .file_stem()
            .ok_or_else(|| eyre!("Invalid task path: {}", original_path.display()))?
            .to_string_lossy()
            .into_owned();
        let extension = original_path
            .extension()
            .map(|e| e.to_string_lossy().into_owned())
            .unwrap_or_default();

        Ok(Self {
            archive_dir,
            stem,
            extension,
            suffix: 1,
        })
    }

    /// Returns the candidate destination path for the current collision counter.
    fn current(&self) -> PathBuf {
        let filename = match (self.suffix, self.extension.is_empty()) {
            (1, true) => self.stem.clone(),
            (1, false) => format!("{}.{}", self.stem, self.extension),
            (n, true) => format!("{}-{n}", self.stem),
            (n, false) => format!("{}-{n}.{}", self.stem, self.extension),
        };
        self.archive_dir.join(filename)
    }

    /// Advances to the next numeric collision suffix.
    fn advance(&mut self) -> Result<()> {
        self.suffix = self
            .suffix
            .checked_add(1)
            .ok_or_else(|| eyre!("Archive collision counter overflow for {}", self.stem))?;
        Ok(())
    }
}

/// Returns true when a hard-link failure reflects filesystem limitations rather than a missing source or collision.
fn should_fallback_to_copy(kind: ErrorKind) -> bool {
    matches!(
        kind,
        ErrorKind::CrossesDevices | ErrorKind::Unsupported | ErrorKind::PermissionDenied
    )
}

/// Atomically moves `src` into `archive_dir` without clobbering existing entries or symlinks.
fn archive_file(archive_dir: &Path, src: &Path) -> Result<PathBuf> {
    archive_file_with(
        archive_dir,
        src,
        |from, to| fs::hard_link(from, to),
        copy_exclusive,
        |path| fs::remove_file(path),
    )
}

/// Moves `src` into `archive_dir` using injectable link, copy, and remove operations for testing.
fn archive_file_with<L, C, R>(
    archive_dir: &Path,
    src: &Path,
    mut link_fn: L,
    copy_fn: C,
    mut remove_fn: R,
) -> Result<PathBuf>
where
    L: FnMut(&Path, &Path) -> io::Result<()>,
    C: FnMut(&Path, &Path) -> io::Result<()>,
    R: FnMut(&Path) -> io::Result<()>,
{
    let mut candidates = ArchiveCandidates::new(archive_dir, src)?;

    loop {
        let candidate = candidates.current();
        match link_fn(src, &candidate) {
            Ok(()) => {
                remove_fn(src)?;
                return Ok(candidate);
            }
            Err(err) if err.kind() == ErrorKind::AlreadyExists => {
                candidates.advance()?;
            }
            Err(err) if should_fallback_to_copy(err.kind()) => {
                return archive_file_by_copy(&mut candidates, src, copy_fn, remove_fn);
            }
            Err(err) => return Err(err.into()),
        }
    }
}

/// Falls back to exclusive copy-and-remove starting from the current candidate path.
fn archive_file_by_copy<C, R>(
    candidates: &mut ArchiveCandidates<'_>,
    src: &Path,
    mut copy_fn: C,
    mut remove_fn: R,
) -> Result<PathBuf>
where
    C: FnMut(&Path, &Path) -> io::Result<()>,
    R: FnMut(&Path) -> io::Result<()>,
{
    loop {
        let candidate = candidates.current();
        match copy_fn(src, &candidate) {
            Ok(()) => {
                remove_fn(src)?;
                return Ok(candidate);
            }
            Err(err) if err.kind() == ErrorKind::AlreadyExists => {
                candidates.advance()?;
            }
            Err(err) => return Err(err.into()),
        }
    }
}

/// Copies `src` to `dest` only if `dest` does not already exist, cleaning up partial writes on failure.
fn copy_exclusive(src: &Path, dest: &Path) -> io::Result<()> {
    // Open the source first so a missing or unreadable source never creates a zero-byte destination file.
    let mut reader = File::open(src)?;
    let mut writer = OpenOptions::new().write(true).create_new(true).open(dest)?;
    if let Err(err) = io::copy(&mut reader, &mut writer) {
        drop(writer);
        let _ = fs::remove_file(dest);
        return Err(err);
    }
    Ok(())
}

#[cfg(test)]
#[expect(clippy::expect_used, reason = "TODO: remove all calls to expect")]
mod tests;
