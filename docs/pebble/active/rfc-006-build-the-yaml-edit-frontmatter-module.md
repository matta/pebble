---
{
  "id": "pebl-mdfwef73bt",
  "title": "RFC 006: Build the yaml-edit frontmatter module",
  "status": "todo",
  "created_at": "2026-12-18T20:18:58.803848+00:00",
  "tags": [
    "rfc006"
  ]
}
---

Implements RFC 006 (`docs/rfcs/006-lenient-yaml-frontmatter.md`) sections 3, 6.1, 7.1 and 7.3. Commands do not use the module until the next task.

## Scope

One module wraps `yaml-edit`: parse, read fields, edit, verify, and write new files. Nothing outside it names a `yaml_edit` type, so the library can be replaced. The fallback is `serde-saphyr` for reading plus our own byte splicing (RFC section 6.2).

## Do these first

- **Save golden fixtures from the current JSON writer** before anything changes it, guided by Pebble's own task repository (short and long lists, unknown fields, colons/`#349`/quotes, non-ASCII titles). Golden files act as an independent correctness oracle—never relying on `yaml-edit` to grade itself.
- Save Prettier's version of the representative fixtures in RFC section 7.2 (HEAD JSON with defaults, new writer's YAML on the repo-guided corpus with defaults, and the combined option set across HEAD JSON / new YAML / hand-written YAML). A small script regenerates them with a pinned Prettier; Rust tests must not need Node.
- Pass `--no-config --no-editorconfig` in that script, so local settings can't change the fixtures.

What Prettier 3.10.3 did to sample frontmatter:

- Default: trailing commas, short lists collapsed to one line, and **long JSON lists moved below their key**, as `"needs":` and then an indented `[` on the next line. A title containing `"` became single-quoted, with `'` doubled.
- `singleQuote`: also single-quotes JSON **keys** (`'id': 'pebl-1'`).
- `proseWrap: always`: folds a long title over several lines, in JSON as well as YAML. Replacing a title must remove all of its lines.
- `tabWidth: 4`: indents JSON and block lists by four.
- `trailingComma: none`, `printWidth: 200` and `endOfLine: crlf` each changed the samples too.
- No effect on the samples: `bracketSpacing`, `useTabs`, `objectWrap`, `quoteProps`, `trailingComma: es5`, and `printWidth: 40`.

## Parsing

- Confirm `file.to_string() == raw`, reject multiple documents, and require a mapping at the root.
- **Always run `yaml_edit::validator::Validator`** and reject on errors. The parser alone accepts `title: a: b`, `{"a": 1 "b": 2}`, `[a,,b]` and duplicate keys (it uses the first).
- Read scalars as text: `title: no`, `id: 0123`, `id: 3e8` and unquoted timestamps are strings. Unquoted YAML null (`null`, `~`, blank) is absent, never the string `"null"`.
- Reject YAML anchors (`&a`), aliases (`*a`), merge keys (`<<`), and explicit YAML tags (`!!str`, `!custom`) on parse—no `AnchorRegistry` needed. Back this with a parser fuzz test confirming cyclic/pathological anchors and tags are rejected safely.
- Fail closed on any invalid known field (wrong type, shape, range, or blank required field); only absent `created_at` remains optional so `check --fix` can backfill it. Record unknown key names for `check` without failing normal loads.
- `byte_offset_to_line_column` gives positions for findings. Add one line for the opening `---`.

## `yaml-edit` behavior seen on 0.3.6 (re-check on the version used)

