//! `json`: one pretty-printed document that tools can build on, described by
//! `schema/output-v3.json`. It holds no run time, so a run prints the same
//! bytes every time.
use std::collections::BTreeMap;
use std::fmt;

use serde::Serialize;

use super::{Report, docs_url};
use crate::Outcome;
use crate::model::{
    BaselineEntry, Level, MemberPair, Related, RuleOrigin, Scene, Summary, Unresolved, Violation,
    Warning,
};

/// The version of the document's shape. Any change to the shape bumps it:
/// adding, removing or renaming a field, or changing what one means.
pub const SCHEMA_VERSION: u32 = 3;

/// The whole document.
#[derive(Serialize)]
#[cfg_attr(
    test,
    derive(schemars::JsonSchema),
    schemars(title = "gdarch output", deny_unknown_fields)
)]
struct Document<'a> {
    tool: &'static str,
    version: &'static str,
    schema_version: u32,
    godot: Godot<'a>,
    summary: &'a Summary,
    violations: Vec<JsonViolation<'a>>,
    /// Each rule in `violations`, by rule ID.
    rules: BTreeMap<&'a str, JsonRule<'a>>,
    /// The stale baseline entries inside the focus, as the baseline file
    /// writes them.
    stale: Vec<&'a BaselineEntry>,
    warnings: Vec<JsonWarning<'a>>,
    parse_warnings: Vec<JsonWarning<'a>>,
    unresolved: Vec<JsonUnresolved<'a>>,
}

/// The Godot version the run checked as, and the one the project declares.
#[derive(Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema), schemars(deny_unknown_fields))]
struct Godot<'a> {
    /// The target Godot version, such as `4.7`.
    version: &'static str,
    /// The first `<digits>.<digits>` entry of `project.godot`'s
    /// `config/features`, as written. `null` when there is none.
    /// `--godot-version` doesn't change it.
    #[cfg_attr(test, schemars(required, extend("type" = ["string", "null"])))]
    declared: Option<&'a str>,
}

/// What a rule flags, in plain words.
#[derive(Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema), schemars(deny_unknown_fields))]
struct JsonRule<'a> {
    /// What the rule flags, as a short phrase. A project rule has its ID.
    title: &'a str,
    /// What is wrong and what it costs. A project rule has its config `message`.
    problem: &'a str,
}

/// A reference whose target gdarch couldn't find, or a `load()` whose
/// argument is neither a string literal nor a constant it can follow.
#[derive(Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema), schemars(deny_unknown_fields))]
struct JsonUnresolved<'a> {
    path: &'a str,
    line: usize,
    mechanism: &'static str,
    /// As the file writes it. Left out for a `load()` argument that is
    /// neither a string literal nor a constant.
    #[serde(skip_serializing_if = "Option::is_none")]
    target: Option<&'a str>,
}

/// One violation, baselined ones included.
#[derive(Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema), schemars(deny_unknown_fields))]
struct JsonViolation<'a> {
    rule: &'a str,
    level: Level,
    path: &'a str,
    /// 1-based. Left out when the violation has no line.
    #[serde(skip_serializing_if = "Option::is_none")]
    line: Option<usize>,
    /// 1-based. Left out when the violation has no column.
    #[serde(skip_serializing_if = "Option::is_none")]
    column: Option<usize>,
    /// The path from the scene root of the node that `line` is about, `.` for
    /// the root. Left out when `path` is no `.tscn`, or when the line is in a
    /// section about no node, such as `[ext_resource]`.
    #[serde(skip_serializing_if = "Option::is_none")]
    node: Option<&'a str>,
    message: &'a str,
    /// The rule's page, which lists its sources. Left out for a project rule,
    /// which has no page.
    #[serde(skip_serializing_if = "Option::is_none")]
    docs_url: Option<String>,
    /// How to fix the violation, in one line. Left out for a project rule.
    #[serde(skip_serializing_if = "Option::is_none")]
    help: Option<&'a str>,
    /// The baseline entries the violation needs.
    keys: Vec<Key<'a>>,
    baselined: bool,
    /// A tangle's member files or folder groups, sorted. Left out for any
    /// other violation.
    #[serde(default, skip_serializing_if = "<[_]>::is_empty")]
    members: &'a [String],
    /// The members of the cycle that a tangle's `message` names, in order,
    /// with the start at both ends. Left out for any other violation.
    #[serde(default, skip_serializing_if = "<[_]>::is_empty")]
    cycle: &'a [String],
    /// A tangle's `related` entries by ordered pair of members, sorted, each
    /// entry in exactly one. Left out for any other violation.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pairs: Vec<Pair<'a>>,
    related: Vec<JsonRelated<'a>>,
}

/// A baseline entry's place: the file and the rule's stable key in it.
#[derive(Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema), schemars(deny_unknown_fields))]
struct Key<'a> {
    path: &'a str,
    key: &'a str,
}

