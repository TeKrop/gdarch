//! Signal connections: the `signal-connect` dependencies from each
//! connecting place, and the signal flows from declarer to handler
//! (SPEC.md §4.1, §4.2).
use std::collections::{BTreeMap, BTreeSet};

use super::composed::compose;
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

/// The scripts on the nodes each lookup finds, over every scene the script
/// runs in. A lookup that finds a node with no project script holds `None`,
/// and a lookup that finds no node in any scene is missing.
type Found<'f> = BTreeMap<LookupKey<'f>, BTreeSet<Option<String>>>;

/// The `signal-connect` dependencies, signal flows and unresolved
/// connections of `scripts` and `scenes`.
pub(in crate::graph) fn signals(
    scripts: &[ScriptFacts],
    scenes: &[SceneFacts],
    resolver: &Resolver<'_>,
) -> Signals {
    let mut signals = Signals::default();
    let found = found_lookups(scenes, resolver);
    let uses = scripts.iter().flat_map(|script| {
        let uses = script.signal_uses.iter();
        uses.map(move |used| (script, used))
    });
    for (script, used) in uses {
        if let SignalUseKind::Connect(handler) = &used.kind {
            code_connection(script, used, handler, &found, resolver, &mut signals);
        }
    }
    let by_path = scenes_by_path(scenes);
    for scene in scenes {
        scene_connections(scene, &by_path, resolver, &mut signals);
    }
    signals.flows.sort();
    signals.flows.dedup();
    signals
}

/// What each own lookup of every running script finds, in the composed
/// tree of each scene.
fn found_lookups<'f>(scenes: &[SceneFacts], resolver: &Resolver<'f>) -> Found<'f> {
    let by_path = scenes_by_path(scenes);
    let mut found = Found::new();
    for scene in scenes {
        scene_lookups(scene, &by_path, resolver, &mut found);
    }
    found
}

/// Adds to `found` what each own lookup of the scripts running in
/// `scene`'s composed tree finds there.
fn scene_lookups<'f>(
    scene: &SceneFacts,
    scenes: &BTreeMap<&str, &SceneFacts>,
    resolver: &Resolver<'f>,
    found: &mut Found<'f>,
) {
    let tree = compose(scene, scenes, resolver, &mut Vec::new());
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
        let scripts = found.entry(key).or_default();
        scripts.insert(tree.nodes[target].script.clone());
    }
}

/// The scripts on the objects that `receiver` in `script` at `line` can
/// be: the script itself for `self`, an autoload's file, or what a node
/// lookup finds. `None` when gdarch can't infer it.
// shortcut: a typed variable or parameter is not inferred, so connecting
// through one counts as unresolved. Read type hints if corpora show many.
fn receiver_scripts(
    script: &ScriptFacts,
    line: usize,
    receiver: Option<&str>,
    found: &Found<'_>,
    resolver: &Resolver<'_>,
) -> Option<BTreeSet<Option<String>>> {
    let Some(receiver) = receiver else {
        return Some(BTreeSet::from([Some(script.path.clone())]));
    };
    if let Some(file) = resolver.autoload(receiver) {
        return Some(BTreeSet::from([Some(file)]));
    }
    found.get(&(script.path.as_str(), line, receiver)).cloned()
}

/// The dependencies and flows of the code connection `used` in `script`.
fn code_connection(
    script: &ScriptFacts,
    used: &SignalUse,
    handler: &Handler,
    found: &Found<'_>,
    resolver: &Resolver<'_>,
    signals: &mut Signals,
) {
    let place = &script.path;
    let receiver = used.receiver.as_deref();
    let Some(declarers) = receiver_scripts(script, used.line, receiver, found, resolver) else {
        signals.unresolved.push(Unresolved {
            from: place.clone(),
            line: used.line,
            mechanism: Mechanism::SignalConnect,
            target: used.receiver.clone(),
        });
        return;
    };
    // shortcut: a handler on another object reaches no file unless it is
    // `self` or an autoload, and makes no flow. Look it up like the signal's
    // receiver if a rule needs it.
    let handlers = match handler {
        Handler::Method {
            receiver: Some(receiver),
            ..
        } => resolver.autoload(receiver),
        Handler::Method { receiver: None, .. } | Handler::Emit(_) | Handler::Other => {
            Some(place.clone())
        }
    };
    let declarers: Vec<String> = declarers.into_iter().flatten().collect();
    signals.add(
        &Connection {
            place,
            line: used.line,
            signal: &used.signal,
            declarers: declarers.iter().map(String::as_str).collect(),
            handler: handlers.as_deref(),
            relay: relay(script, handler),
        },
        Confidence::Inferred,
    );
}

