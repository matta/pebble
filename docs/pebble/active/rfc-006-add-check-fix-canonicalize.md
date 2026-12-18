---
{
  "id": "pebl-95be2odbsh",
  "title": "RFC 006: Add check --fix --canonicalize",
  "status": "todo",
  "created_at": "2026-12-18T20:18:59.383598+00:00",
  "needs": [
    "pebl-vd77ua8h6h"
  ],
  "tags": [
    "rfc006"
  ]
}
---

Implements RFC 006 (`docs/rfcs/006-lenient-yaml-frontmatter.md`) section 4.

`pebble check --fix --canonicalize` rewrites frontmatter as if pebble had just created the file. It is the only operation that reformats, and the supported way to turn JSON into block YAML.

## Notes

- Reuse the writer for new files. There should be one definition of what pebble's own output looks like.
- It requires `--fix`, so plain `check` stays read-only.
- Skip a file with unknown or invalid fields, explicit YAML tags, or anything unreadable, and say why. That is why the writer never has to handle nested unknown values.
- It drops frontmatter comments and expands aliases. `--help` must say so.
- It never touches the Markdown body.
- It does not update `modified_at`: nothing about the task changed.

## Checklist

- [ ] Runs on every input style in RFC section 7.1, and keeps every field's value
- [ ] A second run changes nothing
- [ ] Prettier with default options leaves the output alone (extend the fixture script)
- [ ] Skipped files are reported, and `check` still fails for them
- [ ] `--help`, `help-json` and `docs/cli-contract.md` updated
- [ ] RFC 006 marked `FROZEN` once everything is implemented

Converting this repository's own task files is not part of this task. If wanted, do it in a separate commit.
