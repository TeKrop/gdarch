use super::{
    Builtin, Family, Fix, FixtureFile, Meta, Preset, Rule, Scope, Setting, Source, Strength,
    declare_rule, is_self, is_viewport, node_accesses, node_violation,
};
use crate::model::{Level, NodeAccess, NodeAccessKind, Project, Violation};

/// The default for `max`.
const fn default_max() -> usize {
    0
}

/// The scene tree of `tests/fixtures/upward-node-access-fix`: `coin.gd`
/// climbs to the level in `before`, and `level.gd` looks its child up in
/// `after`.
/// A tree line has no arrow, and a lookup's link id, `flagged` or `passes`,
/// picks its color in `docs/src/gdarch.css`.
const DIAGRAM: &str = r#"flowchart TB
    accDescr: Level holds Coin. Coin calling get_parent() to reach Level is flagged. Level reaching Coin with $Coin passes.
    level["Level (level.gd)"]:::treeNode
    coin["Coin (coin.gd)"]:::treeNode
    level --- coin
    coin flagged1@-->|"get_parent() (flagged)"| level
    level passes1@-->|"$Coin"| coin
"#;

declare_rule! {
    /// Flags a script that reaches up the scene tree: a `get_parent()` call
    /// on the node itself or on `get_viewport()`, and a node path that
    /// climbs more than `max` levels with `..`. A sibling path such as
    /// `$"../Hud"` climbs one level, so siblings count too.
    ///
    /// `owner` passes, because the scene root sets it. A parent that writes
    /// `".."` into a child's property, as in `$Arrow.target_path = ".."`,
    /// looks no node up and passes too.
    ///
    /// ```gdscript
    /// get_parent().add_score(1)       # flagged
    /// self.get_parent().hide()        # flagged
    /// get_viewport().get_parent()     # flagged
    /// $"../Hud".show()                # flagged
    /// get_node("../Hud").show()       # flagged
    /// owner.get_node("Hud").show()    # passes
    /// $Body.get_parent()              # passes, another node's parent
    /// $Arrow.target_path = ".."       # passes, no lookup
    /// ```
    ///
    /// The [Godot notifications](https://docs.godotengine.org/en/4.8/tutorials/best_practices/godot_notifications.html)
    /// page shows a child that caches `get_parent()` on
    /// `NOTIFICATION_PARENTED` and connects to the parent's signal. The rule
    /// flags it. Let the node that adds the child connect the signal
    /// instead, so the child never looks above itself.
    pub(crate) struct UpwardNodeAccess {
        #[serde(default = "default_max")]
        max: usize,
    }
    meta: Meta {
        id: "upward-node-access",
        summary: "A script that reaches up the scene tree",
        problem: "This script looks for a node above or beside its own. It only works under the parent it expects, so moving the node breaks the scene.",
        help: "Emit a signal and let the parent connect it",
        family: Family::NodeAccess,
        scope: Scope::Line,
        presets: &[(Preset::Recommended, Level::Error), (Preset::Strict, Level::Error)],
        settings: &[Setting {
            name: "max",
            default: "0",
            doc: "How many levels a node path may climb with `..`.",
            fields: &[],
        }],
        baseline: "One entry per lookup, keyed by the call as written with whitespace collapsed.",
        why: "Godot lets any node call `get_parent()` or climb the tree with `..`, and \
              a wrong path fails only when the line runs. A node that reaches up works \
              only under the parent it expects, so moving it breaks the scene. \
              KidsCanCode and the Godot docs both name `get_parent()` as the sign of \
              this problem, and both point to signals. gdarch sets `max` to 0, because \
              a path to a sibling climbs too.",
        diagram: Some(DIAGRAM),
        examples: &[],
        fix: Fix {
            prose: "Emit a [signal](https://docs.godotengine.org/en/4.8/getting_started/step_by_step/signals.html) \
                     and let the parent connect it, so the child calls nothing above it.\n\n\
                     Below, `coin.gd` adds to the score through its parent. After the fix, \
                     the coin emits `collected`, and `level.gd` connects it to `add_score`.",
            before: &[
                FixtureFile {
                    path: "coin.gd",
                    text: include_str!("../../tests/fixtures/upward-node-access-fix/before/coin.gd"),
                },
                FixtureFile {
                    path: "level.gd",
                    text: include_str!("../../tests/fixtures/upward-node-access-fix/before/level.gd"),
                },
            ],
            after: &[
                FixtureFile {
                    path: "coin.gd",
                    text: include_str!("../../tests/fixtures/upward-node-access-fix/after/coin.gd"),
                },
                FixtureFile {
                    path: "level.gd",
                    text: include_str!("../../tests/fixtures/upward-node-access-fix/after/level.gd"),
                },
            ],
        },
        since: "0.1.0",
        sources: &[
            Source {
                publisher: "KidsCanCode",
                title: "Node communication (the right way)",
                url: "https://kidscancode.org/godot_recipes/4.x/basics/node_communication/index.html",
                quote: "If you're using `get_parent()` or `get_node(\"..\")`, then you're probably headed for trouble.",
                strength: Strength::Verified,
                note: None,
            },
            Source {
                publisher: "Godot",
                title: "Instancing with signals",
                url: "https://docs.godotengine.org/en/4.8/tutorials/scripting/instancing_with_signals.html",
                quote: "Referring directly to a node's parent means that you can't easily move that node to another location in the scene tree.",
                strength: Strength::Verified,
                note: None,
            },
            Source {
                publisher: "Godot",
                title: "Scene organization",
                url: "https://docs.godotengine.org/en/4.8/tutorials/best_practices/scene_organization.html",
                quote: "Nodes which are siblings should only be aware of their own hierarchies while an ancestor mediates their communications and references.",
                strength: Strength::Verified,
                note: Some("Backs counting a sibling path such as `$\"../Hud\"`."),
            },
            Source {
                publisher: "Godot",
                title: "Autoloads versus regular nodes",
                url: "https://docs.godotengine.org/en/4.8/tutorials/best_practices/autoloads_versus_regular_nodes.html",
                quote: "Store the data in an object to which each node has access, for example using the owner property to access the scene's root node.",
                strength: Strength::Verified,
                note: Some("Backs letting `owner` pass."),
            },
            Source {
                publisher: "abmarnie",
                title: "Game Project Architecture and Organization Advice for Godot 4.0+",
                url: "https://github.com/abmarnie/godot-architecture-organization-advice",
                quote: "The controller script attached to the root node should only directly reference their children (or descendants); otherwise dependencies need to be externally injected",
                strength: Strength::Loose,
                note: None,
            },
        ],
    }
}

