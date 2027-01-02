//! The analyzed project: its files, dependencies, tangles and unresolved
//! references.
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::engine::GodotVersion;

use super::{
    Autoload, Editable, Mechanism, NodePathValue, Origin, SceneFacts, SceneNode, SceneProperty,
    SceneSection, ScriptFacts, Span, Warning,
};

/// A file under `addons/`: rules count dependencies into it but never flag it.
pub(crate) fn is_external(path: &str) -> bool {
    path.starts_with("addons/")
}

/// How sure gdarch is that a dependency exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Confidence {
    Certain,
    /// Read from a node lookup or a connection in code, which runs on
    /// whatever tree the node sits in.
    Inferred,
}

/// One occurrence of a project file using another.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Dependency {
    pub(crate) from: String,
    pub(crate) span: Span,
    pub(crate) to: String,
    pub(crate) mechanism: Mechanism,
    pub(crate) confidence: Confidence,
}

impl Dependency {
    /// Whether this is a type hint or a call to a `class_name`, which
    /// `dependency-cycle` leaves out.
    pub(crate) fn is_class_ref(&self) -> bool {
        self.mechanism == Mechanism::ClassRef
    }
}

/// A signal going from the file that declares it to the file of a handler
/// connected to it (SPEC.md §4.2). The cycle and fan rules never read it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct SignalFlow {
    /// The file that declares the signal: the script on the emitting node.
    pub(crate) from: String,
    pub(crate) signal: String,
    /// The file of the handler: the script on the receiving node.
    pub(crate) to: String,
    /// The connecting place: the script or scene that makes the connection.
    pub(crate) place: String,
    pub(crate) span: Span,
    /// The signal of `to` that the handler re-emits, when the handler is
    /// `my_signal.emit` or a function whose whole body is one emit.
    pub(crate) relay: Option<String>,
}

/// A reference gdarch can't resolve (SPEC.md §4.4).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Unresolved {
    pub(crate) from: String,
    pub(crate) line: usize,
    pub(crate) mechanism: Mechanism,
    /// As the file writes it. `None` for a `load()` argument that is neither
    /// a string literal nor a constant.
    pub(crate) target: Option<String>,
}

/// A `res://` or `uid://` path that names no file or folder on disk (SPEC.md §5.3).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct MissingPath {
    /// The file that writes it, `project.godot` included.
    pub(crate) from: String,
    pub(crate) span: Span,
    /// As the file writes it: an `ext_resource`'s `uid` when it has one.
    pub(crate) path: String,
}

/// A file that a script or scene loads, for the `load` matcher (SPEC.md §6.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Load {
    /// The path of the loaded file from the project root. The file may be no
    /// project file, or not exist.
    pub(crate) path: String,
    /// The string literal or the first name of the constant in a script, the
    /// `[ext_resource]` header in a scene.
    pub(crate) span: Span,
}

/// Each tangle's member files, sorted, and the tangles sorted by first member.
#[derive(Clone, Debug, Default)]
pub(crate) struct Tangles {
    /// Over every dependency.
    pub(crate) all: Vec<Vec<String>>,
    /// Over the dependencies that aren't a `class-ref`. Each member is a
    /// subset of a tangle in `all`, since removing edges only splits a tangle.
    pub(crate) without_class_refs: Vec<Vec<String>>,
}

/// What `unused-file` walks: the files Godot loads with no project file
/// using them, and the files each project file uses (SPEC.md §5.3).
#[derive(Debug, Default)]
pub(crate) struct Reach {
    /// The project file `application/run/main_scene` names, if any.
    pub(crate) main_scene: Option<String>,
    /// The main scene, the autoloads, every `res://` or `uid://` path that
    /// `project.godot` or an `.import` file writes, `default_bus_layout.tres`
    /// and every external file.
    pub(crate) roots: BTreeSet<String>,
    /// The project files each project file uses: its dependencies, counted
    /// before the scene factory drop, every `ext_resource` of a scene or
    /// resource, and every `res://` or `uid://` path it writes.
    pub(crate) uses: Uses,
}

