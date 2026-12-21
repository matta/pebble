//! Typed domain value wrappers parsed at the CLI boundary.

use crate::models::{is_valid_tag, suggest_tag};
use std::fmt;
use std::str::FromStr;

/// Field by which `pebble list --sort` orders tasks.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ListSortField {
    /// Order by task priority (unset priorities sort last).
    Priority,
    /// Order by transitive blocking count.
    Blocking,
    /// Order by creation timestamp.
    CreatedAt,
    /// Order by last-modified timestamp (falling back to creation timestamp).
    ModifiedAt,
    /// Order by canonical lifecycle status (`todo`, `in_progress`, `done`, `canceled`).
    Status,
    /// Order lexicographically by title.
    Title,
}

/// Parsed `--sort` specification (`<field>` or `-<field>`).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct SortSpec {
    /// Field to sort by.
    pub field: ListSortField,
    /// Whether to reverse the field's natural sort order.
    pub descending: bool,
}

impl FromStr for SortSpec {
    type Err = &'static str;

    fn from_str(raw: &str) -> Result<Self, Self::Err> {
        let (descending, field_str) = match raw.strip_prefix('-') {
            Some(stripped) => (true, stripped),
            None => (false, raw),
        };

        let field = match field_str {
            "priority" => ListSortField::Priority,
            "blocking" => ListSortField::Blocking,
            "created_at" => ListSortField::CreatedAt,
            "modified_at" => ListSortField::ModifiedAt,
            "status" => ListSortField::Status,
            "title" => ListSortField::Title,
            _ => {
                return Err(
                    "Invalid sort field; valid fields: priority, blocking, created_at, modified_at, status, title (prefix with '-' for descending)",
                );
            }
        };

        Ok(Self { field, descending })
    }
}

/// A string guaranteed to contain at least one non-whitespace character, kept untrimmed.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NonBlank(String);

impl NonBlank {
    /// Returns the inner string slice.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Consumes this wrapper and returns the inner `String`.
    pub fn into_inner(self) -> String {
        self.0
    }
}

impl AsRef<str> for NonBlank {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for NonBlank {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<NonBlank> for String {
    fn from(value: NonBlank) -> Self {
        value.0
    }
}

impl TryFrom<String> for NonBlank {
    type Error = &'static str;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        if value.trim().is_empty() {
            Err("must not be blank")
        } else {
            Ok(Self(value))
        }
    }
}

impl FromStr for NonBlank {
    type Err = &'static str;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        if value.trim().is_empty() {
            Err("must not be blank")
        } else {
            Ok(Self(value.to_string()))
        }
    }
}

/// A validated tag: lowercase ASCII letters and digits joined by single hyphens.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ValidTag(String);

impl ValidTag {
    /// Returns the validated tag as a string slice.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Consumes this wrapper and returns the inner `String`.
    pub fn into_inner(self) -> String {
        self.0
    }
}

impl AsRef<str> for ValidTag {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ValidTag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<ValidTag> for String {
    fn from(tag: ValidTag) -> Self {
        tag.0
    }
}

impl FromStr for ValidTag {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        if value.trim().is_empty() {
            return Err("must not be blank".to_string());
        }
        if is_valid_tag(value) {
            return Ok(Self(value.to_string()));
        }
        match suggest_tag(value) {
            Some(suggested) => Err(format!(
                "must be lowercase letters and digits joined by single hyphens (try '{suggested}')"
            )),
            None => {
                Err("must be lowercase letters and digits joined by single hyphens".to_string())
            }
        }
    }
}

/// Body text supplied via `--body` or `--append-body`: either inline text or standard input (`-`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BodyArg {
    /// Non-blank body text supplied directly on the command line.
    Inline(NonBlank),
    /// Read body text from standard input (parsed from `-`).
    Stdin,
}