impl Rule for UpwardNodeAccess {
    fn id(&self) -> &str {
        Self::META.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        for (file, access) in node_accesses(project) {
            let message = self.message(access);
            out.extend(
                message.map(|m| node_violation(Self::META.id, file, access, m, &access.text)),
            );
        }
    }
}

impl UpwardNodeAccess {
    /// Why `access` reaches up the tree, or `None` when it doesn't.
    fn message(&self, access: &NodeAccess) -> Option<String> {
        if is_own_parent(access) {
            return Some(format!("`{}` reaches up to the parent", access.text));
        }
        let levels = climbed(access);
        let unit = if levels == 1 { "level" } else { "levels" };
        (levels > self.max).then(|| {
            format!(
                "`{}` climbs {levels} {unit} with `..`, and `max` is {}",
                access.text, self.max
            )
        })
    }
}

/// Whether `access` is `get_parent()` on the node itself or on `get_viewport()`.
fn is_own_parent(access: &NodeAccess) -> bool {
    let receiver = access.receiver.as_deref();
    access.kind == NodeAccessKind::GetParent
        && receiver.is_none_or(|r| is_self(r) || is_viewport(r))
}

/// How many `..` segments the node path of `access` has.
fn climbed(access: &NodeAccess) -> usize {
    access.path.as_deref().map_or(0, |path| {
        path.split('/').filter(|segment| *segment == "..").count()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::GodotVersion;

    #[test]
    fn get_parent_on_the_viewport_is_flagged_whatever_its_spaces() {
        let source = "func f():\n\tget_viewport( ).get_parent()\n\towner.get_parent()\n";
        let config = "[rules]\nupward-node-access = { level = \"error\", max = 0 }\n";
        let checked = crate::in_memory::check(GodotVersion::V4_7, &[("a.gd", source)], config);
        let violations = checked.expect("valid config").violations;
        let found = violations
            .iter()
            .filter(|v| v.rule == UpwardNodeAccess::META.id);
        let keys: Vec<&str> = found.map(|v| v.key[0].1.as_str()).collect();
        assert_eq!(keys, ["get_viewport( ).get_parent()"]);
    }
}
