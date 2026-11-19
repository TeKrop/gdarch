use std::collections::BTreeSet;

use super::{Meta, Preset, Rule, Source, Strength, declare_rule};
use crate::model::{Dependency, Level, Project, Related, Violation, is_external};

declare_rule! {
    /// Flags each tangle: two or more project files that all reach each
    /// other through dependencies. Cut one dependency on every cycle to fix it.
    pub(crate) struct DependencyCycle {}
    meta: Meta {
        id: "dependency-cycle",
        presets: &[(Preset::Recommended, Level::Error), (Preset::Strict, Level::Error)],
        sources: &[
            Source {
                title: "Robert C. Martin, Granularity, the Acyclic Dependencies Principle",
                url: "https://web.archive.org/web/20151130032005/http://www.objectmentor.com/resources/articles/granularity.pdf",
                quote: "THE DEPENDENCY STRUCTURE BETWEEN PACKAGES MUST BE A DIRECTED ACYCLIC GRAPH (DAG). \
                        THAT IS, THERE MUST BE NO CYCLES IN THE DEPENDENCY STRUCTURE.",
                strength: Strength::Verified,
            },
            Source {
                title: "import-linter, Acyclic siblings contract",
                url: "https://import-linter.readthedocs.io/en/stable/contract_types/acyclic_siblings/",
                quote: "An acyclic siblings contract forbids dependency cycles between siblings.",
                strength: Strength::Verified,
            },
        ],
    }
}

impl Rule for DependencyCycle {
    fn id(&self) -> &str {
        Self::META.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        for members in &project.tangles {
            let member_set: BTreeSet<&str> = members.iter().map(String::as_str).collect();
            let is_member = |path: &String| member_set.contains(path.as_str());
            let inner: Vec<&Dependency> = project
                .dependencies
                .iter()
                .filter(|d| is_member(&d.from) && is_member(&d.to))
                .collect();
            let pairs: BTreeSet<(&str, &str)> = inner
                .iter()
                .map(|d| (d.from.as_str(), d.to.as_str()))
                .collect();
            out.push(Violation {
                rule: Self::META.id,
                // An all-external tangle keeps an external path, so the engine drops it.
                path: members
                    .iter()
                    .find(|member| !is_external(member))
                    .unwrap_or(&members[0])
                    .clone(),
                message: format!(
                    "{} files depend on each other through {} dependencies",
                    members.len(),
                    pairs.len()
                ),
                key: pairs
                    .iter()
                    .map(|&(from, to)| (from.to_string(), to.to_string()))
                    .collect(),
                members: members.clone(),
                related: inner
                    .iter()
                    .map(|d| Related {
                        path: d.from.clone(),
                        line: d.line,
                        to: Some(d.to.clone()),
                        note: format!("-> {} ({})", d.to, d.mechanism.as_str()),
                    })
                    .collect(),
                ..Violation::default()
            });
        }
    }
}
