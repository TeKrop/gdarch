use serde::{Deserialize, Deserializer};

use super::{
    Builtin, Example, Family, Field, Fix, FixtureFile, Glob, Meta, Note, Preset, Rule, Scope,
    Setting, Source, Strength, declare_rule,
};
use crate::model::{Dependency, Level, Project, Violation};

/// The fixture. A link's id starts with its mechanism group, which
/// `docs/src/gdarch.css` colors.
const DIAGRAM: &str = r#"flowchart TB
    accDescr: Files in app/rules may not use files in app/ui. app/rules/deal.gd names app/cards/card.gd, which passes, and app/ui/hud.gd naming card.gd passes too. app/rules/score.gd preloading app/ui/hud.gd is flagged, and app/rules/turn.gd calling hud.gd through an autoload is flagged.
    subgraph rules["From: app/rules"]
        deal["app/rules/deal.gd"]:::script
        score["app/rules/score.gd"]:::script
        turn["app/rules/turn.gd"]:::script
    end
    subgraph ui["To: app/ui"]
        hud["app/ui/hud.gd"]:::script
    end
    card["app/cards/card.gd"]:::script
    deal compile1@-->|class-ref| card
    hud compile2@-->|class-ref| card
    score compile3@-.->|"preload (flagged)"| hud
    turn runtime1@-.->|"autoload (flagged)"| hud
"#;

const RULES_UI: &str = r#"[[rules.forbidden-use.forbidden]]
from = ["app/rules"]
to = ["app/ui"]
"#;

const RULES_UI_DIAGRAM: &str = r#"flowchart TB
    accDescr: app/ui/hud.gd names app/rules/score.gd, which passes. app/rules/score.gd calling hud.gd through an autoload is flagged.
    score["app/rules/score.gd"]:::script
    hud["app/ui/hud.gd"]:::script
    hud compile1@-->|class-ref| score
    score runtime1@-.->|"autoload (flagged)"| hud
"#;

const TWO_BANS: &str = r#"[[rules.forbidden-use.forbidden]]
from = ["app/rules"]
to = ["app/ui"]

[[rules.forbidden-use.forbidden]]
from = ["app/audio"]
to = ["app/net"]
"#;

const TWO_BANS_DIAGRAM: &str = r#"flowchart TB
    accDescr: app/rules/score.gd naming app/ui/hud.gd is flagged, and app/audio/mixer.gd naming app/net/sync.gd is flagged. score.gd naming sync.gd passes, and mixer.gd naming hud.gd passes.
    hud["app/ui/hud.gd"]:::script
    sync["app/net/sync.gd"]:::script
    score["app/rules/score.gd"]:::script
    mixer["app/audio/mixer.gd"]:::script
    score compile1@-.->|"class-ref (flagged)"| hud
    mixer compile2@-.->|"class-ref (flagged)"| sync
    score compile3@-->|class-ref| sync
    mixer compile4@-->|class-ref| hud
"#;

