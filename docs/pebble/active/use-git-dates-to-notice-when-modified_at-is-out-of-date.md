---
id: pebl-96rg191tt2
title: Use git dates to notice when modified_at is out of date
status: canceled
created_at: 2026-12-19T02:41:36.919515+00:00
modified_at: 2026-12-20T04:59:23.458140+00:00
resolved_at: 2026-12-20T04:59:23.458131+00:00
tags:
  - idea
---

Work out whether this idea is worth building, and how. It was moved here from `pebl-2ygpgifelm` when that was canceled.

## Problem

`docs/schema.md` called `modified_at` a "clear, deterministic indicator of stale or neglected tasks", but only the CLI sets it. Editing a task body directly leaves it unchanged, so a task in active use can look stale.

## Idea

Git knows when each file last changed, including hand edits. Pebble could compare the file's last commit date with `modified_at`, and use the later one. This needs no new field.

## Decisions

Made by the user on 2026-12-19, as the agent recommended:

- Canceled. `pebble guide` already says that the order can miss direct edits, and to check the file's `git log` before treating a task as abandoned.
- `docs/schema.md` now says that direct edits don't change `modified_at`.

`pebl-lds1hnlok6p` settled the sort rule for tasks without `modified_at`: they use `created_at`. It doesn't take git dates into account.

## Findings

Measured on this repository's history at `5700051`: 128 non-merge commits that touch `docs/pebble`.

**Hand edits rarely leave `modified_at` far behind.** Leaving out commits that hand-edit more than 5 task files, 75 edits changed a task without changing `modified_at`. These are the ones where the commit was much later than `modified_at`:

| Tasks | Hand edits | Over 1 day | Over 7 days | Over 30 days |
| --- | --- | --- | --- | --- |
| All | 75 | 8 | 1 | 0 |
| Open | 58 | 4 | 0 | 0 |

A task that is being worked on usually gets a `pebble update` around the same time. This is one project with short bursts of work, so others may differ.

**"The later one" is always the git date.** A change is committed after it is made, so the commit date is later than `modified_at` in 598 of 599 committed versions of task files. The rule wouldn't correct `modified_at`, it would replace it.

**Bulk commits are common, and they hide stale tasks.** Six commits each changed 19 to 67 task files without touching `modified_at`: format conversions, a renamed field, whitespace cleanup and the move to `active/`. After each one, every task it touched would look fresh.

**The two rules fail in opposite directions.** With `modified_at`, a fresh task can look stale. Someone looks at it, checks `git log` and moves on. With git dates, a stale task looks fresh, so nobody looks. The second is worse for a list whose purpose is finding stale tasks.

**Other tools that take dates from git hit the same problems:**

- The MkDocs plugin `git-revision-date-localized` has an `ignored_commits_file` option for mass changes, a fallback for when git is missing, and warnings about shallow clones.
- Docusaurus has it off by default, and documents that it doesn't work correctly in shallow clones, which are a common default in CI.
- Hugo needs `enableGitInfo`.

Pebble would need the same: a list of commits to ignore, and a rule for shallow clones, projects without git and uncommitted edits. Speed is not a problem: one `git log` over the tasks directory takes about 10 ms here.

## Considered: a content hash in the frontmatter

A later version of this idea was discussed and rejected in `pebl-m68v61qratp`, for different reasons.

- It shows that a file changed, not when.
- Something has to act on a mismatch. If `check` fails, every hand edit breaks CI until someone runs a fix. If `check` only warns, it gets ignored. If read commands repair it, `pebble list` writes files.
- Branches that update different parts of one task would conflict on the hash line, and a clean merge of two body edits leaves a wrong hash.
- `docs/schema.md` leaves audit trails to git history.

Reconsider the hash if pebble has to work without git, or has to detect edits that bypass the CLI for their own sake.
