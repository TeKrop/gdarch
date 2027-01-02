use serde::{Deserialize, Deserializer};

use super::{
    Builtin, Example, Family, Field, Fix, FixtureFile, Glob, Meta, Note, Preset, Rule, Scope,
    Setting, Source, Strength, declare_rule,
};
use crate::model::{Dependency, Level, Project, Violation};

/// The fixture: an addon behind `app/audio` and a private folder. A link's
/// id starts with its mechanism group, which `docs/src/gdarch.css` colors.
const DIAGRAM: &str = r#"flowchart TB
    accDescr: Two protected folders, addons/fmod and app/magik/internal. app/audio/music.gd preloads addons/fmod/fmod.gd and bank.gd inside the folder uses it too, which passes. app/game.gd using fmod.gd through an autoload is flagged. Inside app/magik/internal, glyph.gd names rune.gd, which passes, and app/magik/spell.gd naming rune.gd is flagged.
    game["app/game.gd"]:::script
    music["app/audio/music.gd"]:::script
    spell["app/magik/spell.gd"]:::script
    subgraph fmod["Protected: addons/fmod"]
        api["addons/fmod/fmod.gd"]:::script
        bank["addons/fmod/bank.gd"]:::script
    end
    subgraph internal["Protected: app/magik/internal"]
        rune["app/magik/internal/rune.gd"]:::script
        glyph["app/magik/internal/glyph.gd"]:::script
    end
    music compile1@-->|preload| api
    bank compile2@-->|preload| api
    glyph compile3@-->|class-ref| rune
    game runtime1@-.->|"autoload (flagged)"| api
    spell compile4@-.->|"class-ref (flagged)"| rune
    class api,bank addon
"#;

const ADDON: &str = r#"[[rules.protected-use.protected]]
paths = ["addons/fmod"]
allow = ["app/audio"]
"#;

const ADDON_DIAGRAM: &str = r#"flowchart TB
    accDescr: app/game.gd names app/audio/music.gd, which preloads addons/fmod/fmod.gd. game.gd preloading fmod.gd directly is flagged.
    game["app/game.gd"]:::script
    music["app/audio/music.gd"]:::script
    api["addons/fmod/fmod.gd"]:::script
    game compile1@-->|class-ref| music
    music compile2@-->|preload| api
    game compile3@-.->|"preload (flagged)"| api
    class api addon
"#;

const PRIVATE: &str = r#"[[rules.protected-use.protected]]
paths = ["app/magik/internal"]
allow = []
"#;

const PRIVATE_DIAGRAM: &str = r#"flowchart TB
    accDescr: app/magik/internal/glyph.gd names rune.gd in the same folder, which passes. app/magik/spell.gd naming rune.gd from outside the folder is flagged.
    spell["app/magik/spell.gd"]:::script
    rune["app/magik/internal/rune.gd"]:::script
    glyph["app/magik/internal/glyph.gd"]:::script
    glyph compile1@-->|class-ref| rune
    spell compile2@-.->|"class-ref (flagged)"| rune
"#;

