use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::{Meta, Rule, Source, Strength, declare_rule};
use crate::model::{Dependency, Project, Related, Violation};

declare_rule! {
    /// Flags each tangle: two or more project files that all reach each
    /// other through dependencies. Cut one dependency on every cycle to fix it.
    pub(crate) struct DependencyCycle {}
    meta: Meta {
        id: "dependency-cycle",
        sources: &[
            Source {
                title: "Robert C. Martin, Granularity, the Acyclic Dependencies Principle",
                url: "https://web.archive.org/web/20151130032005/http://www.objectmentor.com/resources/articles/granularity.pdf",
                quote: "THE DEPENDENCY STRUCTURE BETWEEN PACKAGES MUST BE A DIRECTED ACYCLIC GRAPH (DAG). \
                        THAT IS, THERE MUST BE NO CYCLES IN THE DEPENDENCY STRUCTURE.",
                strength: Strength::Verified,
            },
            Source {
                title: "import-linter, Acyclic siblings contract",
                url: "https://import-linter.readthedocs.io/en/stable/contract_types/acyclic_siblings/",
                quote: "An acyclic siblings contract forbids dependency cycles between siblings.",
                strength: Strength::Verified,
            },
        ],
    }
}

impl Rule for DependencyCycle {
    fn id(&self) -> &str {
        Self::META.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        for members in &project.tangles {
            let set: BTreeSet<&str> = members.iter().map(String::as_str).collect();
            let inner: Vec<&Dependency> = project
                .dependencies
                .iter()
                .filter(|d| set.contains(d.from.as_str()) && set.contains(d.to.as_str()))
                .collect();
            let pairs: BTreeSet<(&str, &str)> = inner
                .iter()
                .map(|d| (d.from.as_str(), d.to.as_str()))
                .collect();
            // shortcut: path is the first member, until #45 skips external files.
            let path = members[0].as_str();
            let cycle = shortest_cycle(path, &pairs);
            let related = cycle
                .windows(2)
                .filter_map(|hop| inner.iter().find(|d| d.from == hop[0] && d.to == hop[1]))
                .map(|d| Related {
                    path: d.from.clone(),
                    line: d.line,
                    note: format!("-> {} ({})", d.to, d.mechanism.as_str()),
                })
                .collect::<Vec<_>>();
            let more_pairs = pairs.len() - related.len();
            let more_files = members.len() - related.len();
            let tail = (more_pairs > 0).then(|| {
                let files = match more_files {
                    0 => "the same files".to_string(),
                    n => format!("{n} more {}", plural(n, "file", "files")),
                };
                format!(
                    "... {more_pairs} more {} between {files}, see --format full",
                    plural(more_pairs, "dependency", "dependencies")
                )
            });
            out.push(Violation {
                rule: Self::META.id,
                path: path.to_string(),
                message: format!(
                    "{} files depend on each other through {} dependencies",
                    members.len(),
                    pairs.len()
                ),
                key: pairs
                    .iter()
                    .map(|&(from, to)| (from.to_string(), to.to_string()))
                    .collect(),
                related,
                tail,
                ..Violation::default()
            });
        }
    }
}

fn plural<'a>(count: usize, one: &'a str, many: &'a str) -> &'a str {
    if count == 1 { one } else { many }
}

/// One shortest cycle from `start` back to it, as the files on it with
/// `start` at both ends. Breadth-first over sorted successors, so ties go to
/// the first path in sort order.
fn shortest_cycle<'a>(start: &'a str, pairs: &BTreeSet<(&'a str, &'a str)>) -> Vec<&'a str> {
    let mut parent: BTreeMap<&str, &str> = BTreeMap::new();
    let mut queue = VecDeque::from([start]);
    while let Some(file) = queue.pop_front() {
        for &(_, to) in pairs
            .range((file, "")..)
            .take_while(|(from, _)| *from == file)
        {
            if to == start {
                let mut cycle = vec![start, file];
                while let Some(&previous) = parent.get(cycle[cycle.len() - 1]) {
                    cycle.push(previous);
                }
                cycle.reverse();
                return cycle;
            }
            if !parent.contains_key(to) {
                parent.insert(to, file);
                queue.push_back(to);
            }
        }
    }
    Vec::new()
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