/// The signal of `script` that `handler` re-emits, if any.
fn relay(script: &ScriptFacts, handler: &Handler) -> Option<String> {
    match handler {
        Handler::Emit(signal) => Some(signal.clone()),
        Handler::Method {
            receiver: None,
            name,
        } => relayed(script, name),
        Handler::Method { .. } | Handler::Other => None,
    }
}

/// The signal the function `name` of `script` re-emits, when its whole
/// body is one emit.
fn relayed(script: &ScriptFacts, name: &str) -> Option<String> {
    let mut relays = script.relays.iter();
    relays
        .rfind(|relay| relay.function == name)
        .map(|relay| relay.signal.clone())
}

/// One connection, made at `place` and `line`.
struct Connection<'c> {
    place: &'c str,
    line: usize,
    signal: &'c str,
    /// The scripts that may declare the signal. Empty when the signal's
    /// object has no project script.
    declarers: Vec<&'c str>,
    /// The handler's script, when gdarch knows it.
    handler: Option<&'c str>,
    /// The signal of `handler` that the handler re-emits.
    relay: Option<String>,
}

impl Signals {
    /// The dependencies from `connection`'s place to each script it
    /// knows, and a flow from each declarer to its handler.
    fn add(&mut self, connection: &Connection<'_>, confidence: Confidence) {
        let ends = connection
            .declarers
            .iter()
            .copied()
            .chain(connection.handler);
        for to in ends.filter(|to| *to != connection.place) {
            self.dependencies.push(Dependency {
                from: connection.place.to_string(),
                line: connection.line,
                to: to.to_string(),
                mechanism: Mechanism::SignalConnect,
                confidence,
            });
        }
        let Some(handler) = connection.handler else {
            return;
        };
        let flows = connection.declarers.iter().map(|declarer| SignalFlow {
            from: (*declarer).to_string(),
            signal: connection.signal.to_string(),
            to: handler.to_string(),
            place: connection.place.to_string(),
            line: connection.line,
            relay: connection.relay.clone(),
        });
        self.flows.extend(flows);
    }
}

/// The dependencies and flows of the `[connection]` entries of `scene`,
/// whose `from` and `to` paths start at the scene's root, as
/// `SceneState::instantiate` resolves them.
fn scene_connections(
    scene: &SceneFacts,
    scenes: &BTreeMap<&str, &SceneFacts>,
    resolver: &Resolver<'_>,
    signals: &mut Signals,
) {
    if scene.connections.is_empty() {
        return;
    }
    let tree = compose(scene, scenes, resolver, &mut Vec::new());
    let script_at = |path: &str| {
        let at = tree.find(0, path)?;
        tree.nodes[at].script.as_deref()
    };
    for entry in &scene.connections {
        let declarer = script_at(&entry.from);
        let handler = script_at(&entry.to);
        let handler_facts = handler.and_then(|handler| resolver.scripts.get(handler));
        let relay = handler_facts.and_then(|facts| relayed(facts, &entry.method));
        let connection = Connection {
            place: &scene.path,
            line: entry.line,
            signal: &entry.signal,
            declarers: declarer.into_iter().collect(),
            handler,
            relay,
        };
        signals.add(&connection, Confidence::Certain);
    }
}

/// The script of each singleton autoload that declares only signals, by
/// autoload name.
pub(in crate::graph) fn event_buses(resolver: &Resolver<'_>) -> BTreeMap<String, String> {
    let buses = resolver.autoloads.keys().filter_map(|name| {
        let path = resolver.autoload(name)?;
        let facts = resolver.scripts.get(path.as_str())?;
        is_event_bus(facts).then(|| ((*name).to_string(), path))
    });
    buses.collect()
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
        let mut level = ready(&["$Player.died.connect(_on_died)"]);
        level.push_str("func _on_died():\n\tpass\n");
        let project = composed_project(&[("level.gd", &level)]);
        assert_eq!(
            connects(&project),
            [("level.gd", 5, "player.gd", Confidence::Inferred)]
        );
        assert_eq!(
            flows(&project),
            ["player.gd died -> level.gd at level.gd:5 None"]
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
    fn build_counts_a_connection_whose_receiver_it_cannot_infer_as_unresolved() {
        let level = ready(&[
            "hud.hit.connect(_on_hit)",
            "$Nowhere.hit.connect(_on_hit)",
            "$Player/Body/Sight.visibility_changed.connect(_on_hit)",
            "%Hud.hit.connect(hit.emit)",
            "tree_exited.connect(_on_hit)",
        ]);
        let project = composed_project(&[("level.gd", &level)]);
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
            [
                "hud.gd hit -> level.gd at level.gd:8 Some(\"hit\")",
                "level.gd tree_exited -> level.gd at level.gd:9 None",
            ]
        );
    }
}
