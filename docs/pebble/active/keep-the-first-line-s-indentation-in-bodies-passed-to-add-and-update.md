---
id: pebl-ivcb5l64vz
title: Keep the first line's indentation in bodies passed to add and update
status: done
created_at: 2026-12-19T17:41:11.470101+00:00
modified_at: 2026-12-20T04:36:08.601783+00:00
resolved_at: 2026-12-20T04:36:08.601774+00:00
tags:
  - bug
  - cli
---

## Problem

`add --body`, `update --body` and `update --append-body` trim the whole body when they write it. A body that starts with an indented code block loses the indentation of its first line, so the Markdown changes meaning.

```sh
printf '    let x = 1;\n    let y = 2;\n' | pebble add "Trim" --body -
```

The file then holds:

```text
let x = 1;
    let y = 2;
```

`add --json` still prints the body intact, so the output and the file disagree.

`update --append-body` also does this to a body that was written by hand: appending a line removes the indentation from the existing first line. Updates that only change frontmatter are fine, because they keep the raw body.

Found while reviewing PR #361, and reproduced on `3e25d5f`.

## Where

`TaskNode::get_content_for_disk` in `crates/pebble/src/models.rs` uses `self.body.trim()`. It should remove leading blank lines, but not the indentation of the first line with content. `show` in `crates/pebble/src/commands.rs` trims its text output the same way.

## Checklist

- [x] Keep the first line's indentation in all three flags, and in the text output of `show`
- [x] Make the body in `--json` match the file

## Verify

Tests read the file back after each flag, with a body that starts with an indented code block. One of them appends to a hand-written body.

## Result

- `trim_body` in `models.rs` drops leading blank lines and trailing whitespace. The parser, `TaskNode::new` and `TaskNode::set_body` all use it, so the body in memory is the same as the one read back from the file.
- `--json` therefore no longer includes the trailing newline of a body read from stdin.
- `update --body` with a body that differs only in surrounding blank lines is now a no-op, and leaves `modified_at` alone.
- The body of a hand-written file is still preserved byte for byte when only the frontmatter changes.
