use super::*;
use clap::Parser;

#[test]
fn cli_parses_config_get_into_typed_config_key() {
    let Ok(cli) = Cli::try_parse_from(["pebble", "config", "get", "archive-threshold-days"]) else {
        panic!("valid config key should parse");
    };
    assert!(matches!(
        cli.command,
        Commands::Config {
            cmd: ConfigCommands::Get {
                key: ConfigKey::ArchiveThresholdDays
            }
        }
    ));

    assert!(Cli::try_parse_from(["pebble", "config", "get", "unknown"]).is_err());
}

#[test]
fn cli_parses_list_sort_into_typed_sort_spec() {
    let Ok(cli) = Cli::try_parse_from(["pebble", "list", "--sort", "-created_at"]) else {
        panic!("valid sort spec should parse");
    };
    assert!(matches!(
        cli.command,
        Commands::List {
            sort: Some(SortSpec {
                field: ListSortField::CreatedAt,
                descending: true,
            }),
            ..
        }
    ));

    assert!(Cli::try_parse_from(["pebble", "list", "--sort", "bogus"]).is_err());
}

#[test]
fn cli_parses_add_options_into_typed_domain_values() {
    let Ok(cli) = Cli::try_parse_from([
        "pebble",
        "add",
        " Write docs ",
        "--body",
        "-",
        "--need",
        "PROJ-1",
        "--tag",
        "cli-ux",
        "--blocks",
        "PROJ-2",
    ]) else {
        panic!("valid add invocation should parse");
    };

    let Commands::Add {
        title,
        body,
        needs,
        tags,
        blocks,
        ..
    } = cli.command
    else {
        panic!("expected Commands::Add");
    };

    assert_eq!(title.as_str(), " Write docs ");
    assert_eq!(body, Some(BodyArg::Stdin));
    assert_eq!(
        needs.iter().map(NonBlank::as_str).collect::<Vec<_>>(),
        ["PROJ-1"]
    );
    assert_eq!(
        tags.iter().map(ValidTag::as_str).collect::<Vec<_>>(),
        ["cli-ux"]
    );
    assert_eq!(
        blocks.iter().map(NonBlank::as_str).collect::<Vec<_>>(),
        ["PROJ-2"]
    );

    assert!(Cli::try_parse_from(["pebble", "add", "   "]).is_err());
    assert!(Cli::try_parse_from(["pebble", "add", "Title", "--tag", "Bad Tag"]).is_err());
    assert!(Cli::try_parse_from(["pebble", "add", "Title", "--body", "  "]).is_err());
}

#[test]
fn cli_parses_update_body_and_append_body_args() {
    let Ok(cli) = Cli::try_parse_from([
        "pebble",
        "update",
        "PROJ-1",
        "--body",
        "Inline body",
        "--append-body",
        "-",
        "--add-tag",
        "refactor",
        "--remove-tag",
        "Bad Tag",
    ]) else {
        panic!("valid update invocation should parse");
    };

    let Commands::Update {
        body,
        append_body,
        add_tags,
        remove_tags,
        ..
    } = cli.command
    else {
        panic!("expected Commands::Update");
    };

    assert_eq!(
        body.as_ref().map(|arg| match arg {
            BodyArg::Inline(text) => text.as_str(),
            BodyArg::Stdin => "-",
        }),
        Some("Inline body")
    );
    assert_eq!(append_body, Some(BodyArg::Stdin));
    assert_eq!(
        add_tags.iter().map(ValidTag::as_str).collect::<Vec<_>>(),
        ["refactor"]
    );
    // `--remove-tag` accepts invalid tags so existing tasks can be repaired.
    assert_eq!(
        remove_tags.iter().map(NonBlank::as_str).collect::<Vec<_>>(),
        ["Bad Tag"]
    );
}
