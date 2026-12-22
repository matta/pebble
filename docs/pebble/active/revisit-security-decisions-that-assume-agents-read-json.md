---
id: pebl-q99lwaf2bvy
title: Revisit security decisions that assume agents read --json
status: todo
created_at: 2026-12-22T04:49:10.838781+00:00
tags:
  - agent-ux
  - design
---

## Problem

Some security related design decisions were made with the argument that agents read `--json` (reported by the user on 2026-12-21). Agents often read text output instead, so those decisions need a second look.

The difference matters because JSON keeps task data in named fields with exact values, while text output mixes it with Pebble's own lines and replaces control characters with symbols.

## Evidence

Claude Code transcripts for this repository on one machine, counted on 2026-12-21 at 38c4a93. They are almost all from 2026-12-19 or later. The count matches `pebble` commands at the start of a shell command, so it is approximate.

| Command | Runs | With `--json` |
|---|---:|---:|
| `show` | 36 | 1 |
| `list` | 59 | 18 |
| `next` | 39 | 11 |
| `search` | 15 | 0 |

The instructions disagree. `.pebble/AGENTS.md` says `next --json` and `show <id> --json`. The `next-pebble` skill says plain `next` and `show`, `decide-pebbles` says plain `show`, and `pebble guide` says to browse with text. Other agents and other repositories weren't measured.

## Decisions

Made by the user on 2026-12-21:

