//! The composed tree of a scene, the tree Godot builds at run time (SPEC.md §4.3).
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::iter;
use std::sync::{Arc, Mutex, MutexGuard};

use super::{Resolver, attached, instanced};
use crate::model::{SceneFacts, SceneNode, without_property};

/// The project file at `node`: the script it attaches, else the scene it instances.
fn file_at(scene: &SceneFacts, node: &SceneNode, resolver: &Resolver<'_>) -> Option<String> {
    attached(scene, node, resolver).or_else(|| instanced(scene, node, resolver))
}

/// One node of a composed tree.
#[derive(Clone, Debug)]
pub(super) struct ComposedNode {
    /// The index of the node's parent, `None` for the root.
    parent: Option<usize>,
    /// The node's name, empty for the root.
    name: String,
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
    /// Whether the node stands in for a parent that no scene writes, such as
    /// a node inside an imported model. It holds the nodes written below it,
    /// but no lookup reaches it.
    missing: bool,
}

impl ComposedNode {
    /// The root of an empty tree.
    const fn root() -> Self {
        Self {
            parent: None,
            name: String::new(),
            file: None,
            script: None,
            unique: false,
            owner: 0,
            runs: true,
            missing: false,
        }
    }

    /// A missing node `name` below `parent`, which no scene writes.
    fn missing(parent: usize, name: &str) -> Self {
        Self {
            parent: Some(parent),
            name: name.to_owned(),
            file: None,
            script: None,
            unique: false,
            owner: 0,
            runs: false,
            missing: true,
        }
    }

    /// A node that `scene` writes in `written`, below `parent`.
    fn written(
        scene: &SceneFacts,
        written: &SceneNode,
        resolver: &Resolver<'_>,
        parent: usize,
    ) -> Self {
        Self {
            parent: Some(parent),
            name: written.name.clone(),
            file: file_at(scene, written, resolver),
            script: attached(scene, written, resolver),
            unique: written.unique_name,
            owner: 0,
            runs: true,
            missing: false,
        }
    }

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
        self.unique && self.owner == owner && self.parent.is_some() && self.name == name
    }
}

/// A scene's composed tree, as Godot builds it at run time: the nodes the
/// scene writes, its base's nodes under its root, and each instanced project
/// scene's composed tree at the instance.
#[derive(Clone, Debug)]
pub(super) struct ComposedTree {
    /// Root first, each node after its parent.
    nodes: Vec<ComposedNode>,
    /// Each node's index by its parent's index and its name. One flat map:
    /// a map per parent costs a table per node in a deep tree.
    children: HashMap<(usize, String), usize>,
}

impl ComposedTree {
    /// A tree with only an empty root.
    fn root() -> Self {
        let mut tree = Self {
            nodes: Vec::new(),
            children: HashMap::new(),
        };
        tree.push(ComposedNode::root());
        tree
    }

    /// Adds `node` and returns its index.
    fn push(&mut self, node: ComposedNode) -> usize {
        let at = self.nodes.len();
        if let Some(parent) = node.parent {
            self.children.insert((parent, node.name.clone()), at);
        }
        self.nodes.push(node);
        at
    }

    /// The tree's nodes, root first, each node after its parent.
    pub(super) fn nodes(&self) -> &[ComposedNode] {
        &self.nodes
    }

    /// The index of the child `name` of the node at `at`, missing or not.
    fn child(&self, at: usize, name: &str) -> Option<usize> {
        self.children.get(&(at, name.to_owned())).copied()
    }

    /// `at`, unless the node there is missing, which no lookup reaches.
    fn reachable(&self, at: usize) -> Option<usize> {
        (!self.nodes[at].missing).then_some(at)
    }

