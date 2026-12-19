use super::*;
use crate::parser::parse_task_file;
#[cfg(unix)]
use std::os::unix::fs::symlink;
use tempfile::tempdir;

const OLD: &str = "---\nid: T-1\ntitle: Old\nstatus: todo\n---\n";

/// Writes a task file at `path` and returns the task with a new title.
fn edited_task(path: &Path) -> Result<TaskNode> {
    fs::write(path, OLD)?;
    let mut node = parse_task_file(path, OLD)?;
    node.frontmatter.title = "New".to_string();
    Ok(node)
}

fn is_new(path: &Path) -> Result<bool> {
    Ok(fs::read_to_string(path)?.contains("title: New"))
}

fn file_names(dir: &Path) -> Result<Vec<String>> {
    let mut names = fs::read_dir(dir)?
        .map(|entry| Ok(entry?.file_name().to_string_lossy().into_owned()))
        .collect::<Result<Vec<_>>>()?;
    names.sort();
    Ok(names)
}

#[test]
fn apply_changes_nothing_if_any_edit_cannot_be_staged() -> Result<()> {
    let dir = tempdir()?;
    let node = edited_task(&dir.path().join("a.md"))?;
    let mut missing = node.clone();
    missing.path = dir.path().join("missing.md");

    let edits = vec![
        TaskEdit::Create { node: node.clone() },
        TaskEdit::Replace { node: node.clone() },
        TaskEdit::Move {
            node: node.clone(),
            to_dir: dir.path().to_path_buf(),
        },
        TaskEdit::Replace { node: missing },
    ];
    assert!(apply(edits).is_err());
    assert_eq!(fs::read_to_string(&node.path)?, OLD);
    assert_eq!(file_names(dir.path())?, ["a.md"]);
    Ok(())
}

#[test]
fn apply_returns_tasks_at_their_final_paths() -> Result<()> {
    let dir = tempdir()?;
    let sub = dir.path().join("sub");
    fs::create_dir(&sub)?;
    let a = edited_task(&dir.path().join("a.md"))?;
    let b = edited_task(&dir.path().join("b.md"))?;
    fs::write(sub.join("b.md"), OLD)?;

    let written = apply(vec![
        TaskEdit::Create { node: a.clone() },
        TaskEdit::Replace { node: a },
        TaskEdit::Move {
            node: b,
            to_dir: sub.clone(),
        },
    ])?;

    let paths: Vec<_> = written.into_iter().map(|node| node.path).collect();
    let expected = [
        dir.path().join("a-2.md"),
        dir.path().join("a.md"),
        sub.join("b-2.md"),
    ];
    assert_eq!(paths, expected);
    for path in &paths {
        assert!(is_new(path)?, "{} has the old content", path.display());
    }
    assert_eq!(fs::read_to_string(sub.join("b.md"))?, OLD);
    assert_eq!(file_names(dir.path())?, ["a-2.md", "a.md", "sub"]);
    assert_eq!(file_names(&sub)?, ["b-2.md", "b.md"]);
    Ok(())
}

#[test]
fn reserving_a_name_does_not_overwrite() -> Result<()> {
    let dir = tempdir()?;
    let taken = dir.path().join("a.md");
    let free = dir.path().join("b.md");
    let temp = stage_new(&edited_task(&taken)?)?;

    let Err(err) = reserve_and_rename(temp, &taken) else {
        panic!("should not overwrite an existing file");
    };
    assert_eq!(err.error.kind(), ErrorKind::AlreadyExists);
    assert_eq!(fs::read_to_string(&taken)?, OLD);

    reserve_and_rename(err.path, &free)?;
    assert!(is_new(&free)?);
    assert_eq!(file_names(dir.path())?, ["a.md", "b.md"]);
    Ok(())
}

#[cfg(unix)]
#[test]
fn replace_keeps_permissions_and_create_uses_the_usual_ones() -> Result<()> {
    let dir = tempdir()?;
    let node = edited_task(&dir.path().join("a.md"))?;
    let usual = fs::metadata(&node.path)?.permissions();
    fs::set_permissions(&node.path, Permissions::from_mode(0o640))?;

    apply(vec![
        TaskEdit::Replace { node: node.clone() },
        TaskEdit::Create { node: node.clone() },
    ])?;
    let mode = fs::metadata(&node.path)?.permissions().mode();
    assert_eq!(mode & 0o777, 0o640);
    let created = fs::metadata(dir.path().join("a-2.md"))?;
    assert_eq!(created.permissions(), usual);
    Ok(())
}

#[cfg(unix)]
#[test]
fn moving_a_symlink_replaces_the_file_it_points_to() -> Result<()> {
    let dir = tempdir()?;
    let sub = dir.path().join("sub");
    let target = dir.path().join("target.md");
    let mut node = edited_task(&target)?;
    node.path = dir.path().join("link.md");
    symlink(&target, &node.path)?;

    apply(vec![TaskEdit::Move {
        node,
        to_dir: sub.clone(),
    }])?;
    assert!(fs::symlink_metadata(sub.join("link.md"))?.is_symlink());
    assert!(is_new(&target)?);
    Ok(())
}