/// The paths of the project files each project file uses, keyed by its path.
pub(crate) type Uses = BTreeMap<String, BTreeSet<String>>;

/// The project files that the config's top-level file lists match.
#[derive(Debug, Default)]
pub(crate) struct ListedFiles {
    /// The scripts that `wiring-scripts` matches.
    pub(crate) wiring_scripts: BTreeSet<String>,
    /// The files that `test-files` matches.
    pub(crate) test_files: BTreeSet<String>,
}

/// The analyzed project that every rule reads.
#[derive(Debug, Default)]
pub(crate) struct Project {
    /// Every project file, sorted.
    pub(crate) files: Vec<String>,
    /// Every resolved dependency, sorted, every occurrence kept.
    pub(crate) dependencies: Vec<Dependency>,
    /// Every tangle of files.
    pub(crate) tangles: Tangles,
    /// Every reference that names a class, file or `ext_resource` gdarch
    /// can't find, or `load()`s a path that is no literal, sorted.
    pub(crate) unresolved: Vec<Unresolved>,
    /// The files each script, scene and resource loads, by its path, in file
    /// order. It holds assets too, which make no dependency. A file that
    /// loads none has no entry.
    pub(crate) loads: BTreeMap<String, Vec<Load>>,
    /// Every signal flow, sorted.
    pub(crate) signal_flows: Vec<SignalFlow>,
    /// The script of each singleton autoload that declares only signals, an
    /// event bus, by autoload name.
    pub(crate) event_buses: BTreeMap<String, String>,
    /// The files that the config's top-level file lists match.
    pub(crate) listed: ListedFiles,
    /// Every resource path that names nothing on disk, sorted.
    pub(crate) missing_paths: Vec<MissingPath>,
    /// Every `[autoload]` entry of `project.godot`, in file order.
    pub(crate) autoloads: Vec<Autoload>,
    /// The roots and uses that `unused-file` walks.
    pub(crate) reach: Reach,
    /// Each script's facts, by script path, moved whole out of the
    /// extracted facts.
    pub(crate) scripts: BTreeMap<String, ScriptFacts>,
    /// The depth of each class of each script, by script path, the file's
    /// class first. Same keys as `scripts`.
    pub(crate) class_depths: BTreeMap<String, Vec<ClassDepth>>,
    /// The overrides each script declares, by script path, as indexes into
    /// its [`ScriptFacts::declarations`]: each `func` or `static func` that a
    /// project class above its own class also declares, `addons/` included.
    /// A script with none has no entry.
    pub(crate) overrides: BTreeMap<String, BTreeSet<usize>>,
    /// What the member chain or element that a call names a member on holds,
    /// such as `game.hud` in `game.hud.call("go")` or `games[0]`, by script path, then by index
    /// into its [`ScriptFacts::members_by_name`]. A chain gdarch can't
    /// resolve has no entry.
    pub(crate) chain_origins: BTreeMap<String, BTreeMap<usize, Origin>>,
    /// What the rules read of each scene and resource, by path.
    pub(crate) scenes: BTreeMap<String, Scene>,
    /// The project script that runs on the root node of each scene, by scene
    /// path. An inherited scene that sets none has its base scene's.
    pub(crate) root_scripts: BTreeMap<String, String>,
    /// Every scene whose root node instances another file, sorted by path.
    pub(crate) inherited_scenes: Vec<InheritedScene>,
    /// One per `class_name` or uid that an earlier file in path order
    /// already declares.
    pub(crate) warnings: Vec<Warning>,
    /// The Godot version whose engine names the project was checked against.
    pub(crate) godot: GodotVersion,
    /// [`OnDisk::files`](super::OnDisk::files): every file a `[[companion]]`
    /// companion can be, sorted. It also tells why a project rule's glob
    /// reads nothing.
    pub(crate) disk_files: BTreeSet<String>,
}

impl Project {
    /// Whether the config's `test-files` match the project file `file`.
    pub(crate) fn is_test(&self, file: &str) -> bool {
        self.listed.test_files.contains(file)
    }
}

