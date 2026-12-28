# The engine

For people who change the code. How the numbers were found: **(M)** measured on one Mac on 28 December 2026, **(R)** read, **(C)** concluded.

| Folder | What it is |
|---|---|
| `core` | everything that thinks. No dependency, no standard library, no unsafe code |
| `cli` | reads folders, prints. Depends on `core` only |
| `web` | the module for the browser (`src`), its worker, the page's side of it (`engine.js`) |
| `pack` | makes the file with the lists |
| `proof` | attacks: planted mistakes, damage, a real project, the comparison with the official check. `proof/odd`: pieces of code that look odd and are right |
| `data` | lists, replacements, hints, as they go into program and page. Their form: `data/FACTS-FORM.md` |

## 1. The rules

1. **Only what cannot be right is called "breaks".** Whatever is not known has the type `Any`, and nothing is said about it.
2. **Four levels.** `breaks`: it cannot work with this version. `rule`: the version rule in the code forbids the step. `old`: deprecated. `look`: a person has to decide. Only `breaks` changes the exit code.
3. **Wrong references that sleep are `look`.** OpenTofu reads the content of a `dynamic` block only when the block is really made. A wrong reference there can live for years. The same for members of a loop. So do names behind `[*]`, behind a calculated key, and outputs of a module with `count` or `for_each`: OpenTofu looks them up only while calculating (HCL, `SplatExpr`, `ConditionalExpr`), and `tofu validate` calls such code valid. They are `breaks` only where they are surely calculated: a fixed `count = 2` for `[*]`, and outside of loops, conditions and blocks that may have no copies.
4. **`try` and `can` are respected.** Inside them a missing part of an object may be intended. A missing attribute of a resource is still wrong, because OpenTofu checks it before it calculates (R, `evaluate_valid.go`).
5. **Extra names inside `{ }` are `look`, not `breaks`:** OpenTofu throws them away without a message (R, go-cty, `conversion_object.go`).
6. **A file that cannot be read silences "missing"** in its folder. So does a `terragrunt.hcl` with `generate`, and a pasted piece of code.
7. **Names newer than our lists.** When the code names no version, we assume the newest list. A name that no version ever had and that looks like no other one is then `look`: "a newer version may have it".
8. **The language may be newer than this tool too.** An unknown function or setting is `look`: "this tool does not know ...".
9. **The version:** what the person says, then the lock file, then the newest version that the rules allow. A called folder takes the version of its caller. For a step without a lock file we start at the newest allowed version *before* the big step, because `>= 5.0` would otherwise mean "already there".
10. **Wrong before the step** is shown on its own and not counted as broken by it. The exit code is still 1. Not when the code has arrived in the new version already (chapter 5).
11. **"Did you mean"** only when no other version knows the name. If one does, we say where it was and what replaces it.
12. **The patch** writes, without `--with-update`, only what also works with the version of today. In both cases all of this must hold: the record says `safe`, the new name exists in the new version, it does not stand there already, the file is no JSON, and a second check of the changed text finds fewer places and none of a new kind.
    With `--with-update` the version rule is opened too: `~> 5.80` becomes `~> 6.0`, `>= 5.0, < 6.0` becomes `>= 5.0, < 7.0`; when the folder (or one that it calls) gets a name that only the new version has, the lower end goes up: `>= 6.0, < 7.0`. Every other form is left for a person. Lines around a change keep the columns of `fmt` when they had them before (`patch/write.rs`).
13. **"Fine" only for what was checked.** Every answer says how many of how many names. 100 % is written only for all of them.

14. **Loops:** `for_each` takes a map or a set of texts, never a list, and never stands beside `count` (`breaks`). `x[*].id` over something with `for_each`, `each.values` and `count.idx` are `look`: `tofu validate` lets the first one pass, and only `plan` stops.
15. **"Did you mean"** looks for one or two wrong letters first, then for names that differ in whole words (`security_group_ids`, `vpc_security_group_ids`). Words in common are only a hint: they never turn `look` into `breaks`.

Sources: OpenTofu, MPL-2.0, read on 28 December 2026 (commit 4a6a490e): `evaluate_valid.go`, `validate_traversal.go`, `blocktoattr`, `module_merge.go`, `parser_config_dir.go`, `parse_ref.go`, `functions.go`, `node_resource_validate.go`, `eval_for_each.go`. No code was copied. The source of Terraform was not opened.

## 2. What it reads

