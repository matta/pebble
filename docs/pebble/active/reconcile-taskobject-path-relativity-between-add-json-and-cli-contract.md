---
id: pebl-65zt2lqhr5
title: Reconcile TaskObject.path relativity between add --json and cli-contract
status: todo
priority: 60
created_at: 2026-12-18T21:20:38.948322+00:00
modified_at: 2026-12-19T02:27:54.674236+00:00
tags:
  - docs
  - cli
---

docs/cli-contract.md defines TaskObject.path as relative to tasks-dir (matching list, next, show, and update), whereas run_add (crates/pebble/src/commands_add.rs) overrides obj.path to be relative to current_dir (per pebl-8jx5o6vhe2). Align either the contract doc or the implementation so TaskObject.path has one documented rule.
