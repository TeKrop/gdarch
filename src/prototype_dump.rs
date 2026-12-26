//! PROTOTYPE for issue #34, never merged: writes the analyzed project as JSON
//! to the path in `GDARCH_DUMP`.
use serde_json::json;

use crate::baseline::Verdict;
use crate::model::{Confidence, Level, Project, Violation};

pub(crate) fn dump(project: &Project, violations: &[Violation], verdicts: &[Verdict]) {
    let Ok(path) = std::env::var("GDARCH_DUMP") else { return };
    let files: Vec<_> = project.files.iter().map(|f| json!({
        "path": f,
        "test": project.is_test(f),
        "loc": project.scripts.get(f).map(|s| s.comments.code_lines.len()),
    })).collect();
    let dependencies: Vec<_> = project.dependencies.iter().map(|d| json!([
        d.from, d.span.line, d.to, d.mechanism.as_str(), d.confidence == Confidence::Inferred
    ])).collect();
    let flows: Vec<_> = project.signal_flows.iter().map(|s| json!({
        "from": s.from, "signal": s.signal, "to": s.to, "place": s.place, "line": s.span.line, "relay": s.relay
    })).collect();
    let unresolved: Vec<_> = project.unresolved.iter().map(|u| json!({
        "from": u.from, "line": u.line, "mechanism": u.mechanism.as_str(), "target": u.target
    })).collect();
    let violations: Vec<_> = violations.iter().zip(verdicts).map(|(v, verdict)| json!({
        "rule": v.rule, "error": v.level == Level::Error, "path": v.path, "line": v.line(),
        "message": v.message, "members": v.members, "builtin": v.origin.is_built_in(),
        "baselined": *verdict == Verdict::Accepted,
        "related": v.related.iter().map(|r| json!([r.path, r.line, r.to, r.note])).collect::<Vec<_>>(),
    })).collect();
    let autoloads: Vec<_> = project.autoloads.iter().map(|a| json!([a.name, a.path])).collect();
    let all = json!({
        "godot": project.godot.to_string(), "main": project.reach.main_scene, "autoloads": autoloads,
        "buses": project.event_buses, "files": files, "deps": dependencies, "flows": flows,
        "unresolved": unresolved, "violations": violations,
        "tangles": project.tangles.all, "tanglesNoClassRef": project.tangles.without_class_refs,
    });
    #[expect(clippy::disallowed_methods, reason = "prototype")]
    std::fs::write(path, all.to_string()).expect("prototype dump");
}
