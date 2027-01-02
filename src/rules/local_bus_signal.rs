use std::collections::{BTreeMap, BTreeSet};

use super::{
    Builtin, Family, Fix, FixtureFile, Meta, Preset, Rule, Scope, Source, Strength, declare_rule,
    script_violation,
};
use crate::model::{
    Declaration, DeclarationKind, Dependency, Level, Mechanism, Project, SignalUseKind, Violation,
};

/// The fixture's scenes and the `Events` bus. A scene is a subgraph, a tree
/// line has no arrow, and a bus use's link id, `flagged` or `passes`, picks
/// its color in `docs/src/gdarch.css`.
const DIAGRAM: &str = r#"flowchart TB
    accDescr: The autoload Events sits outside main.tscn. Inside main.tscn, Level holds Door and Player, and Hud sits beside Level. Door emits door_opened on Events and Level connects to it, which is flagged, since both are in level.tscn. Player emits player_died and Hud connects to it, across scenes, which passes.
    events["Events (events.gd), autoload"]:::script
    subgraph mainScene["main.tscn"]
        main["Main"]:::treeNode
        subgraph levelScene["level.tscn"]
            level["Level (level.gd)"]:::treeNode
            subgraph doorScene["door.tscn"]
                door["Door (door.gd)"]:::treeNode
            end
            subgraph playerScene["player.tscn"]
                player["Player (player.gd)"]:::treeNode
            end
        end
        subgraph hudScene["hud.tscn"]
            hud["Hud (hud.gd)"]:::treeNode
        end
    end
    main --- level
    main --- hud
    level --- door
    level --- player
    door flagged1@-->|"emit door_opened (flagged)"| events
    level flagged2@-->|"connect door_opened"| events
    player passes1@-->|"emit player_died"| events
    hud passes2@-->|"connect player_died"| events
"#;

