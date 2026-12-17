use super::*;
use std::path::PathBuf;
use tempfile::tempdir;

#[test]
fn test_archive_candidates_naming() {
    let archive_dir = PathBuf::from("archive");

    // 1. With extension
    let mut with_ext = ArchiveCandidates::new(&archive_dir, Path::new("PROJ-1.md"))
        .expect("valid task path should create candidates");
    assert_eq!(with_ext.current(), archive_dir.join("PROJ-1.md"));
    with_ext.advance().expect("suffix should advance");
    assert_eq!(with_ext.current(), archive_dir.join("PROJ-1-2.md"));
    with_ext.advance().expect("suffix should advance");
    assert_eq!(with_ext.current(), archive_dir.join("PROJ-1-3.md"));

    // 2. Without extension
    let mut no_ext = ArchiveCandidates::new(&archive_dir, Path::new("PROJ-2"))
        .expect("valid extensionless path should create candidates");
    assert_eq!(no_ext.current(), archive_dir.join("PROJ-2"));
    no_ext.advance().expect("suffix should advance");
    assert_eq!(no_ext.current(), archive_dir.join("PROJ-2-2"));
    no_ext.advance().expect("suffix should advance");
    assert_eq!(no_ext.current(), archive_dir.join("PROJ-2-3"));

    // 3. Invalid path without file stem
    assert!(ArchiveCandidates::new(&archive_dir, Path::new("/")).is_err());
}

#[test]
fn test_archive_file_moves_and_handles_collisions() {
    let dir = tempdir().expect("tempdir should be created");
    let archive_dir = dir.path().join("archive");
    fs::create_dir_all(&archive_dir).expect("archive dir should be created");

    // No collision
    let src1 = dir.path().join("PROJ-1.md");
    fs::write(&src1, "task one").expect("source file should be written");
    let moved1 = archive_file(&archive_dir, &src1).expect("archive_file should succeed");
    assert_eq!(moved1, archive_dir.join("PROJ-1.md"));
    assert!(!src1.exists());
    assert_eq!(
        fs::read_to_string(&moved1).expect("archived file should be readable"),
        "task one"
    );

    // Multiple collisions
    let existing_a = archive_dir.join("PROJ-2.md");
    let existing_b = archive_dir.join("PROJ-2-2.md");
    fs::write(&existing_a, "existing a").expect("existing file should be written");
    fs::write(&existing_b, "existing b").expect("existing file should be written");

    let src2 = dir.path().join("PROJ-2.md");
    fs::write(&src2, "task two").expect("source file should be written");
    let moved2 = archive_file(&archive_dir, &src2).expect("archive_file should succeed");
    assert_eq!(moved2, archive_dir.join("PROJ-2-3.md"));
    assert!(!src2.exists());
    assert_eq!(
        fs::read_to_string(&moved2).expect("archived file should be readable"),
        "task two"
    );
    assert_eq!(
        fs::read_to_string(&existing_a).expect("existing file should remain untouched"),
        "existing a"
    );
    assert_eq!(
        fs::read_to_string(&existing_b).expect("existing file should remain untouched"),
        "existing b"
    );
}

#[cfg(unix)]
#[test]
fn test_archive_file_advances_past_dangling_symlink() {
    use std::os::unix::fs::symlink;

    let dir = tempdir().expect("tempdir should be created");
    let archive_dir = dir.path().join("archive");
    fs::create_dir_all(&archive_dir).expect("archive dir should be created");

    let dangling = archive_dir.join("PROJ-1.md");
    symlink(dir.path().join("missing-target.md"), &dangling)
        .expect("dangling symlink should be created");

    let src = dir.path().join("PROJ-1.md");
    fs::write(&src, "task body").expect("source file should be written");

    let moved = archive_file(&archive_dir, &src).expect("archive_file should advance past link");
    assert_eq!(moved, archive_dir.join("PROJ-1-2.md"));
    assert!(!src.exists());
    assert_eq!(
        fs::read_to_string(&moved).expect("archived file should be readable"),
        "task body"
    );
    assert!(
        fs::symlink_metadata(&dangling)
            .expect("dangling symlink should still exist")
            .file_type()
            .is_symlink()
    );
}

