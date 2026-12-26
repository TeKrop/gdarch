---
icon: lucide/clipboard-list
tags:
  - Explanation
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

A tangle violation is reported on its first member in path order that isn't
an external file. A tangle made only of external files isn't reported.

## Selection

A rule reports everything it finds. Selection then decides which violations
the output shows, in this order:

```mermaid
flowchart TD
    accDescr: Each violation the rules found passes four checks in order. It is dropped when it is in an external file, in the rule's exclude or under an inline allow. Otherwise, when the baseline accepts it, it is counted apart as baselined if it touches the focus. When the baseline doesn't accept it, it is reported if it touches the focus. A violation outside the focus is not reported.
    found(["Violations the rules found"]) --> external{"In an external file?"}
    external -->|yes| gone(["Dropped"])
    external -->|no| exclude{"In the rule's exclude?"}
    exclude -->|yes| gone
    exclude -->|no| allow{"Under an inline allow?"}
    allow -->|yes| gone
    allow -->|no| baseline{"Accepted by the baseline?"}
    baseline -->|yes| focusBaselined{"Touches the focus?"}
    baseline -->|no| focusShown{"Touches the focus?"}
    focusBaselined -->|yes| baselined(["Baselined, counted apart"])
    focusShown -->|yes| shown(["Reported"])
    focusBaselined -->|no| hidden(["Not reported"])
    focusShown -->|no| hidden
    class found dRules
    class external,exclude,allow,baseline,focusBaselined,focusShown,baselined,shown dResults
    class gone,hidden dNeutral
```

The baseline matches against every violation in the project, so the focus
never changes which ones it accepts. The focus then picks which reported
violations, baselined violations and stale entries count.

A dropped, excluded or allowed violation appears in no output and never goes
into the baseline. A per-rule `exclude` and an inline `# gdarch:allow` that
hide nothing give a warning on stderr. An allow in a file that the rule's
`exclude` already covers hides nothing, so it warns too. [Suppressions and
baseline](../suppressions.md) shows how to write both.

## Baseline

`gdarch-baseline.json` records how many violations of each rule, path and
key the project accepts, or for a threshold rule the measured value. A check
hides a violation when the baseline accepts every one of its keys, and
counts it as baselined. When the check finds a key more often than its
entry allows, it reports every occurrence. Those violations fail the run only
at `error`. An entry that matches nothing, or allows more than the
check found, is stale. A stale entry inside the focus fails the check, so
the baseline only shrinks.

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
gdarch sorts violations by path, line, column, end, rule and message, so output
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

[Exit codes](../output.md#exit-codes) lists what each code means. A run moves through the stages in order, and each exit code is a final state:

```mermaid
stateDiagram-v2
    accDescr: A run goes through finding the root, reading the baseline and the config, discovering files, extracting and building the graph, checking the rule settings, running the rules and filters, and printing the outcome. Finding, reading, discovering, checking the settings and running the rules can each end in exit 2 with the error on stderr. After printing, the run exits 1 for a violation at error outside the baseline or a stale entry, and 0 otherwise.
    finding: Finding the root
    reading: Reading the baseline and the config
    discovering: Discovering
    analyzing: Extracting and building the graph
    reviewing: Checking the rule settings
    checking: Running the rules and filters
    reporting: Printing the outcome
    state errors <<choice>>
    [*] --> finding
    finding --> reading: every path is in the same project
    finding --> exit2: a path is missing, in no project, or in another project
    reading --> discovering: both are valid, or absent
    reading --> exit2: a malformed file, an unknown key or a bad value
    discovering --> analyzing: every project file is read
    discovering --> exit2: a file or folder can't be read
    analyzing --> reviewing
    reviewing --> checking: every setting fits the project
    reviewing --> exit2: a glob or a variable matches no project file
    checking --> reporting
    checking --> exit2: a malformed inline allow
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
    class reading,reviewing,checking dRules
    class reporting,exit0,exit1 dResults
    class exit2 dError
```

Extraction and resolution never fail. A script that doesn't parse gives
partial facts, and a reference that doesn't resolve gives no dependency.

## Errors

An error stops the check before it prints anything, and exits with code 2.

| Error | When |
|---|---|
| path | A command-line path doesn't exist, isn't inside any project, or lies in a different project than the first path |
| I/O | A project file or folder can't be read. The error names the file and gives the OS's reason. |
| config | A config, baseline or inline allow is wrong. `gdarch.toml` can have an unknown key, a `res://` path, an unknown preset or rule, or a bad value. A rule setting can miss the project, such as a glob that matches no project file. An inline allow can be malformed. `gdarch-baseline.json` can be malformed or have an unknown field or `baseline_version`. The error names the file, line and column. |