- `map.set(key, &built_sequence)` writes unquoted items in JSON and unindented dashes in YAML. Set an empty `Sequence::new_flow()` or `Sequence::new_pending_block()`, fetch it back, then push.
- `set` on a JSON-style value writes non-ASCII text as `\xEB`: valid YAML, but not JSON. To control quoting, set a placeholder and then call `Scalar::set_value` with text we rendered.
- Writing a number through `set_value` made later JSON keys unquoted. Use `Mapping::set(key, i64)`.
- Removing the last key of a multi-line JSON block, or the last item of a multi-line JSON list, pulls the closing bracket up a line. Valid but cosmetic—accept this rather than swapping values with the previous item (which would corrupt inline comments, quoting, and anchors).
- `"\ud83d\ude80"` / `"\uD83D\uDE80"` (UTF-16 surrogate pairs) read as literal escape text with no error. Decode UTF-16 surrogate pairs directly (case-insensitive `\uD800`–`\uDFFF`, not via `serde_json`, which rejects valid YAML-only escapes like `\xEB` or `\_` in the same string).
- Comments above a deleted key stay behind.
- Generated output is not stable under Prettier, and nodes copied from JSON stay JSON-style. New files need our own writer, about 70 lines, scoped to stay Prettier-default-stable on the repo-guided corpus.
- Prettier prefers double quotes, unless that needs more escaping than single quotes (a title with more `"` than `'`).

JSON input does not have to stay strict JSON after an edit (RFC section 3.2), so drop any workaround that exists only for that. Replaced scalars do not try to preserve the old quote style: flow/JSON mappings double-quote strings, and block YAML uses the new-file scalar formatter (plain when safe, double-quoted otherwise).

Reference code from the prototype (fixed to remove all duplicate occurrences and without the comment-corrupting swap hack):

```rust
fn put_raw(&self, key: &str, raw: &str) {
    if !matches!(self.map.get(key), Some(YamlNode::Scalar(ref s)) if !s.is_null() && !s.is_block()) {
        self.map.set(key, "x");
    }
    if let Some(YamlNode::Scalar(s)) = self.map.get(key) { s.set_value(raw) }
}
fn append(&self, key: &str, v: &str) {
    if !matches!(self.map.get(key), Some(YamlNode::Sequence(_))) {
        let s = if self.map.is_flow_style() { Sequence::new_flow() } else { Sequence::new_pending_block() };
        self.map.set(key, &s);
    }
    let Some(YamlNode::Sequence(s)) = self.map.get(key) else { return };
    let raw = self.format_scalar(v);
    s.push("x");
    if let Some(YamlNode::Scalar(x)) = s.last() { x.set_value(&raw) }
}
fn remove_item(&self, key: &str, v: &str) {
    let Some(YamlNode::Sequence(s)) = self.map.get(key) else { return };
    while let Some(i) = s.values().position(|n| n.as_scalar().is_some_and(|x| x.as_string() == v)) {
        s.remove(i);
    }
}
```

## Verify before saving

Re-parse the edited text with `yaml-edit` + `Validator`. Confirm that the edited known fields have their intended values, untouched known fields are unchanged, and the set of unknown top-level key names is intact. Byte-level preservation of untouched lines and unknown values is covered by golden-file, `serde-saphyr`, and fuzz tests.

## Checklist

- [ ] Golden fixtures (guided by Pebble's own repo) and Prettier regeneration script
- [ ] Parse and read (fail-closed on bad known fields; absent `created_at` optional; reject anchors, aliases, merge keys, and explicit YAML tags), with line positions
- [ ] Edits: replace (flow double-quoted / block writer-formatted), insert, delete, append, remove all matching items, create a list; removing the last item removes the key
- [ ] Lightweight read-back verification (known fields + unknown key set), with a test that forces a bad edit
- [ ] Writer for new files, stable under Prettier's default options on the repo-guided corpus
- [ ] High-value surgical edit tests against golden outputs and `serde-saphyr` as an independent oracle
- [ ] Parser fuzz test (seeded with disabled/pathological inputs like cyclic anchors, expansion bombs, explicit tags, invalid surrogates to ensure clean rejection without panics/hangs) + bounded edit property test strictly over the supported YAML/JSON subset checking untouched lines
- [ ] Real files as extra input: the 67 tasks in `docs/pebble/active` as JSON, and as YAML at commit `ad3b8bd`

Keep each Rust file under the 2,500-token limit that `cargo xtask check` enforces.
