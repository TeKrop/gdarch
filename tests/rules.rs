//! Runs `check` on each rule's fixture project and snapshots the `regular` output.
mod common;

use std::path::Path;

fn regular(fixture: &str) -> String {
    output(fixture, gdarch::Format::Regular)
}

/// The `full` output, which lists each file a threshold violation counts.
fn full(fixture: &str) -> String {
    output(fixture, gdarch::Format::Full)
}

fn output(fixture: &str, format: gdarch::Format) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(fixture);
    let outcome = gdarch::check(&root, &gdarch::CheckOptions::default()).unwrap();
    let text = outcome.display(format).to_string();
    anstream::adapter::strip_str(&text).to_string()
}

#[test]
fn dependency_cycle() {
    insta::with_settings!({ filters => vec![common::TIME] }, {
        insta::assert_snapshot!(regular("dependency-cycle"));
    });
}

#[test]
fn class_ref_cycle() {
    insta::with_settings!({ filters => vec![common::TIME] }, {
        insta::assert_snapshot!(regular("class-ref-cycle"));
    });
}

/// `hub.gd` is exempt from both cycle rules. Its tangle with `a.gd` to `d.gd`
/// shrinks to `c.gd` and `d.gd`. The hub preloads `e.gd`, which names `Hub`
/// back, so `class-ref-cycle` keeps only `e.gd` and `f.gd` because it drops
/// every dependency of an exempt file, not only its `class-ref` ones. The
/// folder glob `core` exempts `core/root.gd` from `dependency-cycle` alone, so
/// that rule reports only `g.gd` and `h.gd`. `class-ref-cycle` leaves the
/// tangle of `core/root.gd`, `g.gd` and `h.gd` alone, as it needs no
/// `class-ref`. Only `class-ref-cycle` exempts `k.gd`, so nobody reports its
/// `class-ref` tangle with `m.gd`, which proves each rule reads its own list.
#[test]
fn cycle_exempt() {
    insta::with_settings!({ filters => vec![common::TIME] }, {
        insta::assert_snapshot!(regular("cycle-exempt"));
    });
}

#[test]
fn overloaded_script() {
    insta::with_settings!({ filters => vec![common::TIME] }, {
        insta::assert_snapshot!(regular("overloaded-script"));
        insta::assert_snapshot!("overloaded_script_full", full("overloaded-script"));
    });
}

#[test]
fn allowed_autoloads() {
    insta::with_settings!({ filters => vec![common::TIME] }, {
        insta::assert_snapshot!(regular("allowed-autoloads"));
    });
}

#[test]
fn layer_dependency() {
    insta::with_settings!({ filters => vec![common::TIME] }, {
        insta::assert_snapshot!(regular("layer-dependency"));
    });
}

#[test]
fn port_only_use() {
    insta::with_settings!({ filters => vec![common::TIME] }, {
        insta::assert_snapshot!(regular("port-only-use"));
    });
}

#[test]
fn protected_use() {
    insta::with_settings!({ filters => vec![common::TIME] }, {
        insta::assert_snapshot!(regular("protected-use"));
    });
}

#[test]
fn forbidden_use() {
    insta::with_settings!({ filters => vec![common::TIME] }, {
        insta::assert_snapshot!(regular("forbidden-use"));
    });
}

#[test]
fn folder_cycle() {
    insta::with_settings!({ filters => vec![common::TIME] }, {
        insta::assert_snapshot!(regular("folder-cycle"));
        insta::assert_snapshot!("folder_cycle_full", full("folder-cycle"));
    });
}

#[test]
fn unused_file() {
    insta::with_settings!({ filters => vec![common::TIME] }, {
        insta::assert_snapshot!(regular("unused-file"));
    });
}

#[test]
fn missing_resource_path() {
    insta::with_settings!({ filters => vec![common::TIME] }, {
        insta::assert_snapshot!(regular("missing-resource-path"));
    });
}

#[test]
fn scene_inheritance_depth() {
    insta::with_settings!({ filters => vec![common::TIME] }, {
        insta::assert_snapshot!(regular("scene-inheritance-depth"));
    });
}

#[test]
fn node_path_leaves_scene() {
    insta::with_settings!({ filters => vec![common::TIME] }, {
        insta::assert_snapshot!(regular("node-path-leaves-scene"));
    });
}

#[test]
fn dropped_scene_child() {
    insta::with_settings!({ filters => vec![common::TIME] }, {
        insta::assert_snapshot!(regular("dropped-scene-child"));
    });
}

#[test]
fn editable_children() {
    insta::with_settings!({ filters => vec![common::TIME] }, {
        insta::assert_snapshot!(regular("editable-children"));
    });
}

/// `node-path` dependencies reach the cycle rule, so one upward lookup can
/// fail both `upward-node-access` and `dependency-cycle`.
#[test]
fn node_path_dependencies_reach_the_cycle_rule() {
    insta::with_settings!({ filters => vec![common::TIME] }, {
        insta::assert_snapshot!(regular("node-path"));
    });
}

#[test]
fn signal_bubbling() {
    insta::with_settings!({ filters => vec![common::TIME] }, {
        insta::assert_snapshot!(regular("signal-bubbling"));
    });
}

#[test]
fn member_by_name() {
    insta::with_settings!({ filters => vec![common::TIME] }, {
        insta::assert_snapshot!(regular("member-by-name"));
    });
}

/// `flag-unknown-receivers` flags a string `call()` on a receiver gdarch
/// can't tell. A `Callable`, a method of the project and every `get()` pass.
#[test]
fn member_by_name_unknown_receivers() {
    insta::with_settings!({ filters => vec![common::TIME] }, {
        insta::assert_snapshot!(regular("member-by-name-unknown"));
    });
}

#[test]
fn root_attach() {
    insta::with_settings!({ filters => vec![common::TIME] }, {
        insta::assert_snapshot!(regular("root-attach"));
    });
}

#[test]
fn local_bus_signal() {
    insta::with_settings!({ filters => vec![common::TIME] }, {
        insta::assert_snapshot!(regular("local-bus-signal"));
    });
}