declare_rule! {
    /// Flags a direct dependency into protected files from a file that may
    /// not use them. Each entry of `protected` lists its protected files in
    /// `paths` and the files that may use them in `allow`. The protected
    /// files of one entry may always use each other, and `allow = []` makes
    /// them private to that entry.
    ///
    /// When several entries cover a file, a dependency on it must pass every
    /// one. Every mechanism counts, `autoload` included, and each dependency
    /// is one violation. A dependency that also goes against the layers of
    /// `layer-dependency` is flagged by both rules.
    ///
    /// For example, with `paths = ["addons/fmod"]` and `allow = ["app/audio"]`,
    /// `app/game.gd` preloading `addons/fmod/fmod.gd` is flagged, and
    /// `app/audio/music.gd` doing the same passes.
    ///
    /// The rule passes when `protected` is empty.
    ///
    /// To say that some files may not use others, with every other file
    /// free to use them, write a `forbidden-use` entry instead of listing
    /// every other folder in `allow`.
    pub(crate) struct ProtectedUse {
        #[serde(default, deserialize_with = "entries")]
        #[cfg_attr(test, schemars(extend("default" = [])))]
        protected: Vec<Protected>,
    }
    meta: Meta {
        id: "protected-use",
        summary: "A use of a protected file by a file outside `allow`",
        problem: "Your config lets only some files use the protected one, and this file isn't in `allow`. A change to the protected file can now break this one.",
        help: "Go through a file in `allow`, or add this file to `allow` if it belongs there",
        family: Family::Boundaries,
        scope: Scope::Line,
        presets: &[(Preset::Recommended, Level::Error), (Preset::Strict, Level::Error)],
        settings: &[Setting {
            name: "protected",
            default: "[]",
            doc: "The protected entries, each a `[[rules.protected-use.protected]]` table \
                  with the fields below. An entry with no `paths`, a `paths` or `allow` \
                  entry that matches no project file, and an `allow` entry inside its own \
                  entry's `paths` are config errors. An `allow` entry that no dependency \
                  into the protected files uses gives a config warning.",
            fields: &[
                Field {
                    name: "paths",
                    default: None,
                    doc: "Project-relative globs of the protected files, in gitignore \
                          syntax, anchored at the project root. These files may use each \
                          other.",
                },
                Field {
                    name: "allow",
                    default: None,
                    doc: "Project-relative globs of the other files that may use the \
                          protected files. `[]` makes them private.",
                },
            ],
        }],
        examples: &[
            Example {
                title: "An addon behind one folder",
                prose: "Only `app/audio` may use the `addons/fmod` addon, so the rest of \
                        the game goes through `app/audio`, and replacing the addon \
                        changes that folder alone.",
                config: ADDON,
                diagram: ADDON_DIAGRAM,
            },
            Example {
                title: "A private folder",
                prose: "`allow = []` keeps the files of `app/magik/internal` to \
                        themselves: `glyph.gd` may use `rune.gd`, and `spell.gd`, one \
                        folder up, may not. To let `app/magik` use them too, write \
                        `allow = [\"app/magik\"]`.",
                config: PRIVATE,
                diagram: PRIVATE_DIAGRAM,
            },
        ],
        baseline: "One entry per dependency, keyed by its target's path, at the file \
                   that depends.",
        why: "Godot lets any script name any `class_name`, preload any path and call \
              any autoload, so an addon or a folder's internals end up used all over \
              the project. import-linter's protected contract keeps a Python module \
              to the importers on its allow-list, and gdarch applies it to Godot \
              files. With one folder in front of an addon, an addon update or swap \
              touches that folder only.",
        diagram: Some(DIAGRAM),
        fix: Fix {
            prose: "Use what an allowed file offers instead of the protected file. When \
                     no allowed file offers it yet, add a function there that does the \
                     work, or emit a [signal](https://docs.godotengine.org/en/4.8/getting_started/step_by_step/signals.html) \
                     that an allowed file handles.\n\n\
                     Below, `app/game.gd` calls the `fmod` addon's `FmodApi` to play a sound. \
                     After the fix, `app/audio/audio.gd`, which `allow` lists, wraps \
                     the addon, and `game.gd` calls it.",
            before: &[
                FixtureFile {
                    path: "gdarch.toml",
                    text: include_str!("../../tests/fixtures/protected-use-fix/before/gdarch.toml"),
                },
                FixtureFile {
                    path: "app/game.gd",
                    text: include_str!("../../tests/fixtures/protected-use-fix/before/app/game.gd"),
                },
            ],
            after: &[
                FixtureFile {
                    path: "app/game.gd",
                    text: include_str!("../../tests/fixtures/protected-use-fix/after/app/game.gd"),
                },
                FixtureFile {
                    path: "app/audio/audio.gd",
                    text: include_str!("../../tests/fixtures/protected-use-fix/after/app/audio/audio.gd"),
                },
            ],
        },
        since: "0.1.0",
        sources: &[Source {
            publisher: "import-linter",
            title: "Protected contract",
            url: "https://import-linter.readthedocs.io/en/stable/contract_types/protected/",
            quote: "Protected contracts prevent modules from being directly imported, except \
                    by modules in an allow-list.",
            strength: Strength::Verified,
            note: Some("About Python packages. Files inside `paths` using each other is the \
                        contract's `as_packages` default."),
        }],
    }
}

