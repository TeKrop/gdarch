---
icon: lucide/clipboard-list
---

# :lucide-clipboard-list: Results {.domain .domain-results}

## Violation

One place where a rule's check fails.

| Field | Meaning |
|---|---|
| rule | The rule's ID |
| level | `warn` or `error` |
| path | The project file it's reported on |
| line, column | Where in that file, or none for a violation about a whole file or tangle |
| message | One sentence that states the problem |
| members | For a tangle, its member files, otherwise empty |
| related places | Other places the violation points to. For a tangle, every dependency between two of its members. |
| baseline keys | What the baseline matches on, each a path and a key. For a tangle, one key per pair of member files that depend on each other. |

## Baseline

`gdarch-baseline.json` records how many violations of each rule, path and
key the project accepts, or for a threshold rule the measured value. A check
hides a violation when the baseline accepts every one of its keys, and
counts it as baselined. A key found more often than its entry allows fails
every occurrence. An entry that matches nothing, or allows more than the
check found, is stale and fails the check, so the baseline only shrinks.

A tangle violation is reported on its first member in path order that isn't
an external file. A tangle made only of external files isn't reported.

## Focus

The files and folders named on `gdarch check` are the focus. gdarch still
analyzes the whole project, but it reports a violation only when its path or
one of its related places is a focus file or lies in a focus folder. Only
reported violations count in the summary and the exit code. With no path,
with the project root or with its `project.godot`, the focus is the whole
project, even next to other paths. A focus path that
holds no project file, such as one `exclude` or `.gdignore` removes, gives a
warning on stderr: `x.gd is not a project file`.

## Outcome and summary

The outcome is everything a check found: the sorted violations and a summary.
gdarch sorts violations by path, line, column, rule and message, so output
never depends on the order the rules ran in.

| Summary count | Meaning |
|---|---|
| errors | Violations at `error` that the baseline doesn't hide |
| warnings | Violations at `warn` that the baseline doesn't hide |
| baselined | Violations the baseline hides |
| files | Project files analyzed |
| gd, tscn, tres | Files of each kind, which add up to `files` |
| unparsed | Scripts, scenes and resources that failed to parse |
| unresolved | References gdarch couldn't resolve |

## Output

The default format, `regular`, prints a header line per violation, then the
related places indented below it, then a blank line and two summary lines:
what gdarch read and how long it took, then what it found. A last line names
the rules it reported, so the reader can open their pages with `gdarch rule`. A tangle can hold
many dependencies, so `regular` prints one shortest cycle through the
violation's file and counts the dependencies it leaves out. When two cycles
are equally short, the one that comes first in path order wins, so the choice
is stable across runs. `--format concise` prints only the first line of
each violation, so each violation is one line for `grep` or `wc -l`.

## Exit codes

| Code | Meaning |
|---|---|
| 0 | No violation at `error` outside the baseline, and no stale baseline entry |
| 1 | At least one violation at `error` outside the baseline, or a stale baseline entry |
| 2 | gdarch couldn't run the check |

A run moves through the stages in order, and each exit code is a final state:

```mermaid
stateDiagram-v2
    finding: Finding the root
    discovering: Discovering
    analyzing: Extracting and resolving
    checking: Running the rules
    reporting: Printing the outcome
    state errors <<choice>>
    [*] --> finding
    finding --> discovering: every path is in the same project
    finding --> exit2: a path is missing, in no project, or in another project
    discovering --> analyzing: every project file is read
    discovering --> exit2: a file or folder can't be read
    analyzing --> checking
    checking --> reporting
    reporting --> errors
    errors --> exit1: a violation at error outside the baseline, or a stale entry
    errors --> exit0: none
    exit0: Exit 0
    exit1: Exit 1
    exit2: Exit 2, the error on stderr
    exit0 --> [*]
    exit1 --> [*]
    exit2 --> [*]
    class finding,discovering dProject
    class analyzing dGraph
    class checking dRules
    class reporting,exit0,exit1 dResults
    class exit2 dError
```

Extraction and resolution never fail. A script that doesn't parse gives
partial facts, and a reference that doesn't resolve gives no dependency.

## Errors

An error stops the check before any rule runs, and exits with code 2.

| Error | When |
|---|---|
| path | A command-line path doesn't exist, isn't inside any project, or lies in a different project than the first path |
| I/O | A project file or folder can't be read. The error names the file and gives the OS's reason. |
| config | `gdarch.toml` has an unknown key, a `res://` path, an unknown preset or rule, or a bad value, an inline allow is malformed, or `gdarch-baseline.json` is malformed or has an unknown field or `baseline_version`. The error names the file, line and column. |
