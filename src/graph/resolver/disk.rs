//! What the files on disk say about a path, for `missing-resource-path`.
use std::collections::BTreeSet;
#[cfg(test)]
use std::collections::{BTreeMap, HashMap};

use super::Resolver;
use super::path::relative_path;
use crate::model::OnDisk;

impl Resolver<'_> {
    /// Whether `path`, as the file `from` writes it, names nothing. A path
    /// that climbs above the project root, whatever file reads it, or a
    /// `user://` path, which names the user data folder, names something
    /// outside the project, which gdarch can't see.
    /// A path that Godot's editor scan skips, such as one below a `.gdignore`,
    /// is on disk, so it names something.
    pub(in crate::graph) fn names_nothing(&self, from: &str, path: &str) -> bool {
        if path.starts_with("uid://") {
            return !self.is_known_uid(path);
        }
        relative_path(from, path)
            .is_some_and(|file| !self.on_disk.hidden.contains(&file) && !self.exists(from, path))
    }

    /// Whether `path`, as the file `from` writes it, names a file on disk
    /// whose uid gdarch can't read: no project file, with no `.uid` or
    /// `.import` file beside it. That is a binary resource such as a `.res`,
    /// which holds its uid in a header gdarch doesn't parse. A never-imported
    /// texture, and any other such file, passes too, as do the `.wav` and
    /// `.svg` files of older projects. A hidden file passes the same way.
    ///
    /// A folder doesn't pass. The walk records folders and files in the same
    /// sets, so a folder is told by a path below it. An empty folder looks
    /// like a file and passes.
    // shortcut: any file with no .uid/.import passes, upgrade to reading the RSRC header if a false pass shows up.
    pub(in crate::graph) fn has_unreadable_uid(&self, from: &str, path: &str) -> bool {
        let Some(file) = relative_path(from, path) else {
            return false;
        };
        let OnDisk {
            existing, hidden, ..
        } = self.on_disk;
        let on_disk = |path: &str| existing.contains(path) || hidden.contains(path);
        on_disk(&file)
            && !is_folder(existing, &file)
            && !is_folder(hidden, &file)
            && !self.files.contains(file.as_str())
            && !on_disk(&format!("{file}.uid"))
            && !on_disk(&format!("{file}.import"))
    }
}

/// Whether some path in `paths` lies below `folder`.
fn is_folder(paths: &BTreeSet<String>, folder: &str) -> bool {
    let prefix = format!("{folder}/");
    paths
        .range(prefix.clone()..)
        .next()
        .is_some_and(|path| path.starts_with(&prefix))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::GodotVersion;

    fn on_disk(existing: &[&str], hidden: &[&str]) -> OnDisk {
        let set = |paths: &[&str]| paths.iter().map(ToString::to_string).collect();
        OnDisk {
            existing: set(existing),
            hidden: set(hidden),
            files: BTreeSet::new(),
        }
    }

    fn resolver<'f>(on_disk: &'f OnDisk, extension_classes: &'f BTreeSet<String>) -> Resolver<'f> {
        Resolver {
            scripts: BTreeMap::new(),
            declared: HashMap::new(),
            constants: HashMap::new(),
            classes: BTreeMap::new(),
            autoloads: BTreeMap::new(),
            uids: BTreeMap::new(),
            asset_uids: BTreeSet::new(),
            files: BTreeSet::new(),
            on_disk,
            extension_classes,
            godot: GodotVersion::default(),
        }
    }

    #[test]
    fn names_nothing_accepts_a_nested_hidden_path_and_a_climbing_path() {
        let on_disk = on_disk(
            &["a"],
            &["a/ignored", "a/ignored/deep", "a/ignored/deep/x.res"],
        );
        let none = BTreeSet::new();
        let resolver = resolver(&on_disk, &none);
        assert!(!resolver.names_nothing("s.gd", "res://a/ignored/deep/x.res"));
        assert!(resolver.names_nothing("s.gd", "res://a/ignored/deep/y.res"));
        assert!(!resolver.names_nothing("s.gd", "../outside.res"));
        assert!(!resolver.names_nothing("s.tscn", "user://save.tres"));
    }

    #[test]
    fn has_unreadable_uid_passes_a_bare_file_hidden_or_not() {
        let on_disk = on_disk(&["a.res"], &["ignored", "ignored/b.res"]);
        let none = BTreeSet::new();
        let resolver = resolver(&on_disk, &none);
        assert!(resolver.has_unreadable_uid("s.tscn", "res://a.res"));
        assert!(resolver.has_unreadable_uid("s.tscn", "res://ignored/b.res"));
        assert!(!resolver.has_unreadable_uid("s.tscn", "res://missing.res"));
    }

    #[test]
    fn has_unreadable_uid_fails_with_a_uid_or_import_sibling_or_a_folder() {
        let on_disk = on_disk(
            &[
                "a.gd.uid",
                "a.gd",
                "t.png",
                "t.png.import",
                "dir",
                "dir/c.res",
            ],
            &["h", "h/x.res", "h/x.res.uid", "h/sub", "h/sub/y.res"],
        );
        let none = BTreeSet::new();
        let resolver = resolver(&on_disk, &none);
        assert!(!resolver.has_unreadable_uid("s.tscn", "res://a.gd"));
        assert!(!resolver.has_unreadable_uid("s.tscn", "res://t.png"));
        assert!(!resolver.has_unreadable_uid("s.tscn", "res://h/x.res"));
        assert!(!resolver.has_unreadable_uid("s.tscn", "res://dir"));
        assert!(!resolver.has_unreadable_uid("s.tscn", "res://h/sub"));
        assert!(!resolver.has_unreadable_uid("s.tscn", "../a.gd"));
    }
}
