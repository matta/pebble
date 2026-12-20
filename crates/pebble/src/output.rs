//! Text output that is safe to print to a terminal.
//!
//! Tasks can hold anything, including escape sequences that recolor, hide or forge output. Print
//! all text with `write!` and `writeln!` to [`stdout`] or [`stderr`], which show control
//! characters as symbols such as `␛`. Don't escape values yourself, and color them with
//! [`Output::styled`]. JSON goes through [`TerminalSafeJson`] instead, which keeps the values.

use anstyle::{AnsiColor, Style};
use serde_json::ser::Formatter;
use std::fmt::{self, Display};
use std::io::{self, Write};

/// The style of a task title.
pub const TITLE: Style = Style::new().bold();
/// The style of the label that starts an error.
pub const ERROR: Style = AnsiColor::Red.on_default().bold();

/// A stream that sanitizes the text written to it.
pub struct Output<W: Write>(W);

/// Returns a sanitizing writer for standard output.
pub fn stdout() -> Output<anstream::Stdout> {
    Output(anstream::stdout())
}

/// Returns a sanitizing writer for standard error.
pub fn stderr() -> Output<anstream::Stderr> {
    Output(anstream::stderr())
}

/// Prints a warning on one line.
///
/// If standard error can't be written to, the command still goes on.
pub fn warn(message: impl Display) {
    let _ = writeln!(stderr(), "Warning: {}", one_line(message));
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
/// JSON allows DEL, C1 and bidirectional controls unescaped, and `serde_json` leaves them so.
/// As `\u` escapes they can't affect a terminal, and a parser still reads the same string.
pub struct TerminalSafeJson;

impl Formatter for TerminalSafeJson {
    fn write_string_fragment<W>(&mut self, writer: &mut W, fragment: &str) -> io::Result<()>
    where
        W: ?Sized + Write,
    {
        let mut rest = fragment;
        while let Some((start, c)) = rest.char_indices().find(|&(_, c)| controls_terminal(c)) {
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
        _ if controls_terminal(c) => char::REPLACEMENT_CHARACTER,
        _ => c,
    }
}

/// Returns whether `c` is a control character, or could reorder the text on a line.
fn controls_terminal(c: char) -> bool {
    // This includes C1, which some terminals accept as one-character escape sequences.
    c.is_control()
        || matches!(c,
            '\u{061c}'
            | '\u{200e}'
            | '\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2066}'..='\u{2069}')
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
            ("\u{202e}txt.exe\u{2069}", "\u{fffd}txt.exe\u{fffd}"),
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
        ] {
            assert_eq!(sanitize(text), text);
        }
    }

    #[test]
    fn one_line_shows_newlines_and_tabs() {
        assert_eq!(one_line("a\tb\r\nc\u{1b}"), "a␉b␍␊c␛");
        assert_eq!(one_line("Don't change this"), "Don't change this");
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
