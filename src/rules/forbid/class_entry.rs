//! The grammar of a `class` entry of `[[forbid]]`, and how a written name
//! is told to be a class (SPEC.md §6.1, §6.2).
use std::collections::HashSet;

use super::call_entry::glob;
use crate::engine::GodotVersion;
use crate::model::{
    Declaration, DeclarationKind, Project, Script, Span, WrittenName, class_path, is_name_char,
};

/// One `class` entry: a dotted class name, each segment a glob.
#[derive(Debug)]
pub(super) struct ClassEntry {
    segments: Vec<String>,
}

impl ClassEntry {
    /// The `class` entry `text`, or why it isn't one.
    pub(super) fn parse(text: &str) -> Result<Self, String> {
        if text.starts_with("*.") {
            return Err(
                "starts with `*.`, which a class name never does: glob inside a segment, \
                 as `GameLog.*`"
                    .to_string(),
            );
        }
        if text.contains("()") {
            return Err("holds `()`, write the class name alone".to_string());
        }
        let segments: Vec<&str> = text.split('.').collect();
        if segments.contains(&"") {
            return Err("has an empty segment".to_string());
        }
        if let Some(bad) = text
            .chars()
            .find(|&c| !(c == '*' || c == '.' || is_name_char(c)))
        {
            return Err(format!("holds `{bad}`, which no class name holds"));
        }
        Ok(Self {
            segments: segments.into_iter().map(str::to_string).collect(),
        })
    }

    /// Whether the entry matches the class name `class`, segment by segment.
    pub(super) fn matches(&self, class: &str) -> bool {
        let mut names = class.split('.');
        let all = self
            .segments
            .iter()
            .all(|segment| names.next().is_some_and(|name| glob(segment, name)));
        all && names.next().is_none()
    }

    /// Whether the entry holds a `*`.
    pub(super) fn is_glob(&self) -> bool {
        self.segments.iter().any(|segment| segment.contains('*'))
    }
}

/// The class names code can write: the engine classes of one Godot version,
/// and each `class_name`, inner class and enum of the project, with every
/// shorter name the declaring file writes for it (`Entry`, `Kind`).
pub(super) struct Classes {
    godot: GodotVersion,
    project: HashSet<String>,
}

impl Classes {
    /// The class names of `project`, as it is checked.
    pub(super) fn of(project: &Project) -> Self {
        let mut names = HashSet::new();
        for script in project.scripts.values() {
            add_script_classes(script, &mut names);
        }
        Self {
            godot: project.godot,
            project: names,
        }
    }

    /// Whether `name` is a class name code can write.
    pub(super) fn contains(&self, name: &str) -> bool {
        self.project.contains(name) || self.godot.is_class(name)
    }

    /// Whether `entry` names or matches a class name code can write.
    pub(super) fn any_matches(&self, entry: &ClassEntry) -> bool {
        let mut project = self.project.iter().map(String::as_str);
        let mut engine = self.godot.classes().iter().copied();
        project.any(|name| entry.matches(name)) || engine.any(|name| entry.matches(name))
    }

    /// The class `written` names, and where: the longest leading part of
    /// it that is a class name. `GameLog.Kind` in `GameLog.Kind.MOVE`.
    /// `None` when it starts with no class name.
    pub(super) fn class_in<'w>(&self, written: &'w WrittenName) -> Option<(&'w str, Span)> {
        let ends = written.text.match_indices('.').map(|(at, _)| at);
        let ends = ends.chain([written.text.len()]);
        let prefixes: Vec<&str> = ends.map(|end| &written.text[..end]).collect();
        // Only the first name can be an engine class: the engine has no inner classes.
        let (index, class) = prefixes.iter().enumerate().rev().find(|&(index, prefix)| {
            self.project.contains(*prefix) || (index == 0 && self.godot.is_class(prefix))
        })?;
        let (first, last) = (written.spans[0], written.spans[index]);
        let span = Span {
            end_line: last.end_line,
            end_column: last.end_column,
            ..first
        };
        Some((class, span))
    }
}

