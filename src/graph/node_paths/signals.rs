//! Signal connections: the `signal-connect` dependencies from each
//! connecting place, and the signal flows from declarer to handler
//! (SPEC.md §4.1, §4.2).
use std::collections::{BTreeMap, BTreeSet};

use super::composed::{ComposedTree, compose};
use super::{is_own_lookup, scenes_by_path};
use crate::graph::resolver::Resolver;
use crate::model::{
    Confidence, DeclarationKind, Dependency, Handler, Mechanism, SceneFacts, ScriptFacts,
    SignalFlow, SignalUse, SignalUseKind, Unresolved,
};

/// What the signal connections of every script and scene give.
#[derive(Debug, Default)]
pub(in crate::graph) struct Signals {
    pub(in crate::graph) dependencies: Vec<Dependency>,
    /// Sorted, each once.
    pub(in crate::graph) flows: Vec<SignalFlow>,
    /// One per code connection whose signal's receiver gdarch can't infer.
    pub(in crate::graph) unresolved: Vec<Unresolved>,
}

/// A script's node lookup, by script path, line and text as written.
type LookupKey<'f> = (&'f str, usize, &'f str);

/// A node that a lookup, or a `[connection]` path, finds in one scene.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct FoundNode {
    /// The project script that runs on the node.
    script: Option<String>,
    /// Whether the node sits below the node the lookup runs on: a child's
    /// signal, which a re-emit bubbles up.
    below: bool,
}

/// The nodes each lookup finds, over every scene the script runs in. A
/// lookup that finds no node in any scene is missing.
type Found<'f> = BTreeMap<LookupKey<'f>, BTreeSet<FoundNode>>;

/// The `signal-connect` dependencies, signal flows and unresolved
/// connections of `scripts` and `scenes`.
pub(in crate::graph) fn signals(
    scripts: &[ScriptFacts],
    scenes: &[SceneFacts],
    resolver: &Resolver<'_>,
) -> Signals {
    let mut signals = Signals::default();
    let mut found = Found::new();
    let by_path = scenes_by_path(scenes);
    for scene in scenes {
        let tree = compose(scene, &by_path, resolver, &mut Vec::new());
        scene_lookups(&tree, resolver, &mut found);
        scene_connections(scene, &tree, resolver, &mut signals);
    }
    let uses = scripts.iter().flat_map(|script| {
        let uses = script.signal_uses.iter();
        uses.map(move |used| (script, used))
    });
    for (script, used) in uses {
        if let SignalUseKind::Connect(handler) = &used.kind {
            let lookups = Lookups {
                found: &found,
                resolver,
            };
            code_connection(script, used, handler, &lookups, &mut signals);
        }
    }
    signals.flows.sort();
    signals.flows.dedup();
    signals
}

/// Adds to `found` what each own lookup of the scripts running in `tree` finds.
fn scene_lookups<'f>(tree: &ComposedTree, resolver: &Resolver<'f>, found: &mut Found<'f>) {
    let running = tree.nodes.iter().enumerate().filter(|(_, node)| node.runs);
    let scripts = running
        .filter_map(|(at, node)| Some((at, *resolver.scripts.get(node.script.as_deref()?)?)));
    let lookups = scripts.flat_map(|(at, facts)| {
        let own = facts.node_accesses.iter().filter(|a| is_own_lookup(a));
        own.map(move |access| (at, facts, access))
    });
    for (at, facts, access) in lookups {
        let target = access.path.as_deref().and_then(|path| tree.find(at, path));
        let Some(target) = target else { continue };
        let key = (facts.path.as_str(), access.line, access.text.as_str());
        found
            .entry(key)
            .or_default()
            .insert(target_at(tree, at, target));
    }
}

/// The node at `target` of `tree`, as a lookup from the node at `from` sees it.
fn target_at(tree: &ComposedTree, from: usize, target: usize) -> FoundNode {
    let (from_names, target_names) = (&tree.nodes[from].names, &tree.nodes[target].names);
    FoundNode {
        script: tree.nodes[target].script.clone(),
        below: target_names.len() > from_names.len() && target_names.starts_with(from_names),
    }
}