/// One `[[rules.protected-use.protected]]` table.
#[derive(Debug, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
struct Protected {
    /// Project-relative globs of the protected files.
    #[cfg_attr(test, schemars(with = "Vec<String>"))]
    paths: Vec<Glob>,
    /// Project-relative globs of the other files that may use them.
    #[cfg_attr(test, schemars(with = "Vec<String>"))]
    allow: Vec<Glob>,
}

/// The `protected` list, or the error for an entry with no `paths`.
fn entries<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<Protected>, D::Error> {
    let entries = Vec::<Protected>::deserialize(deserializer)?;
    match entries.iter().position(|entry| entry.paths.is_empty()) {
        Some(index) => Err(serde::de::Error::custom(format!(
            "protected entry {} has no paths",
            index + 1
        ))),
        None => Ok(entries),
    }
}

impl Protected {
    /// Whether `file` is one of the entry's protected files.
    fn covers(&self, file: &str) -> bool {
        self.paths.iter().any(|glob| glob.matches(file))
    }

    /// Whether `d` goes into the entry's protected files from outside them.
    fn enters(&self, d: &Dependency) -> bool {
        self.covers(&d.to) && !self.covers(&d.from)
    }

    /// Whether the entry forbids `d`: it enters the protected files from a
    /// file no `allow` entry matches.
    fn forbids(&self, d: &Dependency) -> bool {
        self.enters(d) && !self.allow.iter().any(|glob| glob.matches(&d.from))
    }

    /// Whether a dependency of `project` uses the `allow` entry `allow`.
    fn is_used(&self, allow: &Glob, project: &Project) -> bool {
        project
            .dependencies
            .iter()
            .any(|d| self.uses_allow(allow, d))
    }

    /// Whether `d` enters the protected files from a file `allow` matches,
    /// so the `allow` entry is in use.
    fn uses_allow(&self, allow: &Glob, d: &Dependency) -> bool {
        self.enters(d) && allow.matches(&d.from)
    }

    /// The config error for the first `paths` or `allow` entry that matches
    /// no project file, or an `allow` entry inside the entry's paths.
    fn error(&self, project: &Project) -> Option<Note> {
        if let Some(glob) = self.paths.iter().find(|glob| glob.matches_no_file(project)) {
            let message = format!("path `{}` matches no project file", glob.text);
            return Some(glob.note(message));
        }
        if let Some(glob) = self.allow.iter().find(|glob| glob.matches_no_file(project)) {
            let message = format!("allow `{}` matches no project file", glob.text);
            return Some(glob.note(message));
        }
        let inside = self
            .allow
            .iter()
            .find(|glob| self.holds_inside(glob, project))?;
        let message = format!("allow `{}` sits inside its own entry's paths", inside.text);
        Some(inside.note(message))
    }

    /// Whether `allow` sits inside the entry's paths: at each file it
    /// matches, a path glob matches the same file or folder, or one above it.
    /// `addons` holds `addons/fmod` and isn't inside it.
    fn holds_inside(&self, allow: &Glob, project: &Project) -> bool {
        let mut matched = project
            .files
            .iter()
            .filter_map(|file| Some((file, allow.matched_prefix(file)?)));
        matched.all(|(file, prefix)| self.contains(file, prefix))
    }

