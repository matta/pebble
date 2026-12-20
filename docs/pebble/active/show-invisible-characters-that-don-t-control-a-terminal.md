---
id: pebl-743pc69gobh
title: Show invisible characters that don't control a terminal
status: canceled
created_at: 2026-12-20T02:55:00.878017+00:00
modified_at: 2026-12-20T23:17:42.305388+00:00
resolved_at: 2026-12-20T23:17:42.305350+00:00
tags:
  - cli
---

## Problem

Output shows control and bidirectional characters, but not other invisible ones. Agents read tokens and tend to miss these, and tag characters can hide whole sentences from a reviewer.

Tested at 533ef96. These come out raw in `list`, `--json` and the body in `show`: zero-width space (U+200B), joiners (U+200C, U+200D), word joiner (U+2060), BOM (U+FEFF), soft hyphen (U+00AD), no-break space (U+00A0), line separator (U+2028), tag characters (such as U+E0041), variation selectors (U+FE0F, U+E0100) and Hangul filler (U+3164). The tags in `show` are printed with `{:?}`, which escapes them.

## Decisions

- The user deferred this on 2026-12-19. Hardening tags, IDs and generated filenames is enough for now.
- Canceled by the user on 2026-12-20, after the analysis below. The display change would cost international users and protects no one.
- Instead, let bidirectional controls through in text output (pebl-f3gn8jq5o6l).
- No `check` rule for hidden text either. No mature crate decides what counts as hidden text in prose, so Pebble would own a Unicode rule that grows with each new trick. Pebble stores and shows task text as written, as git does with commit messages, and leaves spotting hidden text to whatever reviews changes.

Rejected:

- Showing invisible characters as their code, such as `<U+200B>`, in text output.
- Escaping them in JSON.
- Suggesting the matching ID in a "not found" error.
- A `check` rule that rejects hidden text, such as tag characters outside a flag. See [A check rule](#a-check-rule).

## Analysis

By Claude on 2026-12-20, at 0592f7b.

The task mixed three problems:

| Problem | Kind | Where it is handled |
|---|---|---|
| Escape sequences that act on the terminal | Security | Text output replaces them (pebl-z5qhkimoq6e) |
| A newline that forges a line of output | Correctness | `one_line` (pebl-z5qhkimoq6e) |
| An invisible character in an ID or tag, so a copied ID doesn't match | Correctness | IDs and tags are restricted (7331ac5 and tag validation) |
| Hidden text, such as tag characters, that an agent reads and a reviewer doesn't see | Prompt injection | Not handled, by decision. See [A check rule](#a-check-rule) |

Pebble's text output is the wrong place for the last one. Take an outside contributor whose PR adds a task with tag characters that spell an instruction:

1. The reviewer reads the change with `git diff` or another review tool. Pebble doesn't run, so nothing it prints can show the hidden text. This is the step that has to catch it.
2. An agent runs `pebble show`. Shown as `<U+E0041>…`, the instruction is still there for the agent to decode, and the agent can read the file without Pebble.
3. A person watching the agent's terminal might notice the codes, by chance and after the agent has read them.

A `pebble check` rule in CI would run at step 1. [A check rule](#a-check-rule) says why there is none.

International users write most of the characters on the list in ordinary text: ZWNJ in Persian, ZWJ and ZWNJ in Indic scripts, ZWSP between words in Thai, Khmer, Lao and Burmese, soft hyphens in German, no-break spaces in French, ideographic variation selectors in Japanese names, and LRM and RLM in Hebrew, Arabic and Persian mixed with English. Showing them as codes damages correct text.

What comparable tools do:

- git prints commit messages raw, invisible characters and escape sequences included, and quotes only paths (`core.quotePath`). Checked at 0592f7b in a scratch repository.
- gh replaces C0 and C1 control characters in API data, and nothing else.
- VS Code highlights invisible and ambiguous characters, with allowances for the user's locale, and never rewrites them.
- rustc denies bidirectional controls in source and checks identifiers (UAX #31), but leaves strings alone.

The pattern is: replace what acts on the terminal, restrict identifiers, and leave other text alone.

### A check rule

A prototype was built and reviewed (by Gemini Carbon) on 2026-12-20, then dropped. It rejected tag characters (U+E0000 to U+E007F) outside a subdivision flag: U+1F3F4, 3 to 7 tag letters or digits, then U+E007F.

Crates surveyed on 2026-12-20:

- Built for hidden text, all new and barely used: ghosttext, unicode-le, prose-sanitiser-unicode, gremlh, zero-width-strip, invisible_unicode (38 to 7,400 downloads). `unicop` (Mullvad, about 15,000) is a CLI for source code, not a library.
- Mature, but for other jobs: `unicode-security` (UTS #39, identifiers and confusables), `icu_properties` and `unicode-properties` (character properties only), `emojis` (the RGI list, which could validate flags).

Gaps the review found, in case this comes back:

- Tag characters in directory and file names under `tasks-dir` reach agents through `path` in JSON.
- A title with YAML escapes such as `\U000E0069` passes a scan of the raw file, then `update` rewrites it as raw tag characters.
- Variation selector smuggling: a run of variation selectors (U+FE00 to U+FE0F, U+E0100 to U+E01EF) after one character. Legitimate text never has two in a row.
- Unassigned code points U+E0080 to U+E00FF and U+E01F0 to U+E0FFF are invisible too.
- `add` and `update` would also have to refuse what `check` rejects, so that Pebble never writes a file that fails its own check.
- Only three subdivision flags are RGI today (England, Scotland, Wales), but the list is open, so a rule must follow the syntax of a subdivision code rather than the list.
