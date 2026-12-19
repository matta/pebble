---
id: pebl-2ygpgifelm
title: Consider a way to find stale in-progress tasks
status: canceled
priority: 90
created_at: 2026-12-19T02:15:28.829769+00:00
modified_at: 2026-12-19T02:41:36.956098+00:00
resolved_at: 2026-12-19T02:41:36.956093+00:00
tags:
  - cli
  - design
  - agent-ux
---

Finding 5 of issue #352. Its other item, saying in the `init` template when to close a task, is part of the template task.

## Problem

Finished or abandoned work stays open, which makes `pebble next` less trustworthy. In a project with 66 open tasks, two had been `in_progress` for over nine months.

## Checklist

- [ ] Decide whether pebble should help find stale tasks, for example with a `list` filter for `in_progress` tasks not modified in N days. Cancel this task if not.
- [ ] If so, specify it in `docs/cli-contract.md`, including how tasks without `modified_at` are treated
- [ ] Implement it with tests

Template task: `pebl-nv6xovqnvv`.

## Decisions

Made by the user on 2026-12-18:

- Canceled. `pebble list --status in_progress --sort modified_at` already lists the oldest tasks first, and the workflow guide will mention it (`pebl-nv6xovqnvv`).
- The idea of using git dates to notice hand edits is kept in `pebl-96rg191tt2`.
