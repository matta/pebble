//! Property tests for reading and writing task files.
//!
//! An ordinary test checks one input that somebody wrote down. A property test states something
//! that should hold for every input, such as "a task reads back as it was written", and the
//! `proptest` crate tries it on 256 random ones. When an input fails, proptest keeps simplifying it
//! while it still fails, and reports the smallest version it found.
//!
//! # Reading the generators
//!
//! Most of this file describes how to make random inputs. A `Strategy<Value = T>` is a recipe for
//! random values of type `T`. Calling `text()` does not return a string, but a recipe that proptest
//! runs once per test case. Recipes are built from smaller ones:
//!
//! - `0..24` is any number in the range, and `any::<bool>()` is any value of the type.
//! - `Just(x)` is always `x`.
//! - `prop::sample::select(list)` picks one item from the list.
//! - `prop_oneof![4 => a, 1 => b]` uses recipe `a` four times as often as recipe `b`. Without the
//!   numbers, each is equally likely.
//! - `prop::option::of(a)` is sometimes `None`, and `prop::collection::vec(a, 0..3)` is up to two
//!   values from `a`.
//! - A tuple of recipes, `(a, b)`, makes a tuple of values.
//! - `a.prop_map(f)` makes a value from `a`, then passes it through the ordinary function `f`.
//!
//! The tests are at the bottom. `x in recipe` in a test's arguments means "run this for many random
//! `x`". `prop_assert!` is `assert!` for use inside them, and `prop_assume!` skips an input that
//! the test does not apply to.
//!
//! # Running
//!
//! When one fails, proptest saves the seed under `proptest-regressions/`. Commit that file with the
//! fix. Set `PROPTEST_CASES` to search for longer than the default 256 cases, and raise
//! `PROPTEST_MAX_GLOBAL_REJECTS` (default 1024) to match, since some generated files do not parse.

use super::super::*;
use proptest::prelude::*;
use serde_json::Value;
use std::path::{Path, PathBuf};

/// Text that has meaning to YAML, Markdown fences or line splitting.
///
/// Purely random characters would almost never spell `---` or `: `, so most generated text is made
/// by joining pieces from this list.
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

/// One to six [`FRAGMENTS`] joined together, such as `"- null\n---"`.
fn fragments() -> impl Strategy<Value = String> {
    prop::collection::vec(prop::sample::select(FRAGMENTS), 1..7).prop_map(|parts| parts.concat())
}

/// Usually [`fragments`], and sometimes completely random characters.
fn text() -> impl Strategy<Value = String> {
    prop_oneof![4 => fragments(), 1 => any::<String>()]
}

/// [`text`] for fields that Pebble requires to have content. Blank results are thrown away.
fn nonblank_text() -> impl Strategy<Value = String> {
    text().prop_filter("blank", |s| !s.trim().is_empty())
}

/// Any JSON value, for frontmatter fields Pebble does not know, such as `{"~": [null, "---"]}`.
fn json_value() -> impl Strategy<Value = Value> {
    // A value with nothing inside it. Strings are the likeliest, being the hardest to write as
    // YAML.
    let leaf = prop_oneof![
        1 => Just(Value::Null),
        1 => any::<bool>().prop_map(Value::from),
        1 => any::<i64>().prop_map(Value::from),
        1 => any::<u64>().prop_map(Value::from),
        1 => any::<f64>().prop_map(Value::from),
        5 => text().prop_map(Value::from),
    ];
    // Nest those in arrays and objects: up to 3 deep, around 12 values in all, about 4 per
    // container.
    leaf.prop_recursive(3, 12, 4, |inner| {
        prop_oneof![
            prop::collection::vec(inner.clone(), 0..4).prop_map(Value::from),
            prop::collection::vec((text(), inner), 0..4)
                .prop_map(|entries| Value::Object(entries.into_iter().collect())),
        ]
    })
}

/// No date, or any instant in years 0 to 9999, the range RFC 3339 can write.
fn datetime() -> impl Strategy<Value = Option<DateTime<Utc>>> {
    // In seconds from 1970.
    const YEAR_0: i64 = -62_167_219_200;
    const YEAR_10000: i64 = 253_402_300_800;
    prop::option::of((YEAR_0..YEAR_10000, 0..1_000_000_000u32))
        .prop_map(|parts| parts.and_then(|(secs, nanos)| DateTime::from_timestamp(secs, nanos)))
}

