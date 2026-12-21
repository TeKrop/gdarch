use std::collections::BTreeSet;

use super::glob::Glob;
use super::{
    Builtin, Family, Fix, FixtureFile, Meta, Note, Preset, Rule, Scope, Setting, Source, Strength,
    declare_rule,
};
use crate::model::{Level, Project, Uses, Violation};

declare_rule! {
    /// Flags a project file that nothing reaches from a root. A file that no
    /// root reaches never runs, but the team still reads it, keeps it working
    /// and finds it in searches.
    ///
    /// The roots are the files Godot loads with no project file using them:
    /// the main scene, the autoloads, every `res://` or `uid://` path that
    /// `project.godot` or an `.import` file writes, `default_bus_layout.tres`
    /// when no setting names the bus layout, and every file under `addons/`,
    /// where Godot finds editor plugins. The files that `entries` matches and
    /// the ones that the top-level `test-files` lists are roots too, so a file
    /// that only a test uses passes. From the roots, gdarch follows every dependency, the scene
    /// factory's included, every `ext_resource` of a scene or resource, and
    /// every `res://` or `uid://` path a file writes, such as the argument of
    /// `change_scene_to_file()` or an `@export_file` value. A group of files
    /// that use only each other is flagged, file by file.
    ///
    /// A path that a script builds at run time, as in `load(folder + name)`,
    /// reaches nothing, and the summary counts it as unresolved. List the
    /// files it loads in `entries`, along with scripts you run by hand, such
    /// as an `EditorScript` or a script for `godot --script`. The rule passes
    /// when the main scene names no project file and `entries` is empty, as
    /// in an addon project.
    ///
    /// For example, `old_menu.gd`, which no scene attaches and no file loads,
    /// is flagged. `level.tscn`, which `main.gd` opens with
    /// `change_scene_to_file("res://level.tscn")`, passes.
    pub(crate) struct UnusedFile {
        #[serde(default)]
        #[cfg_attr(test, schemars(with = "Vec<String>", extend("default" = [])))]
        entries: Vec<Glob>,
    }
    meta: Meta {
        id: "unused-file",
        summary: "A file that no root reaches",
        help: "Delete the file, or add the place that loads it to `entries`",
        family: Family::Coupling,
        scope: Scope::File,
        presets: &[(Preset::Strict, Level::Warn)],
        settings: &[Setting {
            name: "entries",
            default: "[]",
            doc: "Project-relative globs of more roots, in the gitignore syntax of the \
                  top-level `exclude`, anchored at the project root. A directory stands \
                  for every file below it. A glob that matches no project file is a \
                  config error.",
            fields: &[],
        }],
        baseline: "One entry keyed by the rule ID, at the file.",
        why: "Godot keeps and exports every file in the project, used or not. Its \
              Orphan Resource Explorer lists a file only when no other file depends on \
              it, so two dead files that use each other never show up. Knip, which finds \
              unused files in JavaScript projects, starts from entry files instead and \
              calls a file unused when no entry reaches it. gdarch does the same from \
              Godot's roots. A path built at run time reaches nothing, so the rule sits \
              in `strict` at `warn`.",
        diagram: None,
        examples: &[],
        fix: Fix {
            prose: "Check that no code builds the file's path at run time, then delete the \
                     file. If something loads it in a way gdarch can't follow, such as \
                     `load(folder + name)`, a script you run by hand, add \
                     the file or its folder to `entries`. List the files a test runner loads \
                     in the top-level `test-files`.\n\n\
                     Below, `old_menu.gd` is a menu script that no scene attaches any more. \
                     After the fix, it is gone, and `main.gd` still opens the level.",
            before: &[FixtureFile {
                path: "old_menu.gd",
                text: include_str!("../../tests/fixtures/unused-file-fix/before/old_menu.gd"),
            }],
            after: &[FixtureFile {
                path: "main.gd",
                text: include_str!("../../tests/fixtures/unused-file-fix/after/main.gd"),
            }],
        },
        since: "0.2.1",
        sources: &[
            Source {
                publisher: "Knip",
                title: "How Knip works",
                url: "https://knip.dev/explanations/how-knip-works",
                quote: "a file is unused when no entry reaches it",
                strength: Strength::Verified,
                note: Some("About JavaScript and TypeScript projects, not Godot. gdarch's \
                            roots stand for Knip's entry files."),
            },
            Source {
                publisher: "Godot",
                title: "Source of the Orphan Resource Explorer",
                url: "https://github.com/godotengine/godot/blob/4.8-stable/editor/file_system/dependency_editor.cpp#L1140-L1152",
                quote: "The explorer lists every file whose path no file's dependencies hold.",
                strength: Strength::Loose,
                note: Some("It checks incoming references only and has no roots, so it \
                            misses files that use only each other. At 4.7-stable the \
                            same code is at lines 1119-1131."),
            },
        ],
    }
}

