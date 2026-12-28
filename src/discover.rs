//! Finds the project root and reads every project file once.
#![expect(
    clippy::disallowed_methods,
    reason = "discover reads the project files"
)]

use std::collections::BTreeSet;
use std::io;
use std::path::{Component, Path, PathBuf};

use ignore::Match;
use ignore::gitignore::Gitignore;
use rayon::prelude::*;

use crate::model::{Error, FileKind, OnDisk, PathProblem, ProjectSettings, SourceFile};

/// The folder holding `project.godot`, searched upward from `root` and each
/// focus path. Every path must exist and belong to the same project.
pub(crate) fn find_root(root: &Path, focus: &[PathBuf]) -> Result<PathBuf, Error> {
    let mut found_root: Option<PathBuf> = None;
    for path in std::iter::once(root).chain(focus.iter().map(PathBuf::as_path)) {
        let path_error = |problem: PathProblem| Error::Path {
            path: path.to_path_buf(),
            problem,
        };
        if !path.exists() {
            return Err(path_error(PathProblem::Missing));
        }
        let absolute = canonical(path)?;
        let found = absolute
            .ancestors()
            .find(|folder| folder.join("project.godot").is_file())
            // The absolute path, so the error names the folders it searched.
            .ok_or_else(|| Error::Path {
                path: shown(&absolute),
                problem: PathProblem::NoProject,
            })?;
        match &found_root {
            Some(first) if first != found => {
                return Err(path_error(PathProblem::OtherProject {
                    first: root.to_path_buf(),
                }));
            }
            Some(_) => {}
            None => found_root = Some(found.to_path_buf()),
        }
    }
    // The loop always runs for `root`, so this only fails if that changes.
    found_root.ok_or_else(|| Error::Path {
        path: root.to_path_buf(),
        problem: PathProblem::NoProject,
    })
}

/// The project path of `path`, which must exist inside `root`: relative to
/// `root` and joined with `/`, empty for `root` itself.
pub(crate) fn project_path(root: &Path, path: &Path) -> Result<String, Error> {
    Ok(relative(root, &canonical(path)?))
}

/// The absolute `path` with every link resolved.
fn canonical(path: &Path) -> Result<PathBuf, Error> {
    path.canonicalize().map_err(|source| Error::Io {
        path: path.to_path_buf(),
        source,
    })
}

