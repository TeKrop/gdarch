use super::{
    Builtin, Family, Fix, FixtureFile, Meta, Preset, Rule, Scope, Source, Strength, declare_rule,
};
use crate::model::{Level, MissingPath, Project, Violation};

declare_rule! {
    /// Flags a `res://` or `uid://` path that names no file or folder on
    /// disk, as happens when a file moves outside the Godot editor.
    ///
    /// The rule checks:
    ///
    /// - a complete `"res://..."` or `"uid://..."` string literal anywhere in
    ///   a `.gd` file, but not a string that `%` or `+` builds a path from;
    /// - every `ext_resource` in a `.tscn` or `.tres` file;
    /// - a complete `res://` or `uid://` string value in a `.tscn` or `.tres`
    ///   property, such as an `@export_file` value;
    /// - the main scene and the autoload paths in `project.godot`.
    ///
    /// Any file on disk counts, such as a `.png`, and so does a folder. A
    /// `uid://` counts when a scene's or resource's header, a `.uid` file or
    /// the `[remap]` section of an `.import` file gives it. An
    /// `ext_resource` with a known `uid` passes even when its `path` is
    /// stale, because Godot loads it by uid. One with an unknown `uid` fails
    /// even when its `path` is valid, because Godot then warns on every load,
    /// unless the path is a binary resource, as listed below.
    ///
    /// These pass without a report:
    ///
    /// - a path below a `.gdignore` folder or in a nested project, since the
    ///   file is on disk even though Godot's editor scan skips it;
    /// - a `res://..` path that climbs out of the project, which only a tool
    ///   script reads;
    /// - a string with a `%`, a format template such as
    ///   `res://icons/%s.png`, and a bare `uid://`, a prefix to test for;
    /// - an `ext_resource` with an unknown `uid` whose `path` is a file that
    ///   is no project file and has no `.uid` or `.import` file beside it,
    ///   such as a binary `.res`, `.mesh` or `.theme`, which keeps its uid in
    ///   a header gdarch doesn't read.
    ///
    /// A save or generation target that doesn't exist yet, such as
    /// `ResourceSaver.save(theme, "res://temp.tres")`, and a path to build
    /// output that is gitignored, such as `res://doc/_build/html`, are still
    /// flagged. Baseline them.
    ///
    /// ```gdscript
    /// preload("res://events.gd")           # passes, the file exists
    /// preload("res://sprites/player.png")  # flagged, no file there
    /// load("uid://cvd2m6m1bw3on")          # flagged, no file has that uid
    /// load("res://levels/%s.tscn" % name)  # passes, built with %
    /// load("res://Office.tscn")            # flagged, the file is office.tscn
    /// ```
    pub(crate) struct MissingResourcePath {}
    meta: Meta {
        id: "missing-resource-path",
        summary: "A `res://` or `uid://` path to a missing file",
        problem: "No file or folder has this path or uid, so loading it fails or warns. Often, a file was moved outside Godot. A file the game creates later is flagged too.",
        help: "Change it to the file's new path, or to its `uid://`",
        family: Family::Boundaries,
        scope: Scope::Line,
        presets: &[(Preset::Recommended, Level::Error), (Preset::Strict, Level::Error)],
        settings: &[],
        baseline: "One entry per path, keyed by the path as written: an `ext_resource`'s `uid` when it has one.",
        why: "Godot updates every reference to a file that moves in its FileSystem \
              dock, but not to one moved in a file manager or by `git mv`. The \
              reference then breaks only when Godot loads it, often in a scene \
              nobody opened since. Godot's docs say never to move assets from \
              outside the editor. Since Godot 4.4, a `uid://` reference survives \
              such a move, and a stale uid makes Godot fall back to the path with \
              a warning on every load.",
        diagram: None,
        examples: &[],
        fix: Fix {
            prose: "Do every move, rename and delete in Godot's \
                     [FileSystem dock](https://docs.godotengine.org/en/4.8/tutorials/scripting/filesystem.html), \
                     which updates the references to the file. When a file already moved \
                     outside the editor, point each reference at its new path, or at its \
                     `uid://`, which keeps working after the next move.\n\n\
                     Below, `player.png` moved from `sprites/` to `art/` in a file manager, \
                     and `player.gd` still preloads the old path. After the fix, it \
                     preloads the new one.",
            before: &[FixtureFile {
                path: "player.gd",
                text: include_str!("../../tests/fixtures/missing-resource-path-fix/before/player.gd"),
            }],
            after: &[FixtureFile {
                path: "player.gd",
                text: include_str!("../../tests/fixtures/missing-resource-path-fix/after/player.gd"),
            }],
        },
        since: "0.1.0",
        sources: &[
            Source {
                publisher: "Godot",
                title: "File system",
                url: "https://docs.godotengine.org/en/4.8/tutorials/scripting/filesystem.html",
                quote: "Never move assets from outside Godot, or dependencies will have to be fixed manually",
                strength: Strength::Verified,
                note: None,
            },
            Source {
                publisher: "Godot",
                title: "UID changes coming to Godot 4.4",
                url: "https://godotengine.org/article/uid-changes-coming-to-godot-4-4/",
                quote: "these paths will break if files are moved to a different location in the project",
                strength: Strength::Verified,
                note: Some("About paths written as `res://`, which a `uid://` replaces."),
            },
        ],
    }
}

impl Rule for MissingResourcePath {
    fn id(&self) -> &str {
        Self::META.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        out.extend(project.missing_paths.iter().map(|missing| Violation {
            rule: Self::META.id.into(),
            path: missing.from.clone(),
            span: Some(missing.span),
            message: message(project, missing),
            key: vec![(missing.from.clone(), missing.path.clone())],
            ..Violation::default()
        }));
    }
}

/// The violation message for `missing`. It names the project file that the
/// path matches when case is ignored, because an exported game reads its
/// files from a case-sensitive pack even where the editor ignores case.
fn message(project: &Project, missing: &MissingPath) -> String {
    let path = &missing.path;
    match case_twin(project, path) {
        Some(file) => {
            format!("`{path}` names no file or folder; `res://{file}` differs only in case")
        }
        None => format!("`{path}` names no file or folder"),
    }
}

/// The project file that the `res://` path `path` names when ASCII case is
/// ignored.
fn case_twin<'p>(project: &'p Project, path: &str) -> Option<&'p str> {
    let written = path.strip_prefix("res://")?;
    let mut files = project.files.iter().map(String::as_str);
    files.find(|file| file.eq_ignore_ascii_case(written))
}
