use std::collections::{BTreeMap, BTreeSet};

use super::{
    Builtin, Example, Family, Fix, FixtureFile, Glob, Meta, Preset, Rule, Scope, Setting, Source,
    Strength, declare_rule,
};
use crate::model::{Dependency, FileKind, Level, Mechanism, Project, Violation};

/// The fixture: a port, two adapters, and the files that use them. A link's
/// id starts with its mechanism group, which `docs/src/gdarch.css` colors.
const DIAGRAM: &str = r#"flowchart TB
    game["game.gd"]:::script
    main["main.gd, in wiring"]:::script
    scene["main.tscn"]:::scene
    port["storage/storage.gd, the port"]:::script
    file["storage/file_storage.gd"]:::script
    cached["storage/cached_storage.gd"]:::script
    file inheritance1@-->|extends| port
    cached inheritance2@-->|extends| file
    game compile1@-->|class-ref| port
    main compile2@-->|class-ref| file
    scene wiring1@-->|attaches| file
    game compile3@-.->|"class-ref (flagged)"| file
    game compile4@-.->|"preload (flagged)"| cached
"#;

const WIRING: &str = r#"[rules.port-only-use]
ports = ["storage/storage.gd"]
wiring = ["main.gd"]
"#;

const WIRING_DIAGRAM: &str = r#"flowchart TB
    main["main.gd, in wiring"]:::script
    game["game.gd"]:::script
    port["storage/storage.gd, the port"]:::script
    file["storage/file_storage.gd"]:::script
    file inheritance1@-->|extends| port
    main compile1@-->|class-ref| file
    main compile2@-->|class-ref| game
    game compile3@-->|class-ref| port
"#;

const SCENE: &str = r#"[rules.port-only-use]
ports = ["storage/storage.gd"]
"#;

const SCENE_DIAGRAM: &str = r#"flowchart TB
    scene["game.tscn"]:::scene
    game["game.gd"]:::script
    port["storage/storage.gd, the port"]:::script
    file["storage/file_storage.gd"]:::script
    file inheritance1@-->|extends| port
    scene wiring1@-->|attaches| game
    scene wiring2@-->|attaches| file
    game compile1@-->|class-ref| port
"#;

const FOLDER: &str = r#"[rules.port-only-use]
ports = ["ports/*.gd"]
wiring = ["main.gd"]
"#;

const FOLDER_DIAGRAM: &str = r#"flowchart TB
    game["game.gd"]:::script
    storage["ports/storage.gd"]:::script
    audio["ports/audio.gd"]:::script
    file["adapters/file_storage.gd"]:::script
    mixer["adapters/mixer_audio.gd"]:::script
    file inheritance1@-->|extends| storage
    mixer inheritance2@-->|extends| audio
    game compile1@-->|class-ref| storage
    game compile2@-->|class-ref| audio
    game compile3@-.->|"class-ref (flagged)"| mixer
"#;

