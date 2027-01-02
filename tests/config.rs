//! Runs `check` and `init_config` with config files and snapshots what they
//! report.
#![expect(
    clippy::disallowed_methods,
    reason = "the init test writes a temp project"
)]

mod common;

use std::path::{Path, PathBuf};

use common::TIME;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

/// `check` on the dependency-cycle project with `tests/fixtures/config/<name>.toml`.
fn check_with(name: &str) -> Result<gdarch::Outcome, gdarch::Error> {
    let config = fixture("config").join(format!("{name}.toml"));
    check_config(&fixture("dependency-cycle"), config)
}

/// `check` on the project that holds `root` with the config file `config`.
fn check_config(root: &Path, config: PathBuf) -> Result<gdarch::Outcome, gdarch::Error> {
    let mut options = gdarch::CheckOptions::default();
    options.config = Some(config);
    gdarch::check(root, &options)
}

fn report(outcome: &gdarch::Outcome) -> String {
    let warnings = outcome.warnings.iter().map(|w| format!("warning: {w}"));
    let lines: Vec<String> = warnings
        .chain([anstream::adapter::strip_str(&outcome.to_string()).to_string()])
        .collect();
    lines.join("\n")
}

#[test]
fn a_level_string_sets_the_rule_level() {
    insta::with_settings!({ filters => vec![TIME] }, {
        insta::assert_snapshot!(report(&check_with("warn").unwrap()));
    });
}

#[test]
fn an_off_rule_reports_nothing() {
    let outcome = check_with("off").unwrap();
    assert_eq!(
        outcome.summary.errors + outcome.summary.warnings,
        0,
        "{outcome}"
    );
}

#[test]
fn strict_keeps_recommended_rules_at_error_and_adds_class_ref_cycle_and_an_autoload_at_warn() {
    let summary = check_with("strict").unwrap().summary;
    assert_eq!((summary.errors, summary.warnings), (5, 2));
}

#[test]
fn recommended_leaves_class_ref_cycle_off() {
    let outcome = check_with("recommended").unwrap();
    assert!(
        !outcome.to_string().contains("class-ref-cycle"),
        "{outcome}"
    );
}

#[test]
fn a_custom_preset_extends_its_parent_chain() {
    let summary = check_with("custom-preset").unwrap().summary;
    assert_eq!((summary.errors, summary.warnings), (0, 7));
}

#[test]
fn exclude_drops_files_and_warns_on_an_entry_that_removes_nothing() {
    let report = report(&check_with("exclude").unwrap());
    let root = fixture("config").display().to_string();
    insta::with_settings!({ filters => vec![TIME] }, {
        insta::assert_snapshot!(redact(&report, &root));
    });
}

#[test]
fn gdarch_toml_next_to_project_godot_is_read() {
    let outcome = gdarch::check(&fixture("configured"), &gdarch::CheckOptions::default()).unwrap();
    assert_eq!(outcome.summary.files, 1, "gone.gd is excluded");
}

#[test]
fn config_mistakes_are_errors_with_a_position() {
    let names = [
        "bad-toml",
        "unknown-key",
        "unknown-preset",
        "preset-list",
        "res-path",
        "bad-level",
        "unknown-rule",
        "rule-setting",
        "preset-reserved",
        "preset-unknown-parent",
        "preset-cycle",
        "preset-extends-list",
        "extension-class",
        "layer-name",
        "layer-no-file",
        "layer-tie",
        "layer-one-item",
        "port-no-file",
        "port-not-script",
        "wiring-res",
        "wiring-no-file",
        "wiring-not-script",
        "protected-no-paths",
        "protected-no-file",
        "protected-allow-no-file",
        "protected-allow-inside",
        "forbidden-no-from",
        "forbidden-no-to",
        "forbidden-from-no-file",
        "forbidden-to-no-file",
        "forbidden-overlap",
    ];
    insta::assert_snapshot!(config_errors(&names));
}

/// The error `check_with` gives on each config of `names`, one per line.
fn config_errors(names: &[&str]) -> String {
    let root = fixture("config").display().to_string();
    let errors: Vec<String> = names
        .iter()
        .map(|name| match check_with(name) {
            Ok(outcome) => panic!("{name} passed: {outcome}"),
            Err(error) => redact(&error.to_string(), &root),
        })
        .collect();
    errors.join("\n")
}

