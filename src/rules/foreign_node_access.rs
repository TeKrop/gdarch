use super::{
    Builtin, Family, Fix, FixtureFile, Meta, Preset, Rule, Scope, Source, Strength, declare_rule,
    is_self, is_viewport, node_violation, non_test_node_accesses,
};
use crate::model::{Level, NodeAccess, NodeAccessKind, Project, ResultUse, Violation};

/// The scene tree of `tests/fixtures/foreign-node-access-fix`: `hud.gd`
/// reaches the panel through its score label in `before`, and keeps it in a
/// `%` field in `after`.
/// A tree line has no arrow, and a lookup's link id, `flagged` or `passes`,
/// picks its color in `docs/src/gdarch.css`.
const DIAGRAM: &str = r#"flowchart TB
    accDescr: Hud holds Panel, which holds Score. Hud reaching Score with $Panel/Score and Panel with %Panel passes. Score calling get_parent() to reach Panel is flagged.
    hud["Hud (hud.gd)"]:::treeNode
    panel["Panel"]:::treeNode
    score["Score"]:::treeNode
    hud --- panel
    panel --- score
    hud passes1@-->|"$Panel/Score"| score
    score flagged1@-->|"_score.get_parent() (flagged)"| panel
    hud passes2@-->|"%Panel"| panel
"#;

declare_rule! {
    /// Flags `get_node()`, `get_node_or_null()`, `has_node()` and
    /// `get_parent()` called on another node, your own children included, so
    /// `$Hud.get_node("Label")` is flagged. The script then depends on how
    /// that node arranges its children or where it sits in the tree.
    ///
    /// A `get_parent()` whose result is only tested for null, or compared
    /// with `==` or `!=`, passes. So do `get_child()` and `get_children()`.
    /// `get_viewport().get_parent()` belongs to `upward-node-access`.
    ///
    /// The rule never flags a script that the top-level `test-files` lists,
    /// since a test looks inside the scene it checks.
    ///
    /// ```gdscript
    /// $Hud.get_node("Label").show()                # flagged
    /// $Hud.has_node("Label")                       # flagged
    /// owner.get_node_or_null("Hud")                # flagged
    /// $Body.get_parent().move_child($Body, 0)      # flagged
    /// $Body.get_parent().remove_child($Body)       # flagged
    /// var parent := $Body.get_parent() as Node2D   # flagged
    /// get_node("Hud").show()                       # passes, on the node itself
    /// if $Body.get_parent(): pass                  # passes, a null test
    /// var home := $Body.get_parent() == self       # passes, a comparison
    /// $Hud.get_child(0).show()                     # passes
    /// $Hud.get_children()                          # passes
    /// get_viewport().get_parent()                  # passes, upward-node-access
    /// ```
    pub(crate) struct ForeignNodeAccess {}
    meta: Meta {
        id: "foreign-node-access",
        summary: "`get_node()` or `get_parent()` called on another node",
        problem: "This script looks for a node through another node. It can break when that node's children or parent change, and you only find out when the line runs.",
        help: "Use a `%Name` node of your own scene, or add a method to the other node",
        family: Family::NodeAccess,
        scope: Scope::Line,
        presets: &[(Preset::Strict, Level::Warn)],
        settings: &[],
        baseline: "One entry per lookup, keyed by the call as written with whitespace collapsed.",
        why: "Godot lets a script look up nodes inside any node it holds, and climb \
              to that node's parent. The script then breaks when the other node \
              renames or moves a child, or when the node moves to another parent, \
              and only when the line runs. The Law of Demeter asks a unit to talk to \
              its friends only, and the Godot docs offer scene unique nodes so a \
              script doesn't depend on node paths.",
        diagram: Some(DIAGRAM),
        examples: &[],
        fix: Fix {
            prose: "Reach the node yourself. Mark the container in your own scene as a \
                     [scene unique node](https://docs.godotengine.org/en/4.8/tutorials/scripting/scene_unique_nodes.html) \
                     and keep it in a `%` field. To delete a node, call `free()` or \
                     `queue_free()` on it without the `remove_child()`: the node leaves \
                     its parent on its own. For a position, use the node's own transform \
                     instead of its parent's.\n\n\
                     Below, `hud.gd` shows the panel around its score label through the \
                     label's parent. After the fix, `hud.tscn` marks `Panel` and `Score` \
                     as unique, and `hud.gd` keeps both in `%` fields.",
            before: &[FixtureFile {
                path: "hud.gd",
                text: include_str!("../../tests/fixtures/foreign-node-access-fix/before/hud.gd"),
            }],
            after: &[
                FixtureFile {
                    path: "hud.gd",
                    text: include_str!("../../tests/fixtures/foreign-node-access-fix/after/hud.gd"),
                },
                FixtureFile {
                    path: "hud.tscn",
                    text: include_str!("../../tests/fixtures/foreign-node-access-fix/after/hud.tscn"),
                },
            ],
        },
        since: "0.1.0",
        sources: &[
            Source {
                publisher: "Karl Lieberherr",
                title: "Law of Demeter: General Formulation",
                url: "https://www2.ccs.neu.edu/research/demeter/demeter-method/LawOfDemeter/general-formulation.html",
                quote: "Each unit should only talk to its friends; Don't talk to strangers.",
                strength: Strength::Verified,
                note: Some("A general principle, not about Godot."),
            },
            Source {
                publisher: "Godot",
                title: "Scene unique nodes",
                url: "https://docs.godotengine.org/en/4.8/tutorials/scripting/scene_unique_nodes.html",
                quote: "Using `get_node()` to reference nodes from a script can sometimes be fragile.",
                strength: Strength::Loose,
                note: None,
            },
            Source {
                publisher: "Godot",
                title: "Scene organization",
                url: "https://docs.godotengine.org/en/4.8/tutorials/best_practices/scene_organization.html",
                quote: "If at all possible, you should design scenes to have no dependencies.",
                strength: Strength::Loose,
                note: Some("Backs an ancestor that mediates between siblings, but the page's own example, `$Left.target = $Right.get_node(\"Receiver\")`, reaches into a sibling's child. `Right` could expose `receiver` as a property instead."),
            },
            Source {
                publisher: "KidsCanCode",
                title: "Node communication (the right way)",
                url: "https://kidscancode.org/godot_recipes/4.x/basics/node_communication/index.html",
                quote: "If you're using `get_parent()` or `get_node(\"..\")`, then you're probably headed for trouble.",
                strength: Strength::Loose,
                note: Some("About a node's own parent, not another node's."),
            },
            Source {
                publisher: "abmarnie",
                title: "Game Project Architecture and Organization Advice for Godot 4.0+",
                url: "https://github.com/abmarnie/godot-architecture-organization-advice",
                quote: "Use the new scene unique nodes feature to get nodes in a non-fragile way. Using `@export` is fine too.",
                strength: Strength::Loose,
                note: None,
            },
        ],
    }
}