declare_rule! {
    /// Flags code that names an adapter of a declared port, outside the
    /// adapter's own file and the `wiring` scripts. A port is a script that
    /// says what the game needs, such as saving and loading a score. An
    /// adapter is a script that `extends` the port, directly or through
    /// another adapter, and does the work with one technology. Code that names
    /// the port keeps working when the adapter changes, and code that names
    /// the adapter doesn't.
    ///
    /// A script names an adapter through its `class_name`, in a type hint, a
    /// value or a `.new()` call, or through its path in `preload()` or
    /// `load()`. An adapter that `extends` another adapter is an adapter
    /// itself, so `extends` is allowed. Scenes and resources are no code, so a
    /// scene may attach an adapter or set it on an `@export` variable. Using
    /// an adapter through its autoload name isn't flagged either.
    ///
    /// The scripts in `wiring` choose the adapters: they create them and hand
    /// them to the code that uses them, so they may name adapters. With no
    /// `wiring`, only scenes, resources and autoloads choose adapters.
    ///
    /// For example, with `ports = ["storage/storage.gd"]`, `game.gd` writing
    /// `var storage: FileStorage = FileStorage.new()` is flagged twice, for the
    /// type hint and for the `.new()` call. `var storage: Storage` passes
    /// when a scene or a `wiring` script sets it.
    ///
    /// The rule passes when `ports` is empty.
    pub(crate) struct PortOnlyUse {
        #[serde(default)]
        #[cfg_attr(test, schemars(with = "Vec<String>", extend("default" = [])))]
        ports: Vec<Glob>,
        #[serde(default)]
        #[cfg_attr(test, schemars(with = "Vec<String>", extend("default" = [])))]
        wiring: Vec<Glob>,
    }
    meta: Meta {
        id: "port-only-use",
        summary: "Code that names a port's adapter outside the wiring",
        help: "Type it with the port's `class_name` and set the adapter in `wiring` or a scene",
        family: Family::Boundaries,
        scope: Scope::Line,
        presets: &[(Preset::Recommended, Level::Error), (Preset::Strict, Level::Error)],
        settings: &[
            Setting {
                name: "ports",
                default: "[]",
                doc: "Project-relative globs of the port scripts, such as \
                      `\"storage/storage.gd\"` or `\"ports/*.gd\"`, anchored at the project \
                      root. A glob that matches no project file, or matches a file that \
                      isn't a `.gd` script, is a config error. A port that no script \
                      extends gives a config warning.",
                fields: &[],
            },
            Setting {
                name: "wiring",
                default: "[]",
                doc: "Project-relative globs of the scripts that may name adapters, such \
                      as `\"main.gd\"`, anchored at the project root. A glob that matches \
                      no project file, or matches a file that isn't a `.gd` script, is a \
                      config error.",
                fields: &[],
            },
        ],
        examples: &[
            Example {
                title: "A wiring script chooses the adapter",
                prose: "`main.gd` creates a `FileStorage` and passes it to \
                        `Game.new(storage)`, and `game.gd` takes it in \
                        `_init(storage: Storage)`. Only `main.gd` names the adapter, so \
                        switching to another storage changes `main.gd` alone.",
                config: WIRING,
                diagram: WIRING_DIAGRAM,
            },
            Example {
                title: "The scene chooses the adapter",
                prose: "`Storage` extends `Resource`, and `game.gd` declares \
                        `@export var storage: Storage`. `game.tscn` sets that variable to a \
                        resource whose script is `file_storage.gd`, so no script names the \
                        adapter and `wiring` stays empty. Use this for a node that a scene \
                        creates, since `instantiate()` calls `_init()` with no arguments.",
                config: SCENE,
                diagram: SCENE_DIAGRAM,
            },
            Example {
                title: "Every port in one folder",
                prose: "`ports/*.gd` makes each script in `ports` a port, so a new port \
                        needs no config change. `game.gd` naming the adapter \
                        `MixerAudio` is flagged.",
                config: FOLDER,
                diagram: FOLDER_DIAGRAM,
            },
        ],
        baseline: "One entry keyed by the adapter's path, at the file that names it.",
        why: "Godot lets any script name any `class_name`, so nothing stops game code \
              from reaching past a port to the adapter behind it. Cockburn's hexagonal \
              architecture keeps the application ignorant of what sits behind each \
              port, so an adapter can change without the application changing. In \
              GDScript a port is a base script and an adapter extends it, so gdarch \
              finds adapters through `extends`. Handing a script the adapter it uses, \
              instead of letting it create one, is Fowler's dependency injection. \
              Some place has to choose the adapter, and Seemann calls it the \
              composition root. In Godot it is a scene, an autoload or a script that \
              creates the adapter, and gdarch's `wiring` setting names those scripts.",
        diagram: Some(DIAGRAM),
        fix: Fix {
            prose: "Type the variable, parameter or return value with the port's \
                     `class_name`, and create the adapter in a `wiring` script or set it \
                     in a scene. The [GDScript reference](https://docs.godotengine.org/en/4.7/tutorials/scripting/gdscript/gdscript_basics.html#inheritance) \
                     shows how a script extends another, and how a value of the child \
                     class fits a variable typed with the parent.\n\n\
                     This is dependency injection, since `game.gd` gets its storage \
                     from outside instead of creating it. Constructor injection passes \
                     the adapter to `_init()`, and setter injection sets a variable \
                     after `new()`.\n\n\
                     Below, `game.gd` creates a `FileStorage` and types its `storage` \
                     variable with it. After the fix, `game.gd` types it with the port \
                     `Storage`, and `main.gd`, listed in `wiring`, creates the adapter \
                     and sets it.",
            before: &[FixtureFile {
                path: "game.gd",
                text: include_str!("../../tests/fixtures/port-only-use-fix/before/game.gd"),
            }],
            after: &[
                FixtureFile {
                    path: "gdarch.toml",
                    text: include_str!("../../tests/fixtures/port-only-use-fix/after/gdarch.toml"),
                },
                FixtureFile {
                    path: "game.gd",
                    text: include_str!("../../tests/fixtures/port-only-use-fix/after/game.gd"),
                },
                FixtureFile {
                    path: "main.gd",
                    text: include_str!("../../tests/fixtures/port-only-use-fix/after/main.gd"),
                },
            ],
        },
        since: "0.1.0",
        sources: &[Source {
            publisher: "Alistair Cockburn",
            title: "Hexagonal architecture",
            url: "https://alistair.cockburn.us/hexagonal-architecture/",
            quote: "The application is blissfully ignorant of the nature of the input device.",
            strength: Strength::Verified,
            note: Some("Verified for ports and adapters. The `wiring` setting is gdarch's choice."),
        }, Source {
            publisher: "Martin Fowler",
            title: "Inversion of Control Containers and the Dependency Injection pattern",
            url: "https://martinfowler.com/articles/injection.html",
            quote: "The names I'm using for them are Constructor Injection, Setter Injection, \
                    and Interface Injection.",
            strength: Strength::Verified,
            note: Some("About Java containers. GDScript has no interfaces, so a port is a base script."),
        }, Source {
            publisher: "Mark Seemann",
            title: "Composition Root",
            url: "https://blog.ploeh.dk/2011/07/28/CompositionRoot/",
            quote: "A Composition Root is a (preferably) unique location in an application \
                    where modules are composed together.",
            strength: Strength::Loose,
            note: Some("About .NET applications, which have one root. `wiring` may list several scripts, and scenes also choose adapters."),
        }],
    }
}

