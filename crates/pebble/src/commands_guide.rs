//! The workflow guide, and the key rules that it shares with `.pebble/AGENTS.md`.

use crate::cli_error::CliResult;
use crate::config::find_project_root;
use crate::output::stdout;
use crate::task_io::display_path_from;
use std::cmp::Ordering;
use std::fs;
use std::path::Path;

/// The rules that `init` writes to `.pebble/AGENTS.md`, ending with their revision marker.
///
/// Raise the revision when the meaning changes, so that `pebble guide` suggests an update to
/// projects that have the old text.
pub const KEY_RULES: &str = include_str!("commands_guide/rules.md");

const WORKFLOW: &str = include_str!("commands_guide/guide.md");

/// Prints the workflow guide. It needs no project, and reads no configuration.
///
/// # Errors
///
/// Returns [`crate::cli_error::CliError::Stdout`] if output cannot be written.
pub fn run_guide(current_dir: &Path, json: bool) -> CliResult<()> {
    let mut guide = format!("# Pebble workflow guide\n\n{KEY_RULES}\n{WORKFLOW}");
    if let Some(suggestion) = update_suggestion(current_dir) {
        guide.push('\n');
        guide.push_str(&suggestion);
    }

    if json {
        stdout().write_json(&serde_json::json!({ "guide": guide }))?;
    } else {
        write!(stdout(), "{guide}")?;
    }
    Ok(())
}

/// Returns a section that suggests an update, if the project's key rules are older or newer than
/// this binary's.
///
/// A missing or unreadable file gets no suggestion: the guide is still worth printing, and a
/// project may keep its rules elsewhere.
fn update_suggestion(current_dir: &Path) -> Option<String> {
    let path = find_project_root(current_dir)?.join(".pebble/AGENTS.md");
    let agents_md = fs::read(&path).ok()?;
    let project_revision = rules_revision(&String::from_utf8_lossy(&agents_md));
    let path = display_path_from(current_dir, &path);
    match project_revision.cmp(&rules_revision(KEY_RULES)) {
        Ordering::Less => Some(format!(
            "## Update this project's key rules

`{path}` has no key rules, or an older version of them. Suggest this update to the user: replace the old pebble instructions there with the \"Key rules\" section above, including the `pebble-guidance` line that ends it, and keep anything that is specific to the project.
"
        )),
        Ordering::Equal => None,
        Ordering::Greater => Some(format!(
            "## Update pebble

The key rules in `{path}` are newer than this version of pebble. Where the two disagree, follow `{path}`, not this guide. Suggest to the user that they update pebble.
"
        )),
    }
}

/// Reads the number from the first `<!-- pebble-guidance: N -->` marker.
fn rules_revision(text: &str) -> Option<u32> {
    let mut rest = text;
    loop {
        let (_, tail) = rest.split_once("<!--")?;
        let (comment, tail) = tail.split_once("-->")?;
        if let Some(revision) = comment.trim().strip_prefix("pebble-guidance:") {
            return revision.trim().parse().ok();
        }
        rest = tail;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_rules_have_a_revision() {
        assert!(rules_revision(KEY_RULES).is_some());
    }

    #[test]
    fn rules_revision_reads_the_first_marker() {
        for (text, expected) in [
            ("no marker", None),
            ("<!-- pebble-guidance: 7 -->", Some(7)),
            ("a\r\n<!--pebble-guidance:7-->\r\nb", Some(7)),
            ("<!-- pebble-guidance: x -->", None),
            ("<!-- pebble-guidance: 7", None),
            ("<!-- other --> <!-- pebble-guidance: 7 -->", Some(7)),
            (
                "<!-- pebble-guidance: 1 -->\n<!-- pebble-guidance: 2 -->",
                Some(1),
            ),
        ] {
            assert_eq!(rules_revision(text), expected, "{text:?}");
        }
    }

    #[test]
    fn rules_revision_skips_any_number_of_comments() {
        let text = "<!---->".repeat(100_000) + "<!-- pebble-guidance: 7 -->";
        assert_eq!(rules_revision(&text), Some(7));
    }

    #[test]
    fn this_repository_has_the_current_key_rules() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.pebble/AGENTS.md");
        let agents_md = fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("{} should be readable: {e}", path.display()));
        assert!(
            agents_md.contains(KEY_RULES),
            "copy rules.md into .pebble/AGENTS.md word for word, and raise its revision if the meaning changed"
        );
    }
}
