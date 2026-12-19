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

Finding 2 of issue #352.

## Problem

Sizes from a project with 66 open tasks:

| Command | Bytes |
| --- | ---: |
| `pebble list` | 4,946 |
| `pebble list --json` | 72,234 |
| `pebble list --is-ready --json` | 52,274 |
| `pebble search ci --json` | 43,904 |

Bodies are about 60% of the `list --json` output. The `init` template tells agents to prefer `--json`, so they pay this cost by default. The text output is cheap, but it leaves out priority and whether a task is blocked.

## Decisions

Made by the user on 2026-12-18:

- `list --json` and `search --json` leave out `body` unless `--with-body` is passed. `show` and `next` always include it. The rule of thumb: commands for browsing omit bodies, and commands for working on a task include them. Rejected: keeping bodies by default with a `--no-body` flag, and having no flag at all.

Settled by the agent:

- Leave the `body` key out entirely, rather than sending `null` or an empty string, which could be mistaken for an empty body.
- `--with-body` only affects JSON output.

## Checklist

- [ ] Leave `body` out of `list --json` and `search --json` by default, and add `--with-body`
- [ ] Show priority and blocked state in the text output of `list`, `next` and `search`
- [ ] Change the `init` template to recommend text output for browsing, and `--json` for `next`, `show` and scripts
- [ ] Update `docs/cli-contract.md` and `help-json`
- [ ] Release together with `pebl-65zt2lqhr5`, so the JSON contract breaks only once