/// Whether `d` names its target in code: a script's class name or path use,
/// not an `extends` and no scene's use.
fn names_in_code(d: &Dependency) -> bool {
    let mechanism = matches!(
        d.mechanism,
        Mechanism::ClassRef | Mechanism::Preload | Mechanism::Load
    );
    mechanism && FileKind::of(&d.from) == Some(FileKind::Script)
}

/// The project files `glob`, an entry of the setting `setting`, matches, or
/// the config error when it matches none or a file that is no script.
fn script_files<'p>(
    setting: &str,
    glob: &Glob,
    project: &'p Project,
) -> Result<Vec<&'p str>, String> {
    let files: Vec<&str> = glob.files(project).collect();
    if let Some(file) = files
        .iter()
        .find(|file| FileKind::of(file) != Some(FileKind::Script))
    {
        return Err(format!(
            "{setting} `{}` matches `{file}`, which is no script",
            glob.text
        ));
    }
    if files.is_empty() {
        return Err(format!("{setting} `{}` matches no project file", glob.text));
    }
    Ok(files)
}

/// Every file the entries `globs` of `setting` match, or the config error of
/// the first entry that is wrong.
fn all_script_files<'p>(
    setting: &str,
    globs: &[Glob],
    project: &'p Project,
) -> Result<BTreeSet<&'p str>, String> {
    let mut files = BTreeSet::new();
    for glob in globs {
        files.extend(script_files(setting, glob, project)?);
    }
    Ok(files)
}

