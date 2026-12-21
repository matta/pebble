---
id: pebl-bcy9uneidqn
title: Improve the development workflow in this repo
status: done
priority: 10
created_at: 2026-12-21T15:16:38.412267+00:00
modified_at: 2026-12-21T18:05:12.955261+00:00
resolved_at: 2026-12-21T18:05:12.955251+00:00
---

Add and change project rules for what is and isn't worth doing.

## Problem

The backlog comes from code reviews, not from using Pebble. Seen at `bc09e83`, from git history and the user's Claude and Antigravity sessions since December 17:

- 11 of the 12 older open tasks are review findings. Eight came from two reviews run with `--include-nits --include-pre-existing`, one of them also with `--max-findings all`.
- `AGENTS.md` says to file every bug that a branch won't fix, and `/next-pebble` says not to pass tasks over. So reviews create tasks, and the tasks create more code to review.
- Non-test code grew from about 4,000 to 7,300 lines, and tests from 5,100 to 13,600.
- `docs/cli-contract.md` was cut from about 5,100 words to 3,900 on December 19, and is back to 4,570. The rule to ask before adding a promise is only in `.agents/checks/specifications.md`.
- Six of the 11 review findings argue that the code breaks a promise in the contract. It says "Where it is silent, the implementation may choose", but it is rarely silent.
- Agents often overbuild without asking, and the user finds out afterwards: "have we made the code complex for no good reason?", "we're way off into nit land".

What already helped: the user's last three Antigravity runs of `/next-pebble` asked for an honest cost/benefit check first. One canceled a task, one shipped a small fix, and one stopped to report.

## Decisions

Made by the user on 2026-12-21:

- **Purpose:** Pebble is a tool that the user maintains for their other repositories, continuously but sporadically.
- **The bar** for changing Pebble is the draft below. Rejected: also allowing cheap fixes of visible errors, because agents would argue that everything is cheap, and allowing only what the user asks for.
- **Tests:** still write a failing test first, but replace "Extensive test coverage is required for all new logic" with testing each behavior once.
- **A smaller specification:** it lists only what users and scripts can rely on, and unspecified behavior is not a bug. The rule is in the draft below, and the trim is a step of its own. Silence also means "leave it alone": when the contract didn't say what `next` returns if nothing is ready, agents changed it back and forth.
- **Old tasks:** a fresh agent judges them by the new rules, then they are canceled.
- **Stale files:** delete `conductor/`, `implementation_plan.md`, `docs/ux-for-agents.md` and `.jules/`.
- **Correctness:** the user enjoys it, for example no duplicate tags in task files, but can't say in advance which nits they want fixed. They also want protection from their own perfectionism.

Suggested by Claude, not yet confirmed by the user:

- **One nit per session** (confirmed, see Progress)**.** This answers the correctness point. Agents don't guess which nits matter: they mention them, and the user picks at most one per session. If the user picks more, the agent reminds them of the limit once, then does what they say.
- **Keep `pebl-457uapuuael`** (repeated `--need` and `--tag` values in `add`) as the user's first pick, since they named duplicate tags. Its scope stays `add`. Reporting duplicates in `check` would be a separate choice.
- **Leave `pebble guide` alone.** It also tells agents to file what they notice, but it ships to other repositories and says that a project's own rules win.
- **No new structure:** no protected test tier, because the specification decides which tests are protected. No decision records with trust levels, no `ARCHITECTURE.md` and no new Pebble features either. History shows no problem that they would have prevented. They were proposed in `docs/spike-workflow.md`, which was never committed.

## Draft for the top of AGENTS.md

> Pebble is a task tracker that the operator maintains for their own repositories. Work on it comes in bursts, sometimes months apart.
>
> A change is worth making if:
>
> - the operator asked for it,
> - it fixes something that went wrong in real use, here or in another repository, or
> - it stops Pebble from silently losing or corrupting tasks in ordinary use.
>
> Leave everything else alone, even if it is a real bug. Mention it in one line of your report, and don't file a task. If the specification promises otherwise, suggest loosening it. Full disks, broken symlinks and names that aren't UTF-8 are not ordinary use.
>
> The operator may pick one such leftover to fix per session. If they pick more, remind them of this limit once, then do what they say.
>
> The specification lists what users and scripts can rely on. Where it is silent, do whatever the simplest code does, as long as it doesn't lose tasks or report success after a failure. Unspecified behavior is not a bug, so don't file it, change it for its own sake, or write tests for it. If a test checks something unspecified and gets in the way, loosen or delete it.
>
> Ask before you add an option, a special case or a promise in `docs/`.

## Checklist

One commit per step.

- [x] **`AGENTS.md`:**
  - Add the draft above at the top.
  - Under "Sync discipline", replace the rule to file every bug with a pointer to the bar.
  - Replace the "extensive test coverage" sentence: test each behavior once, at the level where it would break, and don't test unspecified behavior or cases below the bar.
  - Add a short "Returning after a break" list: run `just gauntlet` and fix what broke, merge or close bot PRs, then run `cargo pebble next`. After the last break, a test with a hardcoded date had been failing since March 31, and 66 PRs were open.
