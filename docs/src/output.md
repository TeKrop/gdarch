---
icon: lucide/file-output
tags:
  - Reference
---

# :lucide-file-output: Output formats and exit codes

`gdarch check --format <format>` picks how violations print. The default is `regular`. The report goes to stdout. Warnings and config errors go to stderr, so a pipe or a redirect gets only the report.

`-o <file>` writes the output to a file instead, without color. The terminal then gets only the summary lines and, when they apply, the line naming the rules to read and the line on stale entries. In CI, `gdarch check --format json -o report.json` keeps the document for a later step and a readable summary in the log.

`-q` (`--quiet`) leaves the summary lines out of the terminal. The violations and stale entries still print, and in `github` so do the parse warning annotations. With `-o` the terminal gets nothing. Warnings still go to stderr, `json` keeps its whole document, and the exit code doesn't change.

`--statistics` prints the counts of the violations by rule, file, family and level instead of the violations, with the summary lines after them. On a large project it shows which rules and files to work on first, or which to baseline. `json` and `sarif` have no such form. See [`gdarch check`](cli/check.md).

| Format | Use it for |
|---|---|
| [`concise`](#concise) | One line per violation, for `grep` and `wc -l` |
| [`regular`](#regular) | Reading in a terminal |
| [`full`](#full) | Reading a violation with the source lines it points to |
| [`json`](#json) | Tools and scripts |
| [`github`](#github) | Annotations on a GitHub Actions run |
| [`sarif`](#sarif) | GitHub code scanning, which keeps alerts across runs |

Paths use `/` and no `res://`. The paths at the start of a line are relative to the folder you run gdarch from, so your terminal or editor can open them. `json` and the messages keep paths relative to the project root.

## `regular`

Each violation starts with a header line: the path, the line and column, the level, the rule ID in brackets and a message, as in `grown.gd:5:2:`. The column counts characters and points at the code the rule flags. In a `.tscn`, `.tres` or `project.godot` file it points at the start of the whole entry, a `[node]` header or a `key = value` line. A violation about a whole file or a cycle has no line, so its header starts with just the path. The indented lines below the header are the places the violation points to, such as the dependencies in a cycle. The samples set `dependency-cycle` to `error`, since the `strict` preset has it at `warn`:

```text
a.gd: error[dependency-cycle] 2 files depend on each other through 2 dependencies: a.gd -> b.gd -> a.gd
    a.gd:2 -> b.gd (class-ref)
    b.gd:2 -> a.gd (extends)
game/board.gd: error[dependency-cycle] 3 files depend on each other through 5 dependencies: game/board.gd -> game/card.gd -> game/board.gd
    game/board.gd:3 -> game/card.gd (preload)
    game/card.gd:3 -> game/board.gd (load)
    ... 3 more dependencies between 1 more file, see --format full

Checked 21 files (18 gd, 3 tscn) in 0.04s
Found 2 errors
Read the rule with gdarch rule dependency-cycle
```

The message of a cycle names one shortest loop through the reported file. The indented lines show each dependency on that loop, then count the dependencies it leaves out. A threshold rule such as `overloaded-script` prints its first 3 places and counts the rest.

After the violations, each [stale baseline entry](suppressions.md#stale-entries) prints a line with the rule ID `stale-baseline-entry`.

### The summary

The text formats end with a blank line and two summary lines:

```text
Checked 41 files (30 gd, 8 tscn, 3 tres) in 0.12s, 1 unparsed, 7 references not resolved, listed in --format json
Found 3 errors and 1 warning, and the baseline accepted 40 violations
```

- `Checked` counts the project files by kind, then the time the check took. `unparsed` counts the files gdarch couldn't parse, and the references not resolved are the ones it couldn't follow to a file, which `--format json` lists. Each count shows only when it isn't 0. When the project holds no `.gd`, `.tscn` or `.tres` file, gdarch also warns on stderr, naming the folder it checked.
- `Found` counts the errors and warnings outside the baseline, hidden ones included, and the stale baseline entries. With none it reads `All checks passed`. With `--min-level error`, the warnings it hides follow as `, N warnings hidden`. The count of [baselined](suppressions.md#the-baseline) violations, hidden from the report, follows as `, and the baseline accepted N violations`.

`concise`, `regular` and `full` add a third line when they show a violation of a built-in rule. It names the rules shown, so you can open their pages with `gdarch rule <id>`. When they show a stale baseline entry, a last line says to run `gdarch baseline`.

### Color

`--color <WHEN>` sets when the text formats use color, and the warnings on stderr follow it too. With `auto`, the default, they use color in a terminal that supports it. They print no color when the output is piped, when `NO_COLOR` is set or when `TERM=dumb`, and `CLICOLOR_FORCE` turns color on unless `NO_COLOR` is set. `--color always` colors the output even when it is piped, and `--color never` turns color off, whatever the environment says. Without color the spacing stays the same. `gdarch rule` takes the same flag.

`json`, `github` and `sarif` never use color, and the file `-o` writes never holds color.

## `concise`

The header line of each violation, with nothing below it:

```text
a.gd: error[dependency-cycle] 2 files depend on each other through 2 dependencies: a.gd -> b.gd -> a.gd
events.gd: error[dependency-cycle] 2 files depend on each other through 2 dependencies: events.gd -> hud.gd -> events.gd
```

## `full`

Each violation with the source lines it points to, in the style of the Rust compiler, and a blank line between violations:

```text
error[node-search]: `find_child("Player")` searches the tree for a node
 --> grown.gd:5:2
  |
5 |     find_child("Player")
  |     ^^^^^^^^^^^^^^^^^^^^
  |
help: Export a node property and assign the node in the scene that holds both
```

The carets underline the code the rule flags. In a `.tscn`, `.tres` or `project.godot` file they underline the whole entry. The `help` line says in one line how to fix the violation, and the rule's page gives the whole fix. A project rule has no help line.

A violation with no snippet, such as a cycle or a stale baseline entry, keeps the same header and a `-->` line with its path. A cycle then lists every dependency between its files: first the loop the message names, in order, then the rest in sort order.

## `json`

One pretty-printed document. [`schema/output-v3.json`](https://github.com/TeKrop/gdarch/blob/main/schema/output-v3.json) is its JSON Schema, and `gdarch --schema-version` prints the schema version the binary writes.

```json
{
  "tool": "gdarch",
  "version": "0.1.1",
  "schema_version": 3,
  "godot": {
    "version": "4.7",
    "declared": "4.7"
  },
  "summary": {
    "errors": 0,
    "warnings": 0,
    "hidden": 0,
    "baselined": 1,
    "files": 5,
    "gd": 5,
    "tscn": 0,
    "tres": 0,
    "unparsed": 0,
    "unresolved": 0
  },
  "violations": [
    {
      "rule": "overloaded-script",
      "level": "error",
      "path": "hub.gd",
      "message": "depends on 2 project files (max 1) and has 3 lines of code (min 3)",
      "docs_url": "https://tekrop.github.io/gdarch/rules/overloaded-script.html",
      "help": "Split the script so each part does one job and uses fewer files",
      "keys": [{ "path": "hub.gd", "key": "overloaded-script" }],
      "baselined": true,
      "related": [
        { "path": "hub.gd", "line": 2, "target": "grown.gd", "mechanism": "preload" },
        { "path": "hub.gd", "line": 3, "target": "swap.gd", "mechanism": "preload" }
      ]
    }
  ],
  "rules": {
    "overloaded-script": {
      "title": "A large script that depends on many files",
      "problem": "This script is over the limits for its length and the files it uses, so it probably does several jobs. A change to any of those files can break it."
    }
  },
  "stale": [],
  "warnings": [],
  "parse_warnings": [],
  "unresolved": []
}
```

### Fields

| Field | Meaning |
|---|---|
| `tool` | Always `gdarch` |
| `version` | The gdarch version that wrote the document |
| `schema_version` | The version of the document's shape, the number `gdarch --schema-version` prints |
| `godot.version` | The Godot version gdarch checked the project as: the `--godot-version` value, else the version `project.godot` declares, else the newest version gdarch supports |
| `godot.declared` | The first `X.Y` entry of `config/features` in `project.godot`, as written, or `null` when there is none. `--godot-version` doesn't change it. |
| `violations` | The violations, each with the fields below |
| `violations[].rule` | The rule ID |
| `violations[].level` | `error` fails the run, `warn` doesn't |
| `violations[].path`, `line`, `column` | Where the violation is, relative to the project root. A cycle or a whole-file violation has no `line` or `column`. |
| `violations[].node` | The node that a line in a `.tscn` is about. It is a path from the scene root, which `get_node()` on the root takes. `.` is the root. A `[node]` section gives itself, a `[connection]` its `from` node and an `[editable]` the node it names. Any other section, such as `[ext_resource]`, has no `node`. |
| `violations[].message` | What is wrong at that place |
| `violations[].docs_url` | The rule's page |
| `violations[].help` | The fix in one line |
| `violations[].keys` | The baseline entries the violation needs, each a path and a key |
| `violations[].members` | For a `dependency-cycle`, `class-ref-cycle` or `folder-cycle` violation, its sorted member paths |
| `violations[].cycle` | For the same violations, the members of the cycle that `message` names, in order, with the start at both ends |
| `violations[].pairs` | For the same violations, the `related` entries grouped by pair of members. Each pair has a `from`, a `to` and `related`, the positions of its entries in `violations[].related`, counted from 0. Every entry is in exactly one pair. |
| `violations[].related` | The other places the violation points to, such as each dependency in a cycle. An entry whose line is in a `.tscn` has a `node` too, as a violation does. |
| `violations[].baselined` | `true` when the baseline accepts the violation |
| `rules` | Each rule in `violations`, by rule ID. `title` says what the rule flags, and `problem` what is wrong and what it costs. For a project rule, `title` is its ID and `problem` its `message` in the config. |
| `summary` | The counts of the summary lines |
| `stale` | Baseline entries that match nothing or allow more than the check finds |
| `warnings` | Warnings that never change the exit code: config warnings, a declared Godot version that gdarch doesn't support, a focus path that is no project file, a project with no `.gd`, `.tscn` or `.tres` file, and a `class_name` or uid that an earlier file already declares |
| `parse_warnings` | Files gdarch couldn't parse |
| `unresolved` | References gdarch couldn't follow to a file |

`summary.unparsed` counts the files gdarch couldn't parse. They don't change the exit code, so a run can pass while part of a file went unchecked.

### Compared with the text formats

What sets `json` apart from the text formats:

- It keeps baselined violations, marked `"baselined": true`. `summary.errors` and `summary.warnings` count only the others.
- `--min-level error` leaves the warnings out of `violations`, baselined ones too. `summary.warnings` still counts them, and `summary.hidden` counts the ones outside the baseline.
- A `dependency-cycle`, `class-ref-cycle` or `folder-cycle` violation lists every dependency between its members in `related`.
- Only `json` has `rules`, `cycle`, `pairs` and `node`.
- `stale` lists the stale baseline entries as `gdarch-baseline.json` writes them.
- `unresolved` lists each reference gdarch couldn't follow. The text formats only count them.
- A violation with no line or column has no `line` or `column` field, rather than `null`. A project rule has no page and no help, so its violations have no `docs_url` or `help`.
- The summary holds no run time, so two runs on the same project print the same bytes.

Any change to the document's shape raises `schema_version`: a new field, a removed or renamed one, or a field whose meaning changes. The schema rejects fields it doesn't list, so a validator catches a document newer than it knows. [`schema/output-v1.json`](https://github.com/TeKrop/gdarch/blob/main/schema/output-v1.json) and [`schema/output-v2.json`](https://github.com/TeKrop/gdarch/blob/main/schema/output-v2.json) stay in the repo for documents with `schema_version` 1 and 2.

## `github`

One [workflow command](https://docs.github.com/en/actions/reference/workflows-and-actions/workflow-commands) per violation, which GitHub shows as an annotation on the file and line:

```text
::error file=app/missing.gd,line=3,col=22,endLine=3,endColumn=37,title=gdarch (missing-resource-path)::`res://gone.gd` names no file or folder%0Ahttps://tekrop.github.io/gdarch/rules/missing-resource-path.html
```

- An `error` violation becomes `::error` and a `warn` one `::warning`. `col`, `endLine` and `endColumn` mark the flagged code, as ruff sends them, so GitHub can highlight it. `title` holds `gdarch` and the rule ID, as `gdarch (missing-resource-path)`.
- The places a violation points to go on extra lines of the same annotation, so they don't use up GitHub's limit of 10 error and 10 warning annotations per step. The rule's page comes last.
- A parse warning becomes a `::warning`, and a stale baseline entry an `::error` on its file.
- Paths are relative to the current folder, not the project root. In Actions the current folder is the checkout, so GitHub shows the annotation on the file even when the project is in a subfolder.

The summary lines follow, without color.

## `sarif`

One [SARIF 2.1.0](https://docs.oasis-open.org/sarif/sarif/v2.1.0/sarif-v2.1.0.html) log, the format [GitHub code scanning](https://docs.github.com/en/code-security/code-scanning/integrating-with-code-scanning/sarif-support-for-code-scanning) reads. An annotation from `github` shows on one run only. Code scanning keeps an alert open across runs until a commit fixes it, and closes it then. Upload the log from a workflow. The upload needs the `security-events: write` permission:

```yaml
permissions:
  security-events: write
steps:
- run: gdarch check --format sarif -o gdarch.sarif
  continue-on-error: true
- uses: github/codeql-action/upload-sarif@v4
  with:
    sarif_file: gdarch.sarif
```

- Each result names its rule, and the log lists each rule with its summary, its one-line fix and its page. A project rule shows its `message` instead.
- A violation with no line, such as a cycle, points at line 1 of its file. GitHub needs a line.
- A folder cycle points at the file and line of its first dependency, since GitHub can't show a folder.
- The places a violation points to are related locations of the result.
- Baselined violations stay out, as in the text formats. A stale baseline entry is a result on its file. Parse warnings go only to stderr.
- Paths are relative to the current folder, as in `github`. When the current folder shares no prefix with the project, as on another Windows drive, a path is an absolute `file:` URI.

There are no summary lines, and `-q` keeps the whole log.

## Exit codes

| Code | Meaning |
|---|---|
| 0 | No `error` violation outside the baseline, and no stale baseline entry. Warnings don't fail the run. |
| 1 | At least one `error` violation outside the baseline, or a stale baseline entry. |
| 2 | The check couldn't run, for example because of no `project.godot` above the path, an unknown key in `gdarch.toml`, a failing project-rule example, a Godot 3 project, or a malformed baseline. It also exits 2 when it can't write the `-o` file, after the rules ran. |
| 101 | gdarch crashed. [Open an issue](https://github.com/TeKrop/gdarch/issues/new) with the output. |

- A file that fails to parse prints a warning and counts as `unparsed`. It never changes the exit code, so a check can pass while gdarch skipped part of a file.
- The other warnings, such as an [unused allow](suppressions.md#unused-allows-and-entries) or a `class_name` that two files declare, never change the exit code.
- `--error all` turns every warning into an error for one run. Setting a rule to `error` in `gdarch.toml` does the same for good. `--min-level error` hides the warnings and keeps the exit code.
- When you name files or folders, only the violations that touch them count. [Command line](cli/check.md) lists the options of `gdarch check`.
