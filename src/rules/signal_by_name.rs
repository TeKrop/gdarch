use super::{
    Builtin, Family, Fix, FixtureFile, Meta, Preset, Rule, Scope, Source, Strength, declare_rule,
    per_script, script_violation,
};
use crate::model::{Level, Project, Violation};

declare_rule! {
    /// Flags `connect()` and `emit_signal()` called with a string or
    /// `StringName` literal as the signal name. Godot only checks the name
    /// when the line runs, so a typo or a renamed signal fails at that point
    /// and not when the script loads.
    ///
    /// ```gdscript
    /// %Resume.connect("pressed", _on_resume_pressed)  # flagged
    /// connect(&"died", _on_died)                      # flagged
    /// emit_signal("died")                             # flagged
    /// %Resume.pressed.connect(_on_resume_pressed)     # passes
    /// tree_exited.emit()                              # passes
    /// connect(signal_name, _on_died)                  # passes, no literal
    /// ```
    pub(crate) struct SignalByName {}
    meta: Meta {
        id: "signal-by-name",
        summary: "A signal named by a string when connected or emitted",
        problem: "Godot looks this name up only when the line runs. If you rename or mistype the signal, the script still loads, then this line fails.",
        help: "Use the signal itself: `pressed.connect(handler)` or `died.emit()`",
        family: Family::Signals,
        scope: Scope::Line,
        presets: &[(Preset::Recommended, Level::Error), (Preset::Strict, Level::Error)],
        settings: &[],
        baseline: "One entry per call, keyed by the signal name.",
        why: "Godot 4 gives every signal a property, so a script can connect and \
              emit it as `pressed.connect()` and `pressed.emit()`. Godot checks \
              that property when it loads the script, and the editor completes it. \
              The string form from Godot 3 still works, but Godot only looks the \
              name up when the call runs. The `Object.connect` reference \
              recommends the property form in GDScript.",
        diagram: None,
        examples: &[],
        fix: Fix {
            prose: "Use the [signal's property](https://docs.godotengine.org/en/4.8/classes/class_signal.html): \
                     `pressed.connect(handler)` instead of `connect(\"pressed\", handler)`, \
                     and `closed.emit()` instead of `emit_signal(\"closed\")`.\n\n\
                     Below, `pause_menu.gd` connects its button and emits its own \
                     signal by name. After the fix, it uses both signal properties.",
            before: &[FixtureFile {
                path: "pause_menu.gd",
                text: include_str!("../../tests/fixtures/signal-by-name-fix/before/pause_menu.gd"),
            }],
            after: &[FixtureFile {
                path: "pause_menu.gd",
                text: include_str!("../../tests/fixtures/signal-by-name-fix/after/pause_menu.gd"),
            }],
        },
        since: "0.1.0",
        sources: &[Source {
            publisher: "Godot",
            title: "Object.connect",
            url: "https://docs.godotengine.org/en/4.8/classes/class_object.html#class-object-method-connect",
            quote: "In GDScript, it is generally recommended to connect signals with Signal.connect() instead.",
            strength: Strength::Verified,
            note: Some("The `emit_signal()` reference makes no such recommendation."),
        }],
    }
}

impl Rule for SignalByName {
    fn id(&self) -> &str {
        Self::META.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        for (file, call) in per_script(project, |script| &script.signals_by_name) {
            let message = format!(
                "`{}()` names the signal `{}` by a string",
                call.method, call.signal
            );
            out.push(script_violation(
                Self::META.id,
                file,
                call.span,
                message,
                &call.signal,
            ));
        }
    }
}
