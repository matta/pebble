---
id: pebl-24e4udrr5m
title: Define what constitutes a valid tag
status: todo
created_at: 2026-12-19T00:35:17.046656+00:00
tags:
  - design
---

Pebble accepts any non-blank text as a tag, so `Agent UX`, `agent_ux` and `agent-ux` are three different tags. Decide what counts as a valid tag, based on how popular Markdown-based systems handle tags.

## Decisions

Made by the user on 2026-12-18:

- Don't invent a rule. Analyze the prior art first, then decide.

## Checklist

- [ ] Survey tagging in popular Markdown-based systems, such as Obsidian, Logseq and static site generators, from their own documentation. GitHub labels and topics are useful comparisons.
- [ ] For each, record the allowed characters, case handling, whitespace, namespaces, length limits, normalization, and how tags are written in frontmatter
- [ ] Note what users of those systems complain about or work around
- [ ] Recommend a rule, and list which existing tags it would reject
- [ ] Get the user's decision
- [ ] Specify it in `docs/schema.md`, and file the implementation in `parser.rs`, `pebble check`, `add --tag` and `update --add-tag` (related: `pebl-57h9y54m4q`)
