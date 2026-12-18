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

- **Save fixtures from the current JSON writer** before anything changes it. Include what HEAD writes for short and long lists, unknown fields and non-ASCII titles.
- Save Prettier's version of all three starting formats in RFC section 7.2 under every option set there: HEAD's JSON, the new writer's YAML (once it exists), and hand-written YAML. A script regenerates them with a pinned Prettier. Rust tests must not need Node.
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
- Read scalars as text: `title: no`, `id: 0123`, `id: 3e8` and unquoted timestamps are strings.
- Aliases to scalars can be resolved through `AnchorRegistry`.
- Per-field results, not all-or-nothing: the caller needs to know which fields were bad (RFC section 5.4).
- `byte_offset_to_line_column` gives positions for findings. Add one line for the opening `---`.

## `yaml-edit` behavior seen on 0.3.6 (re-check on the version used)

- `map.set(key, &built_sequence)` writes unquoted items in JSON and unindented dashes in YAML. Set an empty `Sequence::new_flow()` or `Sequence::new_pending_block()`, fetch it back, then push.
- `set` on a JSON-style value writes non-ASCII text as `\xEB`: valid YAML, but not JSON. To control quoting, set a placeholder and then call `Scalar::set_value` with text we rendered.
- Writing a number through `set_value` made later JSON keys unquoted. Use `Mapping::set(key, i64)`.
- Removing the last key of a multi-line JSON block, or the last item of a multi-line JSON list, pulls the closing bracket up a line. Valid but ugly.
- `"\ud83d\ude80"` reads as those literal characters, with no error. Decode double-quoted scalars containing `\ud` through `serde_json`.
- Comments above a deleted key stay behind.
- Generated output is not stable under Prettier, and nodes copied from JSON stay JSON-style. New files need our own writer, about 70 lines.
- Prettier prefers double quotes, unless that needs more escaping than single quotes (a title with more `"` than `'`).

JSON input does not have to stay strict JSON after an edit (RFC section 3.2), so drop any workaround that exists only for that.

Reference code from the prototype, which passed the sample set. `dq` renders a double-quoted scalar, and `quoted` picks quotes to match the old value:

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
    let raw = self.quoted(s.last().as_ref(), v);
    s.push("x");
    if let Some(YamlNode::Scalar(x)) = s.last() { x.set_value(&raw) }
}
fn remove_item(&self, key: &str, v: &str) {
    let Some(YamlNode::Sequence(s)) = self.map.get(key) else { return };
    let Some(mut i) = s.values().position(|n| n.as_scalar().is_some_and(|x| x.as_string() == v)) else { return };
    // Removing the last item of a multi-line flow list glues `]` to the previous line:
    // overwrite it with its neighbour and remove that one instead.
    if s.is_flow_style() && i > 0 && i + 1 == s.len()
        && let (Some(YamlNode::Scalar(p)), Some(YamlNode::Scalar(l))) = (s.get(i - 1), s.get(i)) {
        l.set_value(&p.value());
        i -= 1;
    }
    s.remove(i);
}
```

## Verify before saving

Re-parse the edited text. The intended fields must have their new values, and every other field, known or unknown, must be unchanged, including bad values that were already there. `yaml-edit` was still fixing data-damaging bugs in October 2026, so this is not optional.

## Checklist

- [ ] Fixtures and regeneration script
- [ ] Parse and read, with per-field problems and positions
- [ ] Edits: replace, insert, delete, append, remove an item, create a list; removing the last item removes the key
- [ ] Verification, with a test that forces a bad edit
- [ ] Writer for new files, stable under Prettier's default options, and its output added to the fixtures
- [ ] Edit matrix from RFC section 7.1 with all five assertions, using `serde-saphyr` as the independent parser
- [ ] Random edits (section 7.3). The prototype's 500,000 did not check untouched lines; these must.
- [ ] Real files as extra input: the 67 tasks in `docs/pebble/active` as JSON, and as YAML at commit `ad3b8bd`

Keep each Rust file under the 2,500-token limit that `cargo xtask check` enforces.
