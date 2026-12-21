//! Builds a valid task, writes it, and expects to read the same task back.

#![no_main]

use arbitrary::{Arbitrary, Result, Unstructured};
use chrono::{DateTime, Utc};
use libfuzzer_sys::{Corpus, fuzz_target};
use pebble::models::{Priority, TaskFrontmatter, TaskNode, TaskStatus};
use pebble::parser::parse_task_file_detailed;
use serde_json::Value;
use std::path::{Path, PathBuf};

const KNOWN_FIELDS: &[&str] = &[
    "id",
    "title",
    "status",
    "priority",
    "created_at",
    "modified_at",
    "resolved_at",
    "needs",
    "tags",
];

#[derive(Debug, Arbitrary)]
struct Task {
    id: String,
    title: String,
    status: Status,
    priority: Option<u8>,
    created_at: Option<Date>,
    modified_at: Option<Date>,
    resolved_at: Option<Date>,
    needs: Vec<String>,
    tags: Vec<String>,
    extra: Vec<(String, Json)>,
    body: String,
}

#[derive(Debug, Arbitrary)]
enum Status {
    Todo,
    InProgress,
    Done,
    Canceled,
}

/// Any instant RFC 3339 can express, which means years 0 to 9999.
#[derive(Debug)]
struct Date(DateTime<Utc>);

impl<'a> Arbitrary<'a> for Date {
    fn arbitrary(u: &mut Unstructured<'a>) -> Result<Self> {
        let secs = u.int_in_range(-62_167_219_200..=253_402_300_799i64)?;
        let nanos = u.int_in_range(0..=999_999_999u32)?;
        DateTime::from_timestamp(secs, nanos)
            .map(Date)
            .ok_or(arbitrary::Error::IncorrectFormat)
    }
}

#[derive(Debug)]
struct Json(Value);

impl<'a> Arbitrary<'a> for Json {
    fn arbitrary(u: &mut Unstructured<'a>) -> Result<Self> {
        json(u, 4).map(Json)
    }
}

/// `depth` stays well under the parser's nesting limit of 32.
fn json(u: &mut Unstructured<'_>, depth: u32) -> Result<Value> {
    Ok(match u.int_in_range(0..=if depth == 0 { 5 } else { 7 })? {
        0 => Value::Null,
        1 => u.arbitrary::<bool>()?.into(),
        2 => u.arbitrary::<i64>()?.into(),
        3 => u.arbitrary::<u64>()?.into(),
        4 => u.arbitrary::<f64>()?.into(),
        5 => u.arbitrary::<String>()?.into(),
        6 => {
            let len = u.int_in_range(0..=4)?;
            (0..len)
                .map(|_| json(u, depth - 1))
                .collect::<Result<_>>()?
        }
        _ => {
            let len = u.int_in_range(0..=4)?;
            let entries = (0..len).map(|_| Ok((u.arbitrary()?, json(u, depth - 1)?)));
            Value::Object(entries.collect::<Result<_>>()?)
        }
    })
}

/// Returns `None` for a task Pebble would refuse to read.
fn build(task: Task) -> Option<TaskNode> {
    let blank = |s: &String| s.trim().is_empty();
    if blank(&task.id)
        || blank(&task.title)
        || task.needs.iter().chain(&task.tags).any(blank)
        || task
            .extra
            .iter()
            .any(|(k, _)| KNOWN_FIELDS.contains(&k.as_str()))
    {
        return None;
    }
    let frontmatter = TaskFrontmatter {
        id: task.id.trim().to_string(),
        title: task.title,
        status: match task.status {
            Status::Todo => TaskStatus::todo(),
            Status::InProgress => TaskStatus::in_progress(),
            Status::Done => TaskStatus::done(),
            Status::Canceled => TaskStatus::canceled(),
        },
        priority: task.priority.and_then(|p| Priority::new(p.into())),
        created_at: task.created_at.map(|d| d.0),
        modified_at: task.modified_at.map(|d| d.0),
        resolved_at: task.resolved_at.map(|d| d.0),
        needs: task.needs.into_iter().collect(),
        tags: task.tags.into_iter().collect(),
        extra: task.extra.into_iter().map(|(k, v)| (k, v.0)).collect(),
    };
    Some(TaskNode::new(PathBuf::from("t.md"), frontmatter, task.body))
}

fuzz_target!(|task: Task| -> Corpus {
    let Some(node) = build(task) else {
        return Corpus::Reject;
    };
    let disk = node.get_content_for_disk().expect("render");
    let back = parse_task_file_detailed(Path::new("t.md"), &disk)
        .unwrap_or_else(|err| panic!("could not reparse: {err}\n{disk:?}"));

    assert_eq!(back.frontmatter, node.frontmatter, "file: {disk:?}");
    assert_eq!(back.body, node.body, "file: {disk:?}");
    let again = back.get_content_for_disk().expect("render again");
    assert_eq!(again, disk, "a second write changed the file");
    Corpus::Keep
});
