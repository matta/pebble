//! The workflow guide, and the key rules that it shares with `.pebble/AGENTS.md`.

use crate::commands::emit_json;
use crate::config::find_project_root;
use crate::task_io::display_path_from;
use color_eyre::eyre::Result;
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
/// Returns an error if JSON output cannot be written.
pub fn run_guide(current_dir: &Path, json: bool) -> Result<()> {
    let mut guide = format!("# Pebble workflow guide\n\n{KEY_RULES}\n{WORKFLOW}");
    if let Some(suggestion) = update_suggestion(current_dir) {
        guide.push('\n');
        guide.push_str(&suggestion);
    }

    if json {
        emit_json(&serde_json::json!({ "guide": guide }))
    } else {
        print!("{guide}");
        Ok(())
    }
}

/// Returns a section that suggests updating `.pebble/AGENTS.md`, if its key rules are outdated.
///
/// A missing or unreadable file gets no suggestion: the guide is still worth printing, and a
/// project may keep its rules elsewhere.
fn update_suggestion(current_dir: &Path) -> Option<String> {
    let path = find_project_root(current_dir)?.join(".pebble/AGENTS.md");
    let agents_md = fs::read(&path).ok()?;
    if !is_outdated(&String::from_utf8_lossy(&agents_md)) {
        return None;
    }
    let path = display_path_from(current_dir, &path);
    Some(format!(
        "## Update this project's key rules

`{path}` has no key rules, or an older version of them. Suggest this update to the user: replace the old pebble instructions there with the \"Key rules\" section above, including the `pebble-guidance` line that ends it, and keep anything that is specific to the project.
"
    ))
}

fn is_outdated(agents_md: &str) -> bool {
    rules_revision(agents_md) < rules_revision(KEY_RULES)
}

/// Reads the number from the first `<!-- pebble-guidance: N -->` marker.
fn rules_revision(text: &str) -> Option<u32> {
    let (_, rest) = text.split_once("<!--")?;
    let (comment, rest) = rest.split_once("-->")?;
    match comment.trim().strip_prefix("pebble-guidance:") {
        Some(revision) => revision.trim().parse().ok(),
        None => rules_revision(rest),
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
    fn rules_from_a_newer_pebble_are_not_outdated() {
        assert!(!is_outdated("<!-- pebble-guidance: 4000000000 -->"));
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