impl FromStr for BodyArg {
    type Err = &'static str;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        if value == "-" {
            Ok(Self::Stdin)
        } else {
            NonBlank::from_str(value).map(Self::Inline)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sort_spec_parses_all_fields_ascending_and_descending() {
        let cases = [
            ("priority", ListSortField::Priority),
            ("blocking", ListSortField::Blocking),
            ("created_at", ListSortField::CreatedAt),
            ("modified_at", ListSortField::ModifiedAt),
            ("status", ListSortField::Status),
            ("title", ListSortField::Title),
        ];

        for (name, field) in cases {
            assert_eq!(
                SortSpec::from_str(name),
                Ok(SortSpec {
                    field,
                    descending: false,
                }),
                "ascending {name}"
            );
            assert_eq!(
                SortSpec::from_str(&format!("-{name}")),
                Ok(SortSpec {
                    field,
                    descending: true,
                }),
                "descending -{name}"
            );
        }
    }

    #[test]
    fn sort_spec_rejects_invalid_values() {
        for invalid in ["", "-", "--title", "not-a-field", "TITLE", "title "] {
            let err = SortSpec::from_str(invalid).err();
            assert!(
                err.is_some_and(|msg| msg.contains("Invalid sort field")),
                "expected invalid sort field error for {invalid:?}, got {err:?}"
            );
        }
    }

    #[test]
    fn non_blank_rejects_empty_and_whitespace_only_strings() {
        for blank in ["", " ", "  \t\n", "\u{a0}\u{3000}"] {
            assert_eq!(NonBlank::from_str(blank), Err("must not be blank"));
            assert_eq!(
                NonBlank::try_from(blank.to_string()),
                Err("must not be blank")
            );
        }
    }

    #[test]
    fn non_blank_preserves_surrounding_whitespace_untrimmed() {
        let Ok(parsed) = NonBlank::from_str("  Title  ") else {
            panic!("non-blank value should parse");
        };
        assert_eq!(parsed.as_str(), "  Title  ");
        assert_eq!(parsed.to_string(), "  Title  ");
        assert_eq!(parsed.as_ref(), "  Title  ");
        assert_eq!(String::from(parsed.clone()), "  Title  ");
        assert_eq!(parsed.into_inner(), "  Title  ");

        let Ok(from_owned) = NonBlank::try_from("  Owned  ".to_string()) else {
            panic!("owned non-blank value should convert");
        };
        assert_eq!(from_owned.as_str(), "  Owned  ");
    }

    #[test]
    fn valid_tag_accepts_valid_tags() {
        for raw in ["backend", "agent-ux", "rfc006", "2026", "a-1-b"] {
            let Ok(tag) = ValidTag::from_str(raw) else {
                panic!("valid tag {raw:?} should parse");
            };
            assert_eq!(tag.as_str(), raw);
            assert_eq!(tag.to_string(), raw);
            assert_eq!(tag.as_ref(), raw);
            assert_eq!(String::from(tag.clone()), raw);
            assert_eq!(tag.into_inner(), raw);
        }
    }

    #[test]
    fn valid_tag_rejects_blank_and_malformed_tags_with_suggestions() {
        for blank in ["", "  ", "\t\n"] {
            assert_eq!(
                ValidTag::from_str(blank),
                Err("must not be blank".to_string())
            );
        }

        assert_eq!(
            ValidTag::from_str("Agent UX"),
            Err(
                "must be lowercase letters and digits joined by single hyphens (try 'agent-ux')"
                    .to_string()
            )
        );
        assert_eq!(
            ValidTag::from_str("self_hosted"),
            Err(
                "must be lowercase letters and digits joined by single hyphens (try 'self-hosted')"
                    .to_string()
            )
        );
        assert_eq!(
            ValidTag::from_str("!!!"),
            Err("must be lowercase letters and digits joined by single hyphens".to_string())
        );
    }

    #[test]
    fn body_arg_parses_dash_as_stdin_and_other_non_blank_as_inline() {
        assert_eq!(BodyArg::from_str("-"), Ok(BodyArg::Stdin));

        let Ok(spaced_dash) = BodyArg::from_str(" - ") else {
            panic!("spaced dash should parse as inline text");
        };
        assert_eq!(spaced_dash, BodyArg::Inline(NonBlank(" - ".to_string())));

        let Ok(inline) = BodyArg::from_str("Some body text") else {
            panic!("non-blank body should parse");
        };
        assert_eq!(
            inline,
            BodyArg::Inline(NonBlank("Some body text".to_string()))
        );

        for blank in ["", "   ", "\t\n"] {
            assert_eq!(BodyArg::from_str(blank), Err("must not be blank"));
        }
    }
}
