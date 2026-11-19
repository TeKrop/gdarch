//! Helpers the integration tests share.

/// The insta filter that masks the run time in the summary, which changes
/// from run to run.
pub(crate) const TIME: (&str, &str) = (r" in \d+\.\d+s", " in [TIME]");
