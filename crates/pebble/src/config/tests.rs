use super::*;
use std::collections::BTreeSet;
use std::fs;

#[test]
fn test_parse_default_config() -> Result<()> {
    let toml = "";
    let config = parse_config(toml)?;
    assert_eq!(config.issue_prefix, "issue");
    assert_eq!(config.tasks_dir, PathBuf::from("docs/pebble/"));
    Ok(())
}

#[test]
fn test_parse_custom_config() -> Result<()> {
    let toml = r#"
        issue-prefix = "TKT"
        tasks-dir = "my-tasks/"
        "#;
    let config = parse_config(toml)?;
    assert_eq!(config.issue_prefix, "TKT");
    assert_eq!(config.tasks_dir, PathBuf::from("my-tasks/"));
    Ok(())
}

#[test]
fn test_find_unknown_config_keys() -> Result<()> {
    let cases: [(&str, &[(usize, &str)]); 4] = [
        ("", &[]),
        (
            "issue-prefix = \"a\"\ntasks-dir = \"b\"\narchive-threshold-days = 1\n",
            &[],
        ),
        (
            "# c\nzed = 1\ntasks-dir = \"b\"\nbad = 2\n",
            &[(2, "zed"), (4, "bad")],
        ),
        ("\n[table]\ntasks-dir = \"b\"\n", &[(2, "table")]),
    ];

    for (toml, expected) in cases {
        let file = Path::new("config.toml");
        let found = find_unknown_config_keys(file, toml)?;
        let found: Vec<(usize, &str)> = found
            .iter()
            .map(|unknown| (unknown.line, unknown.key.as_str()))
            .collect();
        assert_eq!(found, expected, "{toml}");
        parse_config(toml)?;
    }
    Ok(())
}

#[test]
fn test_parse_config_rejects_absolute_tasks_dir() {
    let toml = r#"
        tasks-dir = "/absolute/path/to/tasks"
        "#;
    let Err(err) = parse_config(toml) else {
        panic!("Should reject absolute tasks path");
    };
    assert!(
        err.to_string().contains("must be a relative path"),
        "Error was: {err}"
    );
}

#[test]
fn test_parse_config_rejects_parent_dir_components() {
    let cases = [
        r#"tasks-dir = "../parent/dir""#,
        r#"tasks-dir = "nested/../parent""#,
    ];

    for toml in cases {
        let Err(err) = parse_config(toml) else {
            panic!("Should reject parent directory components: {toml}");
        };
        assert!(
            err.to_string()
                .contains("must not contain parent directory components"),
            "Failed to reject invalid config: {toml}. Error was: {err}"
        );
    }
}

#[test]
fn test_parse_config_archive_threshold_days_range() -> Result<()> {
    for days in [0, 1, 30, 36_500] {
        let toml = format!("archive-threshold-days = {days}");
        let config = parse_config(&toml)?;
        assert_eq!(config.archive_threshold_days, days);
    }

    for days in [-1, -9_999_999_999_999_999, 36_501, i64::MAX, i64::MIN] {
        let toml = format!("archive-threshold-days = {days}");
        let Err(err) = parse_config(&toml) else {
            panic!("Should reject out-of-range archive-threshold-days: {days}");
        };
        assert_eq!(
            err.to_string(),
            format!(
                "Configuration error: 'archive-threshold-days' must be between 0 and 36500. Found: {days}"
            )
        );
    }
    Ok(())
}

#[test]
fn test_find_project_root() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();

    let pebble_dir = root.join(".pebble");
    fs::create_dir(&pebble_dir)?;

    let deeply_nested = root.join("some").join("deep").join("path");
    fs::create_dir_all(&deeply_nested)?;

    // Should find the root when starting from the nested directory
    assert_eq!(find_project_root(&deeply_nested), Some(root.to_path_buf()));

    // Should find the root when starting from the root itself
    assert_eq!(find_project_root(root), Some(root.to_path_buf()));

    // Should return None when there is no .pebble dir
    let empty_temp = tempfile::tempdir()?;
    assert_eq!(find_project_root(empty_temp.path()), None);
    Ok(())
}

#[test]
fn test_is_valid_issue_prefix() {
    for valid in ["issue", "PROJ", "pebl", "a", "0", "my-proj-2", "A-1"] {
        assert!(
            is_valid_issue_prefix(valid),
            "expected valid prefix: {valid:?}"
        );
    }

    for invalid in [
        "",
        " ",
        "-",
        "-proj",
        "_proj",
        "a_b",
        "a b",
        "a/../b",
        "pebl\u{009b}",
        "pebl\u{0430}",
        "a\nb",
    ] {
        assert!(
            !is_valid_issue_prefix(invalid),
            "expected invalid prefix: {invalid:?}"
        );
        assert_eq!(
            validate_issue_prefix(invalid),
            Err(IssuePrefixError {
                prefix: invalid.to_string(),
            }),
            "validate_issue_prefix should reject {invalid:?}"
        );
    }
}

