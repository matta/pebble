//! Text output that is safe to print to a terminal.
//!
//! Tasks can hold anything, including escape sequences that recolor, hide or forge output. Print
//! all text with `write!` and `writeln!` to [`stdout`] or [`stderr`], which show control
//! characters as symbols such as `␛`. Don't escape values yourself, and color them with
//! `write_styled`. JSON goes through [`TerminalSafeJson`] instead, which keeps the values.
//!
//! What a command prints on stdout is part of its result, so every write through [`Stdout`]
//! returns [`StdoutError`]. What a command prints on stderr is best effort, and a failure to
//! write it is ignored.

use anstyle::{AnsiColor, Style};
use serde::Serialize;
use serde_json::ser::Formatter;
use std::error::Error;
use std::fmt::{self, Display};
use std::io::{self, Write};
use std::result;

/// The style of a task title.
pub const TITLE: Style = Style::new().bold();
/// The style of the label that starts an error.
pub const ERROR: Style = AnsiColor::Red.on_default().bold();

/// A stream that sanitizes the text written to it.
pub struct Output<W: Write>(W);

/// Returns a sanitizing writer for standard output.
#[expect(
    clippy::disallowed_methods,
    reason = "output::stdout is the single sealed entry point for standard output"
)]
pub fn stdout() -> Stdout {
    Stdout(Output(anstream::stdout()))
}

/// Standard output, whose operations return [`StdoutError`] on failure.
pub struct Stdout(Output<anstream::Stdout>);

impl Stdout {
    /// Makes `write!` and `writeln!` work on this type.
    pub fn write_fmt(&mut self, args: fmt::Arguments<'_>) -> result::Result<(), StdoutError> {
        self.0.write_fmt(args).map_err(StdoutError::new)
    }

    /// Writes `text` in `style`. See [`Output::styled`].
    pub fn write_styled(
        &mut self,
        style: Style,
        text: impl Display,
    ) -> result::Result<(), StdoutError> {
        write!(self.0.styled(style), "{text}").map_err(StdoutError::new)
    }

    /// Writes `line` followed by a newline directly to stdout without sanitizing control
    /// characters (e.g. for `show --path-only`, whose output scripts open directly).
    #[expect(
        clippy::disallowed_methods,
        reason = "output::Stdout seals raw unsanitized writes to standard output"
    )]
    pub fn write_raw_line(&mut self, line: impl Display) -> result::Result<(), StdoutError> {
        write_raw_line_to(&mut io::stdout().lock(), line)
    }

    /// Serializes `data` as compact terminal-safe JSON followed by a newline directly to stdout.
    #[expect(
        clippy::disallowed_methods,
        reason = "output::Stdout seals JSON writes to standard output"
    )]
    pub fn write_json<T: Serialize>(&mut self, data: &T) -> result::Result<(), StdoutError> {
        write_json_to(&mut io::stdout().lock(), data)
    }

    /// Flushes standard output, returning [`StdoutError`] if flushing fails.
    pub fn flush(&mut self) -> result::Result<(), StdoutError> {
        self.0.0.flush().map_err(StdoutError::new)
    }
}

/// Error from writing to or flushing standard output.
#[derive(Debug)]
pub struct StdoutError(io::Error);

impl StdoutError {
    /// Wraps an I/O error returned while writing to standard output.
    pub fn new(err: io::Error) -> Self {
        Self(err)
    }

    /// Returns whether the underlying failure was a broken pipe.
    pub fn is_broken_pipe(&self) -> bool {
        self.0.kind() == io::ErrorKind::BrokenPipe
    }

    /// Returns the underlying I/O error kind.
    pub fn kind(&self) -> io::ErrorKind {
        self.0.kind()
    }
}

impl Display for StdoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "can't write to stdout: {}", self.0)
    }
}

impl Error for StdoutError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&self.0)
    }
}

fn write_json_to<W: Write, T: Serialize>(
    writer: &mut W,
    data: &T,
) -> result::Result<(), StdoutError> {
    let mut serializer = serde_json::Serializer::with_formatter(&mut *writer, TerminalSafeJson);
    // Keeps the `io::Error` of a failed write, so broken pipes remain distinguishable.
    data.serialize(&mut serializer)
        .map_err(io::Error::from)
        .map_err(StdoutError::new)?;
    writeln!(writer).map_err(StdoutError::new)
}

fn write_raw_line_to<W: Write>(
    writer: &mut W,
    line: impl Display,
) -> result::Result<(), StdoutError> {
    writeln!(writer, "{line}").map_err(StdoutError::new)
}

/// Returns a sanitizing writer for standard error.
pub fn stderr() -> Stderr {
    Stderr(Output(anstream::stderr()))
}

