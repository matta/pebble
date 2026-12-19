use clap::Parser;
use clap::error::{ContextKind, ContextValue, ErrorKind};
use color_eyre::eyre::Result;
use pebble::cli::{Cli, Commands, ConfigCommands, suggested_command};
use pebble::commands::{
    ListOptions, RunContext, emit_json, run_config_get, run_list, run_next, run_search, run_show,
};
use pebble::commands_add::{RunAddInput, run_add};
use pebble::commands_archive::run_archive;
use pebble::commands_diagnostics;
use pebble::commands_fix::run_fix;
use pebble::commands_guide::run_guide;
use pebble::commands_write::{RunUpdateInput, run_init, run_update};
use pebble::help_json::help_json_schema;
use pebble::models::{NotFoundError, UsageError};
use std::env;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn run_help_json() -> Result<()> {
    emit_json(&help_json_schema())?;
    Ok(())
}

fn run_list_command(ctx: &RunContext, options: ListOptions) -> Result<()> {
    run_list(ctx, &options)
}

enum DispatchCommand {
    ConfigGet { key: String },
    List(ListOptions),
    Next { limit: usize },
    Search { query: String, with_body: bool },
    Add(RunAddInput),
    Update(RunUpdateInput),
    Archive,
    Check { fix: bool },
    Show { id: String, path_only: bool },
}

fn prepare_dispatch_command(
    current_dir: &Path,
    command: Commands,
    global_dir: Option<PathBuf>,
    json: bool,
) -> Result<Option<DispatchCommand>> {
    match command {
        Commands::HelpJson => {
            run_help_json()?;
            Ok(None)
        }
        Commands::Guide => {
            run_guide(current_dir, json)?;
            Ok(None)
        }
        Commands::Init { issue_prefix, dir } => {
            run_init(
                current_dir.to_path_buf(),
                global_dir.or(dir),
                issue_prefix,
                json,
            )?;
            Ok(None)
        }
        cmd => Ok(Some(to_dispatch_command(cmd))),
    }
}

fn to_dispatch_command(command: Commands) -> DispatchCommand {
    match command {
        Commands::Config { cmd } => match cmd {
            ConfigCommands::Get { key } => DispatchCommand::ConfigGet { key },
        },
        Commands::List {
            statuses,
            tags,
            needs,
            priorities,
            is_ready,
            all,
            limit,
            sort,
            with_body,
        } => DispatchCommand::List(ListOptions {
            statuses,
            tags,
            needs,
            priorities,
            is_ready,
            all,
            limit,
            sort,
            with_body,
        }),
        Commands::Next { limit } => DispatchCommand::Next { limit },
        Commands::Search { query, with_body } => DispatchCommand::Search { query, with_body },
        Commands::Add {
            title,
            status,
            priority,
            body,
            needs,
            tags,
            blocks,
        } => DispatchCommand::Add(RunAddInput {
            title,
            status,
            priority,
            body,
            needs,
            tags,
            blocks,
        }),
        Commands::Update {
            id,
            title,
            status,
            priority,
            clear_priority,
            body,
            append_body,
            add_tags,
            remove_tags,
            add_needs,
            remove_needs,
            blocks,
            remove_blocks,
        } => DispatchCommand::Update(RunUpdateInput {
            id,
            title,
            status,
            priority,
            clear_priority,
            body,
            append_body,
            add_tags,
            remove_tags,
            add_needs,
            remove_needs,
            blocks,
            remove_blocks,
        }),
        Commands::Archive => DispatchCommand::Archive,
        Commands::Check { fix } => DispatchCommand::Check { fix },
        Commands::Show { id, path_only } => DispatchCommand::Show { id, path_only },
        Commands::HelpJson | Commands::Guide | Commands::Init { .. } => {
            unreachable!("handled before dispatch conversion")
        }
    }
}

fn main() -> ExitCode {
    if let Err(err) = run() {
        if let Some(clap_err) = err.downcast_ref::<clap::Error>() {
            if clap_err.kind() == ErrorKind::DisplayHelp
                || clap_err.kind() == ErrorKind::DisplayVersion
            {
                let _ = clap_err.print();
                return ExitCode::SUCCESS;
            }
            if clap_err.kind() == ErrorKind::InvalidSubcommand
                && let Some(ContextValue::String(invalid)) =
                    clap_err.get(ContextKind::InvalidSubcommand)
            {
                let args: Vec<String> = env::args_os()
                    .skip(1)
                    .map(|a| a.to_string_lossy().into_owned())
                    .collect();
                if let Some(suggestion) = suggested_command(&args, invalid) {
                    eprintln!(
                        "error: unrecognized subcommand '{invalid}'\n\n  tip: try '{suggestion}'\n\nFor more information, try '--help'."
                    );
                    return ExitCode::from(2);
                }
            }
            let _ = clap_err.print();
            return ExitCode::from(2);
        }

        if err.is::<UsageError>() {
            eprintln!("Usage error: {}", err);
            return ExitCode::from(2);
        }

        if err.is::<NotFoundError>() {
            eprintln!("{}", err);
        } else {
            eprintln!("Runtime error: {:?}", err);
        }
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}

fn run() -> Result<()> {
    color_eyre::install()?;

    let cli = Cli::try_parse()?;

    if let Some(ref dir) = cli.directory {
        env::set_current_dir(dir)?;
    }

    let current_dir = env::current_dir()?;

    if let Some(command) =
        prepare_dispatch_command(&current_dir, cli.command, cli.dir.clone(), cli.json)?
    {
        let ctx = RunContext::load(current_dir, cli.dir.clone(), cli.config, cli.json)?;
        dispatch_command(&ctx, command)
    } else {
        Ok(())
    }
}

fn dispatch_command(ctx: &RunContext, command: DispatchCommand) -> Result<()> {
    match &command {
        DispatchCommand::Add(_)
        | DispatchCommand::List(_)
        | DispatchCommand::Next { .. }
        | DispatchCommand::Search { .. }
        | DispatchCommand::Update(_)
        | DispatchCommand::Archive
        | DispatchCommand::Show { .. }
        | DispatchCommand::Check { .. } => {
            ctx.ensure_project()?;
        }
        DispatchCommand::ConfigGet { .. } => {
            // No project required for config inspection.
        }
    }

    match command {
        DispatchCommand::ConfigGet { key } => run_config_get(ctx, &key),
        DispatchCommand::List(options) => run_list_command(ctx, options),
        DispatchCommand::Next { limit } => run_next(ctx, limit),
        DispatchCommand::Search { query, with_body } => run_search(ctx, &query, with_body),
        DispatchCommand::Add(input) => run_add(ctx, input),
        DispatchCommand::Update(input) => run_update(ctx, input),
        DispatchCommand::Archive => run_archive(ctx),
        DispatchCommand::Check { fix } => {
            if fix {
                run_fix(ctx)
            } else {
                commands_diagnostics::run_check(ctx)
            }
        }
        DispatchCommand::Show { id, path_only } => run_show(ctx, &id, path_only),
    }
}
