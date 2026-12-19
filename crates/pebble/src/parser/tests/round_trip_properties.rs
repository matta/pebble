//! Property tests for reading and writing task files.
//!
//! When one fails, proptest saves the seed under `proptest-regressions/`. Commit that file with the
//! fix. Set `PROPTEST_CASES` to search for longer than the default 256 cases.

use super::super::*;
use proptest::prelude::*;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// Text that has meaning to YAML, Markdown fences or line splitting.
const FRAGMENTS: &[&str] = &[
    "---",
    "...",
    "\n",
    "\n\n",
    "\r",
    "\r\n",
    " ",
    "\t",
    ":",
    ": ",
    "#",
    " #",
    "- ",
    "'",
    "\"",
    "\\",
    "|",
    ">",
    "%",
    "&a",
    "*a",
    "!",
    "!!str",
    "~",
    "<<",
    "?",
    "{",
    "}",
    "[",
    "]",
    ",",
    "@",
    "`",
    "null",
    "true",
    "no",
    "0123",
    "1e3",
    ".inf",
    "1_000",
    "0x1F",
    "2026-01-01",
    "\0",
    "\u{1b}",
    "\u{7f}",
    "\u{85}",
    "\u{a0}",
    "\u{2028}",
    "\u{feff}",
    "é",
    "🚀",
    "word",
    "a run of ordinary words that is long enough to tempt a serializer into folding the line ",
];

fn fragments() -> impl Strategy<Value = String> {
    prop::collection::vec(prop::sample::select(FRAGMENTS), 1..7).prop_map(|parts| parts.concat())
}

fn text() -> impl Strategy<Value = String> {
    prop_oneof![4 => fragments(), 1 => any::<String>()]
}

fn nonblank_text() -> impl Strategy<Value = String> {
    text().prop_filter("blank", |s| !s.trim().is_empty())
}

fn json_value() -> impl Strategy<Value = Value> {
    let leaf = prop_oneof![
        1 => Just(Value::Null),
        1 => any::<bool>().prop_map(Value::from),
        1 => any::<i64>().prop_map(Value::from),
        1 => any::<u64>().prop_map(Value::from),
        1 => any::<f64>().prop_map(Value::from),
        5 => text().prop_map(Value::from),
    ];
    leaf.prop_recursive(3, 12, 4, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..4).prop_map(Value::from),
            prop::collection::vec((text(), inner), 0..4)
                .prop_map(|entries| Value::Object(entries.into_iter().collect())),
        ]
    })
}

fn datetime() -> impl Strategy<Value = Option<DateTime<Utc>>> {
    const YEAR_10000: i64 = 253_402_300_800;
    prop::option::of((0..YEAR_10000, 0..1_000_000_000u32))
        .prop_map(|parts| parts.and_then(|(secs, nanos)| DateTime::from_timestamp(secs, nanos)))
}

fn valid_frontmatter() -> impl Strategy<Value = TaskFrontmatter> {
    (
        nonblank_text().prop_map(|s| s.trim().to_string()),
        nonblank_text(),
        prop::sample::select(vec![
            TaskStatus::todo(),
            TaskStatus::in_progress(),
            TaskStatus::done(),
            TaskStatus::canceled(),
        ]),
        prop::option::of(0..=99u32),
        (datetime(), datetime(), datetime()),
        prop::collection::vec(nonblank_text(), 0..3),
        prop::collection::vec(nonblank_text(), 0..3),
        prop::collection::btree_map(fragments(), json_value(), 0..3),
    )
        .prop_map(
            |(id, title, status, priority, dates, needs, tags, extra)| TaskFrontmatter {
                id,
                title,
                status,
                priority: priority.and_then(Priority::new),
                created_at: dates.0,
                modified_at: dates.1,
                resolved_at: dates.2,
                needs,
                tags,
                extra,
            },
        )
}

