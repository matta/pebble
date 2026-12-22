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
    write!(output.styled(ERROR), "\u{1b}[31mred")?;
    writeln!(output, " (id)")?;
    assert_eq!(
        String::from_utf8_lossy(&stream),
        "Task: \u{1b}[1m\u{1b}[31m␛[31mred\u{1b}[0m (id)\n"
    );
    Ok(())
}
