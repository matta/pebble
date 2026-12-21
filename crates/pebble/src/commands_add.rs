use crate::cli::{BodyArg, NonBlank, ValidTag};
use crate::cli_error::{CliError, CliResult};
use crate::commands::{
    RunContext, TaskObject, edit_blocked_tasks, resolve_body_arg, validate_task_references,
};
use crate::config::{Config, validate_issue_prefix};
use crate::graph::TaskGraph;
use crate::models::{Priority, TaskFrontmatter, TaskNode, TaskStatus};
use crate::output::{one_line, stderr, stdout};
use crate::task_io::{active_dir, current_task_time, display_path_from};
use crate::task_write::{TaskEdit, apply};
use eyre::Report;
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

const ID_ALPHABET: &[char] = &[
    '0', '1', '2', '3', '4', '5', '6', '7', '8', '9', 'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', 'i',
    'j', 'k', 'l', 'm', 'n', 'o', 'p', 'q', 'r', 's', 't', 'u', 'v', 'w', 'x', 'y', 'z',
];
const MAX_SLUG_LEN: usize = 80;

fn required_random_id_length(n: usize) -> usize {
    if n == 0 {
        return 8;
    }
    let n_f: f64 = n as f64;
    let target_prob: f64 = 1e-12;
    let alphabet_size: f64 = 36.0;
    let l: f64 = ((n_f * n_f) / (2.0 * target_prob)).ln() / alphabet_size.ln();
    l.ceil().max(8.0) as usize
}

fn is_windows_reserved_name(slug: &str) -> bool {
    matches!(slug, "con" | "prn" | "aux" | "nul")
        || matches!(
            slug.as_bytes(),
            [b'c', b'o', b'm', b'0'..=b'9'] | [b'l', b'p', b't', b'0'..=b'9']
        )
}

pub fn slugify(s: &str) -> String {
    let transliterated = deunicode::deunicode(s);
    let mut slug = String::with_capacity(transliterated.len());
    let mut last_was_dash = false;

    for c in transliterated.chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
            last_was_dash = false;
        } else if c == '_' {
            slug.push('_');
            last_was_dash = false;
        } else if !last_was_dash && !slug.is_empty() {
            slug.push('-');
            last_was_dash = true;
        }
    }

    slug.truncate(slug.trim_end_matches('-').len());
    if slug.len() > MAX_SLUG_LEN {
        slug.truncate(MAX_SLUG_LEN);
        slug.truncate(slug.trim_end_matches('-').len());
    }
    if slug.is_empty() {
        "task".to_string()
    } else if is_windows_reserved_name(&slug) {
        format!("{slug}-task")
    } else {
        slug
    }
}

/// Input parameters for creating a new task via [`run_add`].
pub struct RunAddInput {
    /// Task title.
    pub title: NonBlank,
    /// Optional initial status (defaults to `todo`).
    pub status: Option<TaskStatus>,
    /// Optional task priority (`0..=99`).
    pub priority: Option<Priority>,
    /// Optional initial body content (inline or read from stdin).
    pub body: Option<BodyArg>,
    /// Prerequisite task IDs to add to the new task.
    pub needs: Vec<NonBlank>,
    /// Validated tags to attach to the new task.
    pub tags: Vec<ValidTag>,
    /// Task IDs that should depend on the newly created task.
    pub blocks: Vec<NonBlank>,
}

/// Returns a new task in `active/` with a generated ID, for the caller to fill in and write.
///
/// `task_count` is the number of tasks there are already, which sets the length of the ID.
pub(crate) fn new_task(
    tasks_dir: &Path,
    config: &Config,
    task_count: usize,
    title: &str,
    status: TaskStatus,
) -> TaskNode {
    let suffix = nanoid::nanoid!(required_random_id_length(task_count), ID_ALPHABET);
    let created_at = current_task_time();
    let frontmatter = TaskFrontmatter {
        id: format!("{}-{suffix}", config.issue_prefix),
        title: title.to_string(),
        status,
        priority: None,
        created_at: Some(created_at),
        modified_at: None,
        resolved_at: status.is_closed().then_some(created_at),
        needs: Vec::new(),
        tags: Vec::new(),
        extra: BTreeMap::new(),
    };
    let path = active_dir(tasks_dir).join(format!("{}.md", slugify(title)));
    TaskNode::new(path, frontmatter, String::new())
}