/// A YAML value as a person or another tool might write it, starting after `key:`.
fn handwritten_value() -> impl Strategy<Value = String> {
    let block_header = prop::sample::select(vec!["|", "|-", "|+", ">", ">-", ">+"]);
    prop_oneof![
        3 => (block_header, text()).prop_map(|(header, text)| {
            let lines: Vec<String> = text.split('\n').map(|line| format!("  {line}")).collect();
            format!(" {header}\n  x\n{}", lines.join("\n"))
        }),
        2 => json_value().prop_map(|value| format!(" {value}")),
        1 => fragments().prop_map(|text| format!(" {}", text.replace(['\n', '\r'], " "))),
        1 => Just(" # comment".to_string()),
    ]
}

/// A task file in a style Pebble would not write itself. Most parse, but not all.
fn handwritten_file() -> impl Strategy<Value = String> {
    let fence = || prop::sample::select(vec!["---", "--- ", "---\t"]);
    let fields = prop::collection::vec(handwritten_value(), 0..3)
        .prop_map(|values| {
            let extra = values
                .iter()
                .enumerate()
                .map(|(i, v)| format!("x{i}:{v}\n"));
            ["id: p-1\n", "title: t\n", "status: todo\n"]
                .map(str::to_string)
                .into_iter()
                .chain(extra)
                .collect::<Vec<String>>()
        })
        .prop_shuffle();
    let after_fence = prop_oneof![
        1 => Just(String::new()),
        4 => text().prop_map(|body| format!("\n{body}")),
    ];
    (fence(), fields, fence(), any::<bool>(), after_fence).prop_map(
        |(open, fields, close, crlf, after)| {
            let head = format!("{open}\n{}{close}", fields.concat());
            let head = if crlf {
                head.replace('\n', "\r\n")
            } else {
                head
            };
            head + &after
        },
    )
}

/// Fragments arranged as lines, usually inside fences. Rarely a valid task file.
fn malformed_file() -> impl Strategy<Value = String> {
    (any::<bool>(), prop::collection::vec(text(), 0..8)).prop_map(|(fenced, lines)| {
        let lines = lines.join("\n");
        if fenced {
            format!("---\nid: p-1\ntitle: t\n{lines}\n---\n")
        } else {
            lines
        }
    })
}

fn render(node: &TaskNode) -> StdResult<String, TestCaseError> {
    node.get_content_for_disk()
        .map_err(|err| TestCaseError::fail(format!("could not render: {err}")))
}

fn reparse(content: &str) -> StdResult<TaskNode, TestCaseError> {
    parse_task_file(Path::new("t.md"), content)
        .map_err(|err| TestCaseError::fail(format!("could not reparse: {err}\n{content:?}")))
}

proptest! {
    #[test]
    fn written_task_reads_back_unchanged(fm in valid_frontmatter(), body in text()) {
        let node = TaskNode::new(PathBuf::from("t.md"), fm, body);
        let disk = render(&node)?;
        let back = reparse(&disk)?;

        prop_assert_eq!(&back.frontmatter, &node.frontmatter, "file: {:?}", disk);
        prop_assert_eq!(&back.body, node.body.trim(), "file: {:?}", disk);
        prop_assert_eq!(render(&back)?, disk, "a second write changed the file");
    }

    #[test]
    fn accepted_file_survives_rewrite(original in handwritten_file()) {
        let parsed = parse_task_file(Path::new("t.md"), &original);
        // Too many rejected files fails the test, so it cannot pass by parsing nothing.
        prop_assume!(parsed.is_ok());
        let Ok(node) = parsed else { return Ok(()) };
        let disk = render(&node)?;
        let back = reparse(&disk)?;

        prop_assert_eq!(&back, &node, "original: {:?}\nrewritten: {:?}", original, disk);
        let suffix = node.raw_body_suffix.as_deref().unwrap_or_default();
        let closing = format!("\n---{suffix}");
        prop_assert!(original.ends_with(&closing) && disk.ends_with(&closing));
        prop_assert_eq!(render(&back)?, disk, "a second write changed the file");
    }

    #[test]
    fn malformed_file_error_points_inside_the_file(content in malformed_file()) {
        if let Err(err) = parse_task_file_detailed(Path::new("t.md"), &content)
            && let Some(line) = err.line
        {
            // YAML also counts a lone carriage return as a line break.
            let line_count = content.lines().flat_map(|l| l.split('\r')).count().max(1);
            prop_assert!((1..=line_count).contains(&line), "line {} of {:?}", line, content);
        }
    }
}
