// Print through `pebble::output` instead, which sanitizes the text.
#![warn(clippy::print_stdout, clippy::print_stderr)]

use clap::Parser;
use clap::error::{ContextKind, ContextValue, ErrorKind};
use eyre::{Report, Result};
use pebble::cli::{Cli, Commands, ConfigCommands, suggested_command};
use pebble::commands::{
    ListOptions, RunContext, emit_json, run_config_get, run_list, run_next, run_search, run_show,
};
use pebble::commands_add::{RunAddInput, run_add};
use pebble::commands_archive::run_archive;
use pebble::commands_diagnostics;
use pebble::commands_fix::run_fix;
use pebble::commands_guide::run_guide;
use pebble::commands_init::{RunInitInput, run_init};
use pebble::commands_write::{RunUpdateInput, run_update};
use pebble::help_json::help_json_schema;
use pebble::models::{NotFoundError, UsageError};
use pebble::output::{ERROR, stderr};
use std::env;
use std::fmt::Display;
use std::io;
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
    config_file: Option<&PathBuf>,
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
            let input = RunInitInput {
                issue_prefix,
                dir: global_dir.or(dir),
                config_file: config_file.cloned(),
            };
            run_init(current_dir, input, json)?;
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
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => report_error(&err),
    }
}

/// Prints `err` and returns its exit code.
///
/// If standard error can't be written to, the exit code has to be enough.
fn report_error(err: &Report) -> ExitCode {
    if let Some(clap_err) = err.downcast_ref::<clap::Error>() {
        return report_clap_error(clap_err);
    }
    if is_broken_pipe(err) {
        // Whatever was reading the output, such as `head`, has seen enough.
        return ExitCode::from(1);
    }
    if err.is::<UsageError>() {
        let _ = writeln!(stderr(), "Usage error: {}", indent_after_first(err, "  "));
        return ExitCode::from(2);
    }

    let _ = if err.is::<NotFoundError>() {
        writeln!(stderr(), "{}", indent_after_first(err, "  "))
    } else {
        print_runtime_error(err)
    };
    ExitCode::from(1)
}

/// Prints `err` and its causes, or eyre's full report if `RUST_BACKTRACE` is set.
fn print_runtime_error(err: &Report) -> io::Result<()> {
    let mut out = stderr();
    write!(out.styled(ERROR), "Error:")?;
    if env::var_os("RUST_BACKTRACE").is_some_and(|value| value != "0") {
        let report = format!("{err:?}");
        return writeln!(out, " {}", indent_after_first(report, "  "));
    }
    writeln!(out, " {}", indent_after_first(err, "  "))?;
    for cause in err.chain().skip(1) {
        writeln!(out, "  Caused by: {}", indent_after_first(cause, "    "))?;
    }
    Ok(())
}

/// Indents every line of `message` but the first, so that none of them looks like a new message.
fn indent_after_first(message: impl Display, indent: &str) -> String {
    let message = message.to_string();
    message.trim_end().replace('\n', &format!("\n{indent}"))
}

fn is_broken_pipe(err: &Report) -> bool {
    err.downcast_ref::<io::Error>()
        .is_some_and(|err| err.kind() == io::ErrorKind::BrokenPipe)
}

/// Lets clap print its own error or help text, except to suggest a command that it doesn't know.
fn report_clap_error(err: &clap::Error) -> ExitCode {
    if err.kind() == ErrorKind::DisplayHelp || err.kind() == ErrorKind::DisplayVersion {
        let _ = err.print();
        return ExitCode::SUCCESS;
    }
    if err.kind() == ErrorKind::InvalidSubcommand
        && let Some(ContextValue::String(invalid)) = err.get(ContextKind::InvalidSubcommand)
    {
        let args: Vec<String> = env::args_os()
            .skip(1)
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        if let Some(suggestion) = suggested_command(&args, invalid) {
            let _ = writeln!(
                stderr(),
                "error: unrecognized subcommand '{invalid}'\n\n  tip: try '{suggestion}'\n\nFor more information, try '--help'."
            );
            return ExitCode::from(2);
        }
    }
    let _ = err.print();
    ExitCode::from(2)
}

fn run() -> Result<()> {
    let cli = Cli::try_parse()?;

    if let Some(ref dir) = cli.directory {
        env::set_current_dir(dir)?;
    }

    let current_dir = env::current_dir()?;

    if let Some(command) = prepare_dispatch_command(
        &current_dir,
        cli.command,
        cli.dir.clone(),
        cli.config.as_ref(),
        cli.json,
    )? {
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
        | DispatchCommand::Show { .. } => {
            ctx.ensure_project()?;
            ctx.warn_if_tasks_dir_is_missing();
        }
        DispatchCommand::Check { .. } => {
            // Reports a missing tasks directory as a finding instead.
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
