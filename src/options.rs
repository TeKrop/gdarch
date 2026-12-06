//! The optional inputs of a `check` run, which callers build field by field.

use std::path::PathBuf;

use crate::config::LevelFlag;
use crate::engine::GodotVersion;

/// The optional inputs of a [`check`](crate::check) run. Build one from
/// [`CheckOptions::default`], which checks the whole project with the config
/// next to `project.godot`, then set the fields you need.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct CheckOptions {
    /// The config file to read instead of the `gdarch.toml` next to
    /// `project.godot`.
    pub config: Option<PathBuf>,
    /// The files and folders to report on, all in one project. Empty, or
    /// holding the root's `project.godot`, means the whole project.
    pub focus: Vec<PathBuf>,
    /// Rule levels set after the config, a later flag winning. A baseline
    /// entry whose rule only a flag turns off isn't stale.
    pub flags: Vec<LevelFlag>,
    /// The Godot version to check as, instead of the one `project.godot`
    /// declares.
    pub godot: Option<GodotVersion>,
}