#[test]
fn project_rule_mistakes_are_errors_with_a_position() {
    let names = [
        "forbid-unknown-key",
        "forbid-builtin-id",
        "forbid-stale-id",
        "forbid-duplicate-id",
        "forbid-rule-setting",
        "forbid-paths-no-file",
        "forbid-paths-excluded",
        "forbid-paths-other-type",
        "forbid-paths-mixed",
        "forbid-multi-line-message",
        "forbid-parent-path",
        "forbid-no-matcher",
        "forbid-pattern",
        "forbid-scan",
        "vars-table",
    ];
    insta::assert_snapshot!(config_errors(&names));
}

#[test]
fn call_entry_mistakes_are_errors_with_a_position() {
    let names = [
        "forbid-call-string",
        "forbid-call-empty",
        "forbid-call-empty-entry",
        "forbid-call-star",
        "forbid-call-empty-segment",
        "forbid-call-bad-character",
        "forbid-call-arguments",
        "forbid-call-callee-parentheses",
        "forbid-call-self",
        "forbid-call-any-any",
        "forbid-call-double-star",
        "forbid-call-star-mid-chain",
        "forbid-call-paths-scene",
        "forbid-call-paths-other-type",
        "forbid-emit-ends-emit",
        "forbid-class-string",
        "forbid-class-empty",
        "forbid-class-empty-entry",
        "forbid-class-star",
        "forbid-class-empty-segment",
        "forbid-class-bad-character",
        "forbid-class-parentheses",
        "forbid-class-any-receiver",
        "forbid-scene-property-whitespace",
        "forbid-scene-property-paths-script",
    ];
    insta::assert_snapshot!(config_errors(&names));
}

/// The `write` entries share the grammar of `call` and its config errors.
#[test]
fn write_entry_mistakes_are_errors_with_a_position() {
    let names = [
        "forbid-write-string",
        "forbid-write-empty",
        "forbid-write-empty-entry",
        "forbid-write-star",
        "forbid-write-empty-segment",
        "forbid-write-bad-character",
        "forbid-write-arguments",
        "forbid-write-field-parentheses",
        "forbid-write-self",
        "forbid-write-any-any",
        "forbid-write-double-star",
        "forbid-write-star-mid-chain",
        "forbid-write-paths-scene",
    ];
    insta::assert_snapshot!(config_errors(&names));
}

/// `func` and `var` take a declared name. `*` alone is an entry of `var` only.
#[test]
fn declaration_entry_mistakes_are_errors_with_a_position() {
    let names = [
        "forbid-func-string",
        "forbid-func-empty",
        "forbid-func-empty-entry",
        "forbid-func-star",
        "forbid-func-double-star",
        "forbid-func-parentheses",
        "forbid-func-paths-scene",
        "forbid-var-string",
        "forbid-var-empty",
        "forbid-var-empty-entry",
        "forbid-var-double-star",
        "forbid-var-bad-character",
        "forbid-var-paths-scene",
    ];
    insta::assert_snapshot!(config_errors(&names));
}

/// A `load` entry is a path glob, with the path errors of `paths`.
#[test]
fn load_entry_mistakes_are_errors_with_a_position() {
    let names = [
        "forbid-load-string",
        "forbid-load-empty",
        "forbid-load-empty-entry",
        "forbid-load-star",
        "forbid-load-absolute",
        "forbid-load-res",
        "forbid-load-uid",
        "forbid-load-parent",
        "forbid-load-bad-glob",
    ];
    insta::assert_snapshot!(config_errors(&names));
}

/// `icon.png` is on disk but is no project file, so only its repeat warns.
#[test]
fn a_load_entry_that_repeats_or_matches_no_file_on_disk_warns() {
    let outcome = check_with("forbid-load-warnings").unwrap();
    let warnings: Vec<String> = outcome.warnings.iter().map(ToString::to_string).collect();
    let root = fixture("config").display().to_string();
    insta::assert_snapshot!(redact(&warnings.join("\n"), &root));
}

