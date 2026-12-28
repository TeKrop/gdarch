//! The grammar of a `class` entry of `[[forbid]]`, and how a written name
//! is told to be a class (SPEC.md §6.1, §6.2).
use std::collections::{BTreeSet, HashMap, HashSet};

use crate::engine::GodotVersion;
use crate::model::{
    Declaration, DeclarationKind, Dependency, Mechanism, Project, ScriptFacts, Span, WrittenName,
    class_path, is_name_char,
};
use crate::rules::entries::glob;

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
        self.segments.len() == class.split('.').count()
            && self
                .segments
                .iter()
                .zip(class.split('.'))
                .all(|(segment, name)| glob(segment, name))
    }

    /// Whether the entry holds a `*`.
    pub(super) fn is_glob(&self) -> bool {
        self.segments.iter().any(|segment| segment.contains('*'))
    }
}

/// The class names code can write: the engine classes of one Godot version,
/// the classes `extension-classes` lists, each `class_name` of the project
/// with `GameLog.Entry` for its inner classes and enums, and the shorter
/// names (`Entry`, `Kind`) that count only in the file that declares them
/// and in its subclasses (SPEC.md §6.1).
#[derive(Debug)]
pub(super) struct Classes {
    godot: GodotVersion,
    /// The names any file can write.
    global: HashSet<String>,
    /// The short names each script writes for the inner classes and enums
    /// of its own and of every script it extends, by script path.
    local: HashMap<String, HashSet<String>>,
}

impl Classes {
    /// The class names of `project`, as it is checked, and the listed
    /// `extension_classes`.
    pub(super) fn of(project: &Project, extension_classes: &BTreeSet<String>) -> Self {
        let mut global: HashSet<String> = extension_classes.iter().cloned().collect();
        let mut own = HashMap::new();
        for (path, script) in &project.scripts {
            own.insert(path.as_str(), add_script_classes(script, &mut global));
        }
        let bases = bases(&project.dependencies);
        let local = own
            .keys()
            .map(|&path| (path.to_string(), short_names(path, &own, &bases)))
            .collect();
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
        let text = written.text.as_str();
        let dots = text.match_indices('.').map(|(at, _)| at);
        let mut ends = [text.len()].into_iter().chain(dots.rev());
        let end = ends.find(|&end| self.is_class(local, &text[..end]))?;
        let class = &text[..end];
        let index = class.matches('.').count();
        let (first, last) = (written.spans.first()?, written.spans.get(index)?);
        let span = Span {
            end_line: last.end_line,
            end_column: last.end_column,
            ..*first
        };
        Some((class, span))
    }

    /// Whether `name` is a class name in a file whose short names are
    /// `local`: a global name, a short one, or an engine class.
    fn is_class(&self, local: Option<&HashSet<String>>, name: &str) -> bool {
        self.global.contains(name)
            || local.is_some_and(|local| local.contains(name))
            // Only a first name can be an engine class: the engine has no inner classes.
            || (!name.contains('.') && self.godot.is_class(name))
    }
}

/// Adds to `global` the `class_name` of `script`, and `GameLog.Entry` for
/// each of its inner classes and enums. Returns the short names the file
/// writes for them, which count only inside it and its subclasses: the
/// path from the file's top (`Entry`, `Outer.Inner`) and every dotted
/// suffix of it (`Inner`).
fn add_script_classes(script: &ScriptFacts, global: &mut HashSet<String>) -> HashSet<String> {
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

/// The project scripts each script extends, by script path.
// shortcut: a dependency doesn't record which class wrote the `extends`, so an
// inner class's `extends GameLog` makes `Entry` count in its whole file.
// Upgrade if a corpus shows a false positive.
fn bases(dependencies: &[Dependency]) -> HashMap<&str, Vec<&str>> {
    let mut bases: HashMap<&str, Vec<&str>> = HashMap::new();
    let extends = dependencies
        .iter()
        .filter(|dependency| dependency.mechanism == Mechanism::Extends);
    for dependency in extends {
        let to = dependency.to.as_str();
        bases.entry(dependency.from.as_str()).or_default().push(to);
    }
    bases
}

/// The short names the script at `path` writes: those of its own, in `own`,
/// and those of every script it extends through `bases`, transitively.
fn short_names(
    path: &str,
    own: &HashMap<&str, HashSet<String>>,
    bases: &HashMap<&str, Vec<&str>>,
) -> HashSet<String> {
    let mut seen = HashSet::from([path]);
    let mut todo = vec![path];
    let mut names = HashSet::new();
    while let Some(script) = todo.pop() {
        names.extend(own.get(script).into_iter().flatten().cloned());
        let next = bases.get(script).into_iter().flatten().copied();
        // `seen` stops an `extends` cycle.
        todo.extend(next.filter(|base| seen.insert(base)));
    }
    names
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
            // A short name counts only in its file and its subclasses.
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
