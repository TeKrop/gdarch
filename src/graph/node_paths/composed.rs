//! The composed tree of a scene, the tree Godot builds at run time (SPEC.md §4.3).
use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::{Resolver, attached, instanced};
use crate::model::{SceneFacts, SceneNode, without_property};

/// The project file at `node`: the script it attaches, else the scene it instances.
fn file_at(scene: &SceneFacts, node: &SceneNode, resolver: &Resolver<'_>) -> Option<String> {
    attached(scene, node, resolver).or_else(|| instanced(scene, node, resolver))
}

/// One node of a composed tree.
#[derive(Debug)]
pub(super) struct ComposedNode {
    /// The names from the composed root down to the node, empty for the root.
    pub(super) names: Vec<String>,
    /// The file a lookup from outside the node reaches. It is the script that
    /// the outermost scene writing the node attaches, else the scene it
    /// instances.
    pub(super) file: Option<String>,
    /// The project script that runs on the node.
    pub(super) script: Option<String>,
    /// Whether the node is marked `unique_name_in_owner`.
    pub(super) unique: bool,
    /// The index of the scene or instance root that owns the node. The root
    /// of the tree owns itself.
    pub(super) owner: usize,
    /// Whether gdarch resolves the node's script here. False in a second
    /// instance of a subscene under the same parent, where it would find the
    /// same files.
    pub(super) runs: bool,
}

impl ComposedNode {
    /// Applies what `scene` writes in `written` for this node, which the
    /// tree already holds from a base or subscene.
    fn merge(&mut self, scene: &SceneFacts, written: &SceneNode, resolver: &Resolver<'_>) {
        // `script = null` clears the script, and the file with it.
        let kept = self.file.take().filter(|_| written.script.is_none());
        self.file = file_at(scene, written, resolver).or(kept);
        if written.script.is_some() {
            self.script = attached(scene, written, resolver);
            self.runs = true;
        }
        self.unique |= written.unique_name;
    }

    /// Whether the node is the unique node `name` that `owner` owns.
    fn is_unique(&self, owner: usize, name: &str) -> bool {
        self.unique && self.owner == owner && self.names.last().is_some_and(|last| last == name)
    }
}

/// A scene's composed tree, as Godot builds it at run time: the nodes the
/// scene writes, its base's nodes under its root, and each instanced project
/// scene's composed tree at the instance.
#[derive(Debug)]
pub(in crate::graph) struct ComposedTree {
    /// Root first.
    pub(super) nodes: Vec<ComposedNode>,
    /// Each node's index by its [`key`].
    pub(super) index: HashMap<String, usize>,
}

impl ComposedTree {
    /// A tree with only an empty root.
    fn root() -> Self {
        let mut tree = Self {
            nodes: Vec::new(),
            index: HashMap::new(),
        };
        tree.push(ComposedNode {
            names: Vec::new(),
            file: None,
            script: None,
            unique: false,
            owner: 0,
            runs: true,
        });
        tree
    }

    /// Adds `node` and returns its index.
    fn push(&mut self, node: ComposedNode) -> usize {
        let at = self.nodes.len();
        self.index.insert(key(&node.names), at);
        self.nodes.push(node);
        at
    }

    /// Applies `written`, a node `scene` writes, to the tree. Merges it into
    /// the node a base or subscene put at its path and returns `None`, else
    /// adds it, owned by the root, and returns its index.
    fn add_or_merge(
        &mut self,
        scene: &SceneFacts,
        written: &SceneNode,
        resolver: &Resolver<'_>,
    ) -> Option<usize> {
        let names: Vec<String> = node_names(written).into_iter().map(String::from).collect();
        if let Some(&at) = self.index.get(&key(&names)) {
            self.nodes[at].merge(scene, written, resolver);
            return None;
        }
        Some(self.push(ComposedNode {
            names,
            file: file_at(scene, written, resolver),
            script: attached(scene, written, resolver),
            unique: written.unique_name,
            owner: 0,
            runs: true,
        }))
    }

    /// The [`key`] of the parent of the node at `at`.
    fn parent(&self, at: usize) -> String {
        let names = &self.nodes[at].names;
        key(&names[..names.len().saturating_sub(1)])
    }

    /// Puts the nodes of `inner` below the instance root at `at`, owned by
    /// it. The root runs `inner`'s root script unless `written`, the node
    /// that instances `inner`, sets its own.
    fn splice(&mut self, at: usize, inner: Self, written: &SceneNode) {
        let mut inner = inner.nodes.into_iter();
        let Some(root) = inner.next() else {
            return;
        };
        if written.script.is_none() {
            self.nodes[at].script = root.script;
        }
        // `owner` below shifts by `at`, so the subscene goes right after its root.
        debug_assert_eq!(at + 1, self.nodes.len(), "splice right after the instance");
        let prefix = self.nodes[at].names.clone();
        for node in inner {
            let names = prefix.iter().cloned().chain(node.names).collect();
            self.push(ComposedNode {
                names,
                owner: at + node.owner,
                ..node
            });
        }
    }