#[test]
fn a_duplicate_func_or_var_entry_warns_at_the_repeat() {
    let outcome = check_with("forbid-declaration-duplicate").unwrap();
    let warnings: Vec<String> = outcome.warnings.iter().map(ToString::to_string).collect();
    let root = fixture("config").display().to_string();
    insta::assert_snapshot!(redact(&warnings.join("\n"), &root));
}

#[test]
fn a_duplicate_call_entry_warns_at_the_repeat() {
    let outcome = check_with("forbid-call-duplicate").unwrap();
    let warnings: Vec<String> = outcome.warnings.iter().map(ToString::to_string).collect();
    let root = fixture("config").display().to_string();
    insta::assert_snapshot!(redact(&warnings.join("\n"), &root));
}

/// The warnings of `forbid-class-warnings.toml` when checked as `godot`.
fn class_warnings(godot: gdarch::GodotVersion) -> String {
    let mut options = gdarch::CheckOptions::default();
    options.config = Some(fixture("config").join("forbid-class-warnings.toml"));
    options.godot = Some(godot);
    let outcome = gdarch::check(&fixture("dependency-cycle"), &options).unwrap();
    let warnings: Vec<String> = outcome.warnings.iter().map(ToString::to_string).collect();
    redact(
        &warnings.join("\n"),
        &fixture("config").display().to_string(),
    )
}

/// A `class` entry warns when it names an autoload, names no class of the
/// checked Godot version and no project class, or matches none with `*`.
/// `FuzzySearch` exists only in Godot 4.8.
#[test]
fn class_entries_that_flag_nothing_warn() {
    let on_4_7 = class_warnings(gdarch::GodotVersion::V4_7);
    let on_4_8 = class_warnings(gdarch::GodotVersion::V4_8);
    assert!(
        on_4_7.contains("`FuzzySearch` names no class of Godot 4.7"),
        "{on_4_7}"
    );
    assert!(!on_4_8.contains("FuzzySearch"), "{on_4_8}");
    insta::assert_snapshot!(on_4_7);
}

#[test]
fn require_rule_mistakes_are_errors_with_a_position() {
    let names = [
        "require-unknown-key",
        "require-no-when",
        "require-no-call",
        "require-when-empty",
        "require-when-two",
        "require-when-emit",
        "require-func-empty",
        "require-func-star",
        "require-func-double-star",
        "require-func-parentheses",
        "require-when-call-self",
        "require-call-empty",
        "require-call-parentheses",
        "require-paths-no-file",
        "require-paths-scene",
        "require-paths-empty",
        "require-duplicate-id",
    ];
    insta::assert_snapshot!(config_errors(&names));
}

/// A `[[require]]` table with `glob` and `companion` is the form that
/// `[[companion]]` replaced: the error sits on its header and says to
/// rename it (SPEC.md §6.8).
#[test]
fn an_old_require_table_says_to_rename_it() {
    insta::assert_snapshot!(config_errors(&["require-old-form"]));
}

#[test]
fn a_repeated_require_entry_and_an_unused_exclude_warn() {
    let outcome = check_with("require-duplicate").unwrap();
    let warnings: Vec<String> = outcome.warnings.iter().map(ToString::to_string).collect();
    let root = fixture("config").display().to_string();
    insta::assert_snapshot!(redact(&warnings.join("\n"), &root));
}

#[test]
fn companion_rule_mistakes_are_errors_with_a_position() {
    let names = [
        "companion-unknown-key",
        "companion-glob-class",
        "companion-glob-partial-double-star",
        "companion-placeholder-zero",
        "companion-placeholder-past-last",
        "companion-glob-no-file",
        "companion-glob-excluded",
        "companion-glob-other-type",
        "companion-glob-mixed",
        "companion-glob-external",
        "companion-glob-external-and-excluded",
        "companion-parent-path",
        "companion-res-glob",
        "companion-duplicate-id",
        "companion-rule-setting",
        "companion-multi-line-message",
    ];
    insta::assert_snapshot!(config_errors(&names));
}

