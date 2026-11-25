//! Node paths as scenes and scripts write them.

/// The path of a node named `name` under `parent`, from the scene root, as
/// `[node parent=]` and `[editable path=]` write it: `.` for the root itself.
pub(crate) fn node_path(parent: Option<&str>, name: &str) -> String {
    match parent {
        None => ".".to_string(),
        Some(".") => name.to_string(),
        Some(parent) => format!("{parent}/{name}"),
    }
}

/// The node part of the node path `path`, before the property path that a `:` starts.
pub(crate) fn without_property(path: &str) -> &str {
    path.split_once(':').map_or(path, |(nodes, _)| nodes)
}

/// Moves `at`, the names from the scene root down to a node, along the
/// relative node path `path`. `None` when a `..` climbs above the root.
pub(crate) fn walk<'p>(at: &mut Vec<&'p str>, path: &'p str) -> Option<()> {
    for segment in path.split('/') {
        match segment {
            "" | "." => {}
            ".." => {
                at.pop()?;
            }
            name => at.push(name),
        }
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walk_climbs_and_descends_and_stops_above_the_root() {
        let mut at = vec!["UI", "Hud"];
        assert_eq!(walk(&mut at, "../../Player/./Sprite"), Some(()));
        assert_eq!(at, ["Player", "Sprite"]);
        assert_eq!(walk(&mut at, "../../.."), None);
    }
}
