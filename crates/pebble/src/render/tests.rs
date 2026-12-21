use super::*;
use crate::models::{Priority, TaskStatus};
use crate::output::{Output, write_json_to, write_raw_line_to};
use anstyle::Style;
use chrono::{DateTime, Utc};
use serde_json::Value;
use std::fmt::{self, Display};
use std::io;

mod commands;
mod tasks;

pub(super) struct BufferOut {
    output: Output<Vec<u8>>,
}

impl BufferOut {
    pub(super) fn new() -> Self {
        Self {
            output: Output(Vec::new()),
        }
    }

    pub(super) fn text(&self) -> String {
        String::from_utf8(self.output.0.clone()).unwrap_or_else(|e| panic!("valid UTF-8: {e}"))
    }

    pub(super) fn json(&self) -> Value {
        serde_json::from_slice(&self.output.0)
            .unwrap_or_else(|e| panic!("valid JSON ({:?}): {e}", self.text()))
    }
}

impl OutStream for BufferOut {
    fn write_fmt(&mut self, args: fmt::Arguments<'_>) -> result::Result<(), StdoutError> {
        self.output.write_fmt(args).map_err(StdoutError::new)
    }

    fn write_styled(
        &mut self,
        style: Style,
        text: impl Display,
    ) -> result::Result<(), StdoutError> {
        write!(self.output.styled(style), "{text}").map_err(StdoutError::new)
    }

    fn write_raw_line(&mut self, line: impl Display) -> result::Result<(), StdoutError> {
        write_raw_line_to(&mut self.output.0, line)
    }

    fn write_json<T: Serialize>(&mut self, data: &T) -> result::Result<(), StdoutError> {
        write_json_to(&mut self.output.0, data)
    }

    fn flush(&mut self) -> result::Result<(), StdoutError> {
        Ok(())
    }
}

pub(super) struct BufferErr {
    output: Output<Vec<u8>>,
}

impl BufferErr {
    pub(super) fn new() -> Self {
        Self {
            output: Output(Vec::new()),
        }
    }

    pub(super) fn text(&self) -> String {
        String::from_utf8(self.output.0.clone()).unwrap_or_else(|e| panic!("valid UTF-8: {e}"))
    }
}

impl ErrStream for BufferErr {
    fn write_fmt(&mut self, args: fmt::Arguments<'_>) {
        let _ = self.output.write_fmt(args);
    }
}

pub(super) struct FailingOut(pub(super) io::ErrorKind);

impl OutStream for FailingOut {
    fn write_fmt(&mut self, _args: fmt::Arguments<'_>) -> result::Result<(), StdoutError> {
        Err(StdoutError::new(io::Error::from(self.0)))
    }

    fn write_styled(
        &mut self,
        _style: Style,
        _text: impl Display,
    ) -> result::Result<(), StdoutError> {
        Err(StdoutError::new(io::Error::from(self.0)))
    }

    fn write_raw_line(&mut self, _line: impl Display) -> result::Result<(), StdoutError> {
        Err(StdoutError::new(io::Error::from(self.0)))
    }

    fn write_json<T: Serialize>(&mut self, _data: &T) -> result::Result<(), StdoutError> {
        Err(StdoutError::new(io::Error::from(self.0)))
    }

    fn flush(&mut self) -> result::Result<(), StdoutError> {
        Err(StdoutError::new(io::Error::from(self.0)))
    }
}

fn utc(rfc3339: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(rfc3339)
        .unwrap_or_else(|e| panic!("valid timestamp {rfc3339}: {e}"))
        .with_timezone(&Utc)
}

pub(super) fn sample_task(with_body: bool) -> TaskObject {
    TaskObject {
        id: "PROJ-1".to_string(),
        title: "Ship feature".to_string(),
        status: TaskStatus::todo(),
        priority: Some(Priority::try_from(2).unwrap_or_else(|e| panic!("valid priority: {e}"))),
        created_at: Some(utc("2026-03-01T10:00:00+00:00")),
        modified_at: Some(utc("2026-03-02T12:00:00+00:00")),
        resolved_at: None,
        needs: vec!["PROJ-0".to_string()],
        tags: vec!["cli".to_string()],
        is_ready: false,
        blocked_by: vec!["PROJ-0".to_string()],
        blocking: vec!["PROJ-2".to_string()],
        body: with_body.then(|| "Task body line".to_string()),
        path: "docs/pebble/active/ship-feature.md".to_string(),
    }
}

pub(super) fn render_pair(output: CommandOutput, format: OutputFormat) -> (BufferOut, BufferErr) {
    let mut out = BufferOut::new();
    let mut err = BufferErr::new();
    render_to(output, format, &mut out, &mut err)
        .unwrap_or_else(|e| panic!("render should succeed: {e}"));
    (out, err)
}

#[test]
fn output_format_from_json_flag() {
    assert_eq!(OutputFormat::from_json_flag(false), OutputFormat::Human);
    assert_eq!(OutputFormat::from_json_flag(true), OutputFormat::Json);
}