/// `path` without the `\\?\` prefix `canonicalize` adds on Windows, for a
/// message the user reads.
// shortcut: leaves a `\\?\UNC\` network path as it is; strip it to `\\` if users hit one.
pub(crate) fn shown(path: &Path) -> PathBuf {
    let stripped = path.to_str().and_then(|text| text.strip_prefix(r"\\?\"));
    stripped.map_or_else(|| path.to_path_buf(), PathBuf::from)
}

/// The bytes of `root`'s `project.godot`.
pub(crate) fn project_godot(root: &Path) -> Result<Vec<u8>, Error> {
    let path = root.join("project.godot");
    std::fs::read(&path).map_err(|source| Error::Io { path, source })
}

/// The prefix that turns a project path into a path from the cwd: `root`
/// relative to the cwd, joined with `/` and ending with one, empty when the
/// cwd is `root`. The absolute root when the cwd can't be read or shares no
/// prefix with `root`, as on another Windows drive.
pub(crate) fn root_from_cwd(root: &Path) -> String {
    let Ok(cwd) = std::env::current_dir().and_then(|cwd| cwd.canonicalize()) else {
        return format!("{}/", root.display());
    };
    let shared = cwd
        .components()
        .zip(root.components())
        .take_while(|(cwd_part, root_part)| cwd_part == root_part)
        .count();
    if shared == 0 {
        return format!("{}/", root.display());
    }
    let up = cwd.components().skip(shared).map(|_| "../".to_string());
    let down = root
        .components()
        .skip(shared)
        .map(|part| format!("{}/", part.as_os_str().to_string_lossy()));
    up.chain(down).collect()
}

/// What a walk of the project found.
#[derive(Debug)]
pub(crate) struct Discovered {
    /// The project files, sorted by path.
    pub(crate) files: Vec<SourceFile>,
    /// The `exclude` patterns that matched a file.
    pub(crate) used_excludes: BTreeSet<String>,
    /// Every file and folder the walk reached, and the hidden ones apart.
    pub(crate) on_disk: OnDisk,
}

/// Every `.gd`, `.tscn` and `.tres` file below `root` that `exclude` keeps,
/// and every `.uid` and `.import` file. Skips dot-named files and folders,
/// folders holding a `.gdignore`, nested projects, the script templates
/// folder and the project data folder that `settings` name.
pub(crate) fn discover(
    root: &Path,
    exclude: &Gitignore,
    settings: &ProjectSettings,
) -> Result<Discovered, Error> {
    let skipped = skipped_folders(root, settings);
    let walk = ignore::WalkBuilder::new(root)
        // Only Godot's own skips apply, never .gitignore files.
        .standard_filters(false)
        .sort_by_file_name(Ord::cmp)
        .filter_entry(move |entry| is_walked(entry, &skipped))
        .build();
    let mut found = Vec::new();
    let mut used_excludes = BTreeSet::new();
    let mut on_disk = OnDisk::default();
    let mut hidden_root: Option<HiddenRoot> = None;
    for entry in walk {
        let entry = entry.map_err(|error| walk_error(root, error))?;
        let path = entry.path();
        let relative_path = relative(root, path);
        let is_hidden = enters_hidden(&mut hidden_root, &entry);
        if can_be_companion(&entry, hidden_root.as_ref()) {
            on_disk.files.insert(relative_path.clone());
        }
        if is_hidden {
            on_disk.hidden.insert(relative_path);
            continue;
        }
        // A path to a folder counts as existing too (SPEC.md §5.3).
        on_disk.existing.insert(relative_path.clone());
        let Some(kind) = kept_kind(&entry, &relative_path, exclude, &mut used_excludes) else {
            continue;
        };
        found.push(Found {
            path: path.to_path_buf(),
            relative_path,
            kind,
        });
    }
    let files = read_sources(found)?;
    Ok(Discovered {
        files,
        used_excludes,
        on_disk,
    })
}

/// The kind of the file at `entry`, or `None` when it is no project file or
/// `exclude` drops it. Records in `used_excludes` the patterns that matched.
fn kept_kind(
    entry: &ignore::DirEntry,
    relative_path: &str,
    exclude: &Gitignore,
    used_excludes: &mut BTreeSet<String>,
) -> Option<FileKind> {
    if !entry.file_type().is_some_and(|kind| kind.is_file()) {
        return None;
    }
    let kind = FileKind::of(relative_path)?;
    // `exclude` removes vertices. A `.uid` or `.import` file under it
    // still gives the uid of a file on disk.
    let excluded = !kind.gives_uid() && is_excluded(exclude, entry.path(), used_excludes);
    (!excluded).then_some(kind)
}

/// A project file the walk found, not read yet.
struct Found {
    /// Where the file is on disk.
    path: PathBuf,
    /// Its path from the project root.
    relative_path: String,
    kind: FileKind,
}

/// The files at `found`, each read whole, sorted by path. On a read error,
/// the first in `found` order.
fn read_sources(found: Vec<Found>) -> Result<Vec<SourceFile>, Error> {
    let read: Vec<_> = found.into_par_iter().map(read_source).collect();
    let mut files = read.into_iter().collect::<Result<Vec<_>, _>>()?;
    // The walk sorts per folder, so `a/b.gd` and `a.gd` need a total sort.
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
}

/// The file `found`, read whole, as a project file.
fn read_source(found: Found) -> Result<SourceFile, Error> {
    let bytes = std::fs::read(&found.path).map_err(|source| Error::Io {
        path: found.path,
        source,
    })?;
    Ok(SourceFile {
        path: found.relative_path,
        kind: found.kind,
        bytes,
    })
}

/// Whether the walk keeps `entry`. Skips dot-named entries below the root
/// and the `skipped` folders.
fn is_walked(entry: &ignore::DirEntry, skipped: &[PathBuf]) -> bool {
    if entry.depth() == 0 {
        return true;
    }
    if skipped.iter().any(|folder| folder == entry.path()) {
        return false;
    }
    // By name, not ignore's hidden filter, which also skips Windows hidden-attribute files.
    !entry.file_name().as_encoded_bytes().starts_with(b".")
}

/// Whether `entry` is a file a `[[companion]]` companion can be: a file outside
/// `hidden_root`, or below it when it is a `.gdignore` folder.
fn can_be_companion(entry: &ignore::DirEntry, hidden_root: Option<&HiddenRoot>) -> bool {
    let is_file = entry.file_type().is_some_and(|kind| kind.is_file());
    is_file && !hidden_root.is_some_and(|root| root.nested_project)
}

/// A folder Godot's editor scan skips, with everything below it.
struct HiddenRoot {
    path: PathBuf,
    /// Whether it holds a `project.godot`, rather than only a `.gdignore`.
    // shortcut: a nested project below a `.gdignore` folder counts as part of
    // that folder. Classify each folder inside a hidden root if a user hits it.
    nested_project: bool,
}

/// Whether `entry` is a hidden folder or below one, recording a hidden folder
/// as `hidden_root`. The walk is sorted, so a folder comes before what it
/// holds, and nothing after a hidden root is outside it until the walk leaves.
fn enters_hidden(hidden_root: &mut Option<HiddenRoot>, entry: &ignore::DirEntry) -> bool {
    let path = entry.path();
    if hidden_root
        .as_ref()
        .is_some_and(|root| path.starts_with(&root.path))
    {
        return true;
    }
    let is_dir = entry.file_type().is_some_and(|kind| kind.is_dir());
    let hides = entry.depth() > 0 && is_dir && is_hidden_folder(path);
    *hidden_root = hides.then(|| HiddenRoot {
        path: path.to_path_buf(),
        nested_project: path.join("project.godot").exists(),
    });
    hides
}

/// Whether the folder `path` holds a `.gdignore` or a nested `project.godot`,
/// so Godot's editor scan skips everything below it.
fn is_hidden_folder(path: &Path) -> bool {
    // The .gdignore file is never read: Godot ignores its contents.
    path.join(".gdignore").exists() || path.join("project.godot").exists()
}

/// The folders below `root` that `settings` make the walk skip: the script
/// templates folder and a visible project data folder. Godot skips only
/// the data folder at the root (`editor/file_system/editor_file_system.cpp`,
/// 4.7-stable, lines 3477-3480; 4.8-stable, lines 3476-3479), and the hidden `.godot` falls to the dot rule.
fn skipped_folders(root: &Path, settings: &ProjectSettings) -> Vec<PathBuf> {
    let templates = templates_folder(root, settings.templates_search_path.as_deref());
    let data = settings.visible_data_folder.then(|| root.join("godot"));
    templates.into_iter().chain(data).collect()
}

/// Godot's script templates folder when `project.godot` doesn't set one.
const DEFAULT_TEMPLATES: &str = "res://script_templates";

/// The script templates folder that the setting `templates` names, joined to
/// `root`. `None` when the setting names `root` itself or is not a `res://`
/// path. A setting with `..` parts gives a path the walk never reaches.
fn templates_folder(root: &Path, templates: Option<&str>) -> Option<PathBuf> {
    let folder = templates.unwrap_or(DEFAULT_TEMPLATES);
    let relative = folder.strip_prefix("res://")?.trim_matches('/');
    (!relative.is_empty()).then(|| root.join(relative))
}

/// Whether `exclude` drops `path`. Records each entry that matches it in `used`.
fn is_excluded(exclude: &Gitignore, path: &Path, used: &mut BTreeSet<String>) -> bool {
    match exclude.matched_path_or_any_parents(path, false) {
        Match::Ignore(glob) => {
            used.insert(glob.original().to_string());
            true
        }
        // shortcut: a `!` entry counts as used whenever it matches, even with no
        // earlier entry to undo. Track what each `!` re-includes if that misleads.
        Match::Whitelist(glob) => {
            used.insert(glob.original().to_string());
            false
        }
        Match::None => false,
    }
}

/// A walk error as an `Error::Io` on the entry that failed, or on `root` when
/// the walk names none.
fn walk_error(root: &Path, mut error: ignore::Error) -> Error {
    let mut path = root.to_path_buf();
    loop {
        match error {
            ignore::Error::WithDepth { err, .. } => error = *err,
            ignore::Error::WithPath { path: failed, err } => {
                path = failed;
                error = *err;
            }
            ignore::Error::Io(source) => {
                return Error::Io {
                    path,
                    source: os_error(source),
                };
            }
            other => {
                return Error::Io {
                    path,
                    source: io::Error::other(other),
                };
            }
        }
    }
}

/// The OS error under walkdir's wrapper, whose message repeats the path.
fn os_error(error: io::Error) -> io::Error {
    let code = error
        .get_ref()
        .and_then(|walkdir| walkdir.source())
        .and_then(|inner| inner.downcast_ref::<io::Error>())
        .and_then(io::Error::raw_os_error);
    code.map_or(error, io::Error::from_raw_os_error)
}

/// `path` relative to `root`, joined with `/` on every OS.
fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .components()
        .filter_map(|part| match part {
            Component::Normal(name) => Some(name.to_string_lossy()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name)
    }

    #[test]
    fn discover_keeps_godot_files_outside_skipped_folders() {
        let files = discover(
            &fixture("facts"),
            &Gitignore::empty(),
            &ProjectSettings::default(),
        )
        .unwrap()
        .files;
        let paths: Vec<_> = files.iter().map(|file| file.path.as_str()).collect();
        insta::assert_debug_snapshot!(paths);
    }

    #[cfg(unix)]
    #[test]
    fn discover_names_the_folder_it_cannot_read() {
        use std::os::unix::fs::PermissionsExt;

        let root = std::env::temp_dir().join(format!("gdarch-walk-{}", std::process::id()));
        let locked = root.join("locked");
        std::fs::create_dir_all(&locked).unwrap();
        std::fs::write(root.join("project.godot"), "").unwrap();
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
        let result = discover(&root, &Gitignore::empty(), &ProjectSettings::default());
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::remove_dir_all(&root).unwrap();
        let error = result.unwrap_err();
        assert_eq!(
            error.to_string(),
            format!("{}: Permission denied (os error 13)", locked.display())
        );
    }

    #[test]
    fn discover_hides_a_nested_gdignore_folder_and_a_nested_project() {
        let root = std::env::temp_dir().join(format!("gdarch-hidden-{}", std::process::id()));
        for folder in ["a/ignored/deep", "b/nested", "c"] {
            std::fs::create_dir_all(root.join(folder)).unwrap();
        }
        for file in [
            "project.godot",
            "a/ignored/.gdignore",
            "a/ignored/deep/x.res",
            "a/keep.res",
            "b/nested/project.godot",
            "b/nested/y.res",
            "c/z.res",
        ] {
            std::fs::write(root.join(file), "").unwrap();
        }
        let result = discover(&root, &Gitignore::empty(), &ProjectSettings::default());
        std::fs::remove_dir_all(&root).unwrap();
        let on_disk = result.unwrap().on_disk;
        let hidden: Vec<_> = on_disk.hidden.iter().map(String::as_str).collect();
        assert_eq!(
            hidden,
            [
                "a/ignored",
                "a/ignored/deep",
                "a/ignored/deep/x.res",
                "b/nested",
                "b/nested/project.godot",
                "b/nested/y.res"
            ]
        );
        assert!(on_disk.existing.contains("a/keep.res"));
        assert!(on_disk.existing.contains("c/z.res"));
    }

    /// A temp project named `name` holding `scripts/a.gd` and a template at
    /// `template`, both relative to the project root.
    fn templates_project(name: &str, template: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("gdarch-{name}-{}", std::process::id()));
        let template = root.join(template);
        std::fs::create_dir_all(template.parent().unwrap()).unwrap();
        std::fs::create_dir_all(root.join("scripts")).unwrap();
        std::fs::write(root.join("project.godot"), "").unwrap();
        std::fs::write(root.join("scripts/a.gd"), "extends Node\n").unwrap();
        std::fs::write(template, "# meta-name: My node\nextends _BASE_\n").unwrap();
        root
    }

    /// The project file paths `discover` finds below `root` with the templates
    /// setting `templates`, after which it deletes `root`.
    fn discover_and_delete(root: &Path, templates: Option<&str>) -> Vec<String> {
        let settings = ProjectSettings {
            templates_search_path: templates.map(str::to_string),
            ..ProjectSettings::default()
        };
        discover_with_settings_and_delete(root, &settings)
    }

    /// The project file paths `discover` finds below `root` with `settings`,
    /// after which it deletes `root`.
    fn discover_with_settings_and_delete(root: &Path, settings: &ProjectSettings) -> Vec<String> {
        let result = discover(root, &Gitignore::empty(), settings);
        std::fs::remove_dir_all(root).unwrap();
        let files = result.unwrap().files;
        files.into_iter().map(|file| file.path).collect()
    }

    #[test]
    fn discover_skips_the_default_script_templates_folder() {
        let root = templates_project("templates-default", "script_templates/Node/my_node.gd");
        assert_eq!(discover_and_delete(&root, None), ["scripts/a.gd"]);
    }

    #[test]
    fn discover_skips_the_script_templates_folder_the_setting_names() {
        let root = templates_project("templates-custom", "tpl/Node/my_node.gd");
        assert_eq!(
            discover_and_delete(&root, Some("res://tpl/")),
            ["scripts/a.gd"]
        );
    }

    #[test]
    fn discover_skips_nothing_when_the_templates_folder_is_missing_or_not_below_the_root() {
        let settings = ["res://missing_tpl", "res://", "user://tpl", "/tmp/tpl"];
        for (index, setting) in settings.into_iter().enumerate() {
            let root = templates_project(&format!("templates-none-{index}"), "tpl/my_node.gd");
            assert_eq!(
                discover_and_delete(&root, Some(setting)),
                ["scripts/a.gd", "tpl/my_node.gd"],
                "setting {setting:?}"
            );
        }
    }

    #[test]
    fn discover_skips_the_visible_project_data_folder_only_when_the_setting_turns_it_on() {
        let cases: [(bool, &[&str]); 2] = [
            (false, &["godot/c.gd", "scripts/a.gd", "sub/godot/b.gd"]),
            (true, &["scripts/a.gd", "sub/godot/b.gd"]),
        ];
        for (visible, expected) in cases {
            let root = templates_project(&format!("data-{visible}"), "sub/godot/b.gd");
            std::fs::create_dir_all(root.join("godot")).unwrap();
            std::fs::write(root.join("godot/c.gd"), "extends Node\n").unwrap();
            let settings = ProjectSettings {
                visible_data_folder: visible,
                ..ProjectSettings::default()
            };
            assert_eq!(
                discover_with_settings_and_delete(&root, &settings),
                expected,
                "visible {visible}"
            );
        }
    }

    #[test]
    fn shown_drops_the_verbatim_prefix_of_a_windows_path() {
        assert_eq!(shown(Path::new(r"\\?\C:\game")), PathBuf::from(r"C:\game"));
        assert_eq!(shown(Path::new("/game")), PathBuf::from("/game"));
    }

    #[test]
    fn find_root_searches_upward() {
        let root = find_root(&fixture("facts/weapons"), &[]).unwrap();
        assert_eq!(root, fixture("facts").canonicalize().unwrap());
    }

    #[test]
    fn find_root_rejects_paths_in_two_projects() {
        let error = find_root(&fixture("facts"), &[fixture("minimal")]).unwrap_err();
        assert!(
            matches!(
                error,
                Error::Path {
                    problem: PathProblem::OtherProject { .. },
                    ..
                }
            ),
            "{error}"
        );
    }
}
