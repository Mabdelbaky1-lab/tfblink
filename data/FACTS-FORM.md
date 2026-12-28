# The form of replacements.json and hints.json (what the engine reads)

The engine ignores fields that it does not know, so a record may carry more.
Keys are read as written here. A record that the engine cannot use is refused with a reason; the test `the_facts_can_be_used` fails then.

## replacements.json: a name is gone or old, and we know what to write instead

```json
{ "form": 1, "provider": "hashicorp/aws", "replacements": [
  { "id": "eip-vpc",
    "in": "resource", "type": "aws_eip", "path": "vpc",
    "where": "set",
    "old_since": "5.0.0", "gone_since": "6.0.0",
    "do": "value", "to": "domain", "values": { "true": "\"vpc\"" },
    "to_since": "5.0.0",
    "safe": true,
    "text": "Write domain = \"vpc\".", "text_ar": "...",
    "source": "https://... (read on 2026-12-28)" }
] }
```

| Field | Meaning |
|---|---|
| `in` | `resource`, `data`, `ephemeral`, `provider` |
| `type` | exact name; `"*"` for every type (only with `do: "say"`) |
| `path` | argument or block, deeper parts with a dot: `lifecycle_rule.prefix`. Empty: the type itself |
| `where` | `set` (written in a block), `read` (used in an expression, as in `x.y.name`), `both` (default) |
| `old_since`, `gone_since` | first version that calls it deprecated / that no longer has it. May be missing; the lists decide, this is for people |
| `do` | `rename`: same value, new name. `value`: new name and the value from `values`; any other value: say it, do not write it. `into`: the same value as an argument of a block beside it. `remove`: the line has no effect and can go. `move`: another resource takes over. `say`: only the text |
| `to` | the new name (last part only, same depth), for `into` block and argument (`cpu_options.core_count`), for `move` the new resource type |
| `with` | only for `into`: the patch writes this one only where that name (its old or new form) stands beside it, because alone it did nothing |
| `to_since` | first version that knows the new name. The engine writes nothing for a step to an older version |
| `safe` | `true` only when the meaning stays exactly the same. The patch touches only these |
| `planned` | `{ "version": "7.0.0", "what": "gone" }` or `"other meaning"`: shown with old names as "planned", never as "will" |
| `no_effect` | `true`: the provider takes the name and does nothing with it (since `gone_since`). Shown under "look" |
| `list_shows` | `false`: the lists do not mark it as old; the engine then says it from `old_since` on |
| `text`, `text_ar` | one short sentence, code names in backticks |

### `into`: how the patch writes it

All lines for the same block in one resource become one block, at the place of the first line and with its indent. Comments behind the lines go with them, and so do comments directly above every line but the first. A block that stands there already takes the lines when the names are not in it. Left for a person: a `dynamic` block of that name, two blocks, JSON, a value over several lines, parts in an override file, and a name that `ignore_changes` holds (moved alone, the value would count again).
A name that is read (`aws_instance.a.cpu_core_count`) needs a record of its own with `"where": "read"`: a block is a list there (`cpu_options[0].core_count`).

### Versions that were taken back

```json
"withdrawn": [ { "version": "6.1.0", "take": "6.2.0", "source": "https://..." } ]
```
Beside `replacements`. Nobody is sent to such a version, and whoever has it is told to take the other one.

## hints.json: what no list can show (new defaults, new meanings)

```json
{ "form": 1, "provider": "hashicorp/aws", "hints": [
  { "id": "s3-default-x", "in": "resource", "type": "aws_s3_bucket", "path": "acl",
    "when": "missing", "equals": null,
    "since": "6.0.0",
    "text": "...", "text_ar": "...", "source": "https://..." }
] }
```

`when`: `present` (path is written), `missing` (path is not written), `equals` (path is written with the literal value `equals`), `read` (path is used in an expression), `always` (the block exists), `import` (the type stands in `to` of an `import` block). Hints under the key `later` are read too.
`unless`: a list of paths; where one of them is written, the hint is not shown; `path=value` counts only with this value. `null` counts as not written. `stops`: `true` when `tofu plan` can end with an error there.
A hint counts for a step FROM to TO when FROM < `since` <= TO. `path` may be empty with `always`.
With an unknown value (`var.x`) an `equals` hint is still shown, with the words "if the value is ...".
A hint that belongs to no block of the code (for example about the command itself): `"in": "all"`, `"when": "always"`.
