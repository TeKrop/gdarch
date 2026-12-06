use std::collections::BTreeSet;

use super::{
    Builtin, Family, Fix, FixtureFile, Meta, Preset, Rule, Scope, Source, Strength, declare_rule,
    node_violation,
};
use crate::model::{Level, NodeAccess, NodeAccessKind, Project, Violation};

/// The scene tree of `tests/fixtures/root-node-access-fix`: `player.gd`
/// starts at the tree's root to find the HUD in `before`, and `main.gd`
/// connects its two children in `after`.
/// A tree line has no arrow, and a lookup's link id, `flagged` or `passes`,
/// picks its color in `docs/src/gdarch.css`.
const DIAGRAM: &str = r#"flowchart TB
    accDescr: /root holds Main, which holds Player and Hud. Player reaching Hud with get_tree().root.get_node("Main/Hud") is flagged. Main reaching Player with $Player and Hud with $Hud passes.
    root["/root"]:::treeNode
    main["Main (main.gd)"]:::treeNode
    player["Player (player.gd)"]:::treeNode
    hud["Hud"]:::treeNode
    root --- main
    main --- player
    main --- hud
    player flagged1@-->|"get_tree().root.get_node(#quot;Main/Hud#quot;) (flagged)"| hud
    main passes1@-->|"$Player"| player
    main passes2@-->|"$Hud"| hud
"#;

declare_rule! {
    /// Flags a node lookup that starts at the root of the scene tree:
    /// `get_node()`, `get_node_or_null()` or `has_node()` called on
    /// `get_tree().root` or `get_tree().get_root()`, and a node path that
    /// starts at `/root`. Using the root `Window` without looking a node up,
    /// as in `get_tree().root.add_child(popup)`, names no node and passes
    /// (`root-attach` flags that one). A
    /// path to an autoload, `/root/<Name>` or `get_tree().root.get_node("<Name>")`
    /// with nothing after the name, passes too, because Godot adds each
    /// autoload as a child of the root.
    ///
    /// ```gdscript
    /// get_tree().root.get_node("Main/Hud")  # flagged
    /// get_node("/root/Main/Hud")            # flagged
    /// get_tree().root.add_child(popup)      # passes, names no node
    /// get_node("/root/Events")              # passes, an autoload
    /// get_tree().root.get_node("Events")    # passes, an autoload
    /// ```
    pub(crate) struct RootNodeAccess {}
    meta: Meta {
        id: "root-node-access",
        summary: "A node lookup from the scene tree's root",
        help: "Emit a signal and let the scene that holds both nodes connect it",
        family: Family::NodeAccess,
        scope: Scope::Line,
        presets: &[(Preset::Recommended, Level::Error), (Preset::Strict, Level::Error)],
        settings: &[],
        baseline: "One entry per lookup, keyed by the call as written with whitespace collapsed.",
        why: "Godot lets any script start a lookup at the root of the scene tree. The \
              path then names every node between the root and the target, so a change \
              anywhere in the main scene breaks it, and only when the line runs. \
              KidsCanCode shows such a lookup and says these references break easily. \
              An autoload is the one node whose place under the root is fixed, so \
              `/root/<Name>` passes.",
        diagram: Some(DIAGRAM),
        examples: &[],
        fix: Fix {
            prose: "Emit a [signal](https://docs.godotengine.org/en/4.7/getting_started/step_by_step/signals.html) \
                     and let the scene that holds both nodes connect it.\n\n\
                     Below, `player.gd` finds the HUD from the root. After the fix, the \
                     player emits `health_changed`, and `main.gd` connects it to the HUD.",
            before: &[
                FixtureFile {
                    path: "player.gd",
                    text: include_str!("../../tests/fixtures/root-node-access-fix/before/player.gd"),
                },
            ],
            after: &[
                FixtureFile {
                    path: "player.gd",
                    text: include_str!("../../tests/fixtures/root-node-access-fix/after/player.gd"),
                },
                FixtureFile {
                    path: "main.gd",
                    text: include_str!("../../tests/fixtures/root-node-access-fix/after/main.gd"),
                },
            ],
        },
        since: "0.1.0",
        sources: &[
            Source {
                publisher: "KidsCanCode",
                title: "Node communication (the right way)",
                url: "https://kidscancode.org/godot_recipes/4.x/basics/node_communication/index.html",
                quote: "If you do this, you'll soon find that node references like this break easily.",
                strength: Strength::Loose,
                note: Some("The sentence follows an example that calls `get_tree().get_root().get_node()`."),
            },
            Source {
                publisher: "abmarnie",
                title: "Game Project Architecture and Organization Advice for Godot 4.0+",
                url: "https://github.com/abmarnie/godot-architecture-organization-advice",
                quote: "The controller script attached to the root node should only directly reference their children (or descendants); otherwise dependencies need to be externally injected",
                strength: Strength::Loose,
                note: Some("About a scene's own root, not the root of the tree."),
            },
            Source {
                publisher: "Godot",
                title: "Singletons (Autoload)",
                url: "https://docs.godotengine.org/en/4.7/tutorials/scripting/singletons_autoload.html",
                quote: "Note that autoload objects (scripts and/or scenes) are accessed just like any other node in the scene tree.",
                strength: Strength::Loose,
                note: Some("Its C# sample reaches an autoload at `/root/Global`, hence the exemption."),
            },
        ],
    }
}

impl Rule for RootNodeAccess {
    fn id(&self) -> &str {
        Self::META.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        for (file, script) in &project.scripts {
            check_script(project, file, &script.node_accesses, out);
        }
    }
}

