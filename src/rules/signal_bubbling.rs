use std::collections::BTreeSet;

use super::{
    Builtin, Family, Fix, FixtureFile, Meta, Preset, Rule, Source, Strength, declare_rule,
    script_violation,
};
use crate::model::{Level, Project, SignalFlow, Violation};

declare_rule! {
    /// Flags a signal that bubbles up through two or more parents in a row:
    /// a node re-emits its child's signal, and its own parent re-emits that
    /// one again. The second re-emit is flagged, at the place that makes
    /// its connection: a script, or the `.tscn` file of an editor
    /// connection.
    ///
    /// A node re-emits a signal in one of two ways. It connects the child's
    /// signal straight to one of its own signals' `emit`, or it connects it
    /// to a function whose whole body is one `emit` of its own signal.
    ///
    /// ```text
    /// # level.gd, the parent of Player
    /// $Player.died.connect(player_died.emit)       # passes, one level up
    ///
    /// # main.gd, the parent of Level
    /// $Level.player_died.connect(_on_player_died)  # flagged, a second level
    ///
    /// func _on_player_died() -> void:
    ///     game_over.emit()
    /// ```
    pub(crate) struct SignalBubbling {}
    meta: Meta {
        id: "signal-bubbling",
        summary: "A signal re-emitted through two or more parents in a row",
        family: Family::Signals,
        presets: &[(Preset::Recommended, Level::Error), (Preset::Strict, Level::Error)],
        settings: &[],
        baseline: "One entry per second re-emit, keyed by the name of the signal it re-emits.",
        why: "Godot lets any node connect a child's signal and emit its own in \
              turn, so a signal can climb the tree one parent at a time. Each \
              step is one more connection and one more file to open to find \
              where the event starts. GDQuest's guide on signals advises \
              against bubbling a signal more than once and suggests handing \
              the node a reference or using an event bus instead. gdarch \
              accepts one re-emit, a parent that exposes its child's event as \
              its own, and flags the second.",
        diagram: None,
        examples: &[],
        fix: Fix {
            prose: "Connect the signal where it starts. Give the listener a reference to \
                     the node that emits it, or declare the signal in an event bus \
                     [autoload](https://docs.godotengine.org/en/4.7/tutorials/scripting/singletons_autoload.html) \
                     that the emitter and the listener both reach.\n\n\
                     Below, `level.gd` re-emits the player's `died`, and `main.gd` \
                     re-emits it again. After the fix, `player.gd` emits `player_died` \
                     on the `Events` autoload, and `main.gd` connects to it there.",
            before: &[
                FixtureFile {
                    path: "player.gd",
                    text: include_str!("../../tests/fixtures/signal-bubbling-fix/before/player.gd"),
                },
                FixtureFile {
                    path: "level.gd",
                    text: include_str!("../../tests/fixtures/signal-bubbling-fix/before/level.gd"),
                },
                FixtureFile {
                    path: "main.gd",
                    text: include_str!("../../tests/fixtures/signal-bubbling-fix/before/main.gd"),
                },
            ],
            after: &[
                FixtureFile {
                    path: "events.gd",
                    text: include_str!("../../tests/fixtures/signal-bubbling-fix/after/events.gd"),
                },
                FixtureFile {
                    path: "player.gd",
                    text: include_str!("../../tests/fixtures/signal-bubbling-fix/after/player.gd"),
                },
                FixtureFile {
                    path: "level.gd",
                    text: include_str!("../../tests/fixtures/signal-bubbling-fix/after/level.gd"),
                },
                FixtureFile {
                    path: "main.gd",
                    text: include_str!("../../tests/fixtures/signal-bubbling-fix/after/main.gd"),
                },
            ],
        },
        since: "0.1.0",
        sources: &[Source {
            title: "GDQuest, Best practices with Godot signals",
            url: "https://www.gdquest.com/tutorial/godot/best-practices/signals/",
            quote: "We avoid bubbling signals too many times. That is to say, re-emitting a \
                    child’s signal from its parent or owner.",
            strength: Strength::Verified,
            note: Some("The page gives no number of levels. Checked 2026-11-27."),
        }],
    }
}

impl Rule for SignalBubbling {
    fn id(&self) -> &str {
        Self::META.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        let relays = project.signal_flows.iter().filter(|flow| is_relay(flow));
        // Each signal a file emits again from another file's signal.
        let relayed: BTreeSet<(&str, &str)> = relays
            .clone()
            .filter_map(|flow| Some((flow.to.as_str(), flow.relay.as_deref()?)))
            .collect();
        let second = relays.filter(|flow| relayed.contains(&(flow.from.as_str(), &flow.signal)));
        out.extend(second.map(violation));
    }
}

/// Whether `flow` re-emits another file's signal as its handler's own.
fn is_relay(flow: &SignalFlow) -> bool {
    flow.relay.is_some() && flow.from != flow.to
}

/// The violation of the second re-emit `flow`.
fn violation(flow: &SignalFlow) -> Violation {
    let relay = flow.relay.as_deref().unwrap_or_default();
    let message = format!(
        "re-emits `{signal}` of `{from}` as `{relay}`, and `{from}` already re-emits a child's signal as `{signal}`",
        signal = flow.signal,
        from = flow.from
    );
    script_violation(
        SignalBubbling::META.id,
        &flow.place,
        flow.line,
        message,
        &flow.signal,
    )
}
