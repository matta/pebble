---
id: pebl-z5qhkimoq6e
title: Escape control characters in task data that text output prints
status: done
created_at: 2026-12-19T22:54:27.383491+00:00
modified_at: 2026-12-20T00:17:05.457411+00:00
resolved_at: 2026-12-20T00:17:05.457398+00:00
tags:
  - bug
---

## Problem

Pebble reads tasks with odd or invalid values, then prints them to the terminal as they are. A task file from an untrusted repository can recolor, hide or forge output.

Tested at 80ef004 with escape sequences in every field, piped through `cat -v`:

| Output | Printed raw |
|---|---|
| `list`, `next`, `search` | ID, title |
| `show` | ID, title, body |
| `check` | IDs in "Dangling reference in 'needs'", file names |
| `update`, `archive` | ID, in "Updated task" and "Archived" |
| Errors from loading the tasks | File names |
| `show` with an unknown ID | The ID from the command line |

A newline in a title also splits the line, so a title can forge a second task in `list`:

    Y t^[[31mred
    line2 (Todo)

Already escaped: the tags and the blocking lists in `show`, which are printed with `{:?}`, and unknown keys in `check`, which use `escape_debug()`.

The table is what was tested, not a full audit. `check --fix` and the other error messages that include a task ID, such as those in `validate_task_references`, were not.

## Decisions

Made by the user on 2026-12-19:

- Because Pebble accepts and works on invalid tasks, it must escape their values when it prints them in any form other than JSON. JSON already escapes control characters.
- Text goes through a writer that sanitizes it, as in jj. Commands use plain `write!` and `writeln!`, and ask the writer for color. Errors go through it too.
- Plain `eyre` replaces `color-eyre` in the `pebble` crate. Errors start with `Error:`. The source line and backtrace show only with `RUST_BACKTRACE` set. Panics use Rust's default message, which isn't sanitized.
- Clippy's `print_stdout` and `print_stderr` enforce it.
- `show --path-only` stays raw, because scripts open that path.
- clap keeps printing its own errors and help.
- Control characters show as symbols such as `␛`, and bidirectional controls as `�`. Newlines and tabs stay in bodies, but not in IDs, titles and file names. This applies to piped output too.

## Result

`crates/pebble/src/output.rs` has the writer, and `docs/cli-contract.md` specifies the behavior under Text Output and Errors. Found while building it:

- The writer uses `anstream`, as clap does, to decide when to drop color.
- A newline could still forge a line in an error, so `main.rs` indents every line after the first.
- The Clippy lints are attributes in `lib.rs` and `main.rs`, not workspace lints, because `xtask` prints too. `xtask` also keeps `color-eyre`.

## Research

By Claude on 2026-12-19, at 42b755e. Written before the decisions above.

### Why the current code invites mistakes

- There are 27 `print!`, `println!` and `eprintln!` calls in `crates/pebble/src`, two of which print JSON. Each text one has to remember to escape, and nothing fails when one forgets.
- Errors are the larger source. Messages are built with `format!` and `eyre!` throughout the code, from IDs, paths and command-line values, and printed much later in `main.rs`.
- Escaping while building a message is the wrong layer, because the same message can go to JSON. `check` escapes unknown keys that way, so `check --json` reports the key `k<ESC>[31m` as the literal text `k\u{1b}[31m`. In the same output, the ID in a dangling `needs` comes through correctly:

      "message":"Dangling reference in 'needs': 'n\u001b[32m' not found"
      "message":"Unknown frontmatter key: 'k\\u{1b}[31m'"

- Pebble's own text has no control characters except newlines. The colors come only from `color-eyre` and clap. So any other control character in a finished line came from data, and it can be escaped without knowing which part of the line was data. This holds only until something adds color.

### Options

1. **One output module.** All text goes through a few functions, such as `line(...)`, which escapes everything including newlines, and `block(body)`, which keeps newlines and tabs. One `line` call prints exactly one line.
    - For: small, no dependency, and it covers strings built with `format!` elsewhere, including errors if `main.rs` uses it.
    - Against: a stray `println!` bypasses it, unless the Clippy lints forbid that. Colors added later would need a way to be marked.
2. **A template library**, with an escaper that runs on every `{{ value }}`. Candidates are `minijinja` 3.1.0 and `askama` 0.16.1, with about 21 million recent downloads each, and `tera` 2.4.0, with 9 million.
    - For: values are escaped by default, and the layout is in one place.
    - Against: errors don't go through templates. It adds a dependency and templates for about 15 simple lines. These libraries solve keeping the template's markup while escaping the data, and Pebble has no markup.
    - Not checked: that `minijinja` and `askama` accept a custom escaper. This is believed to be true but wasn't tested or looked up.
3. **Types that can't be printed raw.** Wrap `id`, `title`, `needs` and `tags` in a type without `Display`, so that `{title}` doesn't compile and the caller has to pick an escaped form.
    - For: the compiler enforces it, in errors too.
    - Against: it touches most of the code and the structs in `docs/schema.md`. Paths stay easy to print raw through `.display()`.
    - A variant whose `Display` escapes would change less code, but `to_string()` would then return an escaped ID, which could end up in a lookup or a file.
4. **Filter the stream.** `anstream` 1.0.1, already in `Cargo.lock` through clap, can strip ANSI sequences from everything written.
    - For: nothing to remember at each call.
    - Against: it removes sequences instead of showing them, and a newline in a title still forges a line.

`os_display` 0.1.4 also came up. It quotes file names and arguments for display, so it fits paths better than titles.

Claude recommended option 1. The user asked for the options to be recorded as open research instead.

### How other Rust projects do it

Read from each project's main branch on 2026-12-19.

- **[jj](https://github.com/jj-vcs/jj/blob/main/cli/src/formatter.rs)** wraps the output stream. Commands use plain `write!` and `writeln!`, and the writer replaces each ESC byte with the visible `␛`. Color never travels in the text: callers push and pop labels, and the writer adds the color itself. It prints errors, their causes and hints through the same writer, in about 40 lines in [`command_error.rs`](https://github.com/jj-vcs/jj/blob/main/cli/src/command_error.rs), and lets clap render clap's errors. When the output is piped without color, it isn't sanitized. Only ESC is replaced, so a newline in a value still gets through.
- **[fd](https://github.com/sharkdp/fd/blob/master/src/sanitize.rs)** wraps each value, `sanitize_for_term(&name, is_terminal)`, and also only for a terminal. Its list covers control characters, bidirectional controls and invisible characters. Error messages were missed at one point: [issue 2119](https://github.com/sharkdp/fd/issues/2119), now closed.
- **[eza](https://github.com/eza-community/eza/blob/main/src/output/escape.rs)** escapes file names one by one, and colors the escaped characters differently.
- **[rustc](https://github.com/rust-lang/rust/blob/master/compiler/rustc_errors/src/emitter.rs)** replaces control characters with symbols such as `␛`, and bidirectional controls with `�`.
- **[gitoxide](https://rustsec.org/advisories/RUSTSEC-2024-0364)** and **[tracing-subscriber](https://rustsec.org/advisories/RUSTSEC-2025-0055)** didn't handle it, and got security advisories. The gitoxide one is Pebble's case: an untrusted repository that fakes output.
- Cargo, uv and ruff turn on Clippy's `print_stdout` and `print_stderr`.

None of those read uses a template library for this.

This suggests a simpler form of option 1, as in jj: a writer that sanitizes whatever passes through, used with ordinary `writeln!`, instead of `line` and `block` functions. Errors would be simpler too if `main.rs` printed the chain through that writer and Pebble replaced `color-eyre` with plain `eyre`. The workarounds below are needed only to keep `color-eyre`'s report. Newlines in titles would need separate handling, in `task_line` and `show`. Not prototyped.

### What to escape

- `escape_debug()` also escapes quotes, which would make ordinary titles such as `Don't leave duplicates` ugly. Escaping only control characters avoids that.
- In a title, ID, tag or file name, newlines and tabs need escaping too. A body keeps them.
- Unicode's bidirectional controls can reorder the text on a line, and `char::is_control` doesn't match them.

### Boundaries with code that colors

Tested on 2026-12-19 with a probe program, using `color-eyre` 0.6.5 and `clap_builder` 4.6.10.

Order matters: escape the data, then add color, then drop the color if the output isn't a terminal. Once color and data are in one string, nothing can tell our escape sequences from the data's. So option 1 can only take text that has no color in it yet.

| Layer | Job | Must not |
|---|---|---|
| Commands, error messages | Build plain text with raw values | Escape or color, because JSON uses the same strings |
| Output module | Escape, then color, then print | Accept text that is already colored |
| Stream (`anstream`, if colors are added) | Drop color when piped | Be relied on for safety |

**`color-eyre`** builds the report and colors it in one step, and colors it even when piped. By default, data inside the report comes out raw, and escaping the result breaks its colors. Two ways around that both worked in the probe:

- **Escape first, keep the colors.** When `main.rs` prints an error, it copies the error chain with every message escaped, and hands the copy to `color-eyre` with `report.handler().debug(&escaped, f)`. This takes about 20 lines. The report looks as it does today. Text passed to `.note()` isn't part of the chain, so it has to be escaped where it is attached. `scan_for_check` is the only such place.
- **Drop the colors.** With `HookBuilder::default().theme(Theme::new())`, the report is plain text that can go through `block`, notes included. This is simpler, and gives up most of the reason to use `color-eyre`.

Either way, a newline in a value can still add a line to the report. `display_location_section(false)` and `display_env_section(false)` remove the `Location:` and `RUST_BACKTRACE` lines, whichever is chosen.

**Panics** go through `color-eyre`'s own hook, straight to stderr, so they bypass the output module. A panic message can contain data. Neither way of handling errors escapes it.

**clap** builds, colors and prints its own errors and help. The only outside data in them is the command line. `to_string()` gives an error without escape sequences, including those in the data. `render().ansi()` keeps both, and `print()` writes that to a terminal. That last step is from reading the code, not from a test on a terminal. Either let clap print, trusting the command line, or print `to_string()` through `block` and lose clap's colors.

### Related: `init` writes invalid TOML

Filed as `pebl-hyctcnemr48`. The same habit of pasting values into text, on the input side. `run_init` in `commands_write.rs` builds `config.toml` with `format!`, so `pebble init --issue-prefix 'a"b'` exits 0 and writes:

    issue-prefix = "a"b"

`pebble list` then fails with a TOML parse error. Escaping output doesn't fix this. Writing the file with a TOML serializer would.

## Checklist

- [x] Research the options
- [x] Get the user's decisions on the open questions
- [x] Add the writer, in `output.rs`
- [x] Print all text from commands through it
- [x] Print errors through it, and replace `color-eyre`
- [x] Make `check --json` report unknown keys without double escaping
- [x] Turn on the Clippy lints
- [x] Specify the escaping in `docs/cli-contract.md`