impl Rule for ForeignNodeAccess {
    fn id(&self) -> &str {
        Self::META.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        for (file, access) in non_test_node_accesses(project) {
            let message = message(access);
            out.extend(
                message.map(|m| node_violation(Self::META.id, file, access, m, &access.text)),
            );
        }
    }
}

/// What `access` does wrong and how to rewrite it, or `None` when it looks
/// no node up inside or above another node.
fn message(access: &NodeAccess) -> Option<String> {
    let receiver = access.receiver.as_deref().filter(|r| !is_self(r))?;
    let text = &access.text;
    match access.kind {
        NodeAccessKind::GetNode | NodeAccessKind::GetNodeOrNull | NodeAccessKind::HasNode => {
            Some(format!(
                "`{text}` looks inside another node; let that node expose what you need, or keep a node of your own scene in a `%` field"
            ))
        }
        NodeAccessKind::GetParent
            if access.used_as == ResultUse::Tested || is_viewport(receiver) =>
        {
            None
        }
        NodeAccessKind::GetParent if removes_child(&access.used_as) => Some(format!(
            "`{text}` reaches another node's parent; call `free()` on the node without the `remove_child()`, as it leaves its parent on its own"
        )),
        NodeAccessKind::GetParent => Some(format!(
            "`{text}` reaches another node's parent; keep a container of your own scene in a `%` field, or use a transform from the node itself"
        )),
        NodeAccessKind::Dollar
        | NodeAccessKind::Unique
        | NodeAccessKind::FindChild
        | NodeAccessKind::FindChildren
        | NodeAccessKind::TreeRoot => None,
    }
}

/// Whether `used` calls `remove_child()` on the result, as in
/// `a.get_parent().remove_child(a)`.
fn removes_child(used: &ResultUse) -> bool {
    matches!(used, ResultUse::Member(name) if name == "remove_child")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_message_names_the_rewrite_for_how_the_result_is_used() {
        let source = "func f(a):\n\ta.get_node(\"B\")\n\ta.get_parent().remove_child(a)\n\tvar p := a.get_parent() as Node2D\n";
        let facts = crate::script::extract("a.gd", source.as_bytes());
        let messages: Vec<Option<String>> = facts.node_accesses.iter().map(message).collect();
        let rewrites: Vec<bool> = [
            "`%` field",
            "`free()` on the node without the `remove_child()`",
            "a transform from the node itself",
        ]
        .iter()
        .zip(&messages)
        .map(|(rewrite, message)| message.as_ref().is_some_and(|m| m.contains(rewrite)))
        .collect();
        assert_eq!(rewrites, [true, true, true], "{messages:?}");
    }
}
