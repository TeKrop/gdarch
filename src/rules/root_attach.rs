use super::{
    Builtin, Family, Fix, FixtureFile, Meta, Preset, Rule, Scope, Source, Strength, declare_rule,
    node_accesses, node_violation,
};
use crate::model::{Level, NodeAccess, NodeAccessKind, Project, ResultUse, Violation};

declare_rule! {
    /// Flags `add_child()` called on `get_tree().root` or
    /// `get_tree().get_root()`, directly or through its `Callable`, as in
    /// `get_tree().root.add_child.call_deferred(popup)`. A root stored in a
    /// variable is not followed. An `add_child` `Callable` passed on without
    /// a call, as in `connect(get_tree().root.add_child)`, passes. So does
    /// `get_tree().root.call_deferred("add_child", popup)`, which
    /// `member-by-name` flags. A `Callable` from `bind()` passes too, as in
    /// `get_tree().root.add_child.bind(popup).call()`.
    ///
    /// ```gdscript
    /// get_tree().root.add_child(popup)                 # flagged
    /// get_tree().root.add_child.call_deferred(popup)   # flagged
    /// add_child(popup)                                 # passes
    /// get_tree().root.content_scale_factor = 2.0       # passes
    /// ```
    pub(crate) struct RootAttach {}
    meta: Meta {
        id: "root-attach",
        summary: "A node added directly to the root of the scene tree",
        problem: "This script adds a node outside its own scene. The node can stay when you change scenes, and no scene file shows that it's there.",
        help: "Add the node under your own scene, or emit a signal for a scene above to add it",
        family: Family::NodeAccess,
        scope: Scope::Line,
        presets: &[(Preset::Strict, Level::Warn)],
        settings: &[],
        baseline: "One entry per call, keyed by the call as written with whitespace collapsed.",
        why: "A script that adds a node to the root of the scene tree places it \
              outside its own subtree. The scene then reaches into the running \
              game, so it can't be instanced or tested alone, and no scene owns \
              the node it added. Godot's own scene switching tutorial adds scenes \
              to the root, and its scene organization page lets a GUI go there, so \
              the rule sits in `strict` at `warn`. A script that manages scenes \
              this way, such as an autoload, goes in `exclude` or the baseline.",
        diagram: None,
        examples: &[],
        fix: Fix {
            prose: "Add the node under a node of your own scene. When it must outlive \
                     your scene, emit a [signal](https://docs.godotengine.org/en/4.8/getting_started/step_by_step/signals.html) \
                     and let the scene that owns the node's place add it.\n\n\
                     Below, `enemy.gd` adds its blast to the root. After the fix, the \
                     enemy emits `blast_spawned`, and `level.gd` adds the blast under \
                     its `Effects` node.",
            before: &[FixtureFile {
                path: "enemy.gd",
                text: include_str!("../../tests/fixtures/root-attach-fix/before/enemy.gd"),
            }],
            after: &[
                FixtureFile {
                    path: "enemy.gd",
                    text: include_str!("../../tests/fixtures/root-attach-fix/after/enemy.gd"),
                },
                FixtureFile {
                    path: "level.gd",
                    text: include_str!("../../tests/fixtures/root-attach-fix/after/level.gd"),
                },
            ],
        },
        since: "0.2.1",
        sources: &[
            Source {
                publisher: "Godot",
                title: "Scene organization",
                url: "https://docs.godotengine.org/en/4.8/tutorials/best_practices/scene_organization.html",
                quote: "If at all possible, you should design scenes to have no dependencies.",
                strength: Strength::Loose,
                note: Some("The same page lets a GUI be \"manually added as a direct child of the root\"."),
            },
            Source {
                publisher: "Godot",
                title: "Scene organization",
                url: "https://docs.godotengine.org/en/4.8/tutorials/best_practices/scene_organization.html",
                quote: "Whichever object owns the other objects should manage the relationships between them.",
                strength: Strength::Loose,
                note: Some("About relationships between nodes, not where a node is added."),
            },
            Source {
                publisher: "KidsCanCode",
                title: "Node communication (the right way)",
                url: "https://kidscancode.org/godot_recipes/4.x/basics/node_communication/index.html",
                quote: "As a general rule, nodes should manage their children, not the other way around.",
                strength: Strength::Loose,
                note: Some("Says nothing of the root."),
            },
            Source {
                publisher: "Godot",
                title: "Change scenes manually",
                url: "https://docs.godotengine.org/en/4.8/tutorials/scripting/change_scenes_manually.html",
                quote: "There are also cases where you may wish to have many scenes present at the same time, such as adding your own singleton at runtime, or preserving a scene's data between scene changes (adding the scene to the root node).",
                strength: Strength::Loose,
                note: Some("A counterexample: the page adds scenes with `get_tree().root.add_child()`."),
            },
        ],
    }
}

