## Use the commands

- Browse with the default text output of `list` and `search`. It is one short line per task.
- Use `--json` to work on a task, and in scripts.
- `pebble <command> --help` has the details and examples. `pebble help-json` describes every command at once.

## File a task

When you notice a problem that isn't part of your current work, file it and carry on:

```sh
pebble add "Handle empty input in the parser" --tag parser --body - <<'EOF'
## Problem

`mytool parse empty.txt` panics at `src/parser.rs:42`, seen at commit 1a2b3c4:

    index out of bounds: the len is 0 but the index is 0
EOF
```

- Run `pebble search <text>` first. If an open task already covers it, add what you found with `pebble update <id> --append-body -`.
- Include the evidence now: the command, its output, the file and line, and the commit. Later sessions can't see yours.
- Pass `--need <id>` only if the new task can't start before that one is finished, and `--blocks <id>` if that one has to wait for the new task.
- Priorities run from 0 to 99, and lower goes first. Tasks without a priority go last.
- The task is a new file. Others see it only once it is committed and merged. When to commit is up to the project.

Save research and plans the same way, so that the next session doesn't repeat the work.

## Write the body

Write for a reader who has only the task ID. Use the sections that apply:

- **Problem**: what is wrong or missing, with the evidence.
- **Decisions**: what is settled, who settled it, and why. Include the options that were rejected.
- **Open questions**: what someone still has to decide, and who.
- **Current state**: what is done, on which branch, and what comes next.
- **Checklist**: the remaining steps.
- **How to verify**: the commands or checks that show it works.

To edit a body, change the Markdown file itself. `pebble show <id> --path-only` prints its path. Change the frontmatter with `pebble update`.

## Split a task

Keep steps as a checklist in the body by default. Split out a separate task only when the step has its own dependencies or spans several sessions. Don't create one task per checklist line.

Link the tasks with `needs`: the task that has to wait needs the one that goes first. A parent task needs its children.

## Work on a task

- Status is per branch. A task that looks `todo` may already be under way or finished on another branch.
- Record decisions and findings in the body as you go, not at the end.
- Run `pebble check` before you commit. It finds broken task files and missing dependencies.

## Hand off

The next session should be able to continue from the task ID alone.

1. Tick the finished steps, and rewrite the current state instead of adding to a log.
2. Write down what exists only in your conversation: decisions, failed attempts and open questions.
3. Leave the task `in_progress`.
4. Pass on the task ID and the branch, and say what isn't committed yet.

## Close a task

- When the work is done and verified, run `pebble update <id> --status done` and commit the change with the work.
- Close a parent task too if this was its last open child.
- If the work is no longer wanted, say why in the body and set the status to `canceled`.
- If work remains, leave the task `in_progress` and bring its current state up to date.

## Find stale tasks

Start with `pebble list --status in_progress --sort modified_at`. It shows when each task was last updated with `pebble`, oldest first. It doesn't see direct edits to the file, so look through `git log -p --follow -- <file>` for newer commits that change the body before you treat a task as abandoned. Commits that only move or reformat the file don't count. Close it if the work is finished, or bring it up to date.
