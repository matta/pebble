---
id: pebl-m68v61qratp
title: Detect hand edits with a content hash in the frontmatter
status: canceled
created_at: 2026-12-20T05:15:27.556062+00:00
resolved_at: 2026-12-20T05:15:27.556062+00:00
tags:
  - idea
---

## Idea

Proposed by the user on 2026-12-19, while discussing `modified_at` in `pebl-lds1hnlok6p`. Store a hash of the task file in its frontmatter, leaving out `modified_at` and the hash itself. When `pebble update <id>` finds that the hash no longer matches, the file was edited by hand, so it sets `modified_at`.

A plain `pebble update <id>` would then work like `touch` after a hand edit, and write nothing if the file hasn't changed.

## Decisions

Rejected by the user on 2026-12-19, for these reasons:

- **It settles very little.** An `update` that changes a field sets `modified_at` anyway. The hash only decides what an `update` that changes nothing else does.
- **It misses the usual order of work.** Someone resumes an old task with `update --status in_progress`, then edits the body by hand. The hash still matches at the `update`, so the old date stays until another `update` runs after the edit. This repository's history has 75 hand edits with no `update` in the same commit.
- **It has a permanent cost.** Every task file gets a line that means nothing to a reader, and the hashed form has to stay the same in every later version of pebble. Otherwise every task looks edited after an upgrade.

## Objections that don't apply

`pebl-96rg191tt2` lists objections to an earlier version of this idea. This version avoids most of them:

- Only `update` acts on a mismatch, so `check` doesn't fail on hand edits and `list` doesn't write files.
- The hash adds no merge conflicts. In a test, its line conflicted only when both branches had set `modified_at`, which conflicts without a hash too.
- A clean merge can leave a hash that doesn't match, but that is correct: the file did change.

## When to reconsider

If `list` should mark tasks that were edited by hand since `modified_at`, without using git. Nothing has needed that so far: no hand edit to an open task here was committed more than a week after its `modified_at`.
