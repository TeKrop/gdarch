//! What the files on disk say about a path, for `missing-resource-path`.
use super::Resolver;
use super::path::relative_path;

impl Resolver<'_> {
    /// Whether `path`, as the file `from` writes it, names nothing. A path
    /// that climbs above the project root is a tool-only path to a folder
    /// outside it, which gdarch can't see. A path that Godot's editor scan
    /// skips, such as one below a `.gdignore`, is on disk, so it names something.
    pub(in crate::graph) fn names_nothing(&self, from: &str, path: &str) -> bool {
        if path.starts_with("uid://") {
            return !self.is_known_uid(path);
        }
        relative_path(from, path)
            .is_some_and(|file| !self.hidden.contains(&file) && !self.exists(from, path))
    }

    /// Whether `path`, as the file `from` writes it, names a file on disk
    /// whose uid gdarch can't read: no project file, with no `.uid` or
    /// `.import` file beside it. That is a binary resource such as a `.res`,
    /// which holds its uid in a header gdarch doesn't parse.
    // shortcut: a texture never imported has no `.import` file either and passes
    // too. Read the `RSRC` header of the file to tell them apart if that misleads.
    pub(in crate::graph) fn has_unreadable_uid(&self, from: &str, path: &str) -> bool {
        let Some(file) = relative_path(from, path).filter(|file| self.existing.contains(file))
        else {
            return false;
        };
        !self.files.contains(file.as_str())
            && !self.existing.contains(&format!("{file}.uid"))
            && !self.existing.contains(&format!("{file}.import"))
    }
}
