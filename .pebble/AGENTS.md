This project uses `cargo pebble` for task tracking. Use `cargo pebble --help` to see available commands.

## Task state travels with the code

A task's status is a line in a file on your branch, not a ticket in a separate system.

- **The branch that finishes a task also marks it `done`.** Commit the status along with the work. Don't wait for the merge, and don't leave it for a follow-up: merging is what makes the task done on `main`.
- **A branch shows its own state.** Finished work that hasn't merged is `done` on its branch and still `todo` on `main`. That is correct, not stale.
- **The same goes for every other change to a task.** New tasks, decisions and progress notes are commits too, and reach others only when they merge.
