//! `concise`: one line per violation, its related lines indented below. A
//! tangle shows one shortest cycle through `path` and counts the rest. A
//! threshold violation shows its first few related lines and counts the rest.
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

use super::note;
use super::style::{self, DIM, PATH, paint};
use crate::model::{Related, Violation};

pub(super) fn write(out: &mut impl fmt::Write, violations: &[Violation]) -> fmt::Result {
    for violation in violations {
        header(out, violation)?;
        if !violation.members.is_empty() {
            tangle(out, violation)?;
            continue;
        }
        if violation.value.is_some() {
            threshold(out, violation)?;
            continue;
        }
        for related in &violation.related {
            related_line(out, related)?;
        }
    }
    Ok(())
}

/// The violation's first line, `path:line:col: error[rule-id] message`: the
/// path bold, the colons cyan, and `error[rule-id]` in the level's style.
pub(super) fn header(out: &mut impl fmt::Write, violation: &Violation) -> fmt::Result {
    let colon = style::colon();
    write!(out, "{}", paint(PATH, &violation.path))?;
    if let Some(line) = violation.line {
        let column = violation.column.unwrap_or(1);
        write!(out, "{colon}{line}{colon}{column}")?;
    }
    let level = violation.level.label();
    let id = paint(
        style::level(violation.level),
        format!("{level}[{}]", violation.rule),
    );
    writeln!(out, "{colon} {id} {}", violation.message)
}

/// `    path:line -> target (kind)`, with the arrow and the kind dimmed.
pub(super) fn related_line(out: &mut impl fmt::Write, related: &Related) -> fmt::Result {
    let colon = style::colon();
    let note = note(related, "", DIM);
    writeln!(out, "    {}{colon}{} {note}", related.path, related.line)
}

/// Each hop of one shortest cycle, at its first dependency in sort order,
/// then a line counting the file pairs and files the cycle leaves out.
fn tangle(out: &mut impl fmt::Write, violation: &Violation) -> fmt::Result {
    let pairs: BTreeSet<(&str, &str)> = violation
        .related
        .iter()
        .filter_map(|related| Some((related.path.as_str(), related.to.as_deref()?)))
        .collect();
    let cycle = shortest_cycle(&violation.path, &pairs);
    for hop in cycle.windows(2) {
        let first = violation
            .related
            .iter()
            .find(|related| related.path == hop[0] && related.to.as_deref() == Some(hop[1]));
        if let Some(related) = first {
            related_line(out, related)?;
        }
    }
    let hops = cycle.len().saturating_sub(1);
    let more_pairs = pairs.len().saturating_sub(hops);
    if more_pairs == 0 {
        return Ok(());
    }
    let files = match violation.members.len().saturating_sub(hops) {
        0 => "the same files".to_string(),
        n => format!("{n} more {}", plural(n, "file", "files")),
    };
    let more = format!(
        "... {more_pairs} more {} between {files}, see --format full",
        plural(more_pairs, "dependency", "dependencies")
    );
    writeln!(out, "    {}", paint(DIM, more))
}

/// The most related lines `concise` prints for a threshold violation, such
/// as the files a `fan-in` counts. A hub file can have hundreds.
const THRESHOLD_EXAMPLES: usize = 3;

/// The first [`THRESHOLD_EXAMPLES`] related lines, then a line counting the
/// files left out.
fn threshold(out: &mut impl fmt::Write, violation: &Violation) -> fmt::Result {
    for related in violation.related.iter().take(THRESHOLD_EXAMPLES) {
        related_line(out, related)?;
    }
    let more = violation.related.len().saturating_sub(THRESHOLD_EXAMPLES);
    if more == 0 {
        return Ok(());
    }
    let more = format!(
        "... {more} more {}, see --format full",
        plural(more, "file", "files")
    );
    writeln!(out, "    {}", paint(DIM, more))
}

const fn plural<'a>(count: usize, one: &'a str, many: &'a str) -> &'a str {
    if count == 1 { one } else { many }
}

/// One shortest cycle from `start` back to it, as the files on it with
/// `start` at both ends. Breadth-first over sorted successors, so ties go to
/// the first path in sort order.
fn shortest_cycle<'a>(start: &'a str, pairs: &BTreeSet<(&'a str, &'a str)>) -> Vec<&'a str> {
    let mut parent: BTreeMap<&str, &str> = BTreeMap::new();
    let mut queue = VecDeque::from([start]);
    while let Some(file) = queue.pop_front() {
        let successors = pairs
            .range((file, "")..)
            .take_while(|(from, _)| *from == file)
            .map(|&(_, to)| to);
        if successors.clone().any(|to| to == start) {
            return trace_back(start, file, &parent);
        }
        let unseen: Vec<&str> = successors.filter(|to| !parent.contains_key(to)).collect();
        for &to in &unseen {
            parent.insert(to, file);
        }
        queue.extend(unseen);
    }
    Vec::new()
}

/// The cycle that closes at `last`, read back through `parent` to `start`.
fn trace_back<'a>(start: &'a str, last: &'a str, parent: &BTreeMap<&str, &'a str>) -> Vec<&'a str> {
    let mut cycle = vec![start, last];
    while let Some(&previous) = parent.get(cycle[cycle.len() - 1]) {
        cycle.push(previous);
    }
    cycle.reverse();
    cycle
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A threshold violation whose related entries come from `users`.
    fn threshold_violation(users: &[&str]) -> Violation {
        let related = users.iter().map(|user| Related {
            path: (*user).to_string(),
            line: 2,
            to: Some("score.gd".to_string()),
            note: "preload".to_string(),
        });
        Violation {
            rule: "fan-in",
            path: "score.gd".to_string(),
            message: "depends".to_string(),
            value: Some(users.len()),
            related: related.collect(),
            ..Violation::default()
        }
    }

    fn concise(violation: &Violation) -> String {
        let mut out = String::new();
        write(&mut out, std::slice::from_ref(violation)).unwrap();
        anstream::adapter::strip_str(&out).to_string()
    }

    #[test]
    fn a_threshold_violation_shows_three_files_and_counts_the_rest() {
        let text = concise(&threshold_violation(&[
            "a.gd", "b.gd", "c.gd", "d.gd", "e.gd",
        ]));
        let lines: Vec<&str> = text.lines().skip(1).collect();
        assert_eq!(
            lines,
            [
                "    a.gd:2 -> score.gd (preload)",
                "    b.gd:2 -> score.gd (preload)",
                "    c.gd:2 -> score.gd (preload)",
                "    ... 2 more files, see --format full",
            ]
        );
        let one_more = concise(&threshold_violation(&["a.gd", "b.gd", "c.gd", "d.gd"]));
        assert!(
            one_more.ends_with("... 1 more file, see --format full\n"),
            "{one_more}"
        );
        let all = concise(&threshold_violation(&["a.gd", "b.gd", "c.gd"]));
        assert!(!all.contains("more"), "{all}");
    }

    #[test]
    fn shortest_cycle_takes_the_shortest_then_the_first_in_sort_order() {
        let pairs = BTreeSet::from([
            ("a", "b"),
            ("a", "c"),
            ("b", "d"),
            ("c", "d"),
            ("d", "a"),
            ("b", "a"),
        ]);
        assert_eq!(shortest_cycle("a", &pairs), ["a", "b", "a"]);
        let pairs = BTreeSet::from([("a", "c"), ("a", "b"), ("b", "d"), ("c", "d"), ("d", "a")]);
        assert_eq!(shortest_cycle("a", &pairs), ["a", "b", "d", "a"]);
    }
}
