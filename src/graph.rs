//! Resolves references across files into dependencies, and finds tangles.
use std::collections::{BTreeMap, BTreeSet};

use crate::model::{
    Confidence, DeclarationKind, Dependency, Mechanism, Project, ScriptFacts, Target,
};

/// The analyzed project from every project file and the facts of its scripts.
pub(crate) fn build(files: Vec<String>, scripts: &[ScriptFacts]) -> Project {
    // Godot rejects a duplicate class_name, so the first in path order wins.
    // shortcut: a duplicate is silent, until #48 warns with both paths.
    let mut classes: BTreeMap<&str, &str> = BTreeMap::new();
    for script in scripts {
        for declaration in &script.declarations {
            if declaration.kind == DeclarationKind::ClassName {
                classes.entry(&declaration.name).or_insert(&script.path);
            }
        }
    }
    let project_files: BTreeSet<&str> = files.iter().map(String::as_str).collect();
    let mut dependencies = Vec::new();
    for script in scripts {
        for reference in &script.references {
            // shortcut: names and paths that resolve to no project file are
            // dropped, until #48 counts them as unresolved.
            let to = match &reference.target {
                Target::Class(name) => classes.get(name.as_str()).map(|path| (*path).to_string()),
                // Godot resolves a relative preload() against the script's
                // folder, and a relative load() against res://.
                Target::Path(path) => {
                    let from = if reference.mechanism == Mechanism::Load {
                        ""
                    } else {
                        &script.path
                    };
                    resolve_path(from, path).filter(|p| project_files.contains(p.as_str()))
                }
            };
            if let Some(to) = to.filter(|to| *to != script.path) {
                dependencies.push(Dependency {
                    from: script.path.clone(),
                    line: reference.line,
                    to,
                    mechanism: reference.mechanism,
                    confidence: Confidence::Certain,
                });
            }
        }
    }
    dependencies.sort();
    let tangles = tangles(&files, &dependencies);
    Project {
        files,
        dependencies,
        tangles,
    }
}

/// A path as a script writes it, as a project-relative path. `None` for a
/// `uid://` path.
fn resolve_path(from: &str, path: &str) -> Option<String> {
    // shortcut: uid:// paths resolve through the uid table that #44 builds.
    if path.starts_with("uid://") {
        return None;
    }
    let joined = match path.strip_prefix("res://") {
        Some(rest) => rest.to_string(),
        None => match from.rsplit_once('/') {
            Some((folder, _)) => format!("{folder}/{path}"),
            None => path.to_string(),
        },
    };
    let mut parts: Vec<&str> = Vec::new();
    for part in joined.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// Tarjan's algorithm over the files: each set of two or more files that all
/// reach each other, sorted.
fn tangles(files: &[String], dependencies: &[Dependency]) -> Vec<Vec<String>> {
    let index: BTreeMap<&str, usize> = files
        .iter()
        .enumerate()
        .map(|(i, f)| (f.as_str(), i))
        .collect();
    let mut successors = vec![BTreeSet::new(); files.len()];
    for dependency in dependencies {
        if let (Some(&from), Some(&to)) = (
            index.get(dependency.from.as_str()),
            index.get(dependency.to.as_str()),
        ) {
            successors[from].insert(to);
        }
    }
    let successors: Vec<Vec<usize>> = successors
        .into_iter()
        .map(|s| s.into_iter().collect())
        .collect();
    let mut tangles: Vec<Vec<String>> = components(&successors)
        .into_iter()
        .filter(|component| component.len() > 1)
        .map(|component| {
            let mut members: Vec<String> =
                component.into_iter().map(|i| files[i].clone()).collect();
            members.sort();
            members
        })
        .collect();
    tangles.sort();
    tangles
}

/// The strongly connected components of a graph given as successor lists.
/// Iterative, so a long chain of files can't overflow the stack.
fn components(successors: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let count = successors.len();
    let mut order = vec![usize::MAX; count];
    let mut low = vec![0; count];
    let mut on_stack = vec![false; count];
    let mut stack = Vec::new();
    let mut next = 0;
    let mut found = Vec::new();
    for start in 0..count {
        if order[start] != usize::MAX {
            continue;
        }
        // Each frame is a vertex and how many of its successors it has visited.
        let mut frames = vec![(start, 0)];
        order[start] = next;
        low[start] = next;
        next += 1;
        stack.push(start);
        on_stack[start] = true;
        while let Some(&(vertex, visited)) = frames.last() {
            if let Some(&successor) = successors[vertex].get(visited) {
                if let Some(frame) = frames.last_mut() {
                    frame.1 += 1;
                }
                if order[successor] == usize::MAX {
                    order[successor] = next;
                    low[successor] = next;
                    next += 1;
                    stack.push(successor);
                    on_stack[successor] = true;
                    frames.push((successor, 0));
                } else if on_stack[successor] {
                    low[vertex] = low[vertex].min(order[successor]);
                }
                continue;
            }
            frames.pop();
            if let Some(&(parent, _)) = frames.last() {
                low[parent] = low[parent].min(low[vertex]);
            }
            if low[vertex] == order[vertex] {
                let mut component = Vec::new();
                while let Some(member) = stack.pop() {
                    on_stack[member] = false;
                    component.push(member);
                    if member == vertex {
                        break;
                    }
                }
                found.push(component);
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn components_finds_each_cycle_and_leaves_the_rest_alone() {
        // 0 <-> 1, 2 -> 3 -> 4 -> 2, 4 -> 5, and 5 alone.
        let successors = vec![vec![1], vec![0], vec![3], vec![4], vec![2, 5], vec![]];
        let mut found: Vec<Vec<usize>> = components(&successors)
            .into_iter()
            .map(|mut c| {
                c.sort_unstable();
                c
            })
            .collect();
        found.sort();
        assert_eq!(found, vec![vec![0, 1], vec![2, 3, 4], vec![5]]);
    }

    #[test]
    fn resolve_path_reads_res_and_relative_paths() {
        assert_eq!(
            resolve_path("a/b.gd", "res://c/d.gd").as_deref(),
            Some("c/d.gd")
        );
        assert_eq!(resolve_path("a/b.gd", "d.gd").as_deref(), Some("a/d.gd"));
        assert_eq!(resolve_path("a/b.gd", "../d.gd").as_deref(), Some("d.gd"));
        assert_eq!(resolve_path("b.gd", "../d.gd"), None);
        assert_eq!(resolve_path("b.gd", "uid://abc"), None);
    }
}