    /// Keeps the instance at `at` and the nodes spliced below it as targets,
    /// but stops their scripts from running, since an instance of the same
    /// subscene came before under the same parent. A script that `written`
    /// sets on the instance root still runs.
    fn silence_copy(&mut self, at: usize, written: &SceneNode) {
        for node in &mut self.nodes[at..] {
            node.runs = false;
        }
        self.nodes[at].runs = written.script.is_some();
    }

    /// The index of the node that the node path `path` names from the node
    /// at `from`. `None` for an absolute path, a path that climbs above the
    /// root, or a path through a node the tree doesn't hold.
    pub(super) fn find(&self, from: usize, path: &str) -> Option<usize> {
        let path = without_property(path);
        if path.starts_with('/') {
            return None;
        }
        path.split('/')
            .try_fold(from, |at, segment| self.step(at, segment))
    }

    /// The index of the node that one `segment` of a node path names from
    /// the node at `at`, as `Node::get_node_or_null` takes each step: `.`
    /// stays, `..` climbs to the parent, `%Name` finds a unique node, and a
    /// name finds a child. `None` when the node isn't in the tree.
    fn step(&self, at: usize, segment: &str) -> Option<usize> {
        let names = &self.nodes[at].names;
        match segment {
            "" | "." => Some(at),
            ".." => {
                let (_, parent) = names.split_last()?;
                self.index.get(&key(parent)).copied()
            }
            unique if let Some(name) = unique.strip_prefix('%') => self.unique(at, name),
            child => {
                let child_names: Vec<&str> =
                    names.iter().map(String::as_str).chain([child]).collect();
                self.index.get(&key(&child_names)).copied()
            }
        }
    }

    /// The index of the node marked `unique_name_in_owner` with `name` that
    /// a lookup from `from` sees, as Godot finds it: one that `from` owns,
    /// which only a scene or instance root does, else one its owner owns.
    fn unique(&self, from: usize, name: &str) -> Option<usize> {
        let owners = [from, self.nodes[from].owner];
        owners
            .into_iter()
            .find_map(|owner| self.owned_unique(owner, name))
    }

    /// The index of the unique node `name` that `owner` owns.
    fn owned_unique(&self, owner: usize, name: &str) -> Option<usize> {
        let mut nodes = self.nodes.iter();
        nodes.position(|node| node.is_unique(owner, name))
    }

    /// The project file at `target` for a lookup from `from`. From inside
    /// `target`, the node itself or one below it, that is the script running
    /// there, so an instance root reads as its subscene's root.
    pub(super) fn file_seen_from(&self, from: usize, target: usize) -> Option<&str> {
        let (from, target) = (&self.nodes[from], &self.nodes[target]);
        if from.names.starts_with(&target.names) {
            target.script.as_deref()
        } else {
            target.file.as_deref()
        }
    }
}

/// The composed tree of `scene`. `chain` holds the scenes being composed
/// around it: a scene that instances itself, which Godot rejects, stays a
/// leaf where it repeats.
pub(super) fn compose<'f>(
    scene: &'f SceneFacts,
    scenes: &BTreeMap<&str, &'f SceneFacts>,
    resolver: &Resolver<'_>,
    chain: &mut Vec<&'f str>,
) -> ComposedTree {
    chain.push(&scene.path);
    let base = scene
        .nodes
        .first()
        .and_then(|root| subscene(scene, root, scenes, resolver, chain));
    let mut tree = base.map_or_else(ComposedTree::root, |base| {
        compose(base, scenes, resolver, chain)
    });
    // Each instancing parent and the subscene it instances.
    let mut spliced = BTreeSet::new();
    for written in &scene.nodes {
        let Some(at) = tree.add_or_merge(scene, written, resolver) else {
            continue;
        };
        let Some(subscene) = subscene(scene, written, scenes, resolver, chain) else {
            continue;
        };
        let first = spliced.insert((tree.parent(at), subscene.path.as_str()));
        tree.splice(at, compose(subscene, scenes, resolver, chain), written);
        if !first {
            tree.silence_copy(at, written);
        }
    }
    chain.pop();
    tree
}

/// The project scene that `node` of `scene` instances, unless it is on `chain`.
fn subscene<'f>(
    scene: &SceneFacts,
    node: &SceneNode,
    scenes: &BTreeMap<&str, &'f SceneFacts>,
    resolver: &Resolver<'_>,
    chain: &[&str],
) -> Option<&'f SceneFacts> {
    let subscene = scenes.get(instanced(scene, node, resolver)?.as_str())?;
    (!chain.contains(&subscene.path.as_str())).then_some(*subscene)
}

/// The key of a node by its names from the composed root: the names joined with `/`.
fn key<S: std::borrow::Borrow<str>>(names: &[S]) -> String {
    names.join("/")
}

/// The names from the scene root down to `node`, as its `parent` and `name` give them.
fn node_names(node: &SceneNode) -> Vec<&str> {
    let Some(parent) = node.parent.as_deref() else {
        return Vec::new();
    };
    // A `..` in a broken file stays a name, which matches no node.
    let parents = parent
        .split('/')
        .filter(|name| !name.is_empty() && *name != ".");
    parents.chain([node.name.as_str()]).collect()
}