/// The Godot version a run checks as, and the one `project.godot` declares.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct TargetGodot {
    pub(crate) version: GodotVersion,
    /// [`ProjectSettings::declared_godot`](super::ProjectSettings::declared_godot).
    pub(crate) declared: Option<String>,
}

/// What the rules read of one scene or resource, each list in file order.
#[derive(Debug, Default)]
pub(crate) struct Scene {
    /// Root first.
    pub(crate) nodes: Vec<SceneNode>,
    pub(crate) editable: Vec<Editable>,
    /// `NodePath(...)` property values on nodes. `graph` keeps only those of
    /// properties the node's script exports.
    pub(crate) node_paths: Vec<NodePathValue>,
    /// The node paths of instances of imported files, such as a `.glb`
    /// model, which have no root script to export anything. `graph` adds
    /// each `[editable]` path that names one through a base scene or a
    /// subscene.
    pub(crate) imported: Vec<String>,
    /// Every property line of its sections, for the `scene_property` matcher.
    pub(crate) properties: Vec<SceneProperty>,
    /// Every section of a `.tscn`, which [`Scene::node_at`] reads.
    pub(crate) sections: Vec<SceneSection>,
}

impl Scene {
    /// The path from the scene root of the node that the section holding
    /// `line` is about. `None` when that section is about no node.
    pub(crate) fn node_at(&self, line: usize) -> Option<&str> {
        let after = self
            .sections
            .partition_point(|section| section.line <= line);
        self.sections[..after].last()?.node.as_deref()
    }
}

/// Copies everything but `properties` and `sections`, which `graph::build`
/// moves in from the facts.
impl From<&SceneFacts> for Scene {
    fn from(facts: &SceneFacts) -> Self {
        Self {
            nodes: facts.nodes.clone(),
            editable: facts.editable.clone(),
            node_paths: facts.node_paths.clone(),
            properties: Vec::new(),
            sections: Vec::new(),
            imported: facts
                .nodes
                .iter()
                .filter(|node| is_imported_instance(facts, node))
                .map(SceneNode::path)
                .collect(),
        }
    }
}

/// Whether `node` of `facts` instances an imported file.
fn is_imported_instance(facts: &SceneFacts, node: &SceneNode) -> bool {
    let entry = node.instance.as_ref().and_then(|id| facts.ext_resource(id));
    entry.is_some_and(|entry| is_imported(&entry.path))
}

/// Whether a scene instancing the file at `path` instances no scene but an
/// imported model, such as a `.glb`, `.gltf`, `.blend`, `.fbx` or `.dae`.
pub(crate) fn is_imported(path: &str) -> bool {
    let extension = path
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase());
    extension.is_some_and(|extension| extension != "tscn" && extension != "scn")
}

/// How many project classes deep one class of a script is, itself included.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ClassDepth {
    /// The inner class as `Outer.Inner`, or `None` for the file's class.
    pub(crate) class: Option<String>,
    pub(crate) depth: usize,
}

/// A scene whose root node instances another scene or an imported file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InheritedScene {
    pub(crate) path: String,
    /// The root node's `[node]` header.
    pub(crate) span: Span,
    /// How many `instance=` steps its root takes down to a base that
    /// instances nothing, an imported file or a file gdarch can't follow.
    pub(crate) depth: usize,
}

/// One shortest cycle from `start` back to it, as the files on it with
/// `start` at both ends. Breadth-first over sorted successors, so ties go to
/// the first path in sort order.
pub(crate) fn shortest_cycle<'a>(
    start: &'a str,
    pairs: &BTreeSet<(&'a str, &'a str)>,
) -> Vec<&'a str> {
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

    #[test]
    fn is_external_matches_only_the_root_addons_folder() {
        assert!(is_external("addons/dialog/dialog.gd"));
        assert!(!is_external("game/addons/dialog.gd"));
        assert!(!is_external("addons.gd"));
        assert!(!is_external("addons_old/dialog.gd"));
    }
}