/// The violations among `accesses`, the lookups of the script `file`.
fn check_script(project: &Project, file: &str, accesses: &[NodeAccess], out: &mut Vec<Violation>) {
    let tree_roots = accesses
        .iter()
        .filter(|a| a.kind == NodeAccessKind::TreeRoot);
    let tree_roots: BTreeSet<At<'_>> = tree_roots.map(|a| (a.span.line, a.text.as_str())).collect();
    for access in accesses {
        let message = message(project, access, &tree_roots);
        out.extend(
            message.map(|m| node_violation(RootNodeAccess::META.id, file, access, m, &access.text)),
        );
    }
}

/// A script expression by line and text as written, used to match a lookup's
/// receiver against `get_tree().root`.
type At<'p> = (usize, &'p str);

/// Why `access` looks a node up from the root of the scene tree, or `None`
/// when it doesn't or when it names an autoload of `project`. `tree_roots`
/// holds the script's `get_tree().root` expressions. The root alone, as in
/// `get_tree().root.add_child(popup)`, names no node and passes.
fn message(
    project: &Project,
    access: &NodeAccess,
    tree_roots: &BTreeSet<At<'_>>,
) -> Option<String> {
    let receiver = access.receiver.as_deref();
    let on_root = access.kind.takes_path()
        && receiver.is_some_and(|r| tree_roots.contains(&(access.span.line, r)));
    let path = access.path.as_deref();
    // A path that isn't a literal names no autoload, so the empty name flags it.
    let child = if on_root && !path.is_some_and(|path| path.starts_with('/')) {
        path.unwrap_or_default()
    } else {
        under_root(path?)?
    };
    let is_autoload = project.autoloads.iter().any(|a| a.name == child);
    (!is_autoload).then(|| format!("`{}` looks a node up from the root", access.text))
}

/// What the absolute node path `path` names under the root: `Main/Hud`
/// for `/root/Main/Hud`, an empty string for `/root` itself, and `None` for
/// a path that doesn't start at the root.
fn under_root(path: &str) -> Option<&str> {
    let rest = path.strip_prefix("/root")?;
    match rest.strip_prefix('/') {
        Some(rest) => Some(rest),
        None => rest.is_empty().then_some(""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Autoload, ResultUse, Span};

    fn lookup(path: &str) -> NodeAccess {
        NodeAccess {
            kind: NodeAccessKind::GetNode,
            receiver: None,
            path: Some(path.to_string()),
            text: format!("get_node(\"{path}\")"),
            span: Span::on_line(1),
            used_as: ResultUse::Value,
            member_call: None,
            member_call_method: None,
        }
    }

    fn project(accesses: Vec<NodeAccess>) -> Project {
        Project {
            autoloads: vec![Autoload {
                name: "Events".to_string(),
                path: "res://events.gd".to_string(),
                singleton: true,
                span: Span::on_line(1),
            }],
            scripts: [(
                "a.gd".to_string(),
                crate::model::Script {
                    node_accesses: accesses,
                    ..crate::model::Script::default()
                },
            )]
            .into(),
            ..Project::default()
        }
    }

    fn keys(project: &Project) -> Vec<String> {
        let mut out = Vec::new();
        RootNodeAccess {}.check(project, &mut out);
        out.into_iter().map(|v| v.key[0].1.clone()).collect()
    }

    fn keys_of(source: &str) -> Vec<String> {
        let facts = crate::script::extract("a.gd", source.as_bytes());
        keys(&project(facts.node_accesses))
    }

    #[test]
    fn a_lookup_on_the_tree_root_is_one_violation_and_may_name_an_autoload() {
        let source = "func f():\n\tget_tree().root.get_node(\"Main\")\n\tget_tree().root.get_node(\"Events\")\n";
        assert_eq!(keys_of(source), [r#"get_tree().root.get_node("Main")"#]);
    }

    #[test]
    fn get_node_or_null_and_has_node_on_the_root_are_lookups_too() {
        let source = "func f():\n\tget_tree().get_root().get_node_or_null(\"Main/Hud\")\n\tget_tree().root.has_node(\"Main\")\n";
        assert_eq!(
            keys_of(source),
            [
                r#"get_tree().get_root().get_node_or_null("Main/Hud")"#,
                r#"get_tree().root.has_node("Main")"#,
            ]
        );
    }

    #[test]
    fn using_the_root_window_without_looking_a_node_up_passes() {
        let source = "func f(popup):\n\tget_tree().root.add_child(popup)\n\tget_tree().get_root().add_child(popup)\n\tget_tree().root.content_scale_factor = 2.0\n\tget_tree().root.get_child(-1)\n\tget_tree().root.find_child(\"Hud\")\n";
        assert_eq!(keys_of(source), Vec::<String>::new());
    }

    #[test]
    fn an_autoload_path_passes_and_anything_deeper_or_unknown_is_flagged() {
        let paths = [
            "/root/Events",
            "/root/Events/Bus",
            "/root/Main",
            "/root",
            "/rooted",
            "A",
        ];
        assert_eq!(
            keys(&project(paths.map(lookup).to_vec())),
            [
                r#"get_node("/root/Events/Bus")"#,
                r#"get_node("/root/Main")"#,
                r#"get_node("/root")"#,
            ]
        );
    }

    #[test]
    fn a_root_stored_in_a_variable_is_not_followed() {
        let source = "func f():\n\tvar r = get_tree().root\n\tr.get_node(\"Main\")\n";
        assert_eq!(keys_of(source), Vec::<String>::new());
    }

    #[test]
    fn an_absolute_root_path_is_flagged_unless_it_names_an_autoload() {
        let source = "func f():\n\tget_node(\"/root/MainWindow\")\n\tget_node(\"/root/Events\")\n";
        assert_eq!(keys_of(source), [r#"get_node("/root/MainWindow")"#]);
    }
}