/// Standard error, which ignores a failure to write.
///
/// A command that can't print a warning or a confirmation still succeeds, and one that fails keeps
/// its exit code. Otherwise a script that retries a failed `pebble add` would create a duplicate.
pub struct Stderr(Output<anstream::Stderr>);

impl Stderr {
    /// Makes `write!` and `writeln!` work on this type.
    pub fn write_fmt(&mut self, args: fmt::Arguments<'_>) {
        let _ = self.0.write_fmt(args);
    }

    /// Writes `text` in `style`. See [`Output::styled`].
    pub fn write_styled(&mut self, style: Style, text: impl Display) {
        let _ = write!(self.0.styled(style), "{text}");
    }
}

/// Prints a warning on one line.
pub fn warn(message: impl Display) {
    writeln!(stderr(), "Warning: {}", one_line(message));
}

impl<W: Write> Output<W> {
    /// Makes `write!` and `writeln!` work on this type.
    pub fn write_fmt(&mut self, args: fmt::Arguments<'_>) -> io::Result<()> {
        self.0.write_all(sanitize(&args.to_string()).as_bytes())
    }

    /// Returns a writer for text in `style`. The stream drops the style if it can't show color.
    pub fn styled(&mut self, style: Style) -> Styled<'_, W> {
        Styled {
            output: self,
            style,
        }
    }
}

/// Writes sanitized text in one style. See [`Output::styled`].
pub struct Styled<'a, W: Write> {
    output: &'a mut Output<W>,
    style: Style,
}

impl<W: Write> Styled<'_, W> {
    /// Makes `write!` and `writeln!` work on this type.
    pub fn write_fmt(&mut self, args: fmt::Arguments<'_>) -> io::Result<()> {
        let style = self.style;
        let text = sanitize(&args.to_string());
        write!(self.output.0, "{style}{text}{style:#}")
    }
}

/// Compact JSON that also escapes what could control a terminal.
///
/// JSON allows DEL and C1 unescaped, and `serde_json` leaves them so. As `\u` escapes they
/// can't affect a terminal, and a parser still reads the same string.
pub struct TerminalSafeJson;

impl Formatter for TerminalSafeJson {
    fn write_string_fragment<W>(&mut self, writer: &mut W, fragment: &str) -> io::Result<()>
    where
        W: ?Sized + Write,
    {
        let mut rest = fragment;
        while let Some((start, c)) = rest.char_indices().find(|&(_, c)| c.is_control()) {
            writer.write_all(&rest.as_bytes()[..start])?;
            write!(writer, "\\u{:04x}", u32::from(c))?;
            rest = &rest[start + c.len_utf8()..];
        }
        writer.write_all(rest.as_bytes())
    }
}

/// Formats `value` on one line, with newlines and tabs as symbols too.
///
/// Use it for an ID, a title or a path, so that a newline in one can't forge a line of output.
pub fn one_line(value: impl Display) -> String {
    value.to_string().chars().map(visible).collect()
}

/// Replaces the characters that could control a terminal, except newlines and tabs.
fn sanitize(text: &str) -> String {
    let mut chars = text.chars().peekable();
    let mut sanitized = String::with_capacity(text.len());
    while let Some(c) = chars.next() {
        let is_layout = match c {
            '\n' | '\t' => true,
            // Alone, it moves the cursor back to overwrite the line.
            '\r' => chars.peek() == Some(&'\n'),
            _ => false,
        };
        sanitized.push(if is_layout { c } else { visible(c) });
    }
    sanitized
}