impl Rule for RootAttach {
    fn id(&self) -> &str {
        Self::META.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        out.extend(node_accesses(project).filter_map(|(file, access)| violation(file, access)));
    }
}

/// The violation of `access` in the script `file`, when it adds a child to
/// the root of the scene tree.
fn violation(file: &str, access: &NodeAccess) -> Option<Violation> {
    let reads_add_child = matches!(&access.used_as, ResultUse::Member(name) if name == "add_child");
    // `add_child(x)` itself, or its `Callable` called: `add_child.call(x)`,
    // `add_child.call_deferred(x)` or `add_child.callv([x])`.
    let call = access.member_call.as_ref()?;
    let calls_it = matches!(
        call.method.as_str(),
        "add_child" | "call" | "call_deferred" | "callv"
    );
    (access.kind == NodeAccessKind::TreeRoot && reads_add_child && calls_it).then(|| {
        let message = format!("`{}` adds a node to the root of the scene tree", call.text);
        node_violation(RootAttach::META.id, file, access, message, &call.text)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::GodotVersion;

    /// The key of each violation in `a.gd` holding `source`.
    fn keys_of(source: &str) -> Vec<String> {
        let config = "[rules]\nroot-attach = \"warn\"\n";
        let checked = crate::in_memory::check(GodotVersion::V4_7, &[("a.gd", source)], config);
        let violations = checked.expect("valid config").violations.into_iter();
        violations
            .filter(|v| v.rule == RootAttach::META.id)
            .map(|v| v.key[0].1.clone())
            .collect()
    }

    #[test]
    fn add_child_on_the_tree_root_is_one_violation_keyed_by_the_call() {
        let source = "func f(popup):\n\tget_tree().root.add_child( popup )\n\tget_tree().get_root().add_child(popup)\n\tget_tree().root.add_child.call_deferred(popup)\n";
        assert_eq!(
            keys_of(source),
            [
                "get_tree().root.add_child( popup )",
                "get_tree().get_root().add_child(popup)",
                "get_tree().root.add_child.call_deferred(popup)",
            ]
        );
    }

    #[test]
    fn other_uses_of_the_root_and_add_child_elsewhere_pass() {
        let source = "func f(popup):\n\tadd_child(popup)\n\t$Hud.add_child(popup)\n\tget_tree().root.content_scale_factor = 2.0\n\tget_tree().root.get_child(0)\n\tvar r = get_tree().root\n\tr.add_child(popup)\n";
        assert_eq!(keys_of(source), Vec::<String>::new());
    }

    #[test]
    fn calling_the_add_child_callable_is_a_violation() {
        let source = "func f(p):\n\tget_tree().root.add_child.call(p)\n\tget_tree().root.add_child.call_deferred(p)\n";
        assert_eq!(
            keys_of(source),
            [
                "get_tree().root.add_child.call(p)",
                "get_tree().root.add_child.call_deferred(p)",
            ]
        );
    }

    #[test]
    fn calling_the_add_child_callable_with_callv_is_a_violation() {
        let source = "func f(p):\n\tget_tree().root.add_child.callv([p])\n";
        assert_eq!(keys_of(source), ["get_tree().root.add_child.callv([p])"]);
    }

    #[test]
    fn calling_a_parenthesized_add_child_callable_is_a_violation() {
        let source = "func f(p):\n\t( get_tree().root.add_child ).call(p)\n";
        assert_eq!(keys_of(source), ["( get_tree().root.add_child ).call(p)"]);
    }

    #[test]
    fn other_calls_on_the_add_child_callable_pass() {
        let source = "func f(p):\n\tget_tree().root.add_child.get_method()\n\tget_tree().root.add_child.is_valid()\n\tget_tree().root.add_child.bind(p)\n";
        assert_eq!(keys_of(source), Vec::<String>::new());
    }

    #[test]
    fn calling_a_bound_add_child_callable_passes() {
        let source = "func f(p):\n\tget_tree().root.add_child.bind(p).call()\n";
        assert_eq!(keys_of(source), Vec::<String>::new());
    }
}
