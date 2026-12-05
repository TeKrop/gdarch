//! `sarif`: one SARIF 2.1.0 log, the format GitHub code scanning reads.
//! Baselined violations stay out, as in the text formats. Like `json`, it
//! holds no run time, so a run prints the same bytes every time.
use std::collections::BTreeMap;
use std::fmt::{self, Write as _};

use serde::Serialize;

use super::style::PLAIN;
use super::{docs_url, note};
use crate::Outcome;
use crate::model::{Related, RuleOrigin, Violation};

/// The schema the log names, from the OASIS SARIF 2.1.0 standard.
const SCHEMA: &str =
    "https://docs.oasis-open.org/sarif/sarif/v2.1.0/errata01/os/schemas/sarif-schema-2.1.0.json";

/// The whole log, one run.
#[derive(Serialize)]
struct Log<'a> {
    #[serde(rename = "$schema")]
    schema: &'static str,
    version: &'static str,
    runs: [Run<'a>; 1],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Run<'a> {
    tool: Tool<'a>,
    results: Vec<SarifResult<'a>>,
    /// gdarch counts columns in characters, where SARIF defaults to UTF-16 code units.
    column_kind: &'static str,
}

#[derive(Serialize)]
struct Tool<'a> {
    driver: Driver<'a>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Driver<'a> {
    name: &'static str,
    version: &'static str,
    information_uri: &'static str,
    rules: Vec<Descriptor<'a>>,
}

/// A rule a result names. GitHub requires every text here to be non-empty.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Descriptor<'a> {
    id: &'a str,
    short_description: Text<'a>,
    full_description: Text<'a>,
    help: Text<'a>,
    #[serde(skip_serializing_if = "Option::is_none")]
    help_uri: Option<String>,
}

#[derive(Serialize)]
struct Text<'a> {
    text: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SarifResult<'a> {
    rule_id: &'a str,
    rule_index: usize,
    level: &'static str,
    message: Text<'a>,
    locations: [Location<'a>; 1],
    #[serde(skip_serializing_if = "Vec::is_empty")]
    related_locations: Vec<Location<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Location<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    id: Option<usize>,
    #[serde(rename = "physicalLocation")]
    physical: PhysicalLocation,
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<Text<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PhysicalLocation {
    artifact_location: ArtifactLocation,
    region: Region,
}

#[derive(Serialize)]
struct ArtifactLocation {
    uri: String,
}

/// 1-based lines and columns, the end column one past the last character.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Region {
    start_line: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    start_column: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    end_line: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    end_column: Option<usize>,
}

/// Writes the log for the shown violations of `outcome`, then one result per
/// stale entry in `stale`.
pub(super) fn write(
    outcome: &Outcome,
    stale: &[Violation],
    out: &mut impl fmt::Write,
) -> fmt::Result {
    let from_cwd = outcome.report.root_from_cwd.as_str();
    let found: Vec<&Violation> = outcome.report.violations.iter().chain(stale).collect();
    // Sorted by rule ID, so the log doesn't change with report order.
    let by_rule: BTreeMap<&str, &Violation> = found
        .iter()
        .map(|violation| (violation.rule.as_ref(), *violation))
        .collect();
    let index: BTreeMap<&str, usize> = by_rule.keys().zip(0..).map(|(id, i)| (*id, i)).collect();
    let notes: Vec<Vec<String>> = found
        .iter()
        .map(|violation| related_notes(&violation.related, from_cwd))
        .collect();
    let results = found
        .iter()
        .zip(&notes)
        .map(|(violation, notes)| {
            result(violation, notes, index[violation.rule.as_ref()], from_cwd)
        })
        .collect();
    let log = Log {
        schema: SCHEMA,
        version: "2.1.0",
        runs: [Run {
            tool: Tool {
                driver: Driver {
                    name: env!("CARGO_PKG_NAME"),
                    version: env!("CARGO_PKG_VERSION"),
                    information_uri: "https://tekrop.github.io/gdarch/",
                    rules: by_rule.into_values().map(descriptor).collect(),
                },
            },
            results,
            column_kind: "unicodeCodePoints",
        }],
    };
    // The log holds no map, so serde_json can't fail and has nothing to lose here.
    let text = serde_json::to_string_pretty(&log).map_err(|_| fmt::Error)?;
    writeln!(out, "{text}")
}

/// The text of each related entry, its paths shown from the cwd.
fn related_notes(related: &[Related], from_cwd: &str) -> Vec<String> {
    related
        .iter()
        .map(|related| note(related, from_cwd, PLAIN))
        .collect()
}

/// The rule of `violation`. A project rule has no summary or help, so its
/// texts fall back to the message its `[[forbid]]` table sets for every
/// violation. A stale entry's help says how to fix it.
fn descriptor(violation: &Violation) -> Descriptor<'_> {
    let summary = violation.summary.unwrap_or(&violation.message);
    let help = match (violation.help, violation.origin) {
        (Some(help), _) => help,
        (None, RuleOrigin::Baseline) => STALE_HELP,
        (None, _) => &violation.message,
    };
    Descriptor {
        id: &violation.rule,
        short_description: Text { text: summary },
        full_description: Text { text: summary },
        help: Text { text: help },
        help_uri: docs_url(violation),
    }
}