/// Returns a symbol for a character that could control a terminal, and any other as it is.
fn visible(c: char) -> char {
    match c {
        // The symbols for these are in the same order, starting at U+2400.
        '\0'..='\u{1f}' => {
            char::from_u32(0x2400 + u32::from(c)).unwrap_or(char::REPLACEMENT_CHARACTER)
        }
        '\u{7f}' => '␡',
        // C1, which some terminals accept as one-character escape sequences.
        _ if c.is_control() => char::REPLACEMENT_CHARACTER,
        _ => c,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_shows_control_characters() {
        for (text, expected) in [
            ("\u{1b}[31mred", "␛[31mred"),
            (
                "nul\0 bell\u{7} backspace\u{8} delete\u{7f}",
                "nul␀ bell␇ backspace␈ delete␡",
            ),
            ("\u{9b}31m", "\u{fffd}31m"),
            ("over\rwrite", "over␍write"),
            ("end\r", "end␍"),
        ] {
            assert_eq!(sanitize(text), expected);
        }
    }

    #[test]
    fn sanitize_keeps_ordinary_text() {
        for text in [
            "Don't \"quote\" \\ this",
            "line\n\ttabbed\r\nwindows\r\n",
            "naïve 日本語 👩‍💻 ␛",
            "שלום\u{200f} (v2)",
            // An override changes the order in which text is shown, but it can't control the terminal.
            "\u{202e}txt.exe\u{202c}",
        ] {
            assert_eq!(sanitize(text), text);
        }
    }

    #[test]
    fn one_line_shows_newlines_and_tabs() {
        assert_eq!(one_line("a\tb\r\nc\u{1b}"), "a␉b␍␊c␛");
        for text in ["Don't change this", "שלום\u{200f} (v2)"] {
            assert_eq!(one_line(text), text);
        }
    }

    struct FailingWriter(io::ErrorKind);

    impl Write for FailingWriter {
        fn write(&mut self, _buf: &[u8]) -> io::Result<usize> {
            Err(io::Error::from(self.0))
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn stdout_error_formats_and_detects_broken_pipe() {
        let broken = StdoutError::new(io::Error::from(io::ErrorKind::BrokenPipe));
        assert!(broken.is_broken_pipe());
        assert_eq!(broken.kind(), io::ErrorKind::BrokenPipe);

        let cause = io::Error::from(io::ErrorKind::StorageFull);
        let full = StdoutError::new(io::Error::from(io::ErrorKind::StorageFull));
        assert!(!full.is_broken_pipe());
        assert_eq!(full.kind(), io::ErrorKind::StorageFull);
        assert_eq!(full.to_string(), format!("can't write to stdout: {cause}"));
    }

    #[test]
    fn write_json_to_writes_compact_json_with_trailing_newline() {
        let value = serde_json::json!({ "id": "pebble-1", "count": 2 });
        let mut buf = Vec::new();
        assert!(write_json_to(&mut buf, &value).is_ok());
        assert_eq!(
            String::from_utf8(buf).ok().as_deref(),
            Some("{\"count\":2,\"id\":\"pebble-1\"}\n")
        );
    }

    #[test]
    fn write_json_to_escapes_what_could_control_a_terminal() {
        let text = "a\u{1b}b\u{7f}c\u{9b}d\u{202e}e\u{2069}";
        let value = serde_json::json!({ text: [text] });
        let mut buf = Vec::new();
        assert!(write_json_to(&mut buf, &value).is_ok());

        let escaped = "\"a\\u001bb\\u007fc\\u009bd\u{202e}e\u{2069}\"";
        assert_eq!(
            String::from_utf8(buf.clone()).ok().as_deref(),
            Some(format!("{{{escaped}:[{escaped}]}}\n").as_str())
        );
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&buf).ok(),
            Some(value)
        );
    }

    #[test]
    fn write_json_to_keeps_other_text_as_it_is() {
        for text in ["naïve 日本語 👩‍💻 ␛ \u{a0}", "\"quoted\"\n\ttab", r"\u009b"] {
            let mut buf = Vec::new();
            assert!(write_json_to(&mut buf, &text).is_ok());
            assert_eq!(
                String::from_utf8(buf).ok(),
                serde_json::to_string(text).ok().map(|s| format!("{s}\n"))
            );
        }
    }

    #[test]
    fn write_json_to_preserves_broken_pipe_in_stdout_error() {
        let value = serde_json::json!({ "ok": true });
        let mut writer = FailingWriter(io::ErrorKind::BrokenPipe);
        let err = write_json_to(&mut writer, &value).err();
        assert!(err.as_ref().is_some_and(StdoutError::is_broken_pipe));
    }

    #[test]
    fn write_raw_line_to_preserves_escape_sequences_and_reports_stdout_error() {
        let raw = "tasks/\u{1b}[31mred.md";
        let mut buf = Vec::new();
        assert!(write_raw_line_to(&mut buf, raw).is_ok());
        assert_eq!(buf, format!("{raw}\n").as_bytes());

        let mut writer = FailingWriter(io::ErrorKind::StorageFull);
        let err = write_raw_line_to(&mut writer, raw).err();
        assert!(err.is_some_and(|e| e.kind() == io::ErrorKind::StorageFull));
    }

    #[test]
    fn color_comes_only_from_styled() -> io::Result<()> {
        let mut stream = Vec::new();
        let mut output = Output(&mut stream);
        write!(output, "Task: ")?;
        write!(output.styled(TITLE), "\u{1b}[31mred")?;
        writeln!(output, " (id)")?;
        assert_eq!(
            String::from_utf8_lossy(&stream),
            "Task: \u{1b}[1m␛[31mred\u{1b}[0m (id)\n"
        );
        Ok(())
    }
}
