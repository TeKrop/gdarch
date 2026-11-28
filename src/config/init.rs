//! Writes the starter `gdarch.toml` that `init` creates.
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use super::FILE_NAME;
use crate::model::Error;

pub(crate) const STARTER: &str = "\
# The gdarch config. Every key is listed at https://tekrop.github.io/gdarch/config.html
preset = \"recommended\"
";

/// Writes the starter `gdarch.toml` in `root`, never over an existing one.
pub(crate) fn init(root: &Path) -> Result<(), Error> {
    let path = root.join(FILE_NAME);
    let written = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .and_then(|mut file| {
            file.write_all(STARTER.as_bytes()).inspect_err(|_| {
                // A partial file would make the next init refuse to run.
                let _ = std::fs::remove_file(&path);
            })
        });
    written.map_err(|source| init_error(path, source))
}

/// The error for a failed `init`, worded for a `gdarch.toml` that already exists.
fn init_error(path: PathBuf, source: io::Error) -> Error {
    let source = if source.kind() == io::ErrorKind::AlreadyExists {
        io::Error::new(
            source.kind(),
            "already exists, and init never overwrites it",
        )
    } else {
        source
    };
    Error::Io { path, source }
}