- `.tf`, `.tofu`, `.tf.json`, `.tofu.json`, `.terraform.lock.hcl`, `.terraform/modules/modules.json` with the modules that `init` has put there. A `.tofu` file replaces the `.tf` file of the same name.
- Everything of the language: heredocs, templates with `%{if}` and `%{for}`, for expressions, conditions, splats, `dynamic`, functions, comments, Windows line ends, byte order mark. At most 120 brackets inside each other.
- Override files, several folders, modules in the project with variables and outputs, `count` and `for_each`, provider aliases, `import`, `check`, `ephemeral`.
- Links to folders and files (the command follows them), and local modules above the given folder.
- Never: `.git`, `node_modules`, `.terraform/providers`, files above 4 MB, more than 256 MB together.

## 3. Command line

`check`, `upgrade TO`, `range`, `patch TO [--with-update] [--write]`, `history NAME`, `versions`. A folder, a `.zip`, or `-` for a piece of code from standard input.

`--format text | json | github | markdown | sarif`. `github` writes notes beside the lines (GitHub shows 10 errors and 10 warnings of one step (R), so breaks come first). `markdown` is the report for a comment or for `$GITHUB_STEP_SUMMARY`.

A terminal shows the end first, so the text ends with the answer: how many places break, and the commands to type next. Above it stand one line with a sign for each file, the places (broken ones last), and above these the notes and what was not checked. `patch` writes the diff to standard output and everything else beside it.

| Exit code | Meaning |
|---|---|
| 0 | nothing breaks in what was checked |
| 1 | something breaks, or was wrong before and still is. `patch`: places that break are left |
| 2 | not possible: no files, unknown version, nothing could be checked |
| 3 | only with `--strict`: nothing breaks, but not everything was checked, or a name stands in none of the lists |

Text from the code is cleaned before it is printed (one line, no control signs, no backticks), so that a pull request from a stranger cannot steer a terminal, a build log or a comment. Tested.

## 4. The interface for the page

`engine.js` (the page), `worker.js` (its worker), `engine.wasm`, `lists.bin.gz`, `replacements.json`, `hints.json`.

```js
const engine = startEngine({ module, worker, lists, facts });  // bytes, text, ArrayBuffer, [ArrayBuffer, ArrayBuffer]
await engine.ready;                       // answer to { do: 'versions' }, or { error }
readDrop(event.dataTransfer)              // call it at once inside the drop event; gives [{ path, file }]
readInput(input.files)                    // the same for <input multiple> and <input webkitdirectory>
await engine.add(files);                  // also [{ path, text }]; .zip files are opened. Gives { taken } or { error }
await engine.ask(question);               // one JSON answer
await engine.forget();                    // forget the files, keep the lists
engine.last                               // { ms, memory } of the last answer
```

- For a pasted piece of code use the path `piece.tf`.
- After a stop in the middle the answer is `{ error: { code: 'engine_stopped' | 'memory' } }`. A new worker starts by itself; add the files again.
- The module imports nothing. The page should also forbid connections with a Content-Security-Policy: `script-src 'wasm-unsafe-eval'`, `worker-src blob:`. The worker inherits it. Reading a public project from a link needs `connect-src` for that one address; this is the job of the page.

### Exported functions of the module

`room(bytes) -> place`, then one of `take_lists()`, `take_facts()`, `take_file(path_bytes)`, `take_zip()`, `ask() -> bytes`; `answer() -> place`, `forget()`, `memory_is_full()`, `memory`.

### Questions

| `do` | other keys |
|---|---|
| `check` | `version`, `strict`, `lang`, `form`, `all` |
| `upgrade` | `to` (6, 6.20, 6.20.0, latest), `from`, `strict`, `lang`, `form`, `all`; with `form: text` also `call`: folders and options for the commands that the text proposes |
| `range` | `version`, `lang`, `form` (`json`, `text`) |
| `patch` | `to`, `from`, `lang`, `with_update` |
| `history` | `name` (`aws_eip` or `data.aws_region`), `lang`, `form` (`json`, `text`) |
| `versions`, `files` | what the lists hold; what was read, with roots and versions |

`lang`: `en` or `ar`. `form`: `json` (default), `text`, `github`, `markdown`, `sarif`; every form but `json` gives `{ text, exit }` in English.

### Answer to `check` and `upgrade`