#[test]
fn boundary_rules_warn_on_an_unextended_port_and_an_unused_allow() {
    let report = report(&check_with("boundary-warnings").unwrap());
    let root = fixture("config").display().to_string();
    insta::with_settings!({ filters => vec![TIME] }, {
        insta::assert_snapshot!(redact(&report, &root));
    });
}

#[test]
fn each_unused_allow_warns_at_its_own_entry() {
    let name = "protected-repeated-allow";
    let text = std::fs::read_to_string(fixture("config").join(format!("{name}.toml"))).unwrap();
    let outcome = check_with(name).unwrap();
    let warned: Vec<(usize, usize)> = outcome
        .warnings
        .iter()
        .filter(|w| w.message.ends_with("uses allow `log.gd`"))
        .filter_map(|w| w.position.as_ref().map(|at| (at.line, at.column)))
        .collect();
    let expected: Vec<(usize, usize)> = text
        .match_indices("\"log.gd\"")
        .map(|(at, _)| line_column(&text, at))
        .collect();
    assert_eq!(warned, expected, "{:?}", outcome.warnings);
}

/// The 1-based line and column of the byte `at` in `text`.
fn line_column(text: &str, at: usize) -> (usize, usize) {
    let before = &text[..at];
    let line_start = before.rfind('\n').map_or(0, |newline| newline + 1);
    (before.matches('\n').count() + 1, at - line_start + 1)
}

#[test]
fn a_missing_config_path_is_an_error() {
    let error = check_with("missing").unwrap_err();
    assert!(matches!(error, gdarch::Error::Io { .. }), "{error}");
}

