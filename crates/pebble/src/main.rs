// Print through `pebble::output` instead, which sanitizes the text.
#![warn(clippy::print_stdout, clippy::print_stderr)]

use anyhow::{Context, anyhow};
use clap::Parser;
use clap::error::{ContextKind, ContextValue, ErrorKind};
use pebble::cli::{Cli, Commands, ConfigCommands, suggested_command};
use pebble::cli_error::{CliError, CliExit, CliResult, ErrorMessage};
use pebble::commands::{
    ListOptions, RunContext, run_config_get, run_list, run_next, run_search, run_show,
};
use pebble::commands_add::{RunAddInput, run_add};
use pebble::commands_archive::run_archive;
use pebble::commands_diagnostics;
use pebble::commands_fix::run_fix;
use pebble::commands_guide::run_guide;
use pebble::commands_init::{RunInitInput, run_init};
use pebble::commands_write::{RunUpdateInput, run_update};
use pebble::config::ConfigKey;
use pebble::help_json::help_json_schema;
use pebble::output::{ERROR, StdoutError, one_line, stderr, stdout};
use pebble::render::{CommandOutcome, CommandOutput, OutputFormat, render};
use std::env;
use std::path::PathBuf;
use std::process::ExitCode;

fn run_list_command(ctx: &RunContext, options: ListOptions) -> CliResult<CommandOutcome> {
    run_list(ctx, &options)
}

enum DispatchCommand {
    ConfigGet { key: ConfigKey },
    List(ListOptions),
    Next { limit: usize },
    Search { query: String, with_body: bool },
    Add(RunAddInput),
    Update(RunUpdateInput),
    Archive,
    Check { fix: bool },
    Show { id: String, path_only: bool },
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
    let exit = match execute_and_render() {
        Ok(exit) => exit,
        Err(err) => report_error(&err),
    };
    ExitCode::from(exit)
}

/// Parses CLI flags, executes the format-agnostic command, and renders its output.
fn execute_and_render() -> CliResult<CliExit> {
    let Cli {
        json,
        dir,
        directory,
        config,
        command,
    } = Cli::try_parse()?;
    let format = OutputFormat::from_json_flag(json);

    let outcome = match run(directory, dir, config, command) {
        Ok(outcome) => outcome,
        Err(CliError::PartialArchive { archived, cause }) => {
            let mut out = stdout();
            // Best-effort: if both archiving and writing stdout failed, the move failure wins.
            if render(CommandOutput::ArchivedTasks(archived), format, &mut out).is_ok() {
                let _ = out.flush();
            }
            return Err(CliError::runtime(cause));
        }
        Err(err) => return Err(err),
    };

    // Rust flushes stdout at exit too, but ignores a failure.
    let mut out = stdout();
    match outcome {
        CommandOutcome::Ok(output) => {
            render(output, format, &mut out)?;
            out.flush()?;
            Ok(CliExit::Success)
        }
        CommandOutcome::FailedWithOutput { output, failure } => {
            render(output, format, &mut out)?;
            out.flush()?;
            Err(CliError::runtime(anyhow!(failure)))
        }
    }
}

/// Prints `err` and returns its exit code.
fn report_error(err: &CliError) -> CliExit {
    match err {
        CliError::Clap(clap_err) => {
            if let Err(stdout_err) = print_clap_error(clap_err) {
                return report_error(&CliError::from(stdout_err));
            }
        }
        CliError::Usage(_)
        | CliError::NotFound(_)
        | CliError::Stdout(_)
        | CliError::Runtime(_)
        | CliError::PartialArchive { .. } => {
            let include_backtrace = env::var_os("RUST_BACKTRACE").is_some_and(|v| v != "0");
            if let Some(message) = err.format_message(include_backtrace) {
                print_error_message(&message);
            }
        }
    }
    err.exit_code()
}

/// Prints a formatted diagnostic message to stderr.
fn print_error_message(message: &ErrorMessage) {
    match message {
        ErrorMessage::Plain(text) => {
            writeln!(stderr(), "{text}");
        }
        ErrorMessage::Runtime { headline, causes } => {
            let mut out = stderr();
            out.write_styled(ERROR, "Error:");
            writeln!(out, " {headline}");
            for cause in causes {
                writeln!(out, "  Caused by: {cause}");
            }
        }
    }
}

/// Lets clap print its own error or help text, except to suggest a command that it doesn't know.
///
/// Fails only if help or version text, which goes to stdout, can't be printed.
fn print_clap_error(err: &clap::Error) -> Result<(), StdoutError> {
    if err.kind() == ErrorKind::DisplayHelp || err.kind() == ErrorKind::DisplayVersion {
        return err.print().map_err(StdoutError::new);
    }
    if err.kind() == ErrorKind::InvalidSubcommand
        && let Some(ContextValue::String(invalid)) = err.get(ContextKind::InvalidSubcommand)
    {
        let args: Vec<String> = env::args_os()
            .skip(1)
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        if let Some(suggestion) = suggested_command(&args, invalid) {
            writeln!(
                stderr(),
                "error: unrecognized subcommand '{}'\n\n  tip: try '{}'\n\nFor more information, try '--help'.",
                one_line(invalid),
                one_line(suggestion)
            );
            return Ok(());
        }
    }
    let _ = err.print();
    Ok(())
}

/// Runs `command` after applying `-C`, and returns its outcome without printing it.
fn run(
    directory: Option<PathBuf>,
    global_dir: Option<PathBuf>,
    config_file: Option<PathBuf>,
    command: Commands,
) -> CliResult<CommandOutcome> {
    if let Some(ref dir) = directory {
        env::set_current_dir(dir)
            .with_context(|| {
                format!(
                    "Can't change directory to '{}' (from -C)",
                    one_line(dir.display())
                )
            })
            .map_err(CliError::runtime)?;
    }

    let current_dir = env::current_dir()
        .context("Can't find the current directory")
        .map_err(CliError::runtime)?;

    match command {
        Commands::HelpJson => Ok(CommandOutcome::Ok(CommandOutput::HelpJson(
            help_json_schema(),
        ))),
        Commands::Guide => run_guide(&current_dir),
        Commands::Init { issue_prefix, dir } => {
            let input = RunInitInput {
                issue_prefix,
                dir: global_dir.or(dir),
                config_file,
            };
            run_init(&current_dir, input)
        }
        cmd => {
            let ctx = RunContext::load(current_dir, global_dir, config_file)?;
            dispatch_command(&ctx, to_dispatch_command(cmd))
        }
    }
}

fn dispatch_command(ctx: &RunContext, command: DispatchCommand) -> CliResult<CommandOutcome> {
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
        DispatchCommand::ConfigGet { key } => run_config_get(ctx, key),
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