/// Creates a task in `active/`, and adds it to the `needs` of each task in `input.blocks`.
///
/// # Errors
///
/// Returns [`CliError::Usage`] if text read from stdin is blank, [`CliError::NotFound`] if a task in
/// `input.blocks` doesn't exist, and [`CliError::Runtime`] if stdin or the tasks can't be read, the
/// configured issue prefix is invalid, or a file can't be written.
pub fn run_add(ctx: &RunContext, input: RunAddInput) -> CliResult<()> {
    validate_issue_prefix(&ctx.config.issue_prefix)
        .map_err(Report::new)
        .map_err(CliError::runtime)?;
    let RunAddInput {
        title,
        status,
        priority,
        body,
        needs,
        tags,
        blocks,
    } = input;
    let body = body
        .map(|arg| resolve_body_arg(arg, "--body"))
        .transpose()?;
    let mut graph = TaskGraph::load_from_dir(ctx.tasks_dir()).map_err(CliError::runtime)?;
    let deduped_blocks = validate_task_references(&graph, blocks, "--blocks")?;

    let mut node = new_task(
        ctx.tasks_dir(),
        &ctx.config,
        graph.nodes.len(),
        title.as_str(),
        status.unwrap_or(TaskStatus::todo()),
    );
    node.frontmatter.priority = priority;
    node.frontmatter.needs = needs.into_iter().map(NonBlank::into_inner).collect();
    let mut seen_tags = HashSet::new();
    node.frontmatter.tags = tags
        .into_iter()
        .map(ValidTag::into_inner)
        .filter(|tag| seen_tags.insert(tag.clone()))
        .collect();
    node.set_body(body.as_ref().map_or("", NonBlank::as_str));
    let new_id = node.frontmatter.id.clone();
    let mut edits = vec![TaskEdit::Create { node }];
    edits.extend(edit_blocked_tasks(
        &mut graph.nodes,
        &new_id,
        &deduped_blocks,
        &[],
    ));
    let updated_graph = graph.with_written(apply(edits).map_err(CliError::runtime)?);
    let node = &updated_graph.nodes[&new_id];

    if ctx.json {
        stdout().write_json(&TaskObject::from_node(
            node,
            &updated_graph,
            &ctx.current_dir,
        ))?;
    } else {
        let path = display_path_from(&ctx.current_dir, &node.path);
        writeln!(
            stderr(),
            "Created task {} at {}",
            one_line(&new_id),
            one_line(path)
        );
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::slugify;

    #[test]
    fn test_slugify_basic() {
        assert_eq!(slugify("Implement Task Node"), "implement-task-node");
        assert_eq!(slugify("  Lots   of  Spaces  "), "lots-of-spaces");
        assert_eq!(
            slugify("Punctuation! (is) removed?"),
            "punctuation-is-removed"
        );
        assert_eq!(slugify("Already-Slugified"), "already-slugified");
    }

    #[test]
    fn test_slugify_mixed_separators() {
        assert_eq!(
            slugify("mix_of_dashes-and_underscores"),
            "mix_of_dashes-and_underscores"
        );
        assert_eq!(slugify("---Trim-Repeating---"), "trim-repeating");
        assert_eq!(slugify("123-Numbers-456"), "123-numbers-456");
    }

    #[test]
    fn test_slugify_empty_fallback() {
        assert_eq!(slugify(""), "task");
        assert_eq!(slugify("!!!"), "task");
    }

    #[test]
    fn test_slugify_reserved_chars() {
        // Strict character set tests (reserved characters become delimiters)
        assert_eq!(slugify("Windows: < > : \" / \\ | ? *"), "windows");
        assert_eq!(slugify("macOS: / and :"), "macos-and");
        assert_eq!(slugify("Linux/Unix: \0 and /"), "linux-unix-and");
    }

    #[test]
    fn test_slugify_transliterates_non_ascii() {
        assert_eq!(slugify("café"), "cafe");
        assert_eq!(slugify("über cool"), "uber-cool");
        assert_eq!(slugify("naïve approach"), "naive-approach");
        assert_eq!(slugify("résumé"), "resume");
        assert_eq!(slugify("Æneid"), "aeneid");
        assert_eq!(slugify("日本語テスト"), "ri-ben-yu-tesuto");
    }

    #[test]
    fn test_slugify_strips_newlines_from_transliteration() {
        // U+2028 LINE SEPARATOR transliterates to "\n"
        assert_eq!(slugify("before\u{2028}after"), "before-after");
        // U+2029 PARAGRAPH SEPARATOR transliterates to "\n\n"
        assert_eq!(slugify("before\u{2029}after"), "before-after");
        // Multiple separators should not produce consecutive dashes
        assert_eq!(slugify("a\u{2028}\u{2029}b"), "a-b");
    }

    #[test]
    fn test_slugify_handles_unknown_characters() {
        // U+0378 is unknown to deunicode, producing "[?]"
        assert_eq!(slugify("test\u{0378}value"), "test-value");
        // Only unknown characters should fall back to "task"
        assert_eq!(slugify("\u{0378}\u{0379}"), "task");
    }

    #[test]
    fn test_slugify_handles_empty_transliterations() {
        // Control characters pass through deunicode as-is; slugify treats
        // them as non-alphanumeric separators.
        assert_eq!(slugify("\u{0001}hello"), "hello");
        assert_eq!(slugify("hello\u{0002}world"), "hello-world");
        // BOM (U+FEFF) and soft hyphen (U+00AD) transliterate to empty
        assert_eq!(slugify("\u{FEFF}hello"), "hello");
        assert_eq!(slugify("soft\u{00AD}hyphen"), "softhyphen");
    }

    #[test]
    fn test_slugify_handles_multi_char_transliterations() {
        // "北" transliterates to "Bei " (with trailing space)
        assert_eq!(slugify("北"), "bei");
        // "Ж" transliterates to "Zh"
        assert_eq!(slugify("Ж"), "zh");
        // Mixed multi-char transliterations
        assert_eq!(slugify("Жизнь"), "zhizn");
    }

    #[test]
    fn test_slugify_never_produces_unsafe_filenames() {
        let edge_cases = [
            "\u{2028}\u{2029}", // only newline producers
            "\u{0378}\u{0379}", // only unknowns
            "\u{0001}\u{0002}", // only empty transliterations
            "\u{200B}\u{FEFF}", // zero-width space + BOM
        ];
        for input in &edge_cases {
            let slug = slugify(input);
            assert!(!slug.is_empty(), "slug must never be empty for {input:?}");
            assert!(
                !slug.contains('\n'),
                "slug must never contain newline for {input:?}"
            );
            assert!(
                !slug.contains('/'),
                "slug must never contain slash for {input:?}"
            );
            assert!(
                !slug.contains('\0'),
                "slug must never contain null for {input:?}"
            );
            assert!(
                slug.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'),
                "slug contains unexpected char for {input:?}: {slug:?}"
            );
        }
    }

    #[test]
    fn test_slugify_avoids_windows_reserved_names() {
        for (input, expected) in [
            ("CON", "con-task"),
            ("con", "con-task"),
            ("  CON!  ", "con-task"),
            ("PRN", "prn-task"),
            ("AUX", "aux-task"),
            ("nul", "nul-task"),
            ("NUL", "nul-task"),
            ("COM0", "com0-task"),
            ("com1", "com1-task"),
            ("COM9", "com9-task"),
            ("LPT0", "lpt0-task"),
            ("lpt1", "lpt1-task"),
            ("LPT9.", "lpt9-task"),
            ("COM¹", "com1-task"),
        ] {
            assert_eq!(slugify(input), expected, "input={input:?}");
        }

        // Non-reserved names must remain untouched.
        for (input, expected) in [
            ("CON artist", "con-artist"),
            ("com10", "com10"),
            ("lpt10", "lpt10"),
            ("console", "console"),
            ("nullable", "nullable"),
            ("con.txt", "con-txt"),
            ("my-nul", "my-nul"),
        ] {
            assert_eq!(slugify(input), expected, "input={input:?}");
        }
    }
}