#[test]
fn init_writes_a_starter_file_once() {
    let root = std::env::temp_dir().join(format!("gdarch-init-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::write(root.join("project.godot"), "").unwrap();
    let first = gdarch::init_config(&root);
    let written = std::fs::read_to_string(root.join("gdarch.toml"));
    let second = gdarch::init_config(&root);
    let checked = gdarch::check(&root, &gdarch::CheckOptions::default());
    std::fs::remove_dir_all(&root).unwrap();
    first.unwrap();
    insta::assert_snapshot!(written.unwrap());
    assert!(second.is_err(), "init overwrote gdarch.toml");
    checked.unwrap();
}

#[test]
fn a_dependency_that_breaks_layers_protected_and_forbidden_files_fails_each_rule() {
    let report = report(&check_with("boundary-rules").unwrap());
    for rule in ["layer-dependency", "protected-use", "forbidden-use"] {
        assert!(
            report.contains(&format!("a.gd:2:8: error[{rule}]")),
            "{rule} misses a.gd:2:8: {report}"
        );
    }
}

/// Project rules over each matcher: `addons/` is never flagged, `[rules]`
/// and a custom preset set levels, and an `exclude` entry that removes
/// nothing warns.
#[test]
fn project_rules_flag_what_their_matchers_match() {
    let config = fixture("config").join("forbid.toml");
    let outcome = check_config(&fixture("forbid"), config).unwrap();
    let root = fixture("config").display().to_string();
    insta::with_settings!({ filters => vec![TIME] }, {
        insta::assert_snapshot!(redact(&report(&outcome), &root));
    });
}

/// Require rules: one violation per script, on the first declaration or call
/// that matches `when`, unless the file makes one of the calls in `call`,
/// from any class of the file and with or without `self.`. A call in a
/// comment or a string doesn't count, an inline allow and `exclude` apply, and
/// `addons/` is never flagged. Nor is a script that doesn't parse, whose
/// call the parser may have lost.
#[test]
fn require_rules_flag_each_script_that_misses_the_call() {
    let config = fixture("config").join("require.toml");
    let outcome = check_config(&fixture("require"), config).unwrap();
    let root = fixture("config").display().to_string();
    insta::with_settings!({ filters => vec![TIME] }, {
        insta::assert_snapshot!(redact(&report(&outcome), &root));
    });
}

/// `require.toml` keys a violation by the name of the method or by the call
/// rewritten as an entry, so moving either in its file changes no key.
#[test]
fn a_require_violation_is_keyed_by_what_matched_when() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("require-keys");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let config = dir.join("gdarch.toml");
    std::fs::copy(fixture("config").join("require.toml"), &config).unwrap();
    let rewrite = gdarch::BaselineUpdate::Rewrite;
    gdarch::update_baseline(&fixture("require"), Some(&config), rewrite).unwrap();
    let baseline = std::fs::read_to_string(dir.join("gdarch-baseline.json")).unwrap();
    for (path, key) in [("app/spin.gd", "_process"), ("app/worker.gd", "Thread.new")] {
        let entry = format!("\"path\": \"{path}\",\n      \"key\": \"{key}\"");
        assert!(baseline.contains(&entry), "{baseline}");
    }
}

/// Companion rules: one violation per missing companion at the first source
/// that needs it, companions under the excluded `tests/` and a `.gdignore`
/// folder count, one inside a nested project doesn't, an excluded source
/// needs none, an empty `**` match drops its slash, and a header allow
/// covers the file.
#[test]
fn companion_rules_flag_each_missing_companion_once() {
    let config = fixture("config").join("companion.toml");
    let outcome = check_config(&fixture("companion"), config).unwrap();
    let root = fixture("config").display().to_string();
    insta::with_settings!({ filters => vec![TIME] }, {
        insta::assert_snapshot!(redact(&report(&outcome), &root));
    });
}

/// The `call` rule of `forbid.toml` keys a call by the narrowest entry that
/// matches it, so `get_node("A").play()` and `get_node("B").play()` share one
/// entry with a count of 2. Its `emit` rule keys both ways to emit by the
/// signal, so `tween.finished.emit()` and `tween.emit_signal("finished")` do too.
/// Its `class` rule keys `var timer: Timer` and `Timer.new()` as `Timer`, and
/// `GameLog.Kind.MOVE` as `GameLog.Kind`. Its `write` rule keys
/// each way to write `board.piles` as `board.piles`. Its `scene_property` rule
/// keys `pivot_offset` on two nodes of `app/panel.tscn` as `pivot_offset`. The
/// `class` rule keys two `Timer` nodes of `app/hud.tscn` as `Timer`. Its `func`
/// rule keys `_input` in two inner classes as `_input`. Its `load` rule keys each
/// way to load `app/ui/card.png` by that path.
#[test]
fn calls_that_differ_in_their_arguments_share_one_baseline_entry() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("forbid-call-keys");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let config = dir.join("gdarch.toml");
    std::fs::copy(fixture("config").join("forbid.toml"), &config).unwrap();
    gdarch::update_baseline(
        &fixture("forbid"),
        Some(&config),
        gdarch::BaselineUpdate::Rewrite,
    )
    .unwrap();
    let baseline = std::fs::read_to_string(dir.join("gdarch-baseline.json")).unwrap();
    let entry = "\"rule\": \"calls-through-helpers\",\n      \"path\": \"app/calls.gd\",\n      \"key\": \"get_node().play\",\n      \"count\": 2";
    assert!(baseline.contains(entry), "{baseline}");
    let entry = "\"rule\": \"no-timers-or-logs\",\n      \"path\": \"app/classes.gd\",\n      \"key\": \"Timer\",\n      \"count\": 2";
    assert!(baseline.contains(entry), "{baseline}");
    let entry = "\"rule\": \"no-timers-or-logs\",\n      \"path\": \"app/classes.gd\",\n      \"key\": \"GameLog.Kind\",\n      \"count\": 1";
    assert!(baseline.contains(entry), "{baseline}");
    let entry = "\"rule\": \"tweens-finish-in-motion\",\n      \"path\": \"app/emits.gd\",\n      \"key\": \"tween.finished\",\n      \"count\": 2";
    assert!(baseline.contains(entry), "{baseline}");
    let entry = "\"rule\": \"board-owns-its-piles\",\n      \"path\": \"app/writes.gd\",\n      \"key\": \"board.piles\",\n      \"count\": 4";
    assert!(baseline.contains(entry), "{baseline}");
    let entry = "\"rule\": \"input-in-one-place\",\n      \"path\": \"app/card_def.gd\",\n      \"key\": \"_input\",\n      \"count\": 2";
    assert!(baseline.contains(entry), "{baseline}");
    let entry = "\"rule\": \"no-art-in-server\",\n      \"path\": \"app/loads.gd\",\n      \"key\": \"app/ui/card.png\",\n      \"count\": 5";
    assert!(baseline.contains(entry), "{baseline}");
    let entry = "\"rule\": \"layout-in-code\",\n      \"path\": \"app/panel.tscn\",\n      \"key\": \"pivot_offset\",\n      \"count\": 2";
    assert!(baseline.contains(entry), "{baseline}");
    let entry = "\"rule\": \"no-timers-or-logs\",\n      \"path\": \"app/hud.tscn\",\n      \"key\": \"Timer\",\n      \"count\": 2";
    assert!(baseline.contains(entry), "{baseline}");
}

