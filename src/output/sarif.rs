//! `sarif`: one SARIF 2.1.0 log, the format GitHub code scanning reads.
//! Baselined violations stay out, as in the text formats. Like `json`, it
//! holds no run time, so a run prints the same bytes every time.
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt::{self, Write as _};

use serde::Serialize;

use super::style::PLAIN;
use super::{STALE_ENTRY_FIX, docs_url, note};
use crate::Outcome;
use crate::model::{MemberKind, RuleOrigin, Violation};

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

/// The one run: the tool, its results, and how it counts columns.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Run<'a> {
    tool: Tool<'a>,
    results: Vec<SarifResult<'a>>,
    /// gdarch counts columns in characters, where SARIF defaults to UTF-16 code units.
    column_kind: &'static str,
}

/// The tool that made the run.
#[derive(Serialize)]
struct Tool<'a> {
    driver: Driver<'a>,
}

/// gdarch itself, with every rule a result names.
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

/// A message or description, borrowed or built for the log.
#[derive(Serialize)]
struct Text<'a> {
    text: Cow<'a, str>,
}

/// One violation or stale entry.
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

/// Where a result or one of its related entries points.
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

/// A file and a region in it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PhysicalLocation {
    artifact_location: ArtifactLocation,
    region: Region,
}

/// A file, as a URI relative to the cwd.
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
    let index: BTreeMap<&str, usize> = by_rule.keys().copied().zip(0..).collect();
    let results = found
        .iter()
        .map(|violation| result(violation, index[violation.rule.as_ref()], from_cwd))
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

/// What the `stale-baseline-entry` title flags, its rule's description.
const STALE_SUMMARY: &str = "A baseline entry that matches no violation or allows more than found";

/// The rule of `violation`. A project rule has no summary or help, so its
/// texts fall back to the message its `[[forbid]]` table sets for every
/// violation. A stale entry's texts say what it flags and how to fix it.
fn descriptor(violation: &Violation) -> Descriptor<'_> {
    let (summary, help) = match violation.origin {
        RuleOrigin::BuiltIn(info) => (info.summary, info.help),
        RuleOrigin::Baseline => (STALE_SUMMARY, STALE_ENTRY_FIX),
        RuleOrigin::Project => (violation.message.as_str(), violation.message.as_str()),
    };
    Descriptor {
        id: &violation.rule,
        short_description: Text {
            text: summary.into(),
        },
        full_description: Text {
            text: summary.into(),
        },
        help: Text { text: help.into() },
        help_uri: docs_url(violation),
    }
}

/// The result of `violation`, which `rule_index` points into the driver's
/// rules with. Each related entry carries its text, its paths shown from the cwd.
fn result<'a>(violation: &'a Violation, rule_index: usize, from_cwd: &str) -> SarifResult<'a> {
    let related_locations = violation
        .related
        .iter()
        .zip(1..)
        .map(|(related, id)| Location {
            id: Some(id),
            physical: physical(from_cwd, &related.path, line(related.line)),
            message: Some(Text {
                text: note(related, from_cwd, PLAIN).into(),
            }),
        })
        .collect();
    SarifResult {
        rule_id: &violation.rule,
        rule_index,
        level: violation.level.label(),
        message: Text {
            text: violation.message.as_str().into(),
        },
        locations: [Location {
            id: None,
            physical: primary(violation, from_cwd),
            message: None,
        }],
        related_locations,
    }
}

