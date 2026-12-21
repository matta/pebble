# Pebble Graph Semantics & Logic Layer

This document defines the core logic and graph traversal rules for Pebble. Instead of preemptive validation and complex domain logic, Pebble relies on pure, strict graph evaluations to determine task execution states.

## The One True Edge (`needs`)

Pebble models relationships using a pure directed graph.
* **Single Structural Edge**: There is exactly one structural edge: `needs` (dependencies).
* **Collapsing Hierarchy and Temporality**: Both hierarchical composition (Epics and subtasks) and temporal ordering (execution steps) are collapsed into this single edge.
    * If Task E is an Epic requiring tasks X and Y, Task E simply lists `needs: [X, Y]`.
    * If Task B must wait for Task A, Task B lists `needs: [A]`.
This severely simplifies traversal rules by completely eliminating the need for cascading effective statuses or mixed loop handling between different edge types.

## Absolute Readiness Rule

Readiness is computed strictly at read time, not stored or cascaded.
* **Rule definition**: A task is `ready` if and only if:
    1. Its local status is actionable (`todo` or `in_progress`).
    2. **EVERY** task listed in its `needs` array exists.
    3. **EVERY** task listed in its `needs` array has a terminal status (`done` or `canceled`).

## Computed Graph Fields

The following fields are derived at read time and included in every `TaskObject` emitted by the CLI. They are never stored in frontmatter.

* **`is_ready`** — `true` when the task satisfies the Absolute Readiness Rule above; `false` otherwise.
* **`blocked_by`** — The subset of this task's `needs` that are either missing (no file with that ID exists) or non-terminal (status is `todo` or `in_progress`). When `blocked_by` is empty and the task's own status is actionable, `is_ready` is `true`.
* **`blocking`** — The list of non-terminal (`todo` or `in_progress`) task IDs whose `needs` array directly includes this task's ID (the inverse edge of `needs`). Terminal dependents are excluded because concluded work cannot be blocked.

## Permissive Writes, Strict Evaluation

Pebble embraces a "Permissive Writes, Strict Evaluation" philosophy for authoring the graph, treating the CLI not as a strict compiler, but as a fluid evaluation engine.
* **Dangling Pointers**: If a user references a dependency that does not exist, the task is strictly **NOT ready**. The read path simply views it as a missing prerequisite without panicking.
* **Cyclic Dependencies**: If a user authors a dependency cycle (e.g., A depends on B, B depends on A), neither node will ever satisfy the readiness rule. Therefore, neither will ever surface in the "ready" queue. It naturally and perfectly models a deadlock.
The write path allows these structures without failing. Preemptive validation and cycle breaking are intentionally omitted. `pebble check` reports both, and `pebble check --fix` never rewrites dependency edges.

## Starvation Prevention

An urgent task can need a task that nobody marked as urgent. If Pebble looked only at each task's own priority, the urgent task would starve: its blocker would wait behind everything else. So Pebble works out how urgent each task is from the whole graph, every time it reads the tasks. It never stores the result.

`pebble next` and `pebble list` put tasks in this order:

1. **Inherited urgency**: a task counts as urgent as the most urgent open task that is waiting for it, directly or indirectly.
2. **Own priority**: among those, the task with the more urgent priority of its own comes first.
3. **Unblocks more work**: then the task that more open tasks are waiting for, directly or indirectly.
4. **Age**: then the older task.

A lower `priority` is more urgent. A task without a priority sorts as if it had priority 100, just after the least urgent value, 99. This also applies to `--sort priority`.

`pebble list` also shows a task after the tasks in its `needs`, if they are in the list too. This comes before the four rules above. The order within a cycle is unspecified.
