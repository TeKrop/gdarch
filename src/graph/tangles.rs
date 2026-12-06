//! Finds tangles: sets of files that all reach each other.
use std::collections::{BTreeMap, BTreeSet};

use crate::model::{Dependency, Tangles};

/// The tangles of the files, over every dependency and over those that aren't
/// a `class-ref`.
pub(crate) fn tangles<'d>(
    files: &[String],
    dependencies: impl IntoIterator<Item = &'d Dependency> + Clone,
) -> Tangles {
    let without_class_refs = dependencies
        .clone()
        .into_iter()
        .filter(|d| !d.is_class_ref());
    Tangles {
        all: tangles_over(files, dependencies),
        without_class_refs: tangles_over(files, without_class_refs),
    }
}

/// Tarjan's algorithm over the files: each set of two or more files that all
/// reach each other through `dependencies`, sorted.
fn tangles_over<'d>(
    files: &[String],
    dependencies: impl IntoIterator<Item = &'d Dependency>,
) -> Vec<Vec<String>> {
    let known: BTreeSet<&str> = files.iter().map(String::as_str).collect();
    let edges = dependencies
        .into_iter()
        .map(|d| (d.from.as_str(), d.to.as_str()))
        .filter(|(from, to)| known.contains(from) && known.contains(to));
    let tangles = strongly_connected(edges).into_iter();
    tangles
        .map(|members| members.into_iter().map(String::from).collect())
        .collect()
}

/// Tarjan's algorithm over the graph `edges`: each set of two or more nodes
/// that all reach each other, sorted, and the sets sorted by first node.
pub(crate) fn strongly_connected<'n>(
    edges: impl IntoIterator<Item = (&'n str, &'n str)>,
) -> Vec<Vec<&'n str>> {
    let mut successors: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for (from, to) in edges {
        successors.entry(from).or_default().insert(to);
        successors.entry(to).or_default();
    }
    let names: Vec<&str> = successors.keys().copied().collect();
    let index: BTreeMap<&str, usize> = (0..)
        .zip(names.iter().copied())
        .map(|(i, n)| (n, i))
        .collect();
    let successors: Vec<Vec<usize>> = successors
        .values()
        .map(|tos| tos.iter().map(|to| index[to]).collect())
        .collect();
    let components = components(&successors).into_iter();
    let mut found: Vec<Vec<&str>> = components
        .filter(|component| component.len() > 1)
        .map(|component| component.into_iter().map(|i| names[i]).collect())
        .collect();
    for members in &mut found {
        members.sort_unstable();
    }
    found.sort();
    found
}

/// The strongly connected components of a graph given as successor lists.
/// Iterative, so a long chain of files can't overflow the stack.
fn components(successors: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let mut tarjan = Tarjan {
        successors,
        order: vec![usize::MAX; successors.len()],
        low: vec![0; successors.len()],
        on_stack: vec![false; successors.len()],
        stack: Vec::new(),
        next: 0,
        found: Vec::new(),
    };
    for start in 0..successors.len() {
        if tarjan.order[start] == usize::MAX {
            tarjan.visit(start);
        }
    }
    tarjan.found
}

/// The state of one run of Tarjan's algorithm. `order` is `usize::MAX` for a
/// vertex not visited yet.
struct Tarjan<'g> {
    successors: &'g [Vec<usize>],
    order: Vec<usize>,
    low: Vec<usize>,
    on_stack: Vec<bool>,
    stack: Vec<usize>,
    next: usize,
    found: Vec<Vec<usize>>,
}

impl Tarjan<'_> {
    /// Every vertex `start` reaches that no earlier call visited.
    fn visit(&mut self, start: usize) {
        // Each frame is a vertex and how many of its successors it has visited.
        let mut frames = vec![(start, 0)];
        self.enter(start);
        while self.step(&mut frames) {}
    }

    /// Moves the vertex on top of `frames` on to its next successor: enters
    /// it if it is new, or leaves the vertex once none is left. `false` once
    /// `frames` is empty.
    fn step(&mut self, frames: &mut Vec<(usize, usize)>) -> bool {
        let Some((vertex, visited)) = frames.last_mut() else {
            return false;
        };
        let vertex = *vertex;
        let Some(&successor) = self.successors[vertex].get(*visited) else {
            frames.pop();
            self.leave(vertex, frames.last().map(|&(parent, _)| parent));
            return true;
        };
        *visited += 1;
        if self.order[successor] == usize::MAX {
            self.enter(successor);
            frames.push((successor, 0));
        } else if self.on_stack[successor] {
            self.low[vertex] = self.low[vertex].min(self.order[successor]);
        }
        true
    }

    fn enter(&mut self, vertex: usize) {
        self.order[vertex] = self.next;
        self.low[vertex] = self.next;
        self.next += 1;
        self.stack.push(vertex);
        self.on_stack[vertex] = true;
    }

    /// Finishes `vertex` once all its successors are visited: hands its low
    /// link to `parent`, and pops its component if `vertex` is the root.
    fn leave(&mut self, vertex: usize, parent: Option<usize>) {
        if let Some(parent) = parent {
            self.low[parent] = self.low[parent].min(self.low[vertex]);
        }
        if self.low[vertex] == self.order[vertex] {
            self.pop_component(vertex);
        }
    }

    /// Pops the component whose first visited vertex is `root`.
    fn pop_component(&mut self, root: usize) {
        let at = self.stack.iter().rposition(|&member| member == root);
        debug_assert!(at.is_some(), "component root {root} is not on the stack");
        let component = self.stack.split_off(at.unwrap_or(0));
        for &member in &component {
            self.on_stack[member] = false;
        }
        self.found.push(component);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Confidence, Mechanism, Span};

    fn dependency(from: &str, to: &str, mechanism: Mechanism) -> Dependency {
        Dependency {
            from: from.into(),
            span: Span::default(),
            to: to.into(),
            mechanism,
            confidence: Confidence::Certain,
        }
    }

    #[test]
    fn a_cycle_closed_by_a_class_ref_is_no_tangle_without_it() {
        let files = ["a.gd".to_string(), "b.gd".to_string()];
        let dependencies = [
            dependency("a.gd", "b.gd", Mechanism::Preload),
            dependency("b.gd", "a.gd", Mechanism::ClassRef),
        ];
        let tangles = tangles(&files, &dependencies);
        assert_eq!(tangles.all.len(), 1);
        assert_eq!(tangles.without_class_refs.len(), 0);
    }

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
}