/// The short names `Entry` and `Kind` of `forbid.toml`'s `class` rule name
/// an inner class and an enum of `app/game_log.gd`, so neither warns
/// (SPEC.md §6.2).
#[test]
fn a_short_class_name_gets_no_warning() {
    let config = fixture("config").join("forbid.toml");
    let outcome = check_config(&fixture("forbid"), config).unwrap();
    let warnings: Vec<String> = outcome.warnings.iter().map(ToString::to_string).collect();
    for name in ["`Entry`", "`Kind`"] {
        assert!(
            !warnings.iter().any(|warning| warning.contains(name)),
            "{warnings:?}"
        );
    }
}

/// A `class` entry gets no warning when `extension-classes` lists it, or
/// when a scene writes it as a node's type: that node is flagged.
#[test]
fn an_extension_class_entry_gets_no_warning() {
    let config = fixture("config").join("forbid-class-extension.toml");
    let outcome = check_config(&fixture("forbid"), config).unwrap();
    assert!(outcome.warnings.is_empty(), "{:?}", outcome.warnings);
    let report = report(&outcome);
    assert!(
        report.contains("app/hud.tscn:12:1: error[no-extension]"),
        "{report}"
    );
}

/// A node type counts only in a scene the rule reads: `ClipPlayer` warns
/// when `paths` leaves out the scene that writes it.
#[test]
fn a_node_type_of_an_unread_scene_warns() {
    let config = fixture("config").join("forbid-class-unread-scene.toml");
    let outcome = check_config(&fixture("forbid"), config).unwrap();
    let warnings: Vec<String> = outcome.warnings.iter().map(ToString::to_string).collect();
    assert!(
        warnings.len() == 1 && warnings[0].contains("`class` entry `ClipPlayer` names no class"),
        "{warnings:?}"
    );
}

/// A `class` entry matches the type of a node as written: not its base
/// class, nor the type of a `[sub_resource]` or `[ext_resource]`.
#[test]
fn a_class_entry_matches_only_the_written_node_type() {
    let config = fixture("config").join("forbid-class-node-types.toml");
    let outcome = check_config(&fixture("forbid"), config).unwrap();
    let report = report(&outcome);
    assert_eq!(report.matches("error[node-types]").count(), 1, "{report}");
    assert!(report.contains("Matches `Area2D`."), "{report}");
}

/// A `.tres` file holds no node, so a rule with only `class` reads none.
#[test]
fn a_class_rule_reads_no_resource_file() {
    let config = fixture("config").join("forbid-class-paths-resource.toml");
    let error = check_config(&fixture("forbid"), config).unwrap_err();
    let error = error.to_string();
    assert!(
        error.contains("`app/glow.tres` matches no `.gd` or `.tscn` file"),
        "{error}"
    );
}

#[test]
fn a_project_rule_violation_has_no_docs_url() {
    let config = fixture("config").join("forbid.toml");
    let outcome = check_config(&fixture("forbid"), config).unwrap();
    let json = outcome.display(gdarch::Format::Json).to_string();
    assert!(json.contains("\"rule\": \"rules-check\""), "{json}");
    assert!(!json.contains("docs_url"), "{json}");
}

/// `text` with the fixture `root` shown as `[CONFIG]`, and the `\` after it as `/`, as on Windows.
fn redact(text: &str, root: &str) -> String {
    text.replace(&format!("{root}\\"), "[CONFIG]/")
        .replace(root, "[CONFIG]")
}
