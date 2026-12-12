//! The grammar of a `class` entry of `[[forbid]]`, and how a written name
//! is told to be a class (SPEC.md §6.1, §6.2).
use std::collections::{HashMap, HashSet};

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
/// each `class_name` of the project with `GameLog.Entry` for its inner
/// classes and enums, and the shorter names (`Entry`, `Kind`) that count
/// only in the file that declares them (SPEC.md §6.1).
pub(super) struct Classes {
    godot: GodotVersion,
    /// The names any file can write.
    global: HashSet<String>,
    /// The short names each script writes for its own inner classes and
    /// enums, by script path.
    local: HashMap<String, HashSet<String>>,
}

impl Classes {
    /// The class names of `project`, as it is checked.
    pub(super) fn of(project: &Project) -> Self {
        let mut global = HashSet::new();
        let mut local = HashMap::new();
        for (path, script) in &project.scripts {
            let short = add_script_classes(script, &mut global);
            local.insert(path.clone(), short);
        }
        Self {
            godot: project.godot,
            global,
            local,
        }
    }

    /// Each project name: the global ones, then every file's short names.
    fn project_names(&self) -> impl Iterator<Item = &str> {
        let local = self.local.values().flatten();
        self.global.iter().chain(local).map(String::as_str)
    }

    /// Whether `entry` names or matches a class name some file can write.
    pub(super) fn any_matches(&self, entry: &ClassEntry) -> bool {
        let mut engine = self.godot.classes().iter().copied();
        self.project_names().any(|name| entry.matches(name))
            || engine.any(|name| entry.matches(name))
    }

    /// The class `written` names in the script at `file`, and where: the
    /// longest leading part of it that is a class name there. `GameLog.Kind`
    /// in `GameLog.Kind.MOVE`. `None` when it starts with no class name.
    pub(super) fn class_in<'w>(
        &self,
        file: &str,
        written: &'w WrittenName,
    ) -> Option<(&'w str, Span)> {
        let local = self.local.get(file);
        let ends = written.text.match_indices('.').map(|(at, _)| at);
        let ends = ends.chain([written.text.len()]);
        let prefixes: Vec<&str> = ends.map(|end| &written.text[..end]).collect();
        let is_project = |prefix: &str| {
            self.global.contains(prefix) || local.is_some_and(|local| local.contains(prefix))
        };
        // Only the first name can be an engine class: the engine has no inner classes.
        let (index, class) = prefixes.iter().enumerate().rev().find(|&(index, prefix)| {
            is_project(prefix) || (index == 0 && self.godot.is_class(prefix))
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

/// Adds to `global` the `class_name` of `script`, and `GameLog.Entry` for
/// each of its inner classes and enums. Returns the short names the file
/// writes for them, which count only inside it: the path from the file's
/// top (`Entry`, `Outer.Inner`) and every dotted suffix of it (`Inner`).
fn add_script_classes(script: &Script, global: &mut HashSet<String>) -> HashSet<String> {
    let declarations = script.declarations.iter();
    let class_name = declarations
        .clone()
        .find(|declaration| declaration.kind == DeclarationKind::ClassName)
        .map(|declaration| declaration.name.as_str());
    global.extend(class_name.map(str::to_string));
    let mut short = HashSet::new();
    for declaration in declarations.filter(|declaration| is_inner_class(declaration)) {
        let path = class_path(declaration.class.as_deref(), &declaration.name);
        global.extend(class_name.map(|class_name| format!("{class_name}.{path}")));
        let starts = path.match_indices('.').map(|(at, _)| at + 1);
        short.extend(starts.map(|start| path[start..].to_string()));
        short.insert(path);
    }
    short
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

    /// A set of the names `names`.
    fn set(names: &[&str]) -> HashSet<String> {
        names.iter().copied().map(str::to_string).collect()
    }

    #[test]
    fn the_longest_leading_class_name_is_the_class() {
        let classes = Classes {
            godot: GodotVersion::V4_8,
            global: set(&["GameLog", "GameLog.Kind", "GameLog.Entry"]),
            local: HashMap::from([
                ("game_log.gd".to_string(), set(&["Kind", "Entry"])),
                ("other.gd".to_string(), HashSet::new()),
            ]),
        };
        let cases = [
            (
                "game_log.gd",
                "GameLog.Kind.MOVE",
                Some(("GameLog.Kind", 13)),
            ),
            ("other.gd", "GameLog.Kind.MOVE", Some(("GameLog.Kind", 13))),
            ("game_log.gd", "GameLog.new", Some(("GameLog", 8))),
            ("game_log.gd", "Entry", Some(("Entry", 6))),
            ("game_log.gd", "Kind.MOVE", Some(("Kind", 5))),
            // A short name counts only in the file that declares it.
            ("other.gd", "Kind.MOVE", None),
            ("other.gd", "Entry", None),
            (
                "other.gd",
                "Node.ProcessMode.PROCESS_MODE_ALWAYS",
                Some(("Node", 5)),
            ),
            ("other.gd", "position.x", None),
            ("other.gd", "x.Timer", None),
        ];
        for (file, text, want) in cases {
            let name = written(text);
            let got = classes
                .class_in(file, &name)
                .map(|(class, span)| (class, span.end_column));
            assert_eq!(got, want, "{text} in {file}");
        }
    }
}