/// How a connection in code finds the objects its receivers name.
struct Lookups<'l, 'f> {
    found: &'l Found<'f>,
    resolver: &'l Resolver<'f>,
}

impl Lookups<'_, '_> {
    /// The nodes that `receiver` in `script` at `line` can be: the script's
    /// own node for `self`, an autoload, or what a node lookup finds.
    /// `None` when gdarch can't infer it.
    // shortcut: a typed variable or parameter is not inferred, so connecting
    // through one counts as unresolved. Read type hints if corpora show many.
    fn targets(
        &self,
        script: &ScriptFacts,
        line: usize,
        receiver: Option<&str>,
    ) -> Option<BTreeSet<FoundNode>> {
        let Some(receiver) = receiver else {
            return Some(BTreeSet::from([unmoved(script.path.clone())]));
        };
        if let Some(file) = self.resolver.autoload(receiver) {
            return Some(BTreeSet::from([unmoved(file)]));
        }
        self.found
            .get(&(script.path.as_str(), line, receiver))
            .cloned()
    }

    /// The scripts the handler `handler` of a connection in `script` at
    /// `line` runs in. A method on an object gdarch can't infer gives none.
    fn handler_scripts(&self, script: &ScriptFacts, line: usize, handler: &Handler) -> Vec<String> {
        let Handler::Method {
            receiver: Some(receiver),
            ..
        } = handler
        else {
            return vec![script.path.clone()];
        };
        let targets = self
            .targets(script, line, Some(receiver))
            .unwrap_or_default();
        targets
            .into_iter()
            .filter_map(|target| target.script)
            .collect()
    }
}

/// A node with the project script `script` that is no child's.
const fn unmoved(script: String) -> FoundNode {
    FoundNode {
        script: Some(script),
        below: false,
    }
}

/// The dependencies and flows of the code connection `used` in `script`.
fn code_connection(
    script: &ScriptFacts,
    used: &SignalUse,
    handler: &Handler,
    lookups: &Lookups<'_, '_>,
    signals: &mut Signals,
) {
    let receiver = used.receiver.as_deref();
    let Some(targets) = lookups.targets(script, used.line, receiver) else {
        signals.unresolved.push(Unresolved {
            from: script.path.clone(),
            line: used.line,
            mechanism: Mechanism::SignalConnect,
            target: used.receiver.clone(),
        });
        return;
    };
    let handlers = lookups.handler_scripts(script, used.line, handler);
    let handlers: Vec<&str> = handlers.iter().map(String::as_str).collect();
    for target in targets {
        let declarer = target.script.as_deref();
        let declarer = declarer.and_then(|s| lookups.resolver.signal_declarer(s, &used.signal));
        let connection = Connection {
            place: &script.path,
            line: used.line,
            signal: &used.signal,
            declarer,
            handlers: &handlers,
            relay: re_emitted(script, handler).filter(|_| target.below),
        };
        signals.add(&connection, Confidence::Inferred);
    }
}

/// The signal of `script` that `handler` re-emits, if any.
fn re_emitted(script: &ScriptFacts, handler: &Handler) -> Option<String> {
    match handler {
        Handler::Emit(signal) => Some(signal.clone()),
        Handler::Method {
            receiver: None,
            name,
        } => relay_signal(script, name),
        Handler::Method { .. } | Handler::Other => None,
    }
}

/// The signal the function `function` of `script` re-emits, when its whole
/// body is one emit.
fn relay_signal(script: &ScriptFacts, function: &str) -> Option<String> {
    let mut relays = script.relays.iter();
    relays
        .rfind(|relay| relay.function == function)
        .map(|relay| relay.signal.clone())
}

/// One connection, made at `place` and `line`, to one signal's object.
struct Connection<'c> {
    place: &'c str,
    line: usize,
    signal: &'c str,
    /// The project script that declares the signal, if any.
    declarer: Option<&'c str>,
    /// The scripts the handler runs in.
    handlers: &'c [&'c str],
    /// The signal of the handlers that they re-emit, when the signal comes
    /// from a child.
    relay: Option<String>,
}

