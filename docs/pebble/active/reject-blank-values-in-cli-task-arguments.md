---
id: pebl-uil4sdxrf3
title: Reject blank values in CLI task arguments
status: done
priority: 20
created_at: 2026-12-18T21:20:37.967196+00:00
modified_at: 2026-12-19T02:58:25.311097+00:00
resolved_at: 2026-12-19T02:58:25.311077+00:00
tags:
  - bug
  - cli
---

pebble add and pebble update currently accept empty or whitespace-only values for string arguments (--title, --body, --append-body, --tag, --need, --add-tag, --remove-tag, --add-need, --remove-need, --blocks, --remove-blocks), allowing the CLI to write blank titles/tags/needs that violate frontmatter validity. Reject blank values in all these CLI arguments with a usage error (exit 2). Agents can edit the Markdown file directly if they need to clear the body.

## Decisions

Settled by the agent on 2026-12-18:

- The rule also covers the title given to `pebble add`, and text read from stdin with `--body -` or `--append-body -`. An empty pipe is a usage error, not an empty body.
