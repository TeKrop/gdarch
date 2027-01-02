//! Turns a path as a file writes it into a project-relative path.
use super::Resolver;
use crate::model::{Mechanism, Reference, Target};

impl Resolver<'_> {
    /// The file an `ext_resource` names, project file or not, which may not
    /// exist: by `uid` when it is known, else by `path`.
    pub(in crate::graph) fn entry_path(
        &self,
        from: &str,
        uid: Option<&str>,
        path: &str,
    ) -> Option<String> {
        let known = uid.filter(|uid| self.is_known_uid(uid));
        self.named_path(from, known.unwrap_or(path))
    }

    /// The file that the `load()` or `preload()` `reference` in the script
    /// `from` names, project file or not, which may not exist. `None` for any
    /// other reference, an argument that is neither a string literal nor a
    /// constant that one sets, an unknown uid and a path outside the project.
    pub(in crate::graph) fn loaded_path(
        &self,
        from: &str,
        reference: &Reference,
    ) -> Option<String> {
        let mechanism = reference.mechanism;
        if !matches!(mechanism, Mechanism::Load | Mechanism::Preload) {
            return None;
        }
        let path = match &reference.target {
            Target::Path(path) => path,
            Target::Constant(name) => self.constant_string(from, reference, name)?,
            _ => return None,
        };
        self.named_path(relative_to(from, mechanism), path)
    }

    /// The file `path` names, project file or not: a `uid://` path through the
    /// uid tables, or any other path through `relative_path`, which may name
    /// no file on disk.
    pub(super) fn named_path(&self, from: &str, path: &str) -> Option<String> {
        if path.starts_with("uid://") {
            let found = self.uids.get(path).or_else(|| self.asset_uids.get(path));
            return found.map(|path| (*path).to_string());
        }
        relative_path(from, path)
    }
}

/// The file whose folder a relative path in the script `from` starts at.
/// Godot resolves a relative `preload()` against the script's folder, and a
/// relative `load()` against `res://`.
pub(super) fn relative_to(from: &str, mechanism: Mechanism) -> &str {
    if mechanism == Mechanism::Load {
        ""
    } else {
        from
    }
}

/// Whether `path` names Godot's user data folder, outside the project.
pub(super) fn is_user_path(path: &str) -> bool {
    path.starts_with("user://")
}

/// A path as a file writes it, as a project-relative path. `None` when a
/// `..` climbs above the project root, or for a `user://` path, which names
/// the user data folder outside it.
pub(super) fn relative_path(from: &str, path: &str) -> Option<String> {
    if is_user_path(path) {
        return None;
    }
    let joined = match path.strip_prefix("res://") {
        Some(rest) => rest.to_string(),
        None => match from.rsplit_once('/') {
            Some((folder, _)) => format!("{folder}/{path}"),
            None => path.to_string(),
        },
    };
    let mut parts: Vec<&str> = Vec::new();
    for part in joined.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_path_reads_res_and_relative_paths() {
        assert_eq!(
            relative_path("a/b.gd", "res://c/d.gd").as_deref(),
            Some("c/d.gd")
        );
        assert_eq!(relative_path("a/b.gd", "d.gd").as_deref(), Some("a/d.gd"));
        assert_eq!(relative_path("a/b.gd", "../d.gd").as_deref(), Some("d.gd"));
        assert_eq!(relative_path("b.gd", "../d.gd"), None);
    }

    #[test]
    fn relative_path_names_nothing_for_a_user_path() {
        assert_eq!(relative_path("a.gd", "user://x.tres"), None);
    }
}
