---
id: pebl-lxke8n59m03
title: Let a project's own instructions override pebble guide
status: todo
priority: 12
created_at: 2026-12-20T03:29:04.537366+00:00
tags:
  - agent-ux
---

## Problem

The key rules that `init` writes say: "If it disagrees with `.pebble/AGENTS.md`, the guide is right." So text in the pebble binary overrides instructions that a project has committed. Local instructions normally win over a tool's defaults. An agent wrote that rule, and the user was told of it but never asked.

The guide also tells agents in other projects when to commit, as in "Commit the new file." That belongs to each project.

## Decisions

Approved by the user on 2026-12-19:

- Where the project's instructions and the guide disagree, the project's win.
- The guide states as a fact that tasks are files, and that others see them only once they are committed and merged. When to commit is up to the project.

Keep the rule that the commit which finishes a task also marks it `done`. The user asked for that one.

## Notes

- The text is in `crates/pebble/src/commands_guide/rules.md` and `guide.md`. The lines about committing are under "File a task", "Hand off" and "Close a task".
- The meaning of the key rules changes, so raise the marker to `<!-- pebble-guidance: 2 -->`. Projects with the old text then get the suggestion to update.
- `.pebble/AGENTS.md` in this repository has to contain `rules.md` word for word. A unit test in `commands_guide.rs` checks it.
- If a project's rules are newer than the binary, `pebble guide` already says to follow the project's file. Keep that.

## Checklist

- [ ] Write a failing test for the precedence
- [ ] Change `rules.md`, `guide.md` and `.pebble/AGENTS.md`