#[test]
fn test_validate_tasks_dir_returns_typed_domain_errors() {
    assert_eq!(validate_tasks_dir(Path::new("docs/tasks")), Ok(()));

    let abs = Path::new("/absolute/path");
    assert_eq!(
        validate_tasks_dir(abs),
        Err(TasksDirError::Absolute(abs.to_path_buf()))
    );
    assert_eq!(
        TasksDirError::Absolute(abs.to_path_buf()).to_string(),
        "Configuration error: 'tasks-dir' must be a relative path to the project root. Found: /absolute/path"
    );

    let parent = Path::new("docs/../tasks");
    assert_eq!(
        validate_tasks_dir(parent),
        Err(TasksDirError::ParentDir(parent.to_path_buf()))
    );
    assert_eq!(
        TasksDirError::ParentDir(parent.to_path_buf()).to_string(),
        "Configuration error: 'tasks-dir' must not contain parent directory components ('..'). Found: docs/../tasks"
    );
}

#[test]
fn test_validate_issue_prefix_error_display() {
    let err = IssuePrefixError {
        prefix: "bad_prefix".to_string(),
    };
    assert_eq!(
        err.to_string(),
        "Configuration error: 'issue-prefix' must start with an ASCII letter or digit and contain only ASCII letters, digits, and '-'. Found: 'bad_prefix'"
    );
}

#[test]
fn test_config_key_matches_config_keys_and_serialized_fields() -> Result<()> {
    let variant_names: Vec<&str> = ConfigKey::value_variants()
        .iter()
        .map(|key| key.as_str())
        .collect();
    assert_eq!(variant_names, CONFIG_KEYS);

    let clap_names: Vec<String> = ConfigKey::value_variants()
        .iter()
        .filter_map(|key| key.to_possible_value().map(|v| v.get_name().to_string()))
        .collect();
    assert_eq!(clap_names, CONFIG_KEYS);

    let serialized = serde_json::to_value(Config::default())?;
    let Some(object) = serialized.as_object() else {
        panic!("Serialized config should be an object");
    };
    let serialized_keys: BTreeSet<&str> = object.keys().map(String::as_str).collect();
    let variant_set: BTreeSet<&str> = variant_names.into_iter().collect();
    assert_eq!(variant_set, serialized_keys);
    Ok(())
}

#[test]
fn test_config_key_value_enum_parsing_and_config_get() {
    assert_eq!(
        ConfigKey::from_str("issue-prefix", false),
        Ok(ConfigKey::IssuePrefix)
    );
    assert_eq!(
        ConfigKey::from_str("tasks-dir", false),
        Ok(ConfigKey::TasksDir)
    );
    assert_eq!(
        ConfigKey::from_str("archive-threshold-days", false),
        Ok(ConfigKey::ArchiveThresholdDays)
    );
    assert!(ConfigKey::from_str("not-a-key", false).is_err());

    let config = Config {
        issue_prefix: "PROJ".to_string(),
        tasks_dir: PathBuf::from("tasks/"),
        archive_threshold_days: 14,
    };
    assert_eq!(config.get(ConfigKey::IssuePrefix), "PROJ");
    assert_eq!(config.get(ConfigKey::TasksDir), "tasks/");
    assert_eq!(config.get(ConfigKey::ArchiveThresholdDays), "14");
    assert_eq!(ConfigKey::IssuePrefix.to_string(), ISSUE_PREFIX_KEY);
}

#[test]
fn test_find_invalid_issue_prefix() -> Result<()> {
    let file = Path::new("config.toml");

    let valid_toml = "tasks-dir = \"tasks\"\nissue-prefix = \"PROJ\"\n";
    let valid_config = parse_config(valid_toml)?;
    assert_eq!(
        find_invalid_issue_prefix(file, valid_toml, &valid_config)?,
        None
    );

    let invalid_toml = "# comment\ntasks-dir = \"tasks\"\nissue-prefix = \"a_b\"\n";
    let invalid_config = parse_config(invalid_toml)?;
    assert_eq!(
        find_invalid_issue_prefix(file, invalid_toml, &invalid_config)?,
        Some(InvalidIssuePrefix {
            file: file.to_path_buf(),
            line: 3,
            value: "a_b".to_string(),
        })
    );
    Ok(())
}
