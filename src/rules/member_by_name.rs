use std::collections::BTreeMap;

use super::{
    Builtin, Family, Fix, FixtureFile, Meta, Preset, Rule, Scope, Setting, Source, Strength,
    declare_rule, script_violation,
};
use crate::model::{self, Level, Origin, Project, ScriptFacts, Start, Violation};

/// The types whose `get`, `set`, `call`, `callv` or `call_deferred` takes a
/// first argument that names no member: a `Dictionary` key, a `Callable`
/// argument, or anything for an untyped `Variant`. The other builtin types
/// with these methods take an int index (`extension_api.json` 4.7 and 4.8).
const NOT_A_MEMBER_NAME: [&str; 3] = ["Callable", "Dictionary", "Variant"];

declare_rule! {
    /// Flags `call()`, `callv()`, `call_deferred()`, `set()` and `get()`
    /// called with a string or `StringName` literal as the member name, on
    /// an object the script can tell. On a variable declared with no type,
    /// it flags only `call()`, `callv()` and `call_deferred()`. Godot only
    /// looks the name up when the line runs, so a renamed method is an
    /// error at that point, and a renamed property does nothing in `set()`
    /// and gives `null` in `get()`.
    ///
    /// ```gdscript
    /// call_deferred("spawn")            # flagged
    /// $Child.set("visible", false)      # flagged
    /// spawn.call_deferred()             # passes
    /// $Child.visible = false            # passes
    /// stats.get("hp")                   # passes, stats is a Dictionary
    /// set_deferred("visible", true)     # passes, no typed form
    /// $Tree.get("parameters/playback")  # passes, a property path
    /// ```
    ///
    /// gdarch follows a member chain through what each declaration says it
    /// holds. `game.hud.call("refresh")` is flagged when `game` is a `Game`
    /// and the script of `Game` declares `var hud: Hud`. A `call()` on an
    /// autoload, or on a member that a parent script declares, is flagged
    /// too. An element of a typed array or dictionary counts as its element
    /// type, on its own or inside a chain such as `game.huds[0].title`, so the
    /// `call()` below is flagged.
    ///
    /// ```gdscript
    /// # flagged
    /// var nodes: Array[Node]
    /// func wake() -> void:
    ///     nodes[0].call("spawn")
    /// ```
    ///
    /// Below, `target` is a parameter declared with no type, so its `call()`
    /// is flagged.
    ///
    /// ```gdscript
    /// # flagged
    /// func hit(target) -> void:
    ///     target.call("take_damage")
    /// ```
    ///
    /// Its `get()` passes, since such a variable most often holds a
    /// `Dictionary`.
    ///
    /// ```gdscript
    /// # passes, likely a Dictionary key
    /// func heal(target) -> void:
    ///     target.get("hp")
    /// ```
    ///
    /// In a script that the top-level `test-files` lists, a name that starts
    /// with `_` passes, since a test sometimes has to use private members.
    /// `$Game.get("_parts")` passes there, and `$Page.set("compact", true)` is
    /// still flagged.
    ///
    /// With `flag-unknown-receivers = true`, the rule also flags `call()`,
    /// `callv()` and `call_deferred()` on a receiver gdarch can't tell.
    ///
    /// ```gdscript
    /// # passes, unless flag-unknown-receivers is on
    /// var nodes: Array = []
    /// func wake() -> void:
    ///     nodes[0].call("spawn")
    ///     $Hud.get_child(0).call("refresh")
    /// ```
    ///
    /// Every receiver gdarch knows is a `Callable`, a `Dictionary` or a
    /// `Variant` still passes. So does a project method that gdarch finds in
    /// the script's own class, in a class it extends, on an object whose type
    /// it can tell or on a `class_name`, as in `spawn.call_deferred("goblin")`
    /// or `Util.log_it.call("x")`. Any other method is flagged, even when its
    /// first argument is a real string. The usual case is an engine method, as
    /// in `emit_signal.call_deferred("died")`.
    pub(crate) struct MemberByName {
        #[serde(default)]
        flag_unknown_receivers: bool,
    }
    meta: Meta {
        id: "member-by-name",
        summary: "A method or property named by a string in a call",
        problem: "Godot checks this name only when the line runs. If you rename or mistype the method or property, the script still loads, and the line errors or does nothing.",
        help: "Use it directly: `spawn()`, `spawn.call_deferred()` or `visible = false`",
        family: Family::Coupling,
        scope: Scope::Line,
        presets: &[(Preset::Strict, Level::Warn)],
        settings: &[Setting {
            name: "flag-unknown-receivers",
            default: "false",
            doc: "`true` also flags `call()`, `callv()` and `call_deferred()` with a \
                  string or `StringName` literal first on a receiver gdarch can't \
                  tell. `get()` and `set()` there still pass, since such a receiver \
                  most often holds a `Dictionary`.",
            fields: &[],
        }],
        baseline: "One entry per call, keyed by the member name.",
        why: "A call such as `call(\"spawn\")` hides the use of `spawn` from \
              Godot and from gdarch. Godot looks the name up only when the line \
              runs, so the script still loads after a rename. A missing method is \
              then an error, but `set()` does nothing and `get()` gives `null`. \
              The editor can't complete the name either. Every \
              method has a typed form: `spawn()`, `spawn.call_deferred()` or \
              `spawn.callv(args)`, and every property can be read and written \
              directly. A receiver typed as a `Dictionary` or a `Callable` passes, \
              since its `get()` takes a key and its `call()` an argument. A \
              `Variant` and the `Callable` of a project method pass too. A receiver \
              that gdarch can't tell passes unless `flag-unknown-receivers` is \
              `true`, since it may hold a `Callable`. That is an element of an \
              untyped array, the result of a method such as `get_child(0)`, or an \
              engine method's `Callable` such as `emit_signal.call_deferred(\"died\")`. \
              It is also a member chain with a step whose declaration doesn't say \
              what it holds, or with an engine object before the last step, as in \
              `label.owner`. A property path such as `parameters/playback` has no \
              typed form, so it passes. On a parameter, local, loop variable or member \
              variable declared with no type, the rule flags `call()`, `callv()` \
              and `call_deferred()` only, since its `get()` and `set()` most often \
              take a `Dictionary` key. When such a variable holds a `Callable`, \
              type it `Callable` and its `call()` passes.",
        diagram: None,
        examples: &[],
        fix: Fix {
            prose: "Call the method or use the property directly. For a deferred call, \
                     use the method's [Callable](https://docs.godotengine.org/en/4.8/classes/class_callable.html): \
                     `spawn.call_deferred()` instead of `call_deferred(\"spawn\")`.\n\n\
                     Below, `spawner.gd` names a method and a property by strings. \
                     After the fix, it uses the method's `Callable` and the property.",
            before: &[FixtureFile {
                path: "spawner.gd",
                text: include_str!("../../tests/fixtures/member-by-name-fix/before/spawner.gd"),
            }],
            after: &[FixtureFile {
                path: "spawner.gd",
                text: include_str!("../../tests/fixtures/member-by-name-fix/after/spawner.gd"),
            }],
        },
        since: "0.2.1",
        sources: &[
            Source {
                publisher: "Godot",
                title: "Scene organization",
                url: "https://docs.godotengine.org/en/4.8/tutorials/best_practices/scene_organization.html",
                quote: "Initialize a Callable property. Safer than a method as ownership of the method is unnecessary.",
                strength: Strength::Loose,
                note: Some("It ranks a `Callable` above a method call and says nothing of names in strings."),
            },
            Source {
                publisher: "Godot",
                title: "Godot interfaces",
                url: "https://docs.godotengine.org/en/4.8/tutorials/best_practices/godot_interfaces.html",
                quote: "In the case of CanvasItem.visible, one can access the methods, set_visible and is_visible like any other method.",
                strength: Strength::Loose,
                note: Some("Its example labels `child.call(\"set_visible\", false)` a dynamic lookup, next to `child.set_visible(false)`, and judges neither."),
            },
        ],
    }
}

