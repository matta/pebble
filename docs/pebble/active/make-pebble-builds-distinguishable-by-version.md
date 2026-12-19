---
id: pebl-zidd2nlow3
title: Make pebble builds distinguishable by version
status: todo
priority: 50
created_at: 2026-12-19T02:15:28.779594+00:00
modified_at: 2026-12-19T02:27:54.660412+00:00
tags:
  - cli
  - agent-ux
---

Finding 4 of issue #352.

## Problem

`ae5932c` and `ac62f85` both print `pebble 0.1.0`, but they aren't compatible. `ac62f85` writes YAML frontmatter, and `pebble check` in `ae5932c` rejects that as "not canonical". A project that pins the older build in CI fails on tasks added with the newer one, and the version gives no clue why.

In another project, an older installed build ranked a priority 50 task above a priority 1 task. That was also hard to trace to the version.

## Checklist

- [ ] Include the git revision in `pebble --version`
- [ ] Bump the version when the on-disk format or ranking changes, and write that rule down
- [ ] Document that CI and local installs should use the same revision

## Verify

`pebble --version` shows the revision for a local build and for `cargo install --git`. A build without git metadata still succeeds.

## Decisions

Settled by the agent on 2026-12-18:

- While the version is 0.x, raise the minor version when the on-disk format, the JSON contract or the ranking changes.
- Read the git revision at build time without adding a dependency. Leave it out when there is no git metadata.
