//! `concise`: one line per violation, its related lines indented below. A
//! tangle shows one shortest cycle through `path` and counts the rest.
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

use super::style::{self, COLON, DIM, PATH, paint};
use crate::model::{Related, Violation};

pub(super) fn write(out: &mut impl fmt::Write, violations: &[Violation]) -> fmt::Result {
    for violation in violations {
        header(out, violation)?;
        if !violation.members.is_empty() {
            tangle(out, violation)?;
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
    let colon = paint(COLON, ":");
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
    let colon = paint(COLON, ":");
    write!(out, "    {}{colon}{} ", related.path, related.line)?;
    match &related.to {
        Some(to) => {
            let kind = format!("({})", related.note);
            writeln!(out, "{} {to} {}", paint(DIM, "->"), paint(DIM, kind))
        }
        None => writeln!(out, "{}", related.note),
    }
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