```json
{ "do": "upgrade", "tool": "0.1.0",
  "lists": { "provider": "hashicorp/aws", "count": 193, "oldest": "4.67.0", "newest": "6.75.0", "date": "...", "source": "..." },
  "roots": [ { "folder": "", "version": "5.100.0", "how": "the version in the lock file", "to": "6.75.0" } ],
  "counts": { "breaks": 2, "rule": 5, "old": 15, "look": 0, "wrong_before": 0, "patch": 14,
              "files": 56, "lines": 3450, "names": 2511, "names_checked": 2499, "percent": 99 },
  "places": [ { "level": "breaks", "code": "no_argument", "file": "batch.tf", "line": 9, "column": 3, "end_line": 9, "end_column": 34,
                "text": "`x` is not an argument of `aws_y.z`.", "more": ["Write `name_prefix` instead."],
                "source_line": "  x = 1", "name": "aws_y.x", "in": "resource", "read_more": "https://...", "planned": "7.0.0", "patch": true } ],
  "wrong_before": [ "the same form" ],
  "general": [ { "text": "...", "since": "6.0.0", "read_more": "https://..." } ],
  "not_checked": [ { "code": "skip_type", "text": "...", "names": 12, "items": ["`aws_x`"], "places": [ { "file": "...", "line": 1 } ] } ],
  "verdict": { "code": "fine | fine_all | breaks | only_before | nothing", "text": "...", "checked": "...", "never": "..." },
  "exit": 1 }
```

- Names from the code stand between backticks in every sentence. The page splits there and puts them into `<bdi><code dir="ltr">`.
- `name`, `in`, `read_more`, `planned`, `patch` are missing where they have no meaning. `places` of a reason holds at most 50.
- `range`: `start`, `highest`, `highest_is_newest`, `lowest`, `lowest_is_oldest`, `next` and `before` (`{ version, places }` or `null`), `sure`, `unsure`, `unsure_text`, `open_rules`, `wrong_now`, `not_checked`, `percent`.
- `patch`: `to`, `changed` (names), `changed_rules` (version rules), `files` (`{ file, text }`), `diff`, `done`, `left`.
- `history`: `events` (`{ version, what, path, kind, text }`), every one of them. The page and the text of the command put the same change of the same name into one line when it stands in more than three blocks: one new name in `aws_wafv2_web_acl` stands in 396 of them.
- `error`: `{ "error": { "code", "text" }, "exit": 2 }`; codes `no_lists`, `no_files`, `no_type`, `version`, `question`, `form`.
- Never write "all is fine" when the code is `fine`: that means "in what was checked". Show `checked` beside it always.

## 5. More about the answers

| Where | What | Why |
|---|---|---|
| every place | `block` (address of the block around it), `since`, `do`, `to`, `more_codes` | the page can write "vpc is now domain" without reading our sentences |
| `roots` | `how_code`: `given`, `lock`, `rules`, `before`, `newest`, `none` | |
| `files` | `paths`: the files with own code | one line for each in the picture |
| new question `types` | `version` (empty: newest). Gives `whole` and `named` | "Is my resource inside?" |
| `history` | `versions` (`whole`, `name`, `no`, `unsure`), `names`; the event `first` | a gap between two lists is no news |
| `not_checked` | `skip_from`: the version of today has no list | "wrong today" cannot be told from "broken by the step" |
| `verdict.checked` | another sentence when a file could not be read as a whole | "100 %" beside an unread file was wrong |
| `.zip` | one folder around everything is taken off the paths | a patch must fit inside the project |
| `patch` on the command line | names old places that are left, not only broken ones | nothing is left out in silence |

| Where | What |
|---|---|
| Reading | spaces and comments before `(`, `[`, `.` and `::` do not count, nor line breaks while a bracket is open (HCL, `parser.go`). `x.*.block.0.name` goes into each member |
| Override files | only the ending of the name is taken off (OpenTofu, `parser_config_dir.go`) |
| Values | the type `Own` remembers from which resource a value comes, through outputs of modules in the project, local values, loops and functions. So old names, advice and patch work there |
| Loops | a wrong name behind the value of a loop is `look` |
| `import` | the type in `to` is compared. `action`, `moved`, `removed`, `list`, `action_trigger`: reason `skip_block` |
| Counting | `skip_behind`, `skip_elsewhere`: names whose value or declaration nobody can know. They count in the second number of "Checked" |
| Files not read | `Session::not_read(path, why)`, in the module `not_read(0..3)`, in a list for `engine.add()` as `{ path, left }` with `large`, `closed`, `link`, `many`. Reasons `skip_file`, `skip_closed`, `skip_link`, `skip_many`. Nothing is called missing in such a folder. Error code `not_read` when nothing else is there |
| Templates | `*.jinja`, `*.tpl.tf`, `*.tf.tmpl` and the like: reason `skip_template`, for their folder and the one above. `.tftpl` alone is none |
| `upgrade` on code that has arrived | `how_code: "arrived"`, no `wrong_before`, hints of the last big step |
| Unknown version of today | `skip_from`, `skip_from_rule`, `skip_from_unclear`. A rule for one version counts as this version |
| Sentences | `gone_since` only when the version is certain, else `gone_by`; `required_since` names both versions; `read_instead`, `take_out` |
| Verdict | `unknown_names`: names that no list has. With `--strict` exit 3 |
| `roots` | `counts` for each folder; `added`: folders read because others call them |
| `counts` | `patch` counts names only; `patch_now`: those that work today; `patch_rules`: version rules that the patch opens; in each place, also of the level `rule`, `patch_when`: `now` or `update` |
| `patch` | `with_update`; the answer has `from`, `changed_now`, `later`, `exit`; the command adds `written`. A comment above the diff when something needs the update |
| Markdown | the words of the page as heading, how much was checked directly below. Never "safe" or "yes" |
| Command | faults as JSON with `--format json`; options and forms that do not belong to the command are refused |
| `hints.json` | `unless` takes `path=value`; `null` counts as not written |