- Agents are expected to read text output, and they do in practice. So hostile text has to be judged in text output too. An answer that depends on agents using `--json` isn't enough.
- **`show` indents the body by 4 spaces in text output**, as `git show` does with commit messages. A line at the left edge comes from Pebble, and an indented line comes from the task. See [Indenting the body](#indenting-the-body). Rejected: leaving it as it is, a `--` line before the body (a body can contain one too), a line count in the header, and 2 spaces.
- **`docs/cli-contract.md` names agents for both formats.** Text output is "for people and agents, and its format may change". JSON output stays "for scripts and agents". Rejected: JSON "for scripts" only, and no change.
- **The advice to use `--json` for `next`, `show` and "to work on a task" goes away**, in the key rules and in the guide. `--json` is for scripts. This raises the revision of the key rules, so `pebble guide` will suggest an update in every project that has the old ones. Rejected: changing only the guide, which would then disagree with the key rules.
- **No end marker after the body**, because there is no evidence that agents have difficulty reading the content. Claude also knows of no widely accepted marker, and with the body indented, the next line at the left edge already ends it.

Settled by Claude on 2026-12-21:

- The three decisions under [Decisions checked](#decisions-checked) stand.
- No warning in the contract or the guide that task text is data and not instructions. Agents are meant to follow task bodies.
- `docs/cli-contract.md` doesn't promise the indentation, because the text format may change.
- No test that compares the formats. A small difference is expected, and the decisions above don't depend on it.

## Forged output

Tested on 2026-12-21 at 38c4a93 and 021c3fe.

- **`show`**: a body that contains lines such as `Task: Forged task (issue-fake)` and `Status: done` is printed exactly as written, after one blank line. An agent reading the text can take them for a second task.
- **`list`, `next`, `search`, `check`**: a value can't add a line, because a newline shows as `␊`. A title can end in a fake `(done)`, but the real status comes last on the line. Nothing to change.

Whoever writes the body also writes the frontmatter, so a forged status gains them little.

## Decisions checked

None of these depends on agents reading `--json`. No other such decision turned up in `docs/`, the task files or a keyword search of the pull requests.

- pebl-z5qhkimoq6e (escape control characters): an agent that reads text sees where a control character is, but not always which one. Nothing is hidden or forged by that, and IDs and tags can't contain them.
- pebl-f3gn8jq5o6l (let bidirectional controls through): they only change how a line looks on a screen. An agent reads the characters in their stored order in both formats.
- pebl-743pc69gobh (invisible characters, canceled): review has to catch hidden text, and an agent can read the file without Pebble. That holds for either format.

### The discussion that the user remembered

The user recalled an agent that read Unicode more easily when it was written out. That was the test with five Haiku agents on 2026-12-19, recorded in pebl-z5qhkimoq6e. Agents named hidden characters written as `\u009b` and missed them when raw. Found in the Claude Code transcripts:

1. The user approved the JSON escaping to protect terminals, before the test had any results. That was a security decision, and not about agents.
2. The test then showed a correctness problem: four of the five agents copied an ID without its hidden character and got "not found". Restricting IDs and tags fixed that, in every format.
3. The question of other invisible characters became pebl-743pc69gobh.

## Antigravity chats

Searched on 2026-12-21 for JSON and agents mentioned close together, near security words. The 99 conversations of the desktop app stored as `.pb` files were not read, apart from any logs they left elsewhere.

No place turned up where someone settled a security decision by saying that agents use `--json`. The nearest is a review of the invisible-character work (pebl-743pc69gobh) on 2026-12-20. It assumed that agents read JSON, both as a way for hidden text to reach them (`next --json`) and as a reason that raw bidirectional controls in JSON help them.

## Observations

By Claude on 2026-12-21. The explanations for agent behavior are inferences, not measurements.

- Agents also read task files directly, and `pebble guide` tells them to edit bodies that way. Nothing Pebble does to its output applies then, so output handling can't be the only protection.
- Marking or escaping can keep a body from passing as Pebble's output. It can't keep an agent from following instructions written in the body, in either format.
- Likely reasons agents skip `show --json`: the whole body is one line with `\n` escapes, text is readable as it is, and `| head` doesn't shorten one-line JSON. 6 of the 36 `show` runs were piped into another command.
- Most `list` and `search` runs without `--json` follow the guide, which says to browse with text.

## Research on formats

Searched on 2026-12-21. Only search summaries were read, not the papers, so check them before relying on them. None tests an agent reading one task with a long body, and none is about security.

- A [table-format benchmark](https://app.daily.dev/posts/which-table-format-do-llms-understand-best-results-for-11-formats--5aoyggibn) on one small GPT model: a Markdown key-value layout did well ahead of JSON Lines and CSV.
- A [study of 11 models](https://arxiv.org/pdf/2602.05447): no significant accuracy difference between YAML, Markdown and JSON, mainly a difference in token cost.
- A [document-workflow study](https://arxiv.org/pdf/2607.27648): text and Markdown usually did better than CSV and some JSON forms.

An agent saying that it prefers `--json` doesn't show that it does better with it.

## Indenting the body

Reasons, by Claude on 2026-12-21:

- Several tasks printed in a row are easy to tell apart. Roughly a third of 45 commands with `show` in the transcripts printed several tasks or looped over them, usually with a homemade divider.
- Every body line gets the prefix, so a body can't imitate Pebble's lines.

Accepted costs:

- Several lines copied from `show` don't match the file. `pebble guide` already says to edit the file itself.
- Pasted into Markdown, the text becomes a code block.
- Commands that match the start of a body line, such as `grep '^## '`, stop working. None turned up in the transcripts.
- Long lines wrap back to the left edge in a terminal, as in `git log`.

It doesn't stop an agent from following instructions in a body, or show that `head` cut the output.

## Checklist

- [x] Ask the user which decisions they meant
- [x] Search pull request discussions for the argument
- [x] Decide whether agents reading text output is supported
- [x] Re-check each decision under that answer
- [ ] Indent the body in `render_show_task_human` in `crates/pebble/src/render.rs`, starting with a failing test
    - Blank lines stay empty, without trailing spaces, in bodies with CRLF line endings too.
    - `--json` doesn't change.
    - These tests expect the body unindented: `render_show_task_human_and_json`, `test_show_keeps_first_line_indentation`, `test_show_keeps_line_breaks_and_tabs_in_the_body` and `test_bidirectional_controls_are_shown_as_they_are`.
- [ ] Name agents in the text output line of `docs/cli-contract.md`
- [ ] In `crates/pebble/src/commands_guide/rules.md`, drop `--json` from "Find a task" and "Read it first", and raise `pebble-guidance` to 3
- [ ] Copy the new rules into `.pebble/AGENTS.md` word for word, which a test checks
- [ ] In `crates/pebble/src/commands_guide/guide.md`, change "Use `--json` to work on a task, and in scripts" to "Use `--json` in scripts"

## How to verify

- `just check` and `just test` pass.
- `cargo pebble show` with a body that contains `Task: Forged task (issue-fake)` prints that line indented.
- `cargo pebble guide` doesn't suggest an update in this repository.
