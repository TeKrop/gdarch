//! Turns a path as a file writes it into a project-relative path.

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