/// Adds to `names` the `class_name` of `script`, and each of its inner
/// classes and enums under every name code can write for it: `GameLog.Entry`
/// through the `class_name`, and `Entry` inside the file.
fn add_script_classes(script: &Script, names: &mut HashSet<String>) {
    let declarations = script.declarations.iter();
    let class_name = declarations
        .clone()
        .find(|declaration| declaration.kind == DeclarationKind::ClassName)
        .map(|declaration| declaration.name.as_str());
    names.extend(class_name.map(str::to_string));
    for declaration in declarations.filter(|declaration| is_inner_class(declaration)) {
        let path = class_path(declaration.class.as_deref(), &declaration.name);
        names.extend(class_name.map(|class_name| format!("{class_name}.{path}")));
        let starts = path.match_indices('.').map(|(at, _)| at + 1);
        names.extend(starts.map(|start| path[start..].to_string()));
        names.insert(path);
    }
}

/// Whether `declaration` declares an inner class or an enum.
const fn is_inner_class(declaration: &Declaration) -> bool {
    matches!(
        declaration.kind,
        DeclarationKind::Class | DeclarationKind::Enum
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_class_entry_rejects_what_6_2_lists() {
        let cases = [
            ("GameLog..Entry", "has an empty segment"),
            (".Timer", "has an empty segment"),
            ("Timer.", "has an empty segment"),
            ("Ti-mer", "holds `-`, which no class name holds"),
            ("Timer()", "holds `()`, write the class name alone"),
            ("Timer.new()", "holds `()`, write the class name alone"),
        ];
        for (text, want) in cases {
            assert_eq!(ClassEntry::parse(text).unwrap_err(), want, "{text}");
        }
        assert!(
            ClassEntry::parse("*.Timer")
                .unwrap_err()
                .starts_with("starts with `*.`")
        );
    }

    #[test]
    fn a_class_entry_globs_each_segment_and_counts_them() {
        let cases = [
            ("Timer", "Timer", true),
            ("Timer", "Timers", false),
            ("*Server2D", "PhysicsServer2D", true),
            ("GameLog.*", "GameLog.Entry", true),
            ("GameLog.*", "GameLog", false),
            ("*Spell", "Fire.WardSpell", false),
            ("GameLog", "GameLog.Entry", false),
        ];
        for (entry, class, want) in cases {
            let entry_parsed = ClassEntry::parse(entry).unwrap();
            assert_eq!(entry_parsed.matches(class), want, "{entry} on {class}");
        }
    }

    /// A [`WrittenName`] of `text` on line 1, each name one column apart.
    fn written(text: &str) -> WrittenName {
        let mut column = 1;
        let spans = text.split('.').map(|name| {
            let span = Span {
                line: 1,
                column,
                end_line: 1,
                end_column: column + name.len(),
            };
            column += name.len() + 1;
            span
        });
        WrittenName {
            text: text.to_string(),
            spans: spans.collect(),
        }
    }

    #[test]
    fn the_longest_leading_class_name_is_the_class() {
        let classes = Classes {
            godot: GodotVersion::V4_8,
            project: ["GameLog", "GameLog.Kind", "GameLog.Entry", "Kind", "Entry"]
                .map(str::to_string)
                .into(),
        };
        let cases = [
            ("GameLog.Kind.MOVE", Some(("GameLog.Kind", 13))),
            ("GameLog.new", Some(("GameLog", 8))),
            ("Entry", Some(("Entry", 6))),
            ("Node.ProcessMode.PROCESS_MODE_ALWAYS", Some(("Node", 5))),
            ("position.x", None),
            ("x.Timer", None),
        ];
        for (text, want) in cases {
            let name = written(text);
            let got = classes
                .class_in(&name)
                .map(|(class, span)| (class, span.end_column));
            assert_eq!(got, want, "{text}");
        }
    }
}
