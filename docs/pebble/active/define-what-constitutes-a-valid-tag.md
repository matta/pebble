---
id: pebl-24e4udrr5m
title: Define what constitutes a valid tag
status: todo
created_at: 2026-12-19T00:35:17.046656+00:00
tags:
  - design
---

Determine and specify token rules for task `tags` (for example, drawing from prior art such as GitHub labels/topics, Obsidian tags, or slug-style tokens) instead of accepting arbitrary non-blank strings.\n\nConsider:\n- Allowed character set (alphanumeric, hyphens, underscores, slashes/namespaces, case sensitivity)\n- Whether whitespace is forbidden\n- Maximum length and normalization rules\n- Alignment between frontmatter validation (`parser.rs`), `pebble check`, and CLI flags (`add --tag`, `update --add-tag`, related to `pebl-57h9y54m4q`)