#[test]
fn test_archive_file_with_fallback_on_cross_device_unsupported_and_permission_denied() {
    let archive_dir = PathBuf::from("archive");
    let src = PathBuf::from("PROJ-1.md");

    for kind in [
        ErrorKind::CrossesDevices,
        ErrorKind::Unsupported,
        ErrorKind::PermissionDenied,
    ] {
        let mut link_calls = 0usize;
        let mut copy_attempts = Vec::new();
        let mut removed_paths = Vec::new();

        let result = archive_file_with(
            &archive_dir,
            &src,
            |_from, _to| {
                link_calls += 1;
                Err(io::Error::new(kind, "hard link not usable"))
            },
            |_from, to| {
                copy_attempts.push(to.to_path_buf());
                if copy_attempts.len() == 1 {
                    Err(io::Error::new(ErrorKind::AlreadyExists, "collision"))
                } else {
                    Ok(())
                }
            },
            |path| {
                removed_paths.push(path.to_path_buf());
                Ok(())
            },
        )
        .expect("copy fallback should succeed");

        assert_eq!(
            link_calls, 1,
            "link_fn should not be retried after fallback"
        );
        assert_eq!(
            copy_attempts,
            vec![
                archive_dir.join("PROJ-1.md"),
                archive_dir.join("PROJ-1-2.md"),
            ]
        );
        assert_eq!(removed_paths, vec![src.clone()]);
        assert_eq!(result, archive_dir.join("PROJ-1-2.md"));
    }
}

#[test]
fn test_archive_file_with_does_not_fallback_on_not_found() {
    let archive_dir = PathBuf::from("archive");
    let src = PathBuf::from("PROJ-1.md");
    let mut copy_called = false;
    let mut remove_called = false;

    let err = archive_file_with(
        &archive_dir,
        &src,
        |_from, _to| Err(io::Error::new(ErrorKind::NotFound, "missing source")),
        |_from, _to| {
            copy_called = true;
            Ok(())
        },
        |_path| {
            remove_called = true;
            Ok(())
        },
    )
    .expect_err("NotFound should fail without fallback");

    assert!(!copy_called);
    assert!(!remove_called);
    let io_err = err
        .downcast_ref::<io::Error>()
        .expect("error should wrap io::Error");
    assert_eq!(io_err.kind(), ErrorKind::NotFound);
}

#[test]
fn test_copy_exclusive_missing_source_does_not_create_dest() {
    let dir = tempdir().expect("tempdir should be created");
    let src = dir.path().join("missing.md");
    let dest = dir.path().join("dest.md");

    let err = copy_exclusive(&src, &dest).expect_err("missing source should fail");
    assert_eq!(err.kind(), ErrorKind::NotFound);
    assert!(!dest.exists());
    assert!(fs::symlink_metadata(&dest).is_err());
}

#[test]
fn test_copy_exclusive_refuses_existing_file() {
    let dir = tempdir().expect("tempdir should be created");
    let src = dir.path().join("src.md");
    let dest = dir.path().join("dest.md");
    fs::write(&src, "new content").expect("src should be written");
    fs::write(&dest, "existing content").expect("dest should be written");

    let err = copy_exclusive(&src, &dest).expect_err("existing dest should fail");
    assert_eq!(err.kind(), ErrorKind::AlreadyExists);
    assert_eq!(
        fs::read_to_string(&dest).expect("dest should be readable"),
        "existing content"
    );

    #[cfg(unix)]
    {
        use std::os::unix::fs::symlink;

        let symlink_dest = dir.path().join("dangling.md");
        symlink(dir.path().join("nope.md"), &symlink_dest)
            .expect("dangling symlink should be created");
        let sym_err =
            copy_exclusive(&src, &symlink_dest).expect_err("dangling symlink should fail");
        assert_eq!(sym_err.kind(), ErrorKind::AlreadyExists);
        assert!(
            fs::symlink_metadata(&symlink_dest)
                .expect("dangling symlink should still exist")
                .file_type()
                .is_symlink()
        );
    }
}