impl UnusedFile {
    /// Whether an `entries` glob matches the project file `file`.
    fn is_entry(&self, file: &str) -> bool {
        self.entries.iter().any(|glob| glob.matches(file))
    }
}

/// The files that `starts` and the files they use, through `uses`, reach,
/// `starts` included.
fn reached<'p>(starts: impl Iterator<Item = &'p str>, uses: &'p Uses) -> BTreeSet<&'p str> {
    let mut stack: Vec<&str> = starts.collect();
    let mut reached = BTreeSet::new();
    while let Some(file) = stack.pop() {
        if reached.insert(file) {
            let used = uses.get(file).into_iter().flatten();
            stack.extend(used.map(String::as_str));
        }
    }
    reached
}

impl Rule for UnusedFile {
    fn id(&self) -> &str {
        Self::META.id
    }

    fn review(&self, project: &Project) -> Result<Vec<Note>, Note> {
        match self
            .entries
            .iter()
            .find(|glob| glob.matches_no_file(project))
        {
            Some(glob) => Err(glob.note(format!("entry `{}` matches no project file", glob.text))),
            None => Ok(Vec::new()),
        }
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        // With no main scene and no entries, every file but the autoloads
        // would be flagged: an addon project has no game to reach them, and
        // its tests reach only what they check.
        if project.reach.main_scene.is_none() && self.entries.is_empty() {
            return;
        }
        let entries = project.files.iter().filter(|file| self.is_entry(file));
        let entries = entries.chain(&project.test_files);
        let starts = project
            .reach
            .roots
            .iter()
            .chain(entries)
            .map(String::as_str);
        let reached = reached(starts, &project.reach.uses);
        let unused = project
            .files
            .iter()
            .filter(|file| !reached.contains(file.as_str()));
        out.extend(unused.map(|file| Violation {
            rule: Self::META.id.into(),
            path: file.clone(),
            message: "no root reaches this file".to_string(),
            key: vec![(file.clone(), Self::META.id.to_string())],
            ..Violation::default()
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::GodotVersion;
    use crate::in_memory::check;

    #[test]
    fn an_entry_that_matches_no_project_file_is_a_config_error() {
        let text = r#"entries = ["tools", "tolls"]"#;
        let rule: UnusedFile = toml::from_str(text).unwrap();
        let project = crate::in_memory::project(&["tools/bake.gd"]);
        let note = rule.review(&project).unwrap_err();
        assert_eq!(note.message, "entry `tolls` matches no project file");
        let at = text.find("\"tolls\"").unwrap();
        assert_eq!(note.span, Some(at..at + "\"tolls\"".len()));
    }

    #[test]
    fn a_test_file_is_a_root() {
        let files = [
            (
                "project.godot",
                "[application]\nrun/main_scene=\"res://main.tscn\"\n",
            ),
            (
                "main.tscn",
                "[gd_scene format=3]\n\n[node name=\"Main\" type=\"Node\"]\n",
            ),
            ("dead.gd", ""),
            (
                "tests/a.gd",
                "const Helper = preload(\"res://helper.gd\")\n",
            ),
            ("helper.gd", ""),
        ];
        let config = "test-files = [\"tests\"]\n[rules]\nunused-file = \"warn\"\n";
        let checked = check(GodotVersion::V4_7, &files, config).expect("valid config");
        let unused = checked.violations.iter();
        let unused = unused.filter(|v| v.rule == UnusedFile::META.id);
        let paths: Vec<&str> = unused.map(|v| v.path.as_str()).collect();
        assert_eq!(paths, ["dead.gd"]);
    }

    #[test]
    fn test_files_alone_flag_nothing_without_a_main_scene() {
        let files = [("addon.gd", ""), ("tests/a.gd", "")];
        let config = "test-files = [\"tests\"]\n[rules]\nunused-file = \"warn\"\n";
        let checked = check(GodotVersion::V4_7, &files, config).expect("valid config");
        assert!(checked.violations.is_empty(), "{:?}", checked.violations);
    }
}
