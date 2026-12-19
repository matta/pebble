---
id: pebl-9ck2tj70ej
title: Make list and search output cheaper for agents to browse
status: todo
priority: 70
created_at: 2026-12-19T02:15:28.802807+00:00
modified_at: 2026-12-19T02:27:54.688007+00:00
tags:
  - cli
  - design
  - agent-ux
---

Finding 2 of issue #352. Needs a decision about the JSON contract before implementation.

## Problem

Sizes from a project with 66 open tasks:

| Command | Bytes |
| --- | ---: |
| `pebble list` | 4,946 |
| `pebble list --json` | 72,234 |
| `pebble list --is-ready --json` | 52,274 |
| `pebble search ci --json` | 43,904 |

Bodies are about 60% of the `list --json` output. The `init` template tells agents to prefer `--json`, so they pay this cost by default. The text output is cheap, but it leaves out priority and whether a task is blocked.

## Decision needed

Leaving `body` out of `list --json` and `search --json` by default, with a flag to include it, breaks the `TaskObject` shape in `docs/cli-contract.md`. Settle the new shape and the flag name first.

## Checklist

- [ ] Decide the JSON contract change
- [ ] Leave `body` out of `list --json` and `search --json` by default, with a flag to include it
- [ ] Show priority and blocked state in the text output of `list`, `next` and `search`
- [ ] Change the `init` template to recommend text output for browsing, and `--json` for `next`, `show` and scripts
- [ ] Update `docs/cli-contract.md` and `help-json`
