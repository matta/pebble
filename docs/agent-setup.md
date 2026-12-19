# Agent Setup

How to make coding agents use pebble in your project.

## Point agents to the rules

`pebble init` writes a few key rules to `.pebble/AGENTS.md`. They tell agents to run `pebble guide` for the rest of the workflow. Agents may not look in `.pebble/` by themselves, so add a line to the file that yours read at startup, such as `AGENTS.md` or `CLAUDE.md` in the project root:

```markdown
Read .pebble/AGENTS.md before you work on tasks.
```

If your project runs pebble in another way, such as `cargo pebble`, say so in `.pebble/AGENTS.md`, above the key rules.

## Update an existing project

Pebble never edits `.pebble/AGENTS.md` after `init`, so a project that was set up with an older version keeps the old text. To switch:

1. Run `pebble guide`. If the file is outdated, the guide ends with a suggestion to update it.
2. In `.pebble/AGENTS.md`, replace the old instructions with the "Key rules" section of the guide. Include the `<!-- pebble-guidance: N -->` line, which is how pebble recognizes the version.
3. Keep anything that is specific to your project, such as where its tasks are stored.
4. Commit the file.

The guide itself comes with the pebble binary, so it needs no update. Do these steps again only when `pebble guide` suggests it.

## Put skills where your agent looks

If you write a skill for pebble, such as one that picks up the next task, check which folder your agent loads skills from. An agent ignores a skill in the wrong folder without any error. For example, one project kept its pebble skill in `.agent/skills`, and Claude Code never loaded it.

- Claude Code: [`.claude/skills/`](https://code.claude.com/docs/en/skills)
- Codex: [`.agents/skills/`](https://developers.openai.com/codex/skills)

For other agents, see their documentation. To support several, keep one full copy and put a short skill in each of the other folders that says to read it. Pebble's own repository does this with `.claude/skills/next-pebble` and `.agents/skills/next-pebble`.
