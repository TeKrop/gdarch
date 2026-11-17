//! Finds the project root and reads every project file once.
#![expect(
    clippy::disallowed_methods,
    reason = "discover reads the project files"
)]

use std::path::{Component, Path, PathBuf};

use crate::model::{Error, SourceFile};

/// The folder holding `project.godot`, searched upward from each path.
/// Every path must exist and belong to the same project.
pub(crate) fn find_root(paths: &[PathBuf]) -> Result<PathBuf, Error> {
    let mut root: Option<PathBuf> = None;
    for path in paths {
        let path_error = |message: String| Error::Path {
            path: path.clone(),
            message,
        };
        if !path.exists() {
            return Err(path_error("does not exist".into()));
        }
        let absolute = path.canonicalize().map_err(|source| Error::Io {
            path: path.clone(),
            source,
        })?;
        let found = absolute
            .ancestors()
            .find(|folder| folder.join("project.godot").is_file())
            .ok_or_else(|| path_error("is in no folder with a project.godot".into()))?;
        match &root {
            Some(first) if first != found => {
                return Err(path_error(format!(
                    "belongs to a different project than {}",
                    paths[0].display()
                )));
            }
            Some(_) => {}
            None => root = Some(found.to_path_buf()),
        }
    }
    root.ok_or_else(|| Error::Path {
        path: PathBuf::from("."),
        message: "no path given".into(),
    })
}

/// Every `.gd`, `.tscn` and `.tres` file below `root`, sorted by path. Skips
/// dot-named files and folders, folders holding a `.gdignore` and nested projects.
pub(crate) fn discover(root: &Path) -> Result<Vec<SourceFile>, Error> {
    let walk = ignore::WalkBuilder::new(root)
        // Only Godot's own skips apply, never .gitignore files.
        .standard_filters(false)
        .hidden(true)
        .sort_by_file_name(Ord::cmp)
        .filter_entry(|entry| {
            let is_dir = entry.file_type().is_some_and(|kind| kind.is_dir());
            // The .gdignore file is never read: Godot ignores its contents.
            !is_dir
                || entry.depth() == 0
                || !(entry.path().join(".gdignore").exists()
                    || entry.path().join("project.godot").exists())
        })
        .build();
    let mut files = Vec::new();
    for entry in walk {
        let entry = entry.map_err(|error| Error::Io {
            path: root.to_path_buf(),
            source: error
                .into_io_error()
                .unwrap_or_else(|| std::io::Error::other("walk failed")),
        })?;
        let path = entry.path();
        let is_project_file = path
            .extension()
            .is_some_and(|ext| ext == "gd" || ext == "tscn" || ext == "tres");
        if !is_project_file || !entry.file_type().is_some_and(|kind| kind.is_file()) {
            continue;
        }
        let bytes = std::fs::read(path).map_err(|source| Error::Io {
            path: path.to_path_buf(),
            source,
        })?;
        files.push(SourceFile {
            path: relative(root, path),
            bytes,
        });
    }
    // The walk sorts per folder, so `a/b.gd` and `a.gd` need a total sort.
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(files)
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
        let files = discover(&fixture("facts")).unwrap();
        let paths: Vec<_> = files.iter().map(|file| file.path.as_str()).collect();
        insta::assert_debug_snapshot!(paths);
    }

    #[test]
    fn find_root_searches_upward() {
        let root = find_root(&[fixture("facts/weapons")]).unwrap();
        assert_eq!(root, fixture("facts").canonicalize().unwrap());
    }

    #[test]
    fn find_root_rejects_paths_in_two_projects() {
        let error = find_root(&[fixture("facts"), fixture("minimal")]).unwrap_err();
        assert!(error.to_string().contains("belongs to a different project"));
    }
}
