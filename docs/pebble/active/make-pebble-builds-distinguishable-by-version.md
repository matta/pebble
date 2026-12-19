---
id: pebl-zidd2nlow3
title: Make pebble builds distinguishable by version
status: done
priority: 50
created_at: 2026-12-19T02:15:28.779594+00:00
modified_at: 2026-12-19T19:27:52.491844+00:00
resolved_at: 2026-12-19T19:27:52.491825+00:00
tags:
  - cli
  - agent-ux
---

Finding 4 of issue #352.

## Problem

`ae5932c` and `ac62f85` both print `pebble 0.1.0`, but they aren't compatible. `ac62f85` writes YAML frontmatter, and `pebble check` in `ae5932c` rejects that as "not canonical". A project that pins the older build in CI fails on tasks added with the newer one, and the version gives no clue why.

In another project, an older installed build ranked a priority 50 task above a priority 1 task. That was also hard to trace to the version.

## Checklist

- [x] Include the git revision in `pebble --version`
- [x] Bump the version when the on-disk format or ranking changes, and write that rule down
- [x] Document that CI and local installs should use the same revision

## Verify

`pebble --version` shows the revision for a local build and for `cargo install --git`. A build without git metadata still succeeds.

## Decisions

Settled by the agent on 2026-12-18:

- While the version is 0.x, raise the minor version when the on-disk format, the JSON contract or the ranking changes.
- Read the git revision at build time without adding a dependency. Leave it out when there is no git metadata.

Settled by the agent on 2026-12-19:

- `crates/pebble/build.rs` puts the revision in `PEBBLE_VERSION`. It watches the reflog, so each commit or checkout rebuilds the `pebble` crate (about a second in a debug build).
- The version is now 0.2.0, because the format and the JSON paths have changed since the first 0.1.0 builds.
- Uncommitted changes aren't marked. Keeping such a mark correct would mean watching every source file.
- The rule for raising the version and the advice to share one revision are in `docs/cli-contract.md` under "Versions". `AGENTS.md` points to the rule.

## Result

`pebble --version` prints, for example, `pebble 0.2.0 (62b12ac0369e)`. Checked by hand: a local build, a rebuild after a new commit, a worktree, `cargo install --git`, and a copy without git metadata inside another repository, which prints only `pebble 0.2.0`.
