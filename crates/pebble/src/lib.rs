//! `pebble` — a CLI task tracker built on Markdown-native, graph-based storage.
//!
//! Tasks are stored as individual Markdown files with YAML 1.2 frontmatter (delimited by `---`,
//! which naturally includes JSON frontmatter written by earlier versions). The files themselves form
//! a directed dependency graph; no external database is required.

// Print through `output` instead, which sanitizes the text.
#![warn(clippy::print_stdout, clippy::print_stderr)]

pub mod cli;
pub mod cli_error;
pub mod commands;
pub mod commands_add;
pub mod commands_archive;
pub mod commands_diagnostics;
pub mod commands_fix;
pub mod commands_guide;
pub mod commands_init;
pub mod commands_write;

#[cfg(test)]
mod commands_test;
pub mod config;
pub mod graph;
pub mod help_json;
pub mod models;
pub mod output;
pub mod parser;
pub mod render;
pub mod task_io;
pub(crate) mod task_write;
