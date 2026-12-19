//! Treats the input as a task file. Whatever parses must survive being written back.

#![no_main]

use libfuzzer_sys::{Corpus, fuzz_target};
use pebble::parser::parse_task_file_detailed;
use std::path::Path;

fuzz_target!(|content: &str| -> Corpus {
    let path = Path::new("t.md");
    let node = match parse_task_file_detailed(path, content) {
        Ok(node) => node,
        Err(err) => {
            if let Some(line) = err.line {
                // YAML also counts a lone carriage return as a line break.
                let line_count = content.lines().flat_map(|l| l.split('\r')).count().max(1);
                assert!(
                    (1..=line_count).contains(&line),
                    "error on line {line} of a {line_count} line file: {err}"
                );
            }
            return Corpus::Keep;
        }
    };

    let disk = node.get_content_for_disk().expect("render");
    let back = parse_task_file_detailed(path, &disk)
        .unwrap_or_else(|err| panic!("could not reparse: {err}\n{disk:?}"));
    assert_eq!(back, node, "rewritten: {disk:?}");

    // Find the closing fence without trusting the parser's own offsets.
    let is_fence = |line: &str| {
        // Only one line ending comes off: in `---\r\r\n` the first `\r` is part of the line.
        let line = line
            .strip_suffix("\r\n")
            .or(line.strip_suffix('\n'))
            .unwrap_or(line);
        line.strip_prefix("---")
            .is_some_and(|rest| rest.trim_matches([' ', '\t']).is_empty())
    };
    let after_fence = |text: &str| {
        let mut lines = text.split_inclusive('\n');
        let opening = lines.next().map_or(0, str::len);
        let yaml: usize = lines.take_while(|l| !is_fence(l)).map(str::len).sum();
        text[opening + yaml + 3..].to_string()
    };
    assert_eq!(
        after_fence(&disk),
        after_fence(content),
        "body bytes changed"
    );

    let again = back.get_content_for_disk().expect("render again");
    assert_eq!(again, disk, "a second write changed the file");
    Corpus::Keep
});