    /// The index of the node at `names` from the root. Adds a missing node
    /// for each name the tree doesn't hold.
    fn reach(&mut self, names: &[&str]) -> usize {
        let mut at = 0;
        for name in names {
            at = match self.child(at, name) {
                Some(child) => child,
                None => self.push(ComposedNode::missing(at, name)),
            };
        }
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
        let names = node_names(written);
        let Some((_, parents)) = names.split_last() else {
            self.nodes[0].merge(scene, written, resolver);
            return None;
        };
        let parent = self.reach(parents);
        let node = ComposedNode::written(scene, written, resolver, parent);
        match self.child(parent, &written.name) {
            Some(at) if self.nodes[at].missing => {
                // The node a broken file writes after its children.
                self.nodes[at] = node;
                Some(at)
            }
            Some(at) => {
                self.nodes[at].merge(scene, written, resolver);
                None
            }
            None => Some(self.push(node)),
        }
    }

    /// Puts the nodes of `inner` below the instance root at `at`, owned by
    /// it, and returns the index of the first one. The root runs `inner`'s
    /// root script unless `written`, the node that instances `inner`, sets
    /// its own.
    fn splice(&mut self, at: usize, inner: &Self, written: &SceneNode) -> usize {
        let first = self.nodes.len();
        let Some((root, rest)) = inner.nodes.split_first() else {
            return first;
        };
        if written.script.is_none() {
            self.nodes[at].script.clone_from(&root.script);
        }
        // The inner root is `at`, and the inner node at `i` lands at `first + i - 1`.
        let place = |i: usize| if i == 0 { at } else { first + i - 1 };
        for node in rest {
            self.push(ComposedNode {
                parent: node.parent.map(place),
                owner: place(node.owner),
                ..node.clone()
            });
        }
        first
    }

    /// Keeps the instance at `at` and the nodes spliced below it from
    /// `first_spliced` on as targets, but stops their scripts from running,
    /// since an instance of the same subscene came before under the same
    /// parent. A script that `written` sets on the instance root still runs.
    fn silence_copy(&mut self, at: usize, first_spliced: usize, written: &SceneNode) {
        for node in &mut self.nodes[first_spliced..] {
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
        match segment {
            "" | "." => Some(at),
            ".." => self.reachable(self.nodes[at].parent?),
            unique if let Some(name) = unique.strip_prefix('%') => self.unique(at, name),
            child => self.reachable(self.child(at, child)?),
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

    /// The indices of the node at `at` and then of each node above it, up
    /// to the root.
    fn ancestors(&self, at: usize) -> impl Iterator<Item = usize> + '_ {
        iter::successors(Some(at), |&node| self.nodes[node].parent)
    }

    /// Whether the node at `at` is the node at `ancestor` or sits below it.
    pub(super) fn is_within(&self, at: usize, ancestor: usize) -> bool {
        self.ancestors(at).any(|node| node == ancestor)
    }

    /// The project file at `target` for a lookup from `from`. From inside
    /// `target`, the node itself or one below it, that is the script running
    /// there, so an instance root reads as its subscene's root.
    pub(super) fn file_seen_from(&self, from: usize, target: usize) -> Option<&str> {
        let node = &self.nodes[target];
        if self.is_within(from, target) {
            node.script.as_deref()
        } else {
            node.file.as_deref()
        }
    }

    /// The names from the root down to the node at `at`, joined with `/`.
    #[cfg(test)]
    pub(super) fn path(&self, at: usize) -> String {
        let up = self.ancestors(at);
        let mut names: Vec<&str> = up.map(|node| self.nodes[node].name.as_str()).collect();
        names.pop();
        names.reverse();
        names.join("/")
    }
}

/// A composed tree, and whether composing it cut an instance cycle. Only a
/// tree that cut none is the same under any chain of scenes around it.
struct Composed<T> {
    tree: T,
    cut: bool,
}

/// Composes the trees of a project's scenes. It keeps the tree of each
/// scene that another instances or inherits, to splice again instead of
/// composing it anew.
pub(super) struct Composer<'c> {
    scenes: &'c BTreeMap<&'c str, &'c SceneFacts>,
    resolver: &'c Resolver<'c>,
    /// The subscene trees composed so far that cut no instance cycle, by
    /// scene path.
    kept: Mutex<HashMap<&'c str, Arc<ComposedTree>>>,
}

impl<'c> Composer<'c> {
    pub(super) fn new(
        scenes: &'c BTreeMap<&'c str, &'c SceneFacts>,
        resolver: &'c Resolver<'c>,
    ) -> Self {
        Self {
            scenes,
            resolver,
            kept: Mutex::new(HashMap::new()),
        }
    }

