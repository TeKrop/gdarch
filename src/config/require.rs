//! The `[[require]]` tables of project rules (SPEC.md §6.7).
use serde::Deserialize;
use toml::Spanned;
use toml::de::{DeTable, DeValue};

use super::{ConfigFile, validate_read_files};
use crate::model::Error;

/// One `[[require]]` table: a project rule that asks each script which
/// declares or calls one thing to call another.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub(crate) struct Require {
    /// The rule's kebab-case ID, which `[rules]` and custom presets name.
    #[cfg_attr(test, schemars(with = "String"))]
    pub(crate) id: Spanned<String>,
    /// What the violation says, on one line.
    #[cfg_attr(test, schemars(with = "String"))]
    pub(crate) message: Spanned<String>,
    /// The scripts the rule reads, as globs relative to the project root.
    /// Every project script when left out.
    #[serde(default)]
    #[cfg_attr(test, schemars(with = "Option<Vec<String>>"))]
    pub(crate) paths: Option<Spanned<Vec<Spanned<String>>>>,
    /// Gitignore patterns for files of `paths` the rule doesn't read.
    #[serde(default)]
    #[cfg_attr(test, schemars(with = "Vec<String>"))]
    pub(crate) exclude: Vec<Spanned<String>>,
    /// What a script holds for the rule to apply to it.
    pub(crate) when: When,
    /// The calls that satisfy the rule, written as the `call` entries of
    /// `[[forbid]]`. A script needs one of them, anywhere in the file.
    #[cfg_attr(test, schemars(with = "Vec<String>"))]
    pub(crate) call: Spanned<Vec<Spanned<String>>>,
}

/// What a script holds for a `[[require]]` rule to apply to it: a method it
/// declares, listed in `func`, or a call it makes, listed in `call`. A table
/// names one of the two.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "lowercase", try_from = "WhenFields")]
#[cfg_attr(test, derive(schemars::JsonSchema), schemars(!try_from))]
pub(crate) enum When {
    /// Names of methods the script declares, with `*` as a glob: `_process`.
    Func(#[cfg_attr(test, schemars(with = "Vec<String>"))] Spanned<Vec<Spanned<String>>>),
    /// Calls the script makes, written as the `call` entries of
    /// `[[forbid]]`: `Thread.new`.
    Call(#[cfg_attr(test, schemars(with = "Vec<String>"))] Spanned<Vec<Spanned<String>>>),
}

/// The `when` table as the config writes it, before the check that it names
/// one matcher.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WhenFields {
    func: Option<Spanned<Vec<Spanned<String>>>>,
    call: Option<Spanned<Vec<Spanned<String>>>>,
}

impl TryFrom<WhenFields> for When {
    type Error = &'static str;

    fn try_from(fields: WhenFields) -> Result<Self, Self::Error> {
        match (fields.func, fields.call) {
            (Some(func), None) => Ok(Self::Func(func)),
            (None, Some(call)) => Ok(Self::Call(call)),
            (None, None) => Err("`when` names no matcher, add `func` or `call`"),
            (Some(_), Some(_)) => Err("`when` names two matchers, keep `func` or `call`"),
        }
    }
}

/// The config error of the first `[[require]]` field of `requires` that
/// SPEC.md §6.7 rejects without reading the project.
pub(super) fn validate(file: &ConfigFile, requires: &[Require]) -> Result<(), Error> {
    requires.iter().try_for_each(|table| {
        let paths = table.paths.as_ref();
        validate_read_files(file, &table.id, &table.message, paths, &table.exclude)
    })
}

/// The config error of the first `[[require]]` table of `file` in the form
/// that `[[companion]]` replaced (SPEC.md §6.8), or `None` when there is none
/// or `file` isn't TOML.
pub(super) fn old_form_error(file: &ConfigFile) -> Option<Error> {
    let document = DeTable::parse(&file.text).ok()?.into_inner();
    let DeValue::Array(tables) = document.get("require")?.get_ref() else {
        return None;
    };
    let mut tables = tables.iter();
    let (table, fields) = tables.find_map(|table| Some((table, old_form(table.get_ref())?)))?;
    let id = fields.get("id").and_then(|id| id.get_ref().as_str());
    let id = id.map_or_else(String::new, |id| format!("{id}: "));
    let message = format!(
        "{id}`[[require]]` with `glob` and `companion` is now `[[companion]]`. \
         Rename the table header. Its fields don't change."
    );
    Some(file.error(&table.span(), message))
}

/// The fields of `table`, a `[[require]]` table, when it has the old form:
/// a `glob` or a `companion`, and no `when`.
fn old_form<'t, 'd>(table: &'t DeValue<'d>) -> Option<&'t DeTable<'d>> {
    let fields = table.as_table()?;
    let is_old = fields.contains_key("glob") || fields.contains_key("companion");
    (is_old && !fields.contains_key("when")).then_some(fields)
}
