//! Resolves the member chains that `member-by-name` calls are made on.
use std::collections::BTreeMap;

use super::resolver::Resolver;
use crate::model::{MemberByName, Origin, Receiver, ScriptFacts};

/// What each member chain that a call names a member on holds, for
/// [`Project::chain_origins`](crate::model::Project::chain_origins).
pub(super) fn chain_origins(
    scripts: &[ScriptFacts],
    resolver: &Resolver<'_>,
) -> BTreeMap<String, BTreeMap<usize, Origin>> {
    let found = scripts
        .iter()
        .map(|script| (script.path.clone(), script_origins(script, resolver)));
    found.filter(|(_, origins)| !origins.is_empty()).collect()
}

/// What the member chain of each call of `script` holds, by the call's index.
fn script_origins(script: &ScriptFacts, resolver: &Resolver<'_>) -> BTreeMap<usize, Origin> {
    let calls = script.members_by_name.iter().enumerate();
    let origins =
        calls.filter_map(|(index, call)| Some((index, chain_origin(script, call, resolver)?)));
    origins.collect()
}

/// What the member chain `call` of `script` is made on holds. `None` when it
/// is made on no chain, or on one gdarch can't resolve.
fn chain_origin(
    script: &ScriptFacts,
    call: &MemberByName,
    resolver: &Resolver<'_>,
) -> Option<Origin> {
    match &call.receiver {
        Receiver::Object(object) if !object.members.is_empty() => {
            resolver.held_origin(&script.path, object)
        }
        Receiver::Object(_) | Receiver::Untyped => None,
    }
}