    /// The composed tree of `scene`. Copies the kept tree when another scene
    /// already instanced or inherited `scene`, else composes it.
    pub(super) fn tree(&self, scene: &'c SceneFacts) -> ComposedTree {
        let kept = self.kept().get(scene.path.as_str()).cloned();
        if let Some(tree) = kept {
            return Arc::unwrap_or_clone(tree);
        }
        compose(self, scene, &mut Vec::new()).tree
    }

    /// The tree `scene` starts from: its base scene's composed tree, else
    /// an empty root.
    fn base(&self, scene: &'c SceneFacts, chain: &mut Vec<&'c str>) -> Composed<ComposedTree> {
        let root = scene.nodes.first();
        let base = root.and_then(|root| self.subscene(scene, root));
        let inner = base.map(|base| self.subtree(base, chain));
        match inner {
            Some(Some(Composed { tree, cut })) => Composed {
                tree: Arc::unwrap_or_clone(tree),
                cut,
            },
            // The base repeats on `chain`, which cuts the cycle.
            Some(None) => Composed {
                tree: ComposedTree::root(),
                cut: true,
            },
            None => Composed {
                tree: ComposedTree::root(),
                cut: false,
            },
        }
    }

    /// The project scene that `node` of `scene` instances.
    fn subscene(&self, scene: &SceneFacts, node: &SceneNode) -> Option<&'c SceneFacts> {
        let path = instanced(scene, node, self.resolver)?;
        self.scenes.get(path.as_str()).copied()
    }

    /// The composed tree of `subscene`, which the last scene on `chain`
    /// instances or inherits. `None` where it repeats on `chain`, which cuts
    /// the cycle. Keeps a tree that cuts none, since any chain composes it
    /// the same.
    fn subtree(
        &self,
        subscene: &'c SceneFacts,
        chain: &mut Vec<&'c str>,
    ) -> Option<Composed<Arc<ComposedTree>>> {
        let path = subscene.path.as_str();
        if chain.contains(&path) {
            return None;
        }
        let kept = self.kept().get(path).cloned();
        if let Some(tree) = kept {
            return Some(Composed { tree, cut: false });
        }
        let Composed { tree, cut } = compose(self, subscene, chain);
        let tree = Arc::new(tree);
        if !cut {
            self.kept().insert(path, Arc::clone(&tree));
        }
        Some(Composed { tree, cut })
    }

    /// The kept trees, locked.
    #[expect(
        clippy::expect_used,
        reason = "a poisoned lock means a composing thread panicked, which rayon raises again"
    )]
    fn kept(&self) -> MutexGuard<'_, HashMap<&'c str, Arc<ComposedTree>>> {
        self.kept.lock().expect("kept trees lock poisoned")
    }
}

/// The composed tree of `scene`. `chain` holds the scenes being composed
/// around it: a scene that instances itself, which Godot rejects, stays
/// a leaf where it repeats.
fn compose<'c>(
    composer: &Composer<'c>,
    scene: &'c SceneFacts,
    chain: &mut Vec<&'c str>,
) -> Composed<ComposedTree> {
    chain.push(&scene.path);
    let Composed { mut tree, mut cut } = composer.base(scene, chain);
    // Each instancing parent and the subscene it instances.
    let mut spliced = BTreeSet::new();
    for written in &scene.nodes {
        let Some(at) = tree.add_or_merge(scene, written, composer.resolver) else {
            continue;
        };
        let Some(subscene) = composer.subscene(scene, written) else {
            continue;
        };
        let Some(inner) = composer.subtree(subscene, chain) else {
            cut = true;
            continue;
        };
        cut |= inner.cut;
        let first_copy = spliced.insert((tree.nodes[at].parent, subscene.path.as_str()));
        let first_spliced = tree.splice(at, &inner.tree, written);
        if !first_copy {
            tree.silence_copy(at, first_spliced, written);
        }
    }
    chain.pop();
    Composed { tree, cut }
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