declare_rule! {
    /// Flags a direct dependency from files that may not use other files.
    /// Each entry of `forbidden` lists the files that depend in `from` and
    /// the files they may not use in `to`.
    ///
    /// Every mechanism counts, `autoload` included, and each dependency is
    /// one violation. A dependency that also goes against `layer-dependency`
    /// or `protected-use` is flagged by each rule. Only direct dependencies
    /// count, so a file in `from` may still use a file in `to` through
    /// another file.
    ///
    /// For example, with `from = ["app/rules"]` and `to = ["app/ui"]`,
    /// `app/rules/score.gd` preloading `app/ui/hud.gd` is flagged, and
    /// `app/ui/hud.gd` using `app/rules/score.gd` passes.
    ///
    /// The rule passes when `forbidden` is empty.
    pub(crate) struct ForbiddenUse {
        #[serde(default, deserialize_with = "entries")]
        #[cfg_attr(test, schemars(extend("default" = [])))]
        forbidden: Vec<Forbidden>,
    }
    meta: Meta {
        id: "forbidden-use",
        summary: "A use of a file that a `forbidden` entry rules out",
        problem: "Your config says this file may not use the other one. Using it makes one part of the project depend on another that you chose to keep apart.",
        help: "Move the code out of the `from` files, or emit a signal the other file handles",
        family: Family::Boundaries,
        scope: Scope::Line,
        presets: &[(Preset::Recommended, Level::Error), (Preset::Strict, Level::Error)],
        settings: &[Setting {
            name: "forbidden",
            default: "[]",
            doc: "The forbidden entries, each a `[[rules.forbidden-use.forbidden]]` table \
                  with the fields below. An entry with no `from` or no `to`, a `from` or \
                  `to` entry that matches no project file, and a file that both the \
                  `from` and the `to` of one entry match are config errors. So \
                  `from = [\"app\"]` with `to = [\"app/ui\"]` is an error. To keep \
                  the rest of a folder from using a subfolder, use `layer-dependency`, \
                  where a file sits in the layer of its deepest match.",
            fields: &[
                Field {
                    name: "from",
                    default: None,
                    doc: "Project-relative globs of the files that depend, in gitignore \
                          syntax, anchored at the project root.",
                },
                Field {
                    name: "to",
                    default: None,
                    doc: "Project-relative globs of the files they may not use.",
                },
            ],
        }],
        examples: &[
            Example {
                title: "Game rules that don't know the UI",
                prose: "The files of `app/rules` may not use the files of `app/ui`, so the \
                        rules run without a screen, and the UI may still read the rules. \
                        Folders that the entry names in neither list stay unrestricted.",
                config: RULES_UI,
                diagram: RULES_UI_DIAGRAM,
            },
            Example {
                title: "Two bans with no link",
                prose: "`app/rules` may not use `app/ui`, and `app/audio` may not use \
                        `app/net`. Each entry bans only its own pair, so `app/rules` may \
                        still use `app/net`, and `app/audio` may still use `app/ui`. A \
                        `layer-dependency` stack can't say this. With `app/ui` and \
                        `app/net` in the layer above `app/rules` and `app/audio`, it \
                        bans all four of these uses.",
                config: TWO_BANS,
                diagram: TWO_BANS_DIAGRAM,
            },
        ],
        baseline: "One entry per dependency, keyed by its target's path, at the file \
                   that depends.",
        why: "Godot lets any script name any `class_name`, preload any path and call \
              any autoload, so nothing stops one folder from using another. import-linter's \
              forbidden contract keeps one set of Python modules from importing another, \
              and gdarch applies it to Godot files. `protected-use` names the files that \
              may use a target, and this rule names the files that may not, so a new \
              folder is unrestricted until an entry names it. A `layer-dependency` stack \
              puts each file in one layer of one order, so banning `app/rules` from \
              `app/ui` and `app/audio` from `app/net` also bans `app/rules` from \
              `app/net` and `app/audio` from `app/ui`. Each entry of this rule bans \
              only its own pair.",
        diagram: Some(DIAGRAM),
        fix: Fix {
            prose: "Move the code that needs the forbidden file out of the `from` files, \
                     or turn the dependency around. A `from` file can emit a \
                     [signal](https://docs.godotengine.org/en/4.8/getting_started/step_by_step/signals.html) \
                     that the other file connects to.\n\n\
                     Below, `app/rules/score.gd` calls the `Hud` autoload to show the \
                     points. After the fix, `score.gd` emits `changed`, and \
                     `app/ui/hud.gd` connects to it.",
            before: &[
                FixtureFile {
                    path: "gdarch.toml",
                    text: include_str!("../../tests/fixtures/forbidden-use-fix/before/gdarch.toml"),
                },
                FixtureFile {
                    path: "app/rules/score.gd",
                    text: include_str!("../../tests/fixtures/forbidden-use-fix/before/app/rules/score.gd"),
                },
            ],
            after: &[
                FixtureFile {
                    path: "app/rules/score.gd",
                    text: include_str!("../../tests/fixtures/forbidden-use-fix/after/app/rules/score.gd"),
                },
                FixtureFile {
                    path: "app/ui/hud.gd",
                    text: include_str!("../../tests/fixtures/forbidden-use-fix/after/app/ui/hud.gd"),
                },
            ],
        },
        since: "0.2.2",
        sources: &[Source {
            publisher: "import-linter",
            title: "Forbidden contract",
            url: "https://import-linter.readthedocs.io/en/stable/contract_types/forbidden/",
            quote: "Forbidden contracts check that one set of modules is not imported by \
                    another set of modules.",
            strength: Strength::Verified,
            note: Some("About Python packages. The contract also checks indirect imports, \
                        and gdarch checks direct dependencies only. gdarch has none of the \
                        `allow_indirect_imports`, `as_packages`, `ignore_imports`, \
                        `unmatched_ignore_imports_alerting` or `broken_contract_guidance` \
                        options. A file in both `from` and `to` is a config error. The \
                        contract instead lets a package import a forbidden module inside it."),
        }],
    }
}