/// Where the result of `violation` points. A folder group is no file
/// GitHub can show, so a `folder-cycle` result points at its first related
/// entry's file and line. It keeps its folder when it has none. One with no
/// line points at line 1, since GitHub requires a start line.
fn primary(violation: &Violation, from_cwd: &str) -> PhysicalLocation {
    match (
        violation.member_kind,
        violation.related.first(),
        violation.span,
    ) {
        (MemberKind::FolderGroup, Some(related), _) => {
            physical(from_cwd, &related.path, line(related.line))
        }
        (_, _, Some(span)) => {
            let region = Region {
                start_line: span.line,
                start_column: Some(span.column),
                end_line: Some(span.end_line),
                end_column: Some(span.end_column),
            };
            physical(from_cwd, &violation.path, region)
        }
        (_, _, None) => physical(from_cwd, &violation.path, line(1)),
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
/// An absolute path, as when the cwd shares no prefix with the root, gets a
/// `file:` URI instead.
fn physical(from_cwd: &str, path: &str, region: Region) -> PhysicalLocation {
    let path = format!("{from_cwd}{path}");
    PhysicalLocation {
        artifact_location: ArtifactLocation {
            uri: file_uri(&path).unwrap_or_else(|| uri(&path)),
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

/// `path` as an absolute `file:` URI, or `None` when `path` is relative.
/// A Windows path has its backslashes turned to `/` and loses a verbatim `\\?\`
/// prefix, the form a canonical root takes. A drive keeps its colon, and a
/// UNC share's server becomes the URI's host.
fn file_uri(path: &str) -> Option<String> {
    if path.starts_with('/') {
        return Some(format!("file://{}", uri(path)));
    }
    let slashed = path.replace('\\', "/");
    let path = slashed.strip_prefix("//?/UNC/").map_or_else(
        || slashed.strip_prefix("//?/").unwrap_or(&slashed).to_owned(),
        |share| format!("//{share}"),
    );
    if path.starts_with("//") {
        return Some(format!("file:{}", uri(&path)));
    }
    match path.as_bytes() {
        [drive, b':', b'/', ..] if drive.is_ascii_alphabetic() => {
            Some(format!("file:///{}{}", &path[..2], uri(&path[2..])))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Related, Span};

    /// The JSON of `violation`'s result, its path shown from `from_cwd`.
    fn result_json(violation: &Violation, from_cwd: &str) -> serde_json::Value {
        serde_json::to_value(result(violation, 0, from_cwd)).unwrap()
    }

    #[test]
    fn a_uri_percent_encodes_all_but_unreserved_bytes_and_slashes() {
        assert_eq!(uri("../a b/é%.gd"), "../a%20b/%C3%A9%25.gd");
    }

    #[test]
    fn a_relative_path_gets_no_file_uri() {
        assert_eq!(file_uri("../game/hud.gd"), None);
    }

    #[test]
    fn a_unix_absolute_path_gets_a_file_uri() {
        assert_eq!(
            file_uri("/home/me/my game/hud.gd").as_deref(),
            Some("file:///home/me/my%20game/hud.gd")
        );
    }

    #[test]
    fn a_windows_drive_path_gets_a_file_uri_with_its_colon() {
        let want = Some("file:///C:/my%20proj/hud.gd");
        assert_eq!(file_uri(r"C:\my proj\hud.gd").as_deref(), want);
        assert_eq!(file_uri(r"\\?\C:\my proj\hud.gd").as_deref(), want);
    }

    #[test]
    fn a_windows_share_path_gets_its_server_as_host() {
        let want = Some("file://server/share/hud.gd");
        assert_eq!(file_uri(r"\\server\share\hud.gd").as_deref(), want);
        assert_eq!(file_uri(r"\\?\UNC\server\share\hud.gd").as_deref(), want);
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
    fn a_stale_entry_rule_says_what_it_flags_and_how_to_fix_it() {
        let violation = Violation {
            origin: RuleOrigin::Baseline,
            ..Violation::default()
        };
        let rule = serde_json::to_value(descriptor(&violation)).unwrap();
        assert_eq!(
            rule["help"]["text"],
            "Run gdarch baseline to drop or lower the entry"
        );
        assert_eq!(
            rule["shortDescription"]["text"],
            "A baseline entry that matches no violation or allows more than found"
        );
    }

    #[test]
    fn a_folder_group_result_points_at_its_first_related_file() {
        let violation = Violation {
            path: "game".into(),
            member_kind: MemberKind::FolderGroup,
            related: vec![Related {
                path: "game/board.gd".into(),
                line: 3,
                to: Some("ui/hud.gd".into()),
                note: "preload".into(),
            }],
            ..Violation::default()
        };
        let result = result_json(&violation, "p/");
        let location = &result["locations"][0]["physicalLocation"];
        assert_eq!(location["artifactLocation"]["uri"], "p/game/board.gd");
        assert_eq!(location["region"], serde_json::json!({ "startLine": 3 }));
        let related = &result["relatedLocations"][0]["physicalLocation"];
        assert_eq!(related["artifactLocation"]["uri"], "p/game/board.gd");
    }
}
