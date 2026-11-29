use super::{
    Builtin, Family, Fix, FixtureFile, Glob, Meta, Preset, Rule, Scope, Setting, Source, Strength,
    declare_rule, per_script, script_violation,
};
use crate::model::{DeclarationKind, Level, Project, Violation};

declare_rule! {
    /// Flags every `static var`, in any script, with or without
    /// `class_name`. A static variable belongs to the class, so every
    /// instance and every script that names the class reads and writes the
    /// same value: it is global state. Inner classes and private caches
    /// such as `_cache` are flagged too. `static func` and `const` pass.
    ///
    /// Files that may keep static state go in `allow`.
    ///
    /// The [autoloads versus regular nodes](https://docs.godotengine.org/en/4.7/tutorials/best_practices/autoloads_versus_regular_nodes.html)
    /// page offers `static var` as a way to share variables without an
    /// autoload. gdarch counts both as global state, so the fix below uses a
    /// custom resource, which that page also suggests for shared data.
    ///
    /// ```gdscript
    /// # flagged
    /// static var best := 0
    /// ```
    ///
    /// ```gdscript
    /// # flagged, a private cache in an inner class
    /// class Icons:
    ///     static var _cache := {}
    /// ```
    ///
    /// ```gdscript
    /// # passes
    /// const MAX_SCORE := 999
    ///
    /// static func clamp_score(score: int) -> int:
    ///     return clampi(score, 0, MAX_SCORE)
    /// ```
    pub(crate) struct StaticVar {
        #[serde(default)]
        #[cfg_attr(test, schemars(with = "Vec<String>", extend("default" = [])))]
        allow: Vec<Glob>,
    }
    meta: Meta {
        id: "static-var",
        summary: "A `static var`, which is global state",
        help: "Keep the state on an object a scene owns and pass it to its users",
        family: Family::Coupling,
        scope: Scope::Line,
        presets: &[(Preset::Strict, Level::Warn)],
        settings: &[Setting {
            name: "allow",
            default: "[]",
            doc: "Project-relative globs of files whose static variables pass, in the \
                  gitignore syntax of the top-level `exclude`, anchored at the project \
                  root. A glob that matches no project file is a config error.",
            fields: &[],
        }],
        baseline: "One entry per static variable, keyed by its name.",
        why: "GDScript 4.1 added `static var`. Its value lives on the class, so any \
              script that names the class can change it, and it keeps its value \
              between scenes and between tests. That is a global variable with a \
              class name in front. Nystrom's chapter on singletons says such global \
              state makes code harder to reason about and couples the code that \
              shares it. gdarch flags private ones too, because every instance \
              still shares them.",
        diagram: None,
        examples: &[],
        fix: Fix {
            prose: "Keep the state on an object that a scene owns, and hand it to the \
                     scripts that need it, through an \
                     [exported property](https://docs.godotengine.org/en/4.7/tutorials/scripting/gdscript/gdscript_exports.html) \
                     or a method argument. A [custom resource](https://docs.godotengine.org/en/4.7/tutorials/scripting/resources.html#creating-your-own-resources) \
                     suits data that several scenes share.\n\n\
                     Below, `game.gd` writes the best score to a static variable of \
                     `Score`. After the fix, `Score` is a resource with an exported \
                     `best`, and `game.gd` exports the `Score` it writes to.",
            before: &[
                FixtureFile {
                    path: "game.gd",
                    text: include_str!("../../tests/fixtures/static-var-fix/before/game.gd"),
                },
                FixtureFile {
                    path: "score.gd",
                    text: include_str!("../../tests/fixtures/static-var-fix/before/score.gd"),
                },
            ],
            after: &[
                FixtureFile {
                    path: "game.gd",
                    text: include_str!("../../tests/fixtures/static-var-fix/after/game.gd"),
                },
                FixtureFile {
                    path: "score.gd",
                    text: include_str!("../../tests/fixtures/static-var-fix/after/score.gd"),
                },
            ],
        },
        since: "0.1.0",
        sources: &[
            Source {
                publisher: "Robert Nystrom",
                title: "Game Programming Patterns, Singleton",
                url: "https://gameprogrammingpatterns.com/singleton.html",
                quote: "One lesson we learned is that global variables are bad for a variety of reasons:",
                strength: Strength::Verified,
                note: Some("The reasons that follow include \"They make it harder to reason about code.\" and \"They encourage coupling.\""),
            },
            Source {
                publisher: "Godot",
                title: "GDScript reference, Static variables",
                url: "https://docs.godotengine.org/en/4.7/tutorials/scripting/gdscript/gdscript_basics.html#static-variables",
                quote: "This means that static variables share values between multiple instances, unlike regular member variables.",
                strength: Strength::Verified,
                note: Some("Backs the fact that the value is shared, not the advice against it."),
            },
        ],
    }
}

impl Rule for StaticVar {
    fn id(&self) -> &str {
        Self::META.id
    }

    fn review(&self, project: &Project) -> Result<Vec<String>, String> {
        match self.allow.iter().find(|glob| glob.matches_no_file(project)) {
            Some(glob) => Err(format!("allow `{}` matches no project file", glob.text)),
            None => Ok(Vec::new()),
        }
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        let statics = per_script(project, |script| &script.declarations)
            .filter(|(_, declaration)| declaration.kind == DeclarationKind::StaticVar)
            .filter(|(file, _)| !self.allow.iter().any(|glob| glob.matches(file)));
        for (file, declaration) in statics {
            let message = format!(
                "`static var {}` keeps state that every user of the class shares",
                declaration.name
            );
            let (span, name) = (declaration.span, &declaration.name);
            out.push(script_violation(Self::META.id, file, span, message, name));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Declaration, Script, Span};

    /// A script that declares only `declaration`.
    fn script(declaration: Declaration) -> Script {
        Script {
            declarations: vec![declaration],
            ..Script::default()
        }
    }

    #[test]
    fn allow_passes_its_files_and_rejects_a_glob_that_matches_nothing() {
        let rule: StaticVar = toml::from_str(r#"allow = ["cache"]"#).unwrap();
        let declaration = Declaration {
            kind: DeclarationKind::StaticVar,
            name: "icons".to_string(),
            span: Span::on_line(1),
            public: true,
            class: None,
        };
        let project = Project {
            files: vec!["cache/icons.gd".into(), "game.gd".into()],
            scripts: ["cache/icons.gd", "game.gd"]
                .map(|path| (path.to_string(), script(declaration.clone())))
                .into(),
            ..Project::default()
        };
        let mut found = Vec::new();
        rule.check(&project, &mut found);
        let paths: Vec<&str> = found.iter().map(|v| v.path.as_str()).collect();
        assert_eq!(paths, ["game.gd"]);
        assert!(rule.review(&project).is_ok());
        let unmatched: StaticVar = toml::from_str(r#"allow = ["ui"]"#).unwrap();
        assert_eq!(
            unmatched.review(&project).unwrap_err(),
            "allow `ui` matches no project file"
        );
    }
}
