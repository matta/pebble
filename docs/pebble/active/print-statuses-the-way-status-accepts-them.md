---
id: pebl-7t85rnmokjv
title: Print statuses the way --status accepts them
status: done
created_at: 2026-12-19T19:58:26.199381+00:00
modified_at: 2026-12-20T05:25:36.925129+00:00
resolved_at: 2026-12-20T05:25:36.925118+00:00
tags:
  - cli
  - agent-ux
---

Found while building `pebl-9ck2tj70ej`.

Text output spells statuses differently from the rest of the CLI:

- `pebble list`, `next`, `search` and `show` print `Todo`, `InProgress`, `Done` and `Canceled`, from `impl Display for TaskStatus` in `models.rs`.
- `--status`, JSON output and the task files use `todo`, `in_progress`, `done` and `canceled`.

An agent that copies a status from the text output gets an error:

```
$ pebble list --status InProgress
error: invalid value 'InProgress' for '--status <STATUS>'
  [possible values: todo, in_progress, done, canceled]
```

`docs/cli-contract.md` asks for one word per concept. It matters more now that the `init` template tells agents to browse with text output.

## Checklist

- [x] Print the `snake_case` names in text output