impl Signals {
    /// The dependencies from `connection`'s place to each script it
    /// knows, and a flow from its declarer to each handler.
    fn add(&mut self, connection: &Connection<'_>, confidence: Confidence) {
        let ends = connection
            .declarer
            .into_iter()
            .chain(connection.handlers.iter().copied());
        for to in ends.filter(|to| *to != connection.place) {
            self.dependencies.push(Dependency {
                from: connection.place.to_string(),
                line: connection.line,
                to: to.to_string(),
                mechanism: Mechanism::SignalConnect,
                confidence,
            });
        }
        let Some(declarer) = connection.declarer else {
            return;
        };
        let flows = connection.handlers.iter().map(|handler| SignalFlow {
            from: declarer.to_string(),
            signal: connection.signal.to_string(),
            to: (*handler).to_string(),
            place: connection.place.to_string(),
            line: connection.line,
            relay: connection.relay.clone(),
        });
        self.flows.extend(flows);
    }
}

/// The dependencies and flows of the `[connection]` entries of `scene`,
/// whose composed tree is `tree`. Their `from` and `to` paths start at the
/// root, as `SceneState::instantiate` resolves them.
fn scene_connections(
    scene: &SceneFacts,
    tree: &ComposedTree,
    resolver: &Resolver<'_>,
    signals: &mut Signals,
) {
    for entry in &scene.connections {
        let (Some(from), Some(to)) = (tree.find(0, &entry.from), tree.find(0, &entry.to)) else {
            continue;
        };
        let emitter = target_at(tree, to, from);
        let declarer = emitter.script.as_deref();
        let handler = tree.nodes[to].script.as_deref();
        let handler_facts = handler.and_then(|handler| resolver.scripts.get(handler));
        let relay = handler_facts.and_then(|facts| relay_signal(facts, &entry.method));
        let connection = Connection {
            place: &scene.path,
            line: entry.line,
            signal: &entry.signal,
            declarer: declarer.and_then(|s| resolver.signal_declarer(s, &entry.signal)),
            handlers: &handler.into_iter().collect::<Vec<_>>(),
            relay: relay.filter(|_| emitter.below),
        };
        signals.add(&connection, Confidence::Certain);
    }
}

/// The script of each singleton autoload that declares only signals, by
/// autoload name.
pub(in crate::graph) fn event_buses(resolver: &Resolver<'_>) -> BTreeMap<String, String> {
    let names = resolver.autoloads.keys();
    names.filter_map(|name| event_bus(resolver, name)).collect()
}

/// The autoload `name` and its script, when the script is an event bus.
fn event_bus(resolver: &Resolver<'_>, name: &str) -> Option<(String, String)> {
    let path = resolver.autoload(name)?;
    let facts = resolver.scripts.get(path.as_str())?;
    is_event_bus(facts).then(|| (name.to_string(), path))
}

/// Whether `facts` declares signals and nothing else.
fn is_event_bus(facts: &ScriptFacts) -> bool {
    let mut declarations = facts.declarations.iter().peekable();
    declarations.peek().is_some()
        && declarations.all(|declaration| declaration.kind == DeclarationKind::Signal)
}

#[cfg(test)]
mod tests {
    use super::super::tests::{COMPOSED_LEVEL, composed_project, project, ready};
    use crate::model::{Confidence, Mechanism, Project};

    /// Each `signal-connect` dependency of `project` as `(from, line, to, confidence)`.
    fn connects(project: &Project) -> Vec<(&str, usize, &str, Confidence)> {
        let connects = project
            .dependencies
            .iter()
            .filter(|d| d.mechanism == Mechanism::SignalConnect);
        connects
            .map(|d| (d.from.as_str(), d.line, d.to.as_str(), d.confidence))
            .collect()
    }

    /// Each signal flow of `project` as `from signal -> to at place:line, relay`.
    fn flows(project: &Project) -> Vec<String> {
        let flows = project.signal_flows.iter();
        flows
            .map(|f| {
                format!(
                    "{} {} -> {} at {}:{} {:?}",
                    f.from, f.signal, f.to, f.place, f.line, f.relay
                )
            })
            .collect()
    }