/// One `[[rules.forbidden-use.forbidden]]` table.
#[derive(Debug, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
struct Forbidden {
    /// Project-relative globs of the files that depend.
    #[cfg_attr(test, schemars(with = "Vec<String>"))]
    from: Vec<Glob>,
    /// Project-relative globs of the files they may not use.
    #[cfg_attr(test, schemars(with = "Vec<String>"))]
    to: Vec<Glob>,
}

/// The `forbidden` list, or the error for the first entry with no `from` or
/// no `to`.
fn entries<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<Forbidden>, D::Error> {
    let entries = Vec::<Forbidden>::deserialize(deserializer)?;
    let empty = entries
        .iter()
        .enumerate()
        .find_map(|(index, entry)| Some((index, empty_field(entry)?)));
    match empty {
        Some((index, field)) => Err(serde::de::Error::custom(format!(
            "forbidden entry {} has no {field}",
            index + 1
        ))),
        None => Ok(entries),
    }
}

/// The name of the first empty field of `entry`, if any.
const fn empty_field(entry: &Forbidden) -> Option<&'static str> {
    if entry.from.is_empty() {
        Some("from")
    } else if entry.to.is_empty() {
        Some("to")
    } else {
        None
    }
}

/// The first glob of `globs` that matches `file`.
fn first_match<'g>(globs: &'g [Glob], file: &str) -> Option<&'g Glob> {
    globs.iter().find(|glob| glob.matches(file))
}

impl Forbidden {
    /// Whether the entry forbids `d`: it goes from a `from` file to a `to` file.
    fn forbids(&self, d: &Dependency) -> bool {
        let from = self.from.iter().any(|glob| glob.matches(&d.from));
        from && self.to.iter().any(|glob| glob.matches(&d.to))
    }

    /// The config error for the first `from` or `to` entry that matches no
    /// project file, or for the first file both a `from` and a `to` entry match.
    fn error(&self, project: &Project) -> Option<Note> {
        let lists = [("from", &self.from), ("to", &self.to)];
        let no_file = lists.into_iter().find_map(|(name, globs)| {
            Some((
                name,
                globs.iter().find(|glob| glob.matches_no_file(project))?,
            ))
        });
        if let Some((name, glob)) = no_file {
            let message = format!("{name} `{}` matches no project file", glob.text);
            return Some(glob.note(message));
        }
        let (from, to, file) = project.files.iter().find_map(|file| {
            Some((
                first_match(&self.from, file)?,
                first_match(&self.to, file)?,
                file,
            ))
        })?;
        let message = format!(
            "from `{}` and to `{}` both match `{file}`",
            from.text, to.text
        );
        Some(to.note(message))
    }

