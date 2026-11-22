use super::{
    Builtin, Family, Fix, FixtureFile, Meta, Preset, Rule, Source, Strength, declare_rule,
    node_accesses, node_violation,
};
use crate::model::{Level, NodeAccess, NodeAccessKind, Project, Violation};

declare_rule! {
    /// Flags `get_tree().root` and `get_tree().get_root()`, and a node path
    /// that starts at `/root`. A path to an autoload, `/root/<Name>` with
    /// nothing after the name, passes, because Godot adds each autoload as a
    /// child of the root.
    ///
    /// ```gdscript
    /// # Flagged
    /// extends CharacterBody2D
    ///
    /// func take_damage(health: int) -> void:
    ///     get_tree().root.get_node("Main/Hud").update_health(health)
    /// ```
    ///
    /// ```gdscript
    /// # Flagged
    /// extends CharacterBody2D
    ///
    /// func take_damage(health: int) -> void:
    ///     get_node("/root/Main/Hud").update_health(health)
    /// ```
    ///
    /// ```gdscript
    /// # Passes
    /// extends CharacterBody2D
    ///
    /// signal health_changed(health: int)
    ///
    /// func take_damage(health: int) -> void:
    ///     health_changed.emit(health)
    /// ```
    pub(crate) struct RootNodeAccess {}
    meta: Meta {
        id: "root-node-access",
        family: Family::NodeAccess,
        presets: &[(Preset::Recommended, Level::Error), (Preset::Strict, Level::Error)],
        settings: &[],
        baseline: "One entry per lookup, keyed by the call as written with whitespace collapsed.",
        why: "Godot lets any script start a lookup at the root of the scene tree. The \
              path then names every node between the root and the target, so a change \
              anywhere in the main scene breaks it, and only when the line runs. \
              KidsCanCode shows such a lookup and says these references break easily. \
              An autoload is the one node whose place under the root is fixed, so \
              `/root/<Name>` passes.",
        diagram: None,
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
                title: "KidsCanCode, Node communication (the right way)",
                url: "https://kidscancode.org/godot_recipes/4.x/basics/node_communication/index.html",
                quote: "If you do this, you'll soon find that node references like this break easily.",
                strength: Strength::Loose,
                note: Some("The sentence follows an example that calls `get_tree().get_root().get_node()`."),
            },
            Source {
                title: "abmarnie, Game Project Architecture and Organization Advice for Godot 4.0+",
                url: "https://github.com/abmarnie/godot-architecture-organization-advice",
                quote: "The controller script attached to the root node should only directly reference their children (or descendants); otherwise dependencies need to be externally injected",
                strength: Strength::Loose,
                note: Some("About a scene's own root, not the root of the tree."),
            },
            Source {
                title: "Godot 4.7 docs, Singletons (Autoload)",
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
        for (file, access) in node_accesses(project) {
            let message = message(project, access);
            out.extend(
                message.map(|m| node_violation(Self::META.id, file, access, m, &access.text)),
            );
        }
    }
}

/// Why `access` reaches the root of the scene tree, or `None` when it
/// doesn't or when it names an autoload of `project`.
fn message(project: &Project, access: &NodeAccess) -> Option<String> {
    if access.kind == NodeAccessKind::TreeRoot {
        return Some(format!(
            "`{}` reaches the root of the scene tree",
            access.text
        ));
    }
    let child = root_child(access)?;
    let is_autoload = project.autoloads.iter().any(|a| a.name == child);
    (!is_autoload).then(|| format!("`{}` looks a node up from `/root`", access.text))
}

/// What the node path of `access` names after `/root/`: an empty string for
/// `/root` itself, and `None` when the path doesn't start at the root.
fn root_child(access: &NodeAccess) -> Option<&str> {
    let path = access
        .path
        .as_deref()
        .filter(|_| access.kind.takes_path())?;
    let rest = path.strip_prefix("/root")?;
    match rest.strip_prefix('/') {
        Some(rest) => Some(rest),
        None => rest.is_empty().then_some(""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Autoload;

    fn lookup(path: &str) -> NodeAccess {
        NodeAccess {
            kind: NodeAccessKind::GetNode,
            receiver: None,
            path: Some(path.to_string()),
            text: format!("get_node(\"{path}\")"),
            line: 1,
        }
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
        let project = Project {
            autoloads: vec![Autoload {
                name: "Events".to_string(),
                path: "res://events.gd".to_string(),
                singleton: true,
                line: 1,
            }],
            node_accesses: [("a.gd".to_string(), paths.map(lookup).to_vec())].into(),
            ..Project::default()
        };
        let mut out = Vec::new();
        RootNodeAccess {}.check(&project, &mut out);
        let keys: Vec<&str> = out.iter().map(|v| v.key[0].1.as_str()).collect();
        assert_eq!(
            keys,
            [
                r#"get_node("/root/Events/Bus")"#,
                r#"get_node("/root/Main")"#,
                r#"get_node("/root")"#,
            ]
        );
    }
}
