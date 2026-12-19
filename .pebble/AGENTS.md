This project uses `cargo pebble` for task tracking. Where the rules below say `pebble`, run `cargo pebble`. Use `cargo pebble --help` to see available commands.

## Key rules

- **Find a task**: `pebble next --json` picks the next one, `pebble list --is-ready` lists all that are ready, and `pebble search <text>` searches open tasks.
- **Read it first**: `pebble show <id> --json`. The body holds the decisions and progress of earlier sessions.
- **Mark it started**: `pebble update <id> --status in_progress`.
- **Task state travels with the code.** A task's status is a line in a file on your branch, not a ticket in a separate system. The branch that finishes a task also marks it `done`, committed along with the work. Don't wait for the merge. Until then, the task still looks `todo` on the main branch, which is correct.
- **New tasks, decisions and progress notes are commits too.** They reach others only when they merge.
- **Run `pebble guide` before you file a task or hand one off.** It explains the whole workflow. If it disagrees with `.pebble/AGENTS.md`, the guide is right.

<!-- pebble-guidance: 1 -->