    /// The violation message for `d`, which the entry forbids.
    fn message(&self, d: &Dependency) -> String {
        let names: Vec<String> = self
            .from
            .iter()
            .map(|glob| format!("`{}`", glob.text))
            .collect();
        format!(
            "depends on `{}`, which files in {} must not use",
            d.to,
            names.join(" or ")
        )
    }
}

impl ForbiddenUse {
    /// The first entry that forbids `d`, if any.
    fn forbidding(&self, d: &Dependency) -> Option<&Forbidden> {
        self.forbidden.iter().find(|entry| entry.forbids(d))
    }
}

impl Rule for ForbiddenUse {
    fn id(&self) -> &str {
        Self::META.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        let forbidden = project
            .dependencies
            .iter()
            .filter_map(|d| Some((d, self.forbidding(d)?)));
        out.extend(forbidden.map(|(d, entry)| Violation {
            rule: Self::META.id.into(),
            path: d.from.clone(),
            span: Some(d.span),
            message: entry.message(d),
            key: vec![(d.from.clone(), d.to.clone())],
            ..Violation::default()
        }));
    }

    fn review(&self, project: &Project) -> Result<Vec<Note>, Note> {
        match self.forbidden.iter().find_map(|entry| entry.error(project)) {
            Some(error) => Err(error),
            None => Ok(Vec::new()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Confidence, Mechanism, Span};

    fn rule(text: &str) -> Result<ForbiddenUse, String> {
        toml::from_str(text).map_err(|error| error.message().to_string())
    }

    fn dependency(from: &str, to: &str) -> Dependency {
        Dependency {
            from: from.to_string(),
            span: Span::on_line(1),
            to: to.to_string(),
            mechanism: Mechanism::Preload,
            confidence: Confidence::Certain,
        }
    }

    #[test]
    fn an_entry_with_an_empty_list_fails_to_deserialize() {
        let cases = [
            ("[]", "[\"b\"]", "forbidden entry 2 has no from"),
            ("[\"a\"]", "[]", "forbidden entry 2 has no to"),
        ];
        for (from, to, expected) in cases {
            let text = format!(
                "[[forbidden]]\nfrom = [\"x\"]\nto = [\"y\"]\n\
                 [[forbidden]]\nfrom = {from}\nto = {to}\n"
            );
            assert_eq!(rule(&text).err().as_deref(), Some(expected), "{text}");
        }
    }

    #[test]
    fn a_dependency_is_forbidden_from_a_from_file_to_a_to_file_of_one_entry() {
        let rule = rule(
            r#"
            [[forbidden]]
            from = ["rules"]
            to = ["ui", "net"]
            [[forbidden]]
            from = ["net"]
            to = ["ui/hud.gd"]
            "#,
        )
        .unwrap();
        let forbidden = |from, to| rule.forbidding(&dependency(from, to)).is_some();
        assert!(forbidden("rules/score.gd", "ui/hud.gd"));
        assert!(forbidden("rules/score.gd", "net/sync.gd"));
        assert!(
            !forbidden("ui/hud.gd", "rules/score.gd"),
            "the other way passes"
        );
        assert!(forbidden("net/sync.gd", "ui/hud.gd"), "the second entry");
        assert!(!forbidden("net/sync.gd", "ui/menu.gd"));
        assert!(!forbidden("game.gd", "ui/hud.gd"), "no entry names game.gd");
    }

    #[test]
    fn a_file_in_both_from_and_to_is_an_error_at_the_to_entry() {
        let rule = rule("[[forbidden]]\nfrom = [\"game\"]\nto = [\"hud.gd\", \"game/board.gd\"]\n")
            .unwrap();
        let project = crate::in_memory::project(&["game/board.gd", "hud.gd"]);
        let error = rule.forbidden[0].error(&project).map(|note| note.message);
        assert_eq!(
            error.as_deref(),
            Some("from `game` and to `game/board.gd` both match `game/board.gd`")
        );
    }
}