- [x] **`.claude/skills/next-pebble/SKILL.md`:** before building, weigh the task against the bar. If it falls below, stop, report the cost and benefit, and recommend canceling. That is a normal result, not passing the task over. Change "File unrelated problems as new tasks" to match the bar.
- [x] **Stale files:** delete the four listed under Decisions, and remove the four mentions of `implementation_plan.md` from `AGENTS.md`. Its rules are already there, and its MVP task is done.
- [x] **Trim `docs/cli-contract.md`.** The user reviews this diff line by line.
  - Keep: the file format, JSON fields, commands and flags, what "ready" means, that urgent work and its blockers come first, how the config and paths are found, and zero or non-zero exit codes.
  - Cut: exit 1 versus 2, detailed tie-breaking, how filenames are built, which stream `init` writes to, and most of the `help-json` section, which already says it isn't a contract.
  - `docs/graph-semantics.md` and `docs/schema.md` repeat some of these promises, such as the full sort order. Trim them to match. Make `.agents/checks/specifications.md` agree with the new rule.
  - Don't change code or existing tests for this. Exit codes 1 and 2 can stay, just not as a promise. Tests get loosened only when they get in the way.
- [x] **Test the wording:** have a fresh agent judge the 12 older open tasks by the new rules. Don't show it this task, which holds the expected answers. If it disagrees with the list below, fix the wording or ask the user.
- [x] **Cancel** the tasks below the bar, with the reason in each. If a promise that one of them cites is still in the specification, propose looser wording to the user, or the next review will find it again.
- [x] **Archive:** run `cargo pebble archive`, in a commit with nothing else. About 55 closed tasks are old enough.

Expected result for the 12 older tasks:

| Task | Expected |
| --- | --- |
| `pebl-9qpf83q2z79` eyre or anyhow | Keep: the user raised it |
| `pebl-457uapuuael` repeated `--need` and `--tag` | Below the bar, but kept as the user's pick |
| `pebl-0cyf3pn67f5` "No repairs needed" | Borderline: ask the user |
| `pebl-5u22h18my4f` order in filtered lists | Cancel, cites the contract |
| `pebl-bunvz0866wx` `--sort -priority` | Cancel, cites the contract |
| `pebl-7bt3kjtek45` partial files after a failed `init` | Cancel |
| `pebl-o3c306yisov` existing `resolved_at` | Cancel, cites the contract |
| `pebl-q1rxj8w8w1x` dangling config symlink | Cancel, cites the contract |
| `pebl-u0n6ycqtzut` paths that aren't UTF-8 | Cancel, cites the contract |
| `pebl-tz019ai6jfb` empty `tasks-dir` | Cancel |
| `pebl-yzjndv07elt` `config get` with `--dir` | Cancel, cites the contract |
| `pebl-x0sd8i02fb0` `--config` in the hint | Cancel |

## Progress

2026-12-21:

- A fresh agent judged the 12 older tasks by the new rules at `06ce66b` plus the trimmed specification. It keeps `pebl-9qpf83q2z79` and puts the other 11 below the bar, including the borderline `pebl-0cyf3pn67f5`. That matches the list above, so the wording stays as it is.
- Nine tasks are canceled.
- `add` already stores a repeated `--tag` once. Only a repeated `--need` is still stored twice, which is harmless: `blocked_by` lists it once. So the reason to keep `pebl-457uapuuael`, duplicate tags, no longer applies.
- `docs/cli-contract.md` went from 4,568 words to about 1,400.

Decided by the user on 2026-12-21, after seeing the result:

- Keep the limit of one nit per session.
- Leave `pebl-457uapuuael` and `pebl-0cyf3pn67f5` open. Neither is to be canceled or fixed now.
- Drop the promise that `show --path-only` prints the path unchanged.
- Keep starvation prevention in the specification, with its reason and its order: inherited urgency, own priority, how much work a task unblocks, age. The first trim had cut most of it, but it is a key part of how Pebble works.
- A task without a priority sorts as if it had priority 100. That is what the code already did.
- Close the RFC process, because Pebble tasks replaced it. New designs go in a task. RFCs 001, 002, 004, 005 and 006 are now closed tasks with the tag `rfc`. RFC 003, an early version of `docs/cli-contract.md`, and the README are deleted.

## Review

The user reviewed each diff against `main`:

- [x] `docs/cli-contract.md`
- [x] `docs/graph-semantics.md`
- [x] `docs/schema.md`

## How to verify

- `just gauntlet` passes, and `git grep -nE "conductor|implementation_plan|ux-for-agents|\.jules" -- ':!docs/pebble'` finds nothing.
- After about ten more finished tasks, look at where the open tasks came from and whether `docs/cli-contract.md` grew. If reviews still fill the backlog, change the rules. Add more process only for a problem that actually happened.