/// The dependencies of a tangle from one member to another.
#[derive(Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema), schemars(deny_unknown_fields))]
struct Pair<'a> {
    from: &'a str,
    to: &'a str,
    /// 0-based indexes into the violation's `related`.
    related: &'a [usize],
}

/// Another place a violation points to.
#[derive(Serialize)]
#[cfg_attr(
    test,
    derive(schemars::JsonSchema),
    schemars(deny_unknown_fields, transform = one_link)
)]
struct JsonRelated<'a> {
    path: &'a str,
    line: usize,
    /// The node that `line` is about, as in a violation.
    #[serde(skip_serializing_if = "Option::is_none")]
    node: Option<&'a str>,
    #[serde(flatten)]
    link: Link<'a>,
}

/// What a related entry says: the dependency it is, or a free note.
#[derive(Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(untagged)]
enum Link<'a> {
    Dependency { target: &'a str, mechanism: &'a str },
    Note { note: &'a str },
}

/// Makes the `schema` of a related entry match exactly one [`Link`], so an
/// entry with both a note and a target fails. schemars writes `anyOf` for an
/// untagged enum.
#[cfg(test)]
fn one_link(schema: &mut schemars::Schema) {
    if let Some(link) = schema.remove("anyOf") {
        schema.insert("oneOf".into(), link);
    }
}

/// A config problem, a focus path that is no project file, a `class_name`
/// or uid declared twice, or in `parse_warnings` a file that failed to
/// parse at its first error. None changes the exit code.
#[derive(Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema), schemars(deny_unknown_fields))]
struct JsonWarning<'a> {
    path: String,
    /// 1-based. Left out for a focus path and a duplicate.
    #[serde(skip_serializing_if = "Option::is_none")]
    line: Option<usize>,
    /// 1-based. Left out for a focus path and a duplicate.
    #[serde(skip_serializing_if = "Option::is_none")]
    column: Option<usize>,
    message: &'a str,
}

/// Writes the document for `outcome`.
pub(super) fn write(outcome: &Outcome, out: &mut impl fmt::Write) -> fmt::Result {
    let document = Document {
        tool: env!("CARGO_PKG_NAME"),
        version: env!("CARGO_PKG_VERSION"),
        schema_version: SCHEMA_VERSION,
        godot: Godot {
            version: outcome.report.godot.version.as_str(),
            declared: outcome.report.godot.declared.as_deref(),
        },
        summary: &outcome.summary,
        violations: violations(&outcome.report),
        rules: rules(&outcome.report),
        stale: outcome
            .report
            .stale
            .iter()
            .map(|stale| &stale.entry)
            .collect(),
        warnings: outcome.warnings.iter().map(warning).collect(),
        parse_warnings: outcome.parse_warnings.iter().map(warning).collect(),
        unresolved: outcome.report.unresolved.iter().map(unresolved).collect(),
    };
    // The document's only map has string keys, so serde_json can't fail and has nothing to lose here.
    let text = serde_json::to_string_pretty(&document).map_err(|_| fmt::Error)?;
    writeln!(out, "{text}")
}

/// The records of the shown and the baselined violations, in report order.
fn violations(report: &Report) -> Vec<JsonViolation<'_>> {
    let shown = report.violations.iter().map(|shown| (shown, false));
    let baselined = report.baselined.iter().map(|baselined| (baselined, true));
    let mut all: Vec<_> = shown.chain(baselined).collect();
    all.sort_by(|(a, _), (b, _)| a.cmp_report_order(b));
    all.into_iter()
        .map(|(found, baselined)| JsonViolation {
            baselined,
            ..violation(found, &report.scenes)
        })
        .collect()
}

/// Each rule of the shown and the baselined violations, by rule ID.
fn rules(report: &Report) -> BTreeMap<&str, JsonRule<'_>> {
    let all = report.violations.iter().chain(&report.baselined);
    all.filter_map(|found| Some((&*found.rule, rule(found, report)?)))
        .collect()
}

/// What the rule of `violation` flags. `None` for a stale entry, which is no rule.
fn rule<'a>(violation: &'a Violation, report: &'a Report) -> Option<JsonRule<'a>> {
    match violation.origin {
        RuleOrigin::BuiltIn(info) => Some(JsonRule {
            title: info.summary,
            problem: info.problem,
        }),
        RuleOrigin::Project => Some(JsonRule {
            title: &violation.rule,
            problem: report
                .project_messages
                .get(&*violation.rule)
                .map_or(violation.message.as_str(), String::as_str),
        }),
        RuleOrigin::Baseline => None,
    }
}

/// The node that `line` of the file at `path` is about, when it is in a scene.
fn node<'a>(scenes: &'a BTreeMap<String, Scene>, path: &str, line: usize) -> Option<&'a str> {
    scenes.get(path)?.node_at(line)
}