/// How to fix a stale entry: `STALE_FIX` with its object, as `github` puts it.
const STALE_HELP: &str = "Run gdarch baseline to drop or lower the entry";

/// The result of `violation`, which `rule_index` points into the driver's
/// rules with. One with no line points at line 1, since GitHub requires a
/// start line.
fn result<'a>(
    violation: &'a Violation,
    notes: &'a [String],
    rule_index: usize,
    from_cwd: &str,
) -> SarifResult<'a> {
    let region = violation.span.map_or(
        Region {
            start_line: 1,
            start_column: None,
            end_line: None,
            end_column: None,
        },
        |span| Region {
            start_line: span.line,
            start_column: Some(span.column),
            end_line: Some(span.end_line),
            end_column: Some(span.end_column),
        },
    );
    let related_locations = violation
        .related
        .iter()
        .zip(notes)
        .zip(1..)
        .map(|((related, note), id)| Location {
            id: Some(id),
            physical: physical(from_cwd, &related.path, line(related.line)),
            message: Some(Text { text: note }),
        })
        .collect();
    SarifResult {
        rule_id: &violation.rule,
        rule_index,
        level: violation.level.label(),
        message: Text {
            text: &violation.message,
        },
        locations: [Location {
            id: None,
            physical: physical(from_cwd, &violation.path, region),
            message: None,
        }],
        related_locations,
    }
}

/// A region that holds only `line`.
const fn line(line: usize) -> Region {
    Region {
        start_line: line,
        start_column: None,
        end_line: None,
        end_column: None,
    }
}

/// The location of `path`, a project path, shown from the cwd as `github`
/// does: in Actions the cwd is the checkout, which GitHub resolves the URI against.
fn physical(from_cwd: &str, path: &str, region: Region) -> PhysicalLocation {
    PhysicalLocation {
        artifact_location: ArtifactLocation {
            uri: uri(&format!("{from_cwd}{path}")),
        },
        region,
    }
}

/// `path` as a relative URI reference: every byte but an unreserved one
/// and `/` percent-encoded.
fn uri(path: &str) -> String {
    let mut uri = String::with_capacity(path.len());
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
            uri.push(char::from(byte));
        } else {
            // Writing to a `String` can't fail.
            let _ = write!(uri, "%{byte:02X}");
        }
    }
    uri
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Span;

    /// The JSON of `violation`'s result, its path shown from `from_cwd`.
    fn result_json(violation: &Violation, from_cwd: &str) -> serde_json::Value {
        let notes = related_notes(&violation.related, from_cwd);
        serde_json::to_value(result(violation, &notes, 0, from_cwd)).unwrap()
    }

    #[test]
    fn a_uri_percent_encodes_all_but_unreserved_bytes_and_slashes() {
        assert_eq!(uri("../a b/é%.gd"), "../a%20b/%C3%A9%25.gd");
    }

    #[test]
    fn a_result_with_a_span_sends_its_start_and_end() {
        let violation = Violation {
            path: "hud.gd".into(),
            span: Some(Span {
                line: 9,
                column: 2,
                end_line: 10,
                end_column: 5,
            }),
            ..Violation::default()
        };
        let location = &result_json(&violation, "game/")["locations"][0]["physicalLocation"];
        assert_eq!(location["artifactLocation"]["uri"], "game/hud.gd");
        assert_eq!(
            location["region"],
            serde_json::json!({ "startLine": 9, "startColumn": 2, "endLine": 10, "endColumn": 5 })
        );
    }

    #[test]
    fn a_result_with_no_line_points_at_line_1() {
        let violation = Violation {
            path: "hud.gd".into(),
            ..Violation::default()
        };
        let location = &result_json(&violation, "")["locations"][0]["physicalLocation"];
        assert_eq!(location["region"], serde_json::json!({ "startLine": 1 }));
    }

    #[test]
    fn a_project_rule_describes_itself_with_its_message() {
        let violation = Violation {
            rule: "no-print".into(),
            message: "Use the logger".into(),
            origin: RuleOrigin::Project,
            ..Violation::default()
        };
        let rule = serde_json::to_value(descriptor(&violation)).unwrap();
        assert_eq!(rule["shortDescription"]["text"], "Use the logger");
        assert_eq!(rule["help"]["text"], "Use the logger");
        assert!(rule.get("helpUri").is_none(), "{rule}");
    }

    #[test]
    fn a_stale_entry_rule_says_how_to_fix_it() {
        let violation = Violation {
            summary: Some("s"),
            origin: RuleOrigin::Baseline,
            ..Violation::default()
        };
        let rule = serde_json::to_value(descriptor(&violation)).unwrap();
        assert_eq!(rule["help"]["text"], STALE_HELP);
        assert!(
            STALE_HELP.starts_with(super::super::STALE_FIX),
            "{STALE_HELP}"
        );
    }
}