declare_rule! {
    /// Flags a signal of an event bus that only one corner of the project
    /// uses: every script that emits, connects or awaits it sits in one
    /// scene, or in a scene and a scene it instances directly. A script attached in
    /// several scenes counts as being in each. The signal is flagged at its
    /// declaration in the bus.
    ///
    /// An event bus is a singleton autoload whose script declares only
    /// signals. A bus signal that no script both emits and connects passes,
    /// and so does one that a script no scene attaches uses.
    ///
    /// ```text
    /// # door.gd, in door.tscn, which level.tscn instances
    /// Events.door_opened.emit()                         # flagged with the line below
    ///
    /// # level.gd, in level.tscn
    /// Events.door_opened.connect(_on_door_opened)
    ///
    /// # hud.gd, in hud.tscn, which level.tscn doesn't instance
    /// Events.player_died.connect(_on_player_died)       # passes
    /// ```
    pub(crate) struct LocalBusSignal {}
    meta: Meta {
        id: "local-bus-signal",
        summary: "An autoload signal that only nearby nodes use",
        problem: "Only one scene, or a scene and one inside it, uses this signal. Any script can use an autoload, so finding who does means searching the whole project.",
        help: "Declare the signal on the node that emits it, and connect to that node",
        family: Family::Signals,
        scope: Scope::Line,
        presets: &[(Preset::Strict, Level::Warn)],
        settings: &[],
        baseline: "One entry per bus signal, keyed by the signal name.",
        why: "An event bus autoload lets two nodes far apart in the tree talk \
              without a reference to each other. Every script can reach it, so \
              finding who emits a bus signal means searching the whole project. \
              When the emitter and the listener sit in the same scene, or in a \
              scene and its direct child, the scene can connect them itself, in \
              the editor or in its script, and the connection stays where it is \
              used. GDQuest keeps the bus for the cases with no simpler option, \
              such as a node group or a direct connection in a few steps, and \
              keeps signals inside the scene that uses them. Neither source \
              names the scene boundary, so the rule is in `strict` only.",
        diagram: Some(DIAGRAM),
        examples: &[],
        fix: Fix {
            prose: "Declare the signal on the node that emits it, and connect it in the \
                     scene that holds both ends, with a [signal connection](https://docs.godotengine.org/en/4.8/getting_started/step_by_step/signals.html) \
                     in the editor or in the scene's script.\n\n\
                     Below, `door.gd` emits `door_opened` on the `Events` bus and \
                     `level.gd` connects to it, though `level.tscn` instances the door. \
                     After the fix, `door.gd` declares `opened`, and `level.gd` connects \
                     to `$Door.opened`.\n\n\
                     When the emitter sits deeper in the scene, the scene root connects \
                     to it by its [scene unique name](https://docs.godotengine.org/en/4.8/tutorials/scripting/scene_unique_nodes.html), \
                     as in `%Door.opened.connect(_on_door_opened)`, or through an \
                     `@export var door: Door` set in the scene. That is one segment for \
                     [`long-node-path`](long-node-path.md), and not a lookup \
                     [`foreign-node-access`](foreign-node-access.md) flags.",
            before: &[
                FixtureFile {
                    path: "events.gd",
                    text: include_str!("../../tests/fixtures/local-bus-signal-fix/before/events.gd"),
                },
                FixtureFile {
                    path: "door.gd",
                    text: include_str!("../../tests/fixtures/local-bus-signal-fix/before/door.gd"),
                },
                FixtureFile {
                    path: "level.gd",
                    text: include_str!("../../tests/fixtures/local-bus-signal-fix/before/level.gd"),
                },
            ],
            after: &[
                FixtureFile {
                    path: "events.gd",
                    text: include_str!("../../tests/fixtures/local-bus-signal-fix/after/events.gd"),
                },
                FixtureFile {
                    path: "door.gd",
                    text: include_str!("../../tests/fixtures/local-bus-signal-fix/after/door.gd"),
                },
                FixtureFile {
                    path: "level.gd",
                    text: include_str!("../../tests/fixtures/local-bus-signal-fix/after/level.gd"),
                },
            ],
        },
        since: "0.1.0",
        sources: &[
            Source {
                publisher: "GDQuest",
                title: "The Events bus singleton",
                url: "https://www.gdquest.com/library/pattern_event_bus_singleton/",
                quote: "We use it when we don't have an alternative that is simpler to manage, like \
                        node groups or a direct signal connection in a small number of steps",
                strength: Strength::Loose,
                note: Some(
                    "The sentence ends \"as discussed in the previous lesson\", with no link. \
                     The lesson it means is GDQuest's guide on signals, the next source, whose \
                     \"Avoid connections with many steps\" section names node groups and the \
                     bus. The page doesn't say where a scene ends. Checked 2026-11-27.",
                ),
            },
            Source {
                publisher: "GDQuest",
                title: "Best practices with Godot signals",
                url: "https://www.gdquest.com/library/signals_good_practices/",
                quote: "we tend to encapsulate signals inside of scenes, limiting the need to map \
                        and track them around the project",
                strength: Strength::Loose,
                note: Some(
                    "The page doesn't say how far a signal may travel before the bus is \
                     the simpler option. Checked 2026-11-27.",
                ),
            },
        ],
    }
}

impl Rule for LocalBusSignal {
    fn id(&self) -> &str {
        Self::META.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        let scenes = ScenesOf::new(project);
        let buses = project.event_buses.iter();
        let buses = buses.filter_map(|(name, path)| Some((name, path, project.scripts.get(path)?)));
        let signals = buses.flat_map(|(name, path, bus)| {
            let signals = bus
                .declarations
                .iter()
                .filter(|d| d.kind == DeclarationKind::Signal);
            signals.map(move |signal| (name, path, signal))
        });
        let flagged = signals.filter_map(|(name, path, signal)| {
            let local = Sites::of(project, name, &signal.name).local_scenes(&scenes)?;
            Some(violation(path, name, signal, &local))
        });
        out.extend(flagged);
    }
}

/// The scenes that attach each script, and the scenes each scene instances.
struct ScenesOf<'p> {
    attaching: BTreeMap<&'p str, BTreeSet<&'p str>>,
    instanced: BTreeMap<&'p str, BTreeSet<&'p str>>,
}

