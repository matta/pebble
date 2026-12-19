---
id: pebl-n35mrecxkt
title: Make pebble easier for coding agents
status: done
created_at: 2026-12-19T02:15:28.857789+00:00
modified_at: 2026-12-19T21:48:10.919205+00:00
resolved_at: 2026-12-19T21:48:10.919167+00:00
needs:
  - pebl-ptxyyft94h
  - pebl-k56ntc3jex
  - pebl-nv6xovqnvv
  - pebl-zidd2nlow3
  - pebl-9ck2tj70ej
  - pebl-2ygpgifelm
tags:
  - agent-ux
---

Tracks https://github.com/matta/pebble/issues/352.

The issue reviewed about 320 pebble calls in roughly 60 local coding agent sessions (Claude Code, Codex, Amp and Antigravity). Many came from developing pebble itself, so the counts are approximate. Behavior was checked against `ac62f85`.

## Child Tasks

Task priorities hold the preferred order. It is a preference, not a dependency, so the children don't `need` each other.

- `pebl-ptxyyft94h`: document `--body -` (finding 1)
- `pebl-k56ntc3jex`: suggest the right command (finding 3)
- `pebl-zidd2nlow3`: distinguishable versions (finding 4). Before the output change, which breaks the JSON contract and should come with a version bump.
- `pebl-9ck2tj70ej`: cheaper browsing output (finding 2). The related path change, `pebl-65zt2lqhr5`, goes first and doesn't wait for this.
- `pebl-nv6xovqnvv`: teach the workflow with `pebble guide` and the `init` template (finding 6, and the template item from finding 5). Late, so it describes how the CLI ends up behaving.
- `pebl-2ygpgifelm`: find stale tasks (finding 5). Canceled.

## Done when

All children are done or canceled. The branch that finishes the last one also marks this task done, and its pull request closes issue #352.