impl Rule for MemberByName {
    fn id(&self) -> &str {
        Self::META.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        let scripts = project.scripts.iter();
        let calls = scripts.flat_map(|(file, script)| {
            let flagged = self.flagged(script, project.chain_origins.get(file));
            flagged.map(move |call| (file, call))
        });
        // `private-member-access` doesn't flag the typed form in a test either.
        let calls =
            calls.filter(|(file, call)| !(call.member.starts_with('_') && project.is_test(file)));
        for (file, call) in calls {
            let message = format!(
                "`{}()` names the {} `{}` by a string",
                call.method,
                call.method.member_kind(),
                call.member
            );
            out.push(script_violation(
                Self::META.id,
                file,
                call.span,
                message,
                &call.member,
            ));
        }
    }
}

impl MemberByName {
    /// The calls of `script` that name a member by a string. `origins` is
    /// what the member chains they are made on hold, by index.
    fn flagged<'p>(
        &self,
        script: &'p ScriptFacts,
        origins: Option<&'p BTreeMap<usize, Origin>>,
    ) -> impl Iterator<Item = &'p model::MemberByName> {
        let calls = script.members_by_name.iter().enumerate();
        let flagged = calls.filter(move |(index, call)| {
            let chain = origins.and_then(|origins| origins.get(index));
            self.flags(call, chain)
        });
        flagged.map(|(_, call)| call)
    }

    /// Whether the rule flags `call`, made on the member chain that holds
    /// `chain`, if any. A name with a `/`, such as `parameters/playback`, is
    /// a property path with no typed form. On a receiver gdarch can't tell,
    /// only the calls count, when its variable has no type or
    /// `flag-unknown-receivers` is on: its `get()` and `set()` most often
    /// take a `Dictionary` key.
    fn flags(&self, call: &model::MemberByName, chain: Option<&Origin>) -> bool {
        if call.member.contains('/') {
            return false;
        }
        names_a_member(call, chain).unwrap_or_else(|| {
            call.method.names_a_method() && (call.untyped || self.flag_unknown_receivers)
        })
    }
}

/// Whether the literal of `call` names a method or property of the object it
/// is made on: the script's own, a node, an engine object, or a class other
/// than those in [`NOT_A_MEMBER_NAME`]. `chain` is what the member chain it
/// is made on holds. `None` when gdarch can't tell the object.
fn names_a_member(call: &model::MemberByName, chain: Option<&Origin>) -> Option<bool> {
    let object = call.receiver.as_ref()?;
    if !object.steps.is_empty() {
        return chain.map(has_named_member);
    }
    match &object.start {
        Start::Own { .. } => Some(true),
        Start::Held(origin) => Some(has_named_member(origin)),
    }
}

/// Whether a literal names a member of what `origin` holds: it does on
/// every object but one of a class in [`NOT_A_MEMBER_NAME`].
fn has_named_member(origin: &Origin) -> bool {
    match origin {
        Origin::Lookup { .. } | Origin::Engine => true,
        Origin::Class(class) | Origin::Collection { class, .. } => {
            !NOT_A_MEMBER_NAME.contains(&class.as_str())
        }
    }
}