impl Rule for PortOnlyUse {
    fn id(&self) -> &str {
        Self::META.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        // `review` already reported a misconfigured port or wiring entry.
        let ports = all_script_files("port", &self.ports, project).unwrap_or_default();
        let wiring = all_script_files("wiring", &self.wiring, project).unwrap_or_default();
        let adapters = adapters(project, &ports);
        let named = project.dependencies.iter().filter(|d| names_in_code(d));
        let unwired = named.filter(|d| !wiring.contains(d.from.as_str()));
        let found = unwired.filter_map(|d| Some((d, *adapters.get(d.to.as_str())?)));
        out.extend(found.map(|(d, port)| violation(d, port)));
    }

    fn review(&self, project: &Project) -> Result<Vec<String>, String> {
        let ports = all_script_files("port", &self.ports, project)?;
        all_script_files("wiring", &self.wiring, project)?;
        let adapters = adapters(project, &ports);
        let extended: BTreeSet<&str> = adapters.into_values().collect();
        let unextended = ports.into_iter().filter(|port| !extended.contains(port));
        Ok(unextended
            .map(|port| format!("no script extends the port `{port}`"))
            .collect())
    }
}

/// Each adapter, with the port it extends, directly or through other adapters.
fn adapters<'p>(project: &'p Project, ports: &BTreeSet<&'p str>) -> BTreeMap<&'p str, &'p str> {
    let mut adapters: BTreeMap<&str, &str> = BTreeMap::new();
    let mut parents: Vec<(&str, &str)> = ports.iter().map(|&port| (port, port)).collect();
    while let Some((parent, port)) = parents.pop() {
        let extends = project.dependencies.iter().filter(|d| is_extends(d));
        let children = extends.filter(|d| d.to == parent).map(|d| d.from.as_str());
        // A port that extends a port stays a port, and a loop ends.
        let children: Vec<&str> = children
            .filter(|child| !ports.contains(child))
            .filter(|child| !adapters.contains_key(child))
            .collect();
        for child in children {
            adapters.insert(child, port);
            parents.push((child, port));
        }
    }
    adapters
}

/// Whether `d` is an `extends`, which makes its file a subclass of its target.
fn is_extends(d: &Dependency) -> bool {
    d.mechanism == Mechanism::Extends
}

/// The violation for `d`, which names an adapter of `port`.
fn violation(d: &Dependency, port: &str) -> Violation {
    Violation {
        rule: PortOnlyUse::META.id.into(),
        path: d.from.clone(),
        span: Some(d.span),
        message: format!(
            "names `{}`, an adapter of the port `{port}`, outside its own file and the `wiring` scripts",
            d.to
        ),
        key: vec![(d.from.clone(), d.to.clone())],
        ..Violation::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Confidence, Span};

    fn extends(from: &str, to: &str) -> Dependency {
        Dependency {
            from: from.to_string(),
            span: Span::on_line(1),
            to: to.to_string(),
            mechanism: Mechanism::Extends,
            confidence: Confidence::Certain,
        }
    }

    #[test]
    fn adapters_extend_a_port_directly_or_through_another_adapter() {
        let project = Project {
            dependencies: vec![
                extends("file.gd", "port.gd"),
                extends("cached.gd", "file.gd"),
                extends("other.gd", "base.gd"),
            ],
            ..Project::default()
        };
        let adapters = adapters(&project, &BTreeSet::from(["port.gd"]));
        let found: Vec<(&str, &str)> = adapters.into_iter().collect();
        assert_eq!(found, [("cached.gd", "port.gd"), ("file.gd", "port.gd")]);
    }
}
