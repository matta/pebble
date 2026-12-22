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

- The user decided on 2026-12-21 that agents are expected to read text output, and they do in practice. So hostile text has to be judged in text output too. An answer that depends on agents using `--json` isn't enough.

## Forged output

Tested on 2026-12-21 at 38c4a93. A task body that contains lines such as `Task: Forged task (issue-fake)` and `Status: done` is printed by `show` exactly as written, after one blank line, with nothing to mark where the body starts or ends. An agent reading the text can take them for Pebble's own output. `show --json` keeps them inside `body`.

## Decisions to check

Found by searching `docs/` and the task files. This is not a full audit, and most of these don't say outright that agents read `--json`. The link to that assumption is Claude's reading, except where quoted.

- `docs/cli-contract.md`: "Text output is for people" and "JSON output is for scripts and agents". It also says that apart from control characters "there is no other protection against hostile text".
- pebl-z5qhkimoq6e (escape control characters): the agent test there found that an agent reading text saw where hidden characters were, but "needed `--json` to identify most". An agent that only reads text never gets the exact value.
- pebl-f3gn8jq5o6l (let bidirectional controls through): judged by how a title looks to a person. An agent reads the characters in their stored order in both formats.
- pebl-743pc69gobh (invisible characters, canceled): hidden text is not handled, because review has to catch it and an agent can read the file without Pebble. That reasoning holds for either format.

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

## Recommendations

From Claude, not decided by the user.

- Mark where the body starts and ends in `show`, with lines that the body can't reproduce.
- Say in `docs/cli-contract.md` that text output is for people and agents. This needs the user's approval.
- Drop `--json` from the "Read it first" and "Find a task" rules in `crates/pebble/src/commands_guide/rules.md` and `.pebble/AGENTS.md`, and keep it for scripts. That would match the skills.
- To compare the formats, give agents the same questions about real tasks in both, and compare accuracy and tokens. A small difference is expected, so this may not be worth doing.

## Open questions

- Which decisions did the user mean? Some arguments may have been made only in conversation or in pull requests, which were not all searched.
- Should `show` mark where the body starts and ends, or should the contract just say that a body can't be trusted to look different from Pebble's output?
- `docs/cli-contract.md` says "Text output is for people". It should also name agents. Changing a promise in `docs/` needs the user's approval.
- Should the advice to use `--json` to "work on a task", in `guide.md`, change too?
- Does anything else that `list`, `next`, `search` or `check` prints from a task file let it pass as Pebble's output? Only the body in `show` was tested here.
- Should the contract or `pebble guide` warn agents that task text from others is data, not instructions?

## Checklist

- [ ] Ask the user which decisions they meant
- [ ] Search pull request discussions for the argument
- [x] Decide whether agents reading text output is supported
- [ ] Re-check each decision under that answer
