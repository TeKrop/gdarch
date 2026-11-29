//! `concise`: the header line of each violation and nothing below it, so
//! each violation is one line for `grep`, `wc -l` or vim's quickfix list.
use std::fmt;

use super::regular::header;
use crate::model::Violation;

/// Each violation's header, with `root_from_cwd` before its path.
pub(super) fn write(
    out: &mut impl fmt::Write,
    violations: &[Violation],
    root_from_cwd: &str,
) -> fmt::Result {
    violations
        .iter()
        .try_for_each(|violation| header(out, violation, root_from_cwd))
}