    /// Whether a path glob matches the project file `file` at `prefix`, one
    /// of its folders, or at a folder above `prefix`.
    fn contains(&self, file: &str, prefix: &str) -> bool {
        let mut paths = self
            .paths
            .iter()
            .filter_map(|glob| glob.matched_prefix(file));
        paths.any(|path| is_within(prefix, path))
    }
    /// The violation message for `d`, which the entry forbids.
    fn message(&self, d: &Dependency) -> String {
        let globs = self.paths.iter().chain(&self.allow);
        let names: Vec<String> = globs.map(|glob| format!("`{}`", glob.text)).collect();
        format!(
            "depends on `{}`, which only files in {} may use",
            d.to,
            names.join(" or ")
        )
    }
}

/// Whether `prefix` is `path` or sits below it.
fn is_within(prefix: &str, path: &str) -> bool {
    let below = prefix.strip_prefix(path);
    below.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

impl ProtectedUse {
    /// The first entry that forbids `d`, if any.
    fn forbidding(&self, d: &Dependency) -> Option<&Protected> {
        self.protected.iter().find(|entry| entry.forbids(d))
    }
}

impl Rule for ProtectedUse {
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
        if let Some(error) = self.protected.iter().find_map(|entry| entry.error(project)) {
            return Err(error);
        }
        let allows = self
            .protected
            .iter()
            .flat_map(|entry| entry.allow.iter().map(move |allow| (entry, allow)));
        let unused = allows.filter(|&(entry, allow)| !entry.is_used(allow, project));
        Ok(unused
            .map(|(_, allow)| {
                let message = format!(
                    "no dependency into its protected files uses allow `{}`",
                    allow.text
                );
                allow.note(message)
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Confidence, Mechanism, Span};

    fn rule(text: &str) -> Result<ProtectedUse, String> {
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
    fn an_entry_with_no_paths_fails_to_deserialize() {
        let error = rule("[[protected]]\npaths = []\nallow = []\n").err();
        assert_eq!(error.as_deref(), Some("protected entry 1 has no paths"));
    }

    #[test]
    fn an_allow_is_inside_paths_only_when_its_matches_are_protected() {
        let cases = [
            ("addons/fmod", "addons", false),
            ("addons/fmod", "addons/fmod/a.gd", true),
            ("addons/fmod/", "addons/fmod", true),
            ("addons/fmod", "addons/fmodx", false),
        ];
        let project = crate::in_memory::project(&["addons/fmod/a.gd", "addons/fmodx/b.gd"]);
        for (paths, allow, inside) in cases {
            let text = format!("[[protected]]\npaths = [\"{paths}\"]\nallow = [\"{allow}\"]\n");
            let rule = rule(&text).unwrap();
            let entry = &rule.protected[0];
            let found = entry.holds_inside(&entry.allow[0], &project);
            assert_eq!(found, inside, "paths {paths}, allow {allow}");
        }
    }

    #[test]
    fn a_dependency_must_pass_every_entry_that_covers_its_target() {
        let rule = rule(
            r#"
            [[protected]]
            paths = ["magik"]
            allow = ["game"]
            [[protected]]
            paths = ["magik/internal"]
            allow = ["magik"]
            "#,
        )
        .unwrap();
        let forbidden = |from, to| rule.forbidding(&dependency(from, to)).is_some();
        assert!(!forbidden("magik/spell.gd", "magik/internal/rune.gd"));
        assert!(!forbidden("magik/internal/a.gd", "magik/internal/b.gd"));
        assert!(!forbidden("game/main.gd", "magik/spell.gd"));
        assert!(
            forbidden("game/main.gd", "magik/internal/rune.gd"),
            "the second entry forbids it"
        );
        assert!(forbidden("hud.gd", "magik/spell.gd"));
        assert!(!forbidden("hud.gd", "game/main.gd"), "no entry covers it");
    }
}