    #[test]
    fn build_connects_down_to_a_child_signal_without_a_cycle() {
        let mut level = ready(&[
            "$Player.died.connect(_on_died)",
            "$Player.died.connect(%Hud.show_death)",
        ]);
        level.push_str("func _on_died():\n\tpass\n");
        let player = "extends Node2D\nsignal died\n";
        let project = composed_project(&[("level.gd", &level), ("player.gd", player)]);
        assert_eq!(
            connects(&project),
            [
                ("level.gd", 5, "player.gd", Confidence::Inferred),
                ("level.gd", 6, "hud.gd", Confidence::Inferred),
                ("level.gd", 6, "player.gd", Confidence::Inferred),
            ]
        );
        assert_eq!(
            flows(&project),
            [
                "player.gd died -> hud.gd at level.gd:6 None",
                "player.gd died -> level.gd at level.gd:5 None",
            ]
        );
        assert!(project.tangles.is_empty(), "{:?}", project.tangles);
        assert!(project.unresolved.is_empty(), "{:?}", project.unresolved);
    }

    #[test]
    fn build_reads_a_scene_connection_from_the_root_and_its_relay() {
        let scene = format!(
            "{COMPOSED_LEVEL}\n[connection signal=\"died\" from=\"Player\" to=\".\" method=\"_on_died\"]\n"
        );
        let level = "extends Node2D\nsignal lost\nfunc _on_died():\n\tlost.emit()\n";
        let project = project(&[
            ("level.gd", level),
            ("level.tscn", &scene),
            ("player.gd", "extends Node2D\nsignal died\n"),
            ("player.tscn", super::super::tests::PLAYER),
        ]);
        let line = scene.lines().count();
        assert_eq!(
            connects(&project),
            [
                ("level.tscn", line, "level.gd", Confidence::Certain),
                ("level.tscn", line, "player.gd", Confidence::Certain),
            ]
        );
        assert_eq!(
            flows(&project),
            [format!(
                "player.gd died -> level.gd at level.tscn:{line} Some(\"lost\")"
            )]
        );
    }

    #[test]
    fn build_takes_the_declarer_up_the_extends_chain_and_a_relay_only_from_a_child() {
        let player = "extends \"res://actor.gd\"\n";
        let actor = "extends Node2D\nsignal died\n";
        let gun = "extends Node2D\nsignal fired\nfunc _ready():\n\tget_node(\"..\").died.connect(fired.emit)\n\tget_node(\"..\").visibility_changed.connect(fired.emit)\n";
        let project =
            composed_project(&[("actor.gd", actor), ("gun.gd", gun), ("player.gd", player)]);
        assert_eq!(
            flows(&project),
            ["actor.gd died -> gun.gd at gun.gd:4 None"],
            "the parent's signal is no child's, and an engine signal has no declarer"
        );
    }

    #[test]
    fn build_counts_a_connection_whose_receiver_it_cannot_infer_as_unresolved() {
        let level = ready(&[
            "hud.hit.connect(_on_hit)",
            "$Nowhere.hit.connect(_on_hit)",
            "$Player/Body/Sight.visibility_changed.connect(_on_hit)",
            "%Hud.hit.connect(hit.emit)",
            "tree_exited.connect(_on_hit)",
        ]);
        let hud = "extends Node2D\nsignal hit\n";
        let project = composed_project(&[("hud.gd", hud), ("level.gd", &level)]);
        let unresolved: Vec<_> = project
            .unresolved
            .iter()
            .filter(|u| u.mechanism == Mechanism::SignalConnect)
            .map(|u| (u.line, u.mechanism, u.target.clone()))
            .collect();
        assert_eq!(
            unresolved,
            [
                (5, Mechanism::SignalConnect, Some("hud".to_string())),
                (6, Mechanism::SignalConnect, Some("$Nowhere".to_string())),
            ],
            "Sight is found and has no script, so its type is the engine's"
        );
        assert_eq!(
            flows(&project),
            ["hud.gd hit -> level.gd at level.gd:8 Some(\"hit\")"],
            "`tree_exited` is the engine's, with no project declarer"
        );
    }
}