/// The record of `violation`, with its rule's docs page, not baselined.
fn violation<'a>(
    violation: &'a Violation,
    scenes: &'a BTreeMap<String, Scene>,
) -> JsonViolation<'a> {
    let line = violation.line();
    JsonViolation {
        rule: &violation.rule,
        level: violation.level,
        path: &violation.path,
        line,
        column: violation.span.map(|span| span.column),
        node: line.and_then(|line| node(scenes, &violation.path, line)),
        message: &violation.message,
        docs_url: docs_url(violation),
        help: violation.origin.info().map(|info| info.help),
        keys: violation.key.iter().map(key).collect(),
        baselined: false,
        members: &violation.members,
        cycle: &violation.cycle,
        pairs: violation.pairs.iter().map(pair).collect(),
        related: violation
            .related
            .iter()
            .map(|entry| related(entry, scenes))
            .collect(),
    }
}

/// A `(path, key)` baseline pair as a record.
fn key((path, key): &(String, String)) -> Key<'_> {
    Key { path, key }
}

/// The record of a pair of a tangle's members.
fn pair(pair: &MemberPair) -> Pair<'_> {
    Pair {
        from: &pair.from,
        to: &pair.to,
        related: &pair.related,
    }
}

/// A dependency entry's `to` becomes `target`, and its note the mechanism.
fn related<'a>(related: &'a Related, scenes: &'a BTreeMap<String, Scene>) -> JsonRelated<'a> {
    let note = related.note.as_str();
    let link = match &related.to {
        Some(target) => Link::Dependency {
            target,
            mechanism: note,
        },
        None => Link::Note { note },
    };
    JsonRelated {
        path: &related.path,
        line: related.line,
        node: node(scenes, &related.path, related.line),
        link,
    }
}

/// The record of an unresolved reference.
fn unresolved(unresolved: &Unresolved) -> JsonUnresolved<'_> {
    JsonUnresolved {
        path: &unresolved.from,
        line: unresolved.line,
        mechanism: unresolved.mechanism.as_str(),
        target: unresolved.target.as_deref(),
    }
}

/// The record of a warning, its path as given or found, or a project path.
fn warning(warning: &Warning) -> JsonWarning<'_> {
    JsonWarning {
        path: warning.path.display().to_string(),
        line: warning.position.map(|position| position.line),
        column: warning.position.map(|position| position.column),
        message: &warning.message,
    }
}

#[cfg(test)]
mod tests {
    #![expect(
        clippy::disallowed_methods,
        reason = "the test reads and writes its schema file"
    )]
    use super::*;
    use crate::model::{Family, RuleOrigin};

    #[test]
    fn a_record_carries_its_rule_help_and_leaves_out_a_missing_one() {
        let built_in = Violation {
            rule: "static-var".into(),
            origin: RuleOrigin::built_in(Family::Coupling, "Move the state into an autoload"),
            ..Violation::default()
        };
        let record = serde_json::to_value(violation(&built_in, &BTreeMap::new())).unwrap();
        assert_eq!(record["help"], "Move the state into an autoload");
        let project = Violation {
            rule: "no-print".into(),
            ..Violation::default()
        };
        let record = serde_json::to_value(violation(&project, &BTreeMap::new())).unwrap();
        assert!(record.get("help").is_none(), "{record}");
    }

    #[test]
    fn a_related_entry_is_either_a_dependency_or_a_note() {
        let schema = serde_json::to_value(schemars::schema_for!(JsonRelated<'static>)).unwrap();
        let validator = jsonschema::validator_for(&schema).unwrap();
        let dependency = r#"{"path": "a.gd", "line": 1, "target": "b.gd", "mechanism": "preload"}"#;
        let note = r#"{"path": "a.gd", "line": 1, "note": "here"}"#;
        let both = r#"{"path": "a.gd", "line": 1, "target": "b.gd", "mechanism": "preload", "note": "here"}"#;
        let is_valid = |entry: &str| validator.is_valid(&serde_json::from_str(entry).unwrap());
        assert!(is_valid(dependency));
        assert!(is_valid(note));
        assert!(!is_valid(both));
    }

    #[test]
    fn the_committed_schema_matches_the_document_types() {
        let schema = schemars::schema_for!(Document<'static>);
        let schema = format!("{}\n", serde_json::to_string_pretty(&schema).unwrap());
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/schema/output-v3.json");
        if std::env::var_os("GDARCH_UPDATE_DOCS").is_some() {
            std::fs::write(path, schema).unwrap();
        } else {
            let committed = std::fs::read_to_string(path).unwrap_or_default();
            assert_eq!(committed, schema, "run `just generate` to rewrite {path}");
        }
    }
}
