//! `regular`, the default: one line per violation, its related lines
//! indented below. A tangle shows one shortest cycle through `path` and
//! counts the rest, by file or by folder group. A threshold violation shows
//! its first few related lines and counts the rest.
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

use super::note;
use super::style::{self, DIM, PATH, paint};
use crate::model::{MemberKind, Related, Violation, is_inside};

pub(super) fn write(out: &mut impl fmt::Write, violations: &[Violation]) -> fmt::Result {
    for violation in violations {
        header(out, violation)?;
        if !violation.members.is_empty() {
            match violation.member_kind {
                MemberKind::File => tangle(out, violation)?,
                MemberKind::FolderGroup => folder_tangle(out, violation)?,
            }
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

/// The violation's first line, `path:line:col: error[rule-id] message`, with
/// no line or column it doesn't know: the path bold, the colons cyan, and
/// `error[rule-id]` in the level's style.
pub(super) fn header(out: &mut impl fmt::Write, violation: &Violation) -> fmt::Result {
    let colon = style::colon();
    write!(out, "{}", paint(PATH, &violation.path))?;
    if let Some(line) = violation.line {
        write!(out, "{colon}{line}")?;
        if let Some(column) = violation.column {
            write!(out, "{colon}{column}")?;
        }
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
    more_line(out, violation, pairs.len(), cycle.len())
}

/// Each hop of one shortest folder cycle with its count of file pairs, then
/// a line counting the folder dependencies and groups the cycle leaves out.
fn folder_tangle(out: &mut impl fmt::Write, violation: &Violation) -> fmt::Result {
    let folder_dependencies = folder_dependencies(violation);
    let pairs: BTreeSet<(&str, &str)> = folder_dependencies.keys().copied().collect();
    let cycle = shortest_cycle(&violation.path, &pairs);
    for hop in cycle.windows(2) {
        let related = folder_dependencies.get(&(hop[0], hop[1]));
        folder_dependency_line(out, hop[0], hop[1], related.map_or(&[], Vec::as_slice))?;
    }
    more_line(out, violation, pairs.len(), cycle.len())
}

/// The line counting what the shown cycle of `cycle_len` members, its
/// start counted twice, leaves out of a tangle with `dependencies`. Nothing
/// when the cycle shows every dependency.
fn more_line(
    out: &mut impl fmt::Write,
    violation: &Violation,
    dependencies: usize,
    cycle_len: usize,
) -> fmt::Result {
    let hops = cycle_len.saturating_sub(1);
    let more_dependencies = dependencies.saturating_sub(hops);
    if more_dependencies == 0 {
        return Ok(());
    }
    let (dependency, member) = match violation.member_kind {
        MemberKind::File => (["dependency", "dependencies"], ["file", "files"]),
        MemberKind::FolderGroup => (
            ["folder dependency", "folder dependencies"],
            ["folder group", "folder groups"],
        ),
    };
    let members = match violation.members.len().saturating_sub(hops) {
        0 => format!("the same {}", member[1]),
        n => format!("{n} more {}", plural(n, member[0], member[1])),
    };
    let more = format!(
        "... {more_dependencies} more {} between {members}, see --format full",
        plural(more_dependencies, dependency[0], dependency[1])
    );
    writeln!(out, "    {}", paint(DIM, more))
}

/// The related dependencies of a `folder-cycle` violation, by the ordered
/// pair of its folder groups they run between.
pub(super) fn folder_dependencies(violation: &Violation) -> BTreeMap<(&str, &str), Vec<&Related>> {
    let mut by_folder_groups: BTreeMap<(&str, &str), Vec<&Related>> = BTreeMap::new();
    for related in &violation.related {
        let Some(to) = related.to.as_deref() else {
            continue;
        };
        let folder_groups = (
            folder_group_of(&violation.members, &related.path),
            folder_group_of(&violation.members, to),
        );
        by_folder_groups
            .entry(folder_groups)
            .or_default()
            .push(related);
    }
    by_folder_groups
}

/// The deepest of the folder groups `members` that holds `file`. The root's
/// own files, `.`, hold only files no other group does.
fn folder_group_of<'v>(members: &'v [String], file: &str) -> &'v str {
    let holding = members
        .iter()
        .filter(|member| member.as_str() == "." || is_inside(file, member));
    let deepest = holding.max_by_key(|member| {
        if member.as_str() == "." {
            0
        } else {
            member.len()
        }
    });
    deepest.map_or("", String::as_str)
}

/// `    from -> to (N file pairs)`, the arrow and the count dimmed.
pub(super) fn folder_dependency_line(
    out: &mut impl fmt::Write,
    from: &str,
    to: &str,
    related: &[&Related],
) -> fmt::Result {
    let pairs: BTreeSet<(&str, Option<&str>)> = related
        .iter()
        .map(|related| (related.path.as_str(), related.to.as_deref()))
        .collect();
    let count = format!(
        "({} {})",
        pairs.len(),
        plural(pairs.len(), "file pair", "file pairs")
    );
    writeln!(
        out,
        "    {from} {} {to} {}",
        paint(DIM, "->"),
        paint(DIM, count)
    )
}

/// The most related lines `regular` prints for a threshold violation, such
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
            rule: "fan-in".into(),
            path: "score.gd".to_string(),
            message: "depends".to_string(),
            value: Some(users.len()),
            related: related.collect(),
            ..Violation::default()
        }
    }

    fn regular(violation: &Violation) -> String {
        let mut out = String::new();
        write(&mut out, std::slice::from_ref(violation)).unwrap();
        anstream::adapter::strip_str(&out).to_string()
    }

    #[test]
    fn a_threshold_violation_shows_three_files_and_counts_the_rest() {
        let text = regular(&threshold_violation(&[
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
        let one_more = regular(&threshold_violation(&["a.gd", "b.gd", "c.gd", "d.gd"]));
        assert!(
            one_more.ends_with("... 1 more file, see --format full\n"),
            "{one_more}"
        );
        let all = regular(&threshold_violation(&["a.gd", "b.gd", "c.gd"]));
        assert!(!all.contains("more"), "{all}");
    }

    #[test]
    fn a_folder_tangle_counts_file_pairs_per_hop_and_the_folder_dependencies_left_out() {
        let dependency = |from: &str, to: &str| Related {
            path: from.to_string(),
            line: 1,
            to: Some(to.to_string()),
            note: "preload".to_string(),
        };
        let violation = Violation {
            rule: "folder-cycle".into(),
            path: ".".to_string(),
            message: "depends".to_string(),
            members: vec![".".into(), "game".into(), "ui".into()],
            member_kind: MemberKind::FolderGroup,
            related: vec![
                dependency("main.gd", "game/a.gd"),
                dependency("game/a.gd", "ui/a.gd"),
                dependency("game/b.gd", "ui/a.gd"),
                dependency("ui/a.gd", "main.gd"),
                dependency("ui/b.gd", "game/a.gd"),
            ],
            ..Violation::default()
        };
        let text = regular(&violation);
        let lines: Vec<&str> = text.lines().skip(1).collect();
        assert_eq!(
            lines,
            [
                "    . -> game (1 file pair)",
                "    game -> ui (2 file pairs)",
                "    ui -> . (1 file pair)",
                "    ... 1 more folder dependency between the same folder groups, see --format full",
            ]
        );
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
