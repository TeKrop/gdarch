//! How the `func` and `var` entries of `[[forbid]]` flag declarations
//! (SPEC.md §6.1, §6.3).
use super::ProjectRule;
use crate::model::{Declaration, DeclarationKind, Project, Violation};
use crate::rules::entries::Entries;

/// Whether `kind` is a member variable without `@export`.
pub(super) const fn is_unexported_var(kind: DeclarationKind) -> bool {
    matches!(kind, DeclarationKind::Var | DeclarationKind::StaticVar)
}

impl ProjectRule {
    /// Adds a violation for each declaration of a kind that `is_kind` accepts,
    /// in a script the rule reads, whose name one of `entries` matches: over
    /// the name, keyed by it (SPEC.md §6.3).
    pub(super) fn check_declarations(
        &self,
        project: &Project,
        entries: &Entries<()>,
        is_kind: fn(DeclarationKind) -> bool,
        out: &mut Vec<Violation>,
    ) {
        let declarations = self.read_picked(project, |script| &script.declarations);
        let declarations = declarations.filter(|(_, found)| is_kind(found.kind));
        out.extend(declarations.filter_map(|(file, declaration)| {
            self.declaration_violation(file, declaration, entries)
        }));
    }

    /// The violation at `declaration` in `file`, when one of `entries` matches
    /// its name, naming the first in config order.
    fn declaration_violation(
        &self,
        file: &str,
        declaration: &Declaration,
        entries: &Entries<()>,
    ) -> Option<Violation> {
        let message = self.matched_message(entries.matching_name(&declaration.name)?);
        Some(self.violation_at(file, declaration.span, message, declaration.name.clone()))
    }
}
