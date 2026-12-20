---
id: pebl-24e4udrr5m
title: Define what constitutes a valid tag
status: done
created_at: 2026-12-19T00:35:17.046656+00:00
modified_at: 2026-12-19T23:32:32.949770+00:00
resolved_at: 2026-12-19T23:32:32.949760+00:00
tags:
  - design
---

Pebble accepts any non-blank text as a tag, so `Agent UX`, `agent_ux` and `agent-ux` are three different tags. Decide what counts as a valid tag, based on how popular Markdown-based systems handle tags.

## Decisions

Made by the user on 2026-12-18:

- Don't invent a rule. Analyze the prior art first, then decide.

Made by the user on 2026-12-19, after the survey below:

- A tag is lowercase ASCII letters and digits, in words joined by single hyphens. Underscores, `/` namespaces and Obsidian's wider rule were the alternatives.
- `pebble check` reports a bad tag in a file and exits non-zero. Other commands still read the task.
- `add --tag "Agent UX"` fails and suggests `agent-ux`, instead of storing `agent-ux`.

The rule is specified in `docs/schema.md`. `pebl-n4rgzy0laoc` implements it.

## Recommendation

A tag is lowercase ASCII letters and digits, in words joined by single hyphens: `agent-ux`, `rfc006`, `2026`.

- This is the rule GitHub documents for repository topics and Stack Overflow for its tags. The only part that goes further is refusing a leading, trailing or doubled hyphen.
- Each tag then has one spelling. `Agent UX` and `agent_ux` are invalid, so nothing has to treat different spellings as equal, and `--tag` stays an exact match.
- The systems that accept several spellings have to fold them together, and that folding is what their users report bugs about (see below).
- Leave out `/` namespaces, non-ASCII letters and a length limit. No task needs them. Allowing more later breaks nobody, but forbidding more later does.

How it would behave:

- `pebble add "x" --tag "Agent UX"` is a usage error (exit code 2) that suggests `agent-ux`, and writes nothing. `update --add-tag` does the same.
- `pebble check` reports a bad tag in a file and exits non-zero, as it does for unknown keys. Other commands still read the task. If the parser rejected it instead, as it does for blank tags, one `self_hosted` would make every command fail, including the `update` that would fix it.
- `list --tag` and `update --remove-tag` accept any text, so that bad tags can be found and removed.

### Existing tags it rejects

Of the 21 distinct tags on this repository's 91 tasks, two: `self_hosted` (28 tasks) and `review_followup` (14 tasks). They are on 28 tasks in all, every one closed. Both become valid by replacing `_` with `-`.

## Survey

Read on 2026-12-19, from each project's own documentation unless noted.

| System | Characters | Case | Spaces | Hierarchy | In frontmatter |
|---|---|---|---|---|---|
| [Obsidian](https://github.com/obsidianmd/obsidian-help/blob/master/en/Editing%20and%20formatting/Tags.md) | Letters, digits, `_`, `-`, `/`, Unicode and emoji; not only digits | Insensitive; shows the first spelling created | No | `/` | YAML list |
| [Logseq](https://github.com/logseq/docs/blob/master/pages/Properties.md) | Tags are page references; its tags page is an unfinished stub | Page names insensitive, per forum users | Yes, as `#[[two words]]` | `/` in page names | `tags:: a, b`, not YAML |
| [Hugo](https://github.com/gohugoio/hugoDocs/blob/master/content/en/content-management/taxonomies.md) | Any, but advises letters, digits, spaces and `_-#+.@~` | Insensitive | Yes; same as `-` | None | YAML list |
| [Jekyll](https://jekyllrb.com/docs/posts/) | No stated limit | No folding stated | Yes in a list; a plain string is split at spaces | None | List or string |
| [Material for MkDocs](https://github.com/squidfunk/mkdocs-material/blob/master/docs/plugins/tags.md) | Any, or only those in `tags_allowed` | Compared case-sensitively by default | Not stated | `/`, opt-in | YAML list |
| [Docusaurus](https://github.com/facebook/docusaurus/blob/main/packages/docusaurus-utils-validation/src/validationSchemas.ts) (source) | Any string, or keys from a tags file | Not checked | Not checked | Not checked | YAML list of strings |
| [Foam](https://github.com/foambubble/foam/blob/main/docs/user/features/tags.md) | Not stated | Not stated | Not stated | `/` | YAML list |
| [Org mode](https://orgmode.org/manual/Tags.html) | Letters, digits, `_@#%` | Not stated | No | Separate feature | Not YAML |
| [Taskwarrior](https://taskwarrior.org/docs/tags/) | Anything but whitespace; some first characters barred | All capitals reserved | No | None | Not YAML |
| [GitHub topics](https://docs.github.com/en/repositories/managing-your-repositorys-settings-and-features/customizing-your-repository/classifying-your-repository-with-topics) | Lowercase letters, digits, `-`; 50 characters at most | Lowercase only | No | None | None |
| GitHub labels | Free text | Insensitive: the API returns `bug` when asked for `BUG` (tried) | Yes | None | None |
| [Stack Overflow](https://stackoverflow.com/help/tagging) | Asks for lowercase, with `-` for spaces | Lowercase | No | None | None |

Obsidian, GitHub topics and Stack Overflow are the ones that tell people how to write a tag. All three allow hyphens and forbid spaces.

### What users complain about

- **Two spellings of one tag.** Hugo treats `Tag A`, `tag a` and `tag-a` as one tag, but its docs say the title it shows may change between builds. A non-breaking space [still made a duplicate](https://discourse.gohugo.io/t/tag-normalization-for-0-123/48446) that lost a page.
- **Case folding that isn't applied everywhere.** Obsidian's Bases [matched case-sensitively](https://forum.obsidian.md/t/file-tags-are-case-sensitive-in-bases-but-non-case-sensitive-everywhere-else/105862) when the rest of the app didn't.
- **Rules that aren't enforced in frontmatter.** Obsidian [accepted characters in YAML](https://forum.obsidian.md/t/forbidden-tag-characters-are-allowed-in-properties/64962) that its inline tags forbid.
- **Spaces.** People ask for them in [Obsidian](https://forum.obsidian.md/t/a-request-and-proposal-for-multi-word-tags/1120), [Logseq](https://discuss.logseq.com/t/enable-tags-including-blanks-as-in-tag-with-blanks/92) and [Discourse](https://meta.discourse.org/t/missing-feature-multi-word-and-case-sensitive-tags/76090). The usual workaround is a hyphen. Discourse refuses by design. This is the main cost of the recommendation.
- **Slashes.** A Hugo user who wrote `Here/There` for hierarchy [got it listed twice](https://discourse.gohugo.io/t/duplicate-pages-in-taxonomy-when-used-with-slashes/28809).

### Pebble today

- `--tag " x "` is stored with its spaces, and `add --tag dup --tag dup` stores `dup` twice.
- Unquoted `2026` and `true` in a tag list load without complaint.

## Checklist

- [x] Survey tagging in popular Markdown-based systems, such as Obsidian, Logseq and static site generators, from their own documentation. GitHub labels and topics are useful comparisons.
- [x] For each, record the allowed characters, case handling, whitespace, namespaces, length limits, normalization, and how tags are written in frontmatter
- [x] Note what users of those systems complain about or work around
- [x] Recommend a rule, and list which existing tags it would reject
- [x] Get the user's decision
- [x] Specify it in `docs/schema.md`, and file the implementation in `parser.rs`, `pebble check`, `add --tag` and `update --add-tag`