## 6. The lists

One file for all versions; its exact form stands at the top of `core/src/lists/write.rs`. Names are stored once; a block that occurs often is stored once; a changed block as "like number 812, plus `region`". A resource is unpacked when it is asked for. The file may be packed with gzip.

Three states for each type and version, because this is where false alarms would come from: **not there** (only when the list of the version is complete), **there, content unknown**, **no answer**. `tfblink-pack` refuses a "complete" list with too few types; this caught a cut off file during the work (M).

All 193 versions that the public project has (4.67.0 and 5.3.0 to 6.75.0, 2,476 types) take 257,651 bytes packed. Opening them takes 5 ms, unpacking one version 9 ms (M, on GitHub's computers).

**From the store to the product, one line:** `tfblink-pack data/lists.bin --store FOLDER --date ... --source ... && gzip -9n data/lists.bin`

## 7. Proofs

`./check.sh` runs the tests of this project. `proof/run.sh` needs folders with public projects, which are not part of it. Last values (M):

| Test | Result |
|---|---|
| 50 public projects, each with its own version, 925 files, 148,293 lines | 0 breaks; 114,641 of 129,188 names checked (88 %) |
| planted mistakes, 12 kinds, 3,508 | 89.8 % as `breaks`, 98.8 % together with `look` (outputs of modules that may have no copies are `look`) |
| random damage in code, JSON, lists, .zip, questions | 0 stops in 112,910 cases |
| `range` against asking every version at which a type changes, for every type in the lists | the same answer (`cli/tests/range.rs`) |
| the same questions to program and module, 925 files | the same answers, letter by letter |

Released projects that many people use are taken as right, so every `breaks` there is looked at by hand.

**The official check** (`proof/validate`, workflow `truth`) runs on GitHub's computers, because OpenTofu and the provider are only there. Run 52216067706, 28 December 2026, OpenTofu 1.13.13, provider 6.75.0, all 193 versions (M):

| Question | Result |
|---|---|
| 84 public projects whose rule allows only version 5: our answer before the update, `tofu validate` after it | 134 places, the same on both sides. 95 stood in its first answer; 13 came up after its first errors were taken out, 26 after errors from before the update were taken out (run 52220054204: in the 22 projects with such errors nothing else was hidden behind them; one of them has a damaged JSON file and could not be emptied to the end) |
| 12 more projects | could not be compared: OpenTofu could not prepare them |
| 21 places in public modules and 67 odd pieces of right code | no `breaks` that the official check accepts |
| 300 planted mistakes | 289 seen by both, 7 by the official check only after a second question (it passes by blocks behind a `dynamic` of the same name), 3 only `look` with us, 1 not comparable, 0 missed |
| the patch for three projects, then `tofu fmt` | nothing to change |
| the same 50 public projects, fetched again, 930 files | 0 breaks; 114,700 of 129,295 names checked |
| 701 files | `check` 0.19 s, `upgrade` from 5.100.0 0.34 s, `patch` 0.65 s, `range` 0.38 s |

Added after this run: rules 14 and 15 of chapter 1. In 177 folders of public projects and odd pieces they change no answer (354 answers of the program before and after, the same places and sentences), so the numbers above stand; the official check has not judged these rules yet.

The 84 projects were found by a text search for names that the upgrade guide calls gone, so this says little about rare names. In one of them six more places stood inside modules of others; they are visible only after `init`.

**What it cannot see**:

- outputs of modules that are not among the files: 0 of 228. After `init` they are there and are checked;
- names inside free values such as `environment { variables = { ... } }`: 0 of 296. Nobody could;
- deeper parts of local values (103 of 281) and of variables (131 of 299), mostly inside `try`, `merge`, `for` or `any`;
- which values are allowed, which arguments exclude each other, what a new default does. Every answer says this in its last sentence;
- the settings of `provider "aws"` and the names of its functions: the public lists do not have them, our own will.