/// Frontmatter that Pebble should accept, with awkward text in every field that allows it.
///
/// The tuple has one recipe per field, and `prop_map` assembles the results into the struct.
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
        prop::collection::btree_set(nonblank_text(), 0..3),
        prop::collection::btree_set(nonblank_text(), 0..3),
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

/// The text of a timestamp as a person or another tool might write it: any date, any time and any
/// UTC offset, such as `0417-11-05T08:42:00-03:30`.
///
/// Pebble converts to UTC on reading, so this differs from [`datetime`], which starts out in UTC.
fn handwritten_timestamp() -> impl Strategy<Value = String> {
    // Days stop at 28 so that every month has them.
    let date = (0..=9999, 1..=12, 1..=28)
        .prop_map(|(year, month, day)| format!("{year:04}-{month:02}-{day:02}"));
    let time = (0..24, 0..60, 0..60)
        .prop_map(|(hour, minute, second)| format!("{hour:02}:{minute:02}:{second:02}"));
    // `Z` means UTC. Otherwise, a sign with hours and minutes.
    let offset = prop_oneof![
        Just("Z".to_string()),
        (prop::sample::select(vec!['+', '-']), 0..24, 0..60)
            .prop_map(|(sign, hours, minutes)| format!("{sign}{hours:02}:{minutes:02}")),
    ];
    (date, time, offset).prop_map(|(date, time, offset)| format!("{date}T{time}{offset}"))
}

/// A YAML value as a person or another tool might write it, starting after `key:`.
///
/// The value may not be valid YAML, in which case the test skips the file.
fn handwritten_value() -> impl Strategy<Value = String> {
    let block_header = prop::sample::select(vec!["|", "|-", "|+", ">", ">-", ">+"]);
    prop_oneof![
        // A block scalar: ` |-`, then the text on indented lines below it.
        3 => (block_header, text()).prop_map(|(header, text)| {
            let lines: Vec<String> = text.split('\n').map(|line| format!("  {line}")).collect();
            format!(" {header}\n  x\n{}", lines.join("\n"))
        }),
        // JSON, which is also YAML, such as ` [1, "a"]`.
        2 => json_value().prop_map(|value| format!(" {value}")),
        // Unquoted text on one line, such as ` word #`.
        1 => fragments().prop_map(|text| format!(" {}", text.replace(['\n', '\r'], " "))),
        // No value, only a comment.
        1 => Just(" # comment".to_string()),
    ]
}

/// A task file in a style Pebble would not write itself. Most parse, but not all. For example:
///
/// ```text
/// ---
/// status: todo
/// x0: |+
///   x
///   ...
/// id: p-1
/// created_at: 0417-11-05T08:42:00-03:30
/// title: t
/// ---
/// any text
/// ```
fn handwritten_file() -> impl Strategy<Value = String> {
    // Pebble allows spaces and tabs after the dashes.
    let fence = || prop::sample::select(vec!["---", "--- ", "---\t"]);
    let date = prop::option::of(handwritten_timestamp());
    // The required fields, up to two unknown ones and perhaps a date, in random order. Order
    // matters, because the last field sits against the closing fence.
    let fields = (prop::collection::vec(handwritten_value(), 0..3), date)
        .prop_map(|(values, date)| {
            let extra = values
                .iter()
                .enumerate()
                .map(|(i, v)| format!("x{i}:{v}\n"));
            ["id: p-1\n", "title: t\n", "status: todo\n"]
                .map(str::to_string)
                .into_iter()
                .chain(extra)
                .chain(date.map(|date| format!("created_at: {date}\n")))
                .collect::<Vec<String>>()
        })
        .prop_shuffle();
    // The file may end right at the closing fence, without even a newline.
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
    /// Task to file to task: whatever Pebble writes, it can read back.
    #[test]
    fn written_task_reads_back_unchanged(fm in valid_frontmatter(), body in text()) {
        let node = TaskNode::new(PathBuf::from("t.md"), fm, &body);
        let disk = render(&node)?;
        let back = reparse(&disk)?;

        prop_assert_eq!(&back.frontmatter, &node.frontmatter, "file: {:?}", disk);
        prop_assert_eq!(&back.body, &node.body, "file: {:?}", disk);
        prop_assert_eq!(back.body.trim(), body.trim(), "file: {:?}", disk);
        prop_assert_eq!(render(&back)?, disk, "a second write changed the file");
    }

    /// File to task to file: rewriting someone else's file changes neither its meaning nor its
    /// body.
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

    /// A reported line number is one the reader can go to.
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