impl<'p> ScenesOf<'p> {
    fn new(project: &'p Project) -> Self {
        Self {
            attaching: edges(project, Mechanism::Attaches, |d| {
                (d.to.as_str(), d.from.as_str())
            }),
            instanced: edges(project, Mechanism::Instances, |d| {
                (d.from.as_str(), d.to.as_str())
            }),
        }
    }
}

/// The dependencies of `mechanism` in `project`, as a table from one end to
/// the set of the other ends. `ends` gives a dependency's key and value.
fn edges<'p>(
    project: &'p Project,
    mechanism: Mechanism,
    ends: fn(&'p Dependency) -> (&'p str, &'p str),
) -> BTreeMap<&'p str, BTreeSet<&'p str>> {
    let mut table: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    let dependencies = project.dependencies.iter();
    for d in dependencies.filter(|d| d.mechanism == mechanism) {
        let (key, value) = ends(d);
        table.entry(key).or_default().insert(value);
    }
    table
}

/// The scripts that emit and connect one bus signal.
struct Sites<'p> {
    emitting: BTreeSet<&'p str>,
    connecting: BTreeSet<&'p str>,
}

impl<'p> Sites<'p> {
    /// The sites of the signal `signal` of the bus autoload `bus`.
    fn of(project: &'p Project, bus: &str, signal: &str) -> Self {
        let mut sites = Self {
            emitting: BTreeSet::new(),
            connecting: BTreeSet::new(),
        };
        let uses = project.scripts.iter().flat_map(|(file, script)| {
            let uses = script.signal_uses.iter();
            uses.map(move |used| (file.as_str(), used))
        });
        let uses = uses.filter(|(_, u)| u.signal == signal && u.receiver.as_deref() == Some(bus));
        for (file, used) in uses {
            let side = match used.kind {
                SignalUseKind::Connect(_) => &mut sites.connecting,
                SignalUseKind::Emit => &mut sites.emitting,
            };
            side.insert(file);
        }
        sites
    }

    /// The one scene, or the scene and the scene it instances directly,
    /// that hold every site, when the signal is both emitted and connected.
    fn local_scenes(&self, scenes: &ScenesOf<'p>) -> Option<Vec<&'p str>> {
        if self.emitting.is_empty() || self.connecting.is_empty() {
            return None;
        }
        let sites: BTreeSet<&str> = self.emitting.union(&self.connecting).copied().collect();
        let holders: Vec<&BTreeSet<&str>> = sites
            .iter()
            .map(|site| scenes.attaching.get(site))
            .collect::<Option<_>>()?;
        let candidates = holders.iter().flat_map(|holder| holder.iter().copied());
        let mut groups = candidates.flat_map(|scene| groups(scene, scenes));
        groups.find(|group| holds_all(group, &holders))
    }
}

/// `scene` alone, then `scene` with each scene it instances directly.
fn groups<'p>(scene: &'p str, scenes: &ScenesOf<'p>) -> Vec<Vec<&'p str>> {
    let children = scenes.instanced.get(scene).into_iter().flatten();
    let pairs = children.map(|child| vec![scene, *child]);
    std::iter::once(vec![scene]).chain(pairs).collect()
}

/// Whether every scene of each site in `holders` is in `group`. A script
/// attached in several scenes counts as being in each.
fn holds_all(group: &[&str], holders: &[&BTreeSet<&str>]) -> bool {
    let mut scenes = holders.iter().flat_map(|holder| holder.iter());
    scenes.all(|scene| group.contains(scene))
}

/// The violation of the bus signal `signal`, declared in `path` for the
/// autoload `bus`, whose sites all sit in `scenes`.
fn violation(path: &str, bus: &str, signal: &Declaration, scenes: &[&str]) -> Violation {
    let scenes: Vec<String> = scenes.iter().map(|scene| format!("`{scene}`")).collect();
    let message = format!(
        "`{bus}.{}` is only emitted and connected in {}",
        signal.name,
        scenes.join(" and ")
    );
    script_violation(
        LocalBusSignal::META.id,
        path,
        signal.span,
        message,
        &signal.name,
    )
}
