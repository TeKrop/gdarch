use std::collections::{BTreeMap, BTreeSet};

use super::{
    Builtin, Example, Family, Fix, FixtureFile, Glob, Meta, Note, Preset, Rule, Scope, Setting,
    Source, Strength, all_script_files, declare_rule,
};
use crate::model::{Dependency, FileKind, Level, Mechanism, Project, Violation};

/// The fixture: a port, two adapters, and the files that use them. A link's
/// id starts with its mechanism group, which `docs/src/gdarch.css` colors.
const DIAGRAM: &str = r#"flowchart TB
    accDescr: storage/storage.gd is the port, file_storage.gd extends it and cached_storage.gd extends file_storage.gd. game.gd naming the port passes, as do main.gd in wiring-scripts naming file_storage.gd and main.tscn attaching it. main.gd typing a member variable with file_storage.gd or casting an existing value to it is flagged. game.gd naming file_storage.gd or preloading cached_storage.gd is flagged.
    game["game.gd"]:::script
    main["main.gd, in wiring-scripts"]:::script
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
    main compile5@-.->|"member type (flagged)"| file
    main compile6@-.->|"cast (flagged)"| file
"#;

const WIRING: &str = r#"wiring-scripts = ["main.gd"]

[rules.port-only-use]
ports = ["storage/storage.gd"]
"#;

const WIRING_DIAGRAM: &str = r#"flowchart TB
    accDescr: main.gd, in wiring-scripts, names storage/file_storage.gd and game.gd. game.gd names only storage/storage.gd, the port that file_storage.gd extends. Nothing is flagged.
    main["main.gd, in wiring-scripts"]:::script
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
    accDescr: game.tscn attaches game.gd and storage/file_storage.gd. game.gd names only storage/storage.gd, the port that file_storage.gd extends. Nothing is flagged.
    scene["game.tscn"]:::scene
    game["game.gd"]:::script
    port["storage/storage.gd, the port"]:::script
    file["storage/file_storage.gd"]:::script
    file inheritance1@-->|extends| port
    scene wiring1@-->|attaches| game
    scene wiring2@-->|attaches| file
    game compile1@-->|class-ref| port
"#;

const FOLDER: &str = r#"wiring-scripts = ["main.gd"]

[rules.port-only-use]
ports = ["ports/*.gd"]
"#;

const FOLDER_DIAGRAM: &str = r#"flowchart TB
    accDescr: game.gd names the ports ports/storage.gd and ports/audio.gd, which passes. adapters/file_storage.gd and adapters/mixer_audio.gd extend them. game.gd naming adapters/mixer_audio.gd is flagged.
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
    /// adapter's own file and the `wiring-scripts`. In a wiring script, it
    /// flags only the type of what the script keeps and of a value that
    /// already exists. A port is a script that says what the game needs, such
    /// as saving and loading a score. An adapter is a script that `extends`
    /// the port, directly or through another adapter, and does the work with
    /// one technology. Code that names the port keeps working when the adapter
    /// changes, and code that names the adapter doesn't.
    ///
    /// A script names an adapter through its `class_name`, in a type hint, a
    /// value or a `.new()` call, or through its path in `preload()` or
    /// `load()`. An adapter that `extends` another adapter is an adapter
    /// itself, so `extends` is allowed. Scenes and resources are no code, so a
    /// scene may attach an adapter or set it on an `@export` variable. Using
    /// an adapter through its autoload name isn't flagged either.
    ///
    /// The top-level `wiring-scripts` choose the adapters: they create them and
    /// hand them to the code that uses them, so they may name adapters. With no
    /// `wiring-scripts`, only scenes, resources and autoloads choose adapters.
    ///
    /// A wiring script still types what it keeps with the port. An adapter in
    /// the type of a member variable, a parameter or a return value is flagged
    /// there, `@export` variables included. So is a type that `:=` infers from
    /// `FileStorage.new()`, `preload("file_storage.gd").new()` or
    /// `as FileStorage`. A local variable may have the adapter's type, so the
    /// script can configure the adapter before it hands it over. An enum or an
    /// inner class of the adapter, as in `FileStorage.Mode`, isn't flagged. A
    /// type written through a constant, as in
    /// `const Adapter = preload("file_storage.gd")`, isn't either.
    ///
    /// A wiring script doesn't get the adapter back from the port either. The
    /// rule flags `storage is FileStorage` and `storage as FileStorage` there,
    /// and a node lookup such as `$Storage as FileStorage`, since the scene
    /// chose that adapter. A cast of what the script creates or loads passes,
    /// as in `preload("file_storage.tscn").instantiate() as FileStorage`.
    ///
    /// The rule also flags a local `var local: FileStorage = storage`, when
    /// `storage` is a node lookup, or a variable or parameter that the script
    /// types with a class other than an adapter. The local passes when gdarch
    /// can't tell the class from that declaration: a value with no written type
    /// or typed `Variant`, a type written through a constant, an inner class or
    /// a dotted type. A function call, an element such as `storages[0]` and a
    /// cast such as `$Storage as Storage` pass too.
    ///
    /// A script that the top-level `test-files` lists may name adapters too,
    /// since the test of an adapter has to create it.
    ///
    /// For example, with `ports = ["storage/storage.gd"]`, `game.gd` writing
    /// `var storage: FileStorage = FileStorage.new()` is flagged twice, for the
    /// type hint and for the `.new()` call. `var storage: Storage` passes
    /// when a scene or a wiring script sets it.
    ///
    /// The rule passes when `ports` is empty.
    pub(crate) struct PortOnlyUse {
        #[serde(default)]
        #[cfg_attr(test, schemars(with = "Vec<String>", extend("default" = [])))]
        ports: Vec<Glob>,
    }
    meta: Meta {
        id: "port-only-use",
        summary: "Code that names a subclass of a script in `ports`",
        problem: "This code names one subclass instead of the base class listed in `ports`. To switch to another subclass, you have to change this code too.",
        help: "Type it as the base class, and pick the subclass in a scene or `wiring-scripts`",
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
        ],
        examples: &[
            Example {
                title: "A wiring script chooses the adapter",
                prose: "`main.gd` creates a `FileStorage` and passes it to \
                        `Game.new(storage)`, and `game.gd` takes it in \
                        `_init(storage: Storage)`. Only `main.gd` names the adapter, so \
                        switching to another storage changes `main.gd` alone. If \
                        `main.gd` keeps the storage in a member variable, it writes \
                        `var storage: Storage`, since `var storage: FileStorage` is \
                        flagged.",
                config: WIRING,
                diagram: WIRING_DIAGRAM,
            },
            Example {
                title: "The scene chooses the adapter",
                prose: "`Storage` extends `Resource`, and `game.gd` declares \
                        `@export var storage: Storage`. `game.tscn` sets that variable to a \
                        resource whose script is `file_storage.gd`, so no script names the \
                        adapter and `wiring-scripts` stays empty. Use this for a node that a scene \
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
              creates the adapter, and gdarch's top-level `wiring-scripts` setting names those scripts.",
        diagram: Some(DIAGRAM),
        fix: Fix {
            prose: "Type the variable, parameter or return value with the port's \
                     `class_name`, and create the adapter in a script listed in `wiring-scripts` or set it \
                     in a scene. The [GDScript reference](https://docs.godotengine.org/en/4.8/tutorials/scripting/gdscript/gdscript_basics.html#inheritance) \
                     shows how a script extends another, and how a value of the child \
                     class fits a variable typed with the parent.\n\n\
                     This is dependency injection, since `game.gd` gets its storage \
                     from outside instead of creating it. Constructor injection passes \
                     the adapter to `_init()`, and setter injection sets a variable \
                     after `new()`.\n\n\
                     Below, `game.gd` creates a `FileStorage` and types its `storage` \
                     variable with it. After the fix, `game.gd` types it with the port \
                     `Storage`, and `main.gd`, listed in `wiring-scripts`, creates the adapter \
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
            note: Some("Verified for ports and adapters. The `wiring-scripts` setting is gdarch's choice."),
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
            note: Some("About .NET applications, which have one root. `wiring-scripts` may list several scripts, and scenes also choose adapters."),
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

impl PortOnlyUse {
    /// The warning on `port`, a port file no script extends, at the first
    /// `ports` entry that matches it.
    fn unextended(&self, port: &str) -> Note {
        let message = format!("no script extends the port `{port}`");
        match self.ports.iter().find(|glob| glob.matches(port)) {
            Some(glob) => glob.note(message),
            None => Note::at_entry(message),
        }
    }
}

impl Rule for PortOnlyUse {
    fn id(&self) -> &str {
        Self::META.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        // `review` already reported a misconfigured port entry.
        let ports = all_script_files("port", &self.ports, &project.files).unwrap_or_default();
        let adapters = adapters(project, &ports);
        let named = project.dependencies.iter().filter(|d| names_in_code(d));
        let found = named.filter_map(|d| Some((d, *adapters.get(d.to.as_str())?)));
        out.extend(found.filter_map(|(d, port)| {
            let place = flagged_place(project, &adapters, d)?;
            Some(violation(d, port, place))
        }));
    }

    fn review(&self, project: &Project) -> Result<Vec<Note>, Note> {
        let ports = all_script_files("port", &self.ports, &project.files)
            .map_err(|(index, message)| self.ports[index].note(message))?;
        let adapters = adapters(project, &ports);
        let extended: BTreeSet<&str> = adapters.into_values().collect();
        let unextended = ports.into_iter().filter(|port| !extended.contains(port));
        Ok(unextended.map(|port| self.unextended(port)).collect())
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

/// Whether `d` names the type of a member variable, a parameter or a return
/// value of its script.
// shortcut: a type written through a constant, `const Adapter = preload(...)`,
// makes no reference, so it passes. Follow the constant if a project needs it.
fn types_what_it_keeps(project: &Project, d: &Dependency) -> bool {
    let facts = project.scripts.get(&d.from);
    facts.is_some_and(|facts| facts.kept_types.contains(&d.span))
}

/// Whether `d` gives its script an adapter back from a value it already has. A
/// variable typed with one of `adapters` already gives it.
fn types_an_existing_value(
    project: &Project,
    adapters: &BTreeMap<&str, &str>,
    d: &Dependency,
) -> bool {
    let facts = project.scripts.get(&d.from);
    let mut types = facts
        .into_iter()
        .flat_map(|facts| &facts.existing_value_types);
    let Some(existing) = types.find(|existing| existing.span == d.span) else {
        return false;
    };
    let mut named = project.dependencies.iter().filter(|n| n.from == d.from);
    !named.any(|n| Some(n.span) == existing.declared_as && adapters.contains_key(n.to.as_str()))
}

/// How the message says where `d` names an adapter, or `None` where it may: in
/// a test file, and in a wiring script for anything but the type of what the
/// script keeps or of a value it already has.
fn flagged_place(
    project: &Project,
    adapters: &BTreeMap<&str, &str>,
    d: &Dependency,
) -> Option<&'static str> {
    if project.is_test(&d.from) {
        return None;
    }
    if !project.listed.wiring_scripts.contains(&d.from) {
        return Some("outside its own file and the wiring scripts");
    }
    if types_what_it_keeps(project, d) {
        return Some("as the type of a member variable, a parameter or a return value");
    }
    types_an_existing_value(project, adapters, d).then_some("as the type of an existing value")
}

/// The violation for `d`, which names an adapter of `port` at `place`.
fn violation(d: &Dependency, port: &str, place: &str) -> Violation {
    Violation {
        rule: PortOnlyUse::META.id.into(),
        path: d.from.clone(),
        span: Some(d.span),
        message: format!("names `{}`, an adapter of the port `{port}`, {place}", d.to),
        key: vec![(d.from.clone(), d.to.clone())],
        ..Violation::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::GodotVersion;

    #[test]
    fn adapters_extend_a_port_directly_or_through_another_adapter() {
        let files = [
            ("port.gd", ""),
            ("file.gd", "extends \"res://port.gd\"\n"),
            ("cached.gd", "extends \"res://file.gd\"\n"),
            ("base.gd", ""),
            ("other.gd", "extends \"res://base.gd\"\n"),
        ];
        let project = crate::in_memory::check(GodotVersion::V4_7, &files, "")
            .expect("valid config")
            .project;
        let adapters = adapters(&project, &BTreeSet::from(["port.gd"]));
        let found: Vec<(&str, &str)> = adapters.into_iter().collect();
        assert_eq!(found, [("cached.gd", "port.gd"), ("file.gd", "port.gd")]);
    }

    /// The lines of `main.gd`, a wiring script holding `source`, that the
    /// rule flags. `storage.gd` is the port and `file.gd` its adapter `File`.
    fn wiring_lines(source: &str) -> Vec<usize> {
        let files = [
            ("storage.gd", "class_name Storage\n"),
            ("file.gd", "class_name File\nextends Storage\n"),
            ("cached.gd", "class_name Cached\nextends File\n"),
            ("main.gd", source),
        ];
        let config = "wiring-scripts = [\"main.gd\"]\n\
                      [rules.port-only-use]\nports = [\"storage.gd\"]\n";
        let checked =
            crate::in_memory::check(GodotVersion::V4_7, &files, config).expect("valid config");
        let found = checked.violations.iter();
        let found = found.filter(|v| v.rule == PortOnlyUse::META.id && v.path == "main.gd");
        found.filter_map(|v| Some(v.span?.line)).collect()
    }

    #[test]
    fn a_wiring_script_types_what_it_keeps_with_the_port() {
        let flagged = [
            "var a: File",
            "var a: File = File.new()",
            "static var a: File",
            "@export var a: File",
            "var a: Array[File]",
            "var a: Dictionary[String, File]",
            "var a := File.new()",
            "var a := (File.new())",
            "var a := preload(\"res://file.gd\").new()",
            "@onready var a := $File as File",
            "class Inner:\tvar a: File",
            "signal made(a: File)",
            "func f(a: File): pass",
            "func f(a := File.new()): pass",
            "func f() -> File: return null",
            "func f() -> Array[File]: return []",
            "func f(): return func(a: File) -> void: pass",
        ];
        for source in flagged {
            assert_eq!(wiring_lines(source), [1], "{source}");
        }
    }

    #[test]
    fn a_wiring_script_creates_and_configures_an_adapter() {
        let passing = [
            "var a: Storage = File.new()",
            "var a := File.new() as Storage",
            "var a = File.new()",
            "const A = preload(\"res://file.gd\")",
            "var a := preload(\"res://file.gd\")",
            "func f(a: Storage = File.new()): pass",
            "func f():\n\tvar a: File = File.new()",
            "func f():\n\tvar a := File.new()",
            "func f():\n\tfor a: File in []: pass",
            "var a: File.Mode",
            "var a: Dictionary[String, File.Inner]",
            "var a := $File as File.Inner",
            "func f(): return load(\"res://file.gd\").new()",
        ];
        for source in passing {
            assert_eq!(wiring_lines(source), [0; 0], "{source}");
        }
    }

    /// The lines the rule flags in a function whose third line is `line`,
    /// below a member variable `kept` typed with the port.
    fn function_lines(line: &str) -> Vec<usize> {
        wiring_lines(&format!(
            "var kept: Storage\nfunc f(p: Storage, u):\n\t{line}\n"
        ))
    }

    #[test]
    fn a_wiring_script_never_gets_the_adapter_back_from_a_value() {
        let flagged = [
            "print(kept is File)",
            "print(kept is not File)",
            "print(u is Array[File])",
            "(kept as File).path()",
            "var a := kept as File",
            "var a := (self.kept) as File",
            "var a := u as Array[File]",
            "var a := _make() as File",
            "var a := $File as File",
            "var a: Storage = $File as File",
            "var a: File = kept",
            "var a: File = (self.kept)",
            "var a: File = p",
            "var a: File = $File",
            "var a: File = get_node(\"File\")",
            "for s: Storage in []: var a: File = s",
        ];
        for line in flagged {
            assert_eq!(function_lines(line), [3], "{line}");
        }
    }

    #[test]
    fn a_wiring_script_types_a_local_with_the_adapter_it_creates() {
        let passing = [
            "var a := File.new() as File",
            "var a := preload(\"res://file.tscn\").instantiate() as File",
            "var a := (load(\"res://file.tscn\").instantiate()) as File",
            "var a: File = u.instantiate()",
            "var a := preload(\"res://file.tres\") as File",
            "var a := load(\"res://file.tres\") as File",
            "var a := ResourceLoader.load(\"res://file.tres\") as File",
            "var a := (ResourceLoader).load(\"res://file.tres\") as File",
            "var a: File",
            "print(kept is File.Inner)",
            "print(kept as Storage)",
            // The type of the value is unknown, or already an adapter.
            "var a: File = u",
            "var a: File = _make()",
            "for c: Cached in []: var a: File = c",
            "for s: Alias in []: var a: File = s",
            "for s: Array[File] in []: var a: Array[File] = s",
        ];
        for line in passing {
            let source = format!("{line}\nconst Alias = preload(\"res://file.gd\")");
            assert_eq!(function_lines(&source), [0; 0], "{line}");
        }
    }

    #[test]
    fn a_value_types_a_local_by_the_declaration_it_names() {
        let member = "var s: Storage\n";
        let found = [
            ("func f(x):\n\tmatch x:\n\t\tvar s: var a: File = s", None),
            ("func f():\n\tconst s = null\n\tvar a: File = s", None),
            ("var b:\n\tset(s):\n\t\tvar a: File = s", None),
            ("var b:\n\tset(v):\n\t\tvar a: File = s", Some(4)),
            (
                "class In extends File:\n\tpass\nfunc f(p: In):\n\tvar a: File = p",
                None,
            ),
            (
                "class In:\n\tconst Storage = 3\nfunc f():\n\tvar a: File = s",
                Some(5),
            ),
            (
                "func g():\n\tconst Storage = 3\nfunc f():\n\tvar a: File = s",
                Some(5),
            ),
            ("var b: Storage:\n\tset(v):\n\t\tvar a: File = v", Some(4)),
            ("var b: File:\n\tset(v): var a: File = v", Some(2)),
            (
                "func f(x):\n\tmatch x:\n\t\tvar s: pass\n\tvar a: File = s",
                Some(5),
            ),
            (
                "func f(x):\n\tif x:\n\t\tconst s = null\n\tvar a: File = s",
                Some(5),
            ),
            ("func f(p: Variant):\n\tvar a: File = p", None),
            ("func f(p: File.In):\n\tvar a: File = p", None),
            ("func f():\n\tvar a: File = $File as Storage", None),
        ];
        for (source, line) in found {
            let lines = wiring_lines(&format!("{member}{source}\n"));
            assert_eq!(lines, Vec::from_iter(line), "{source}");
        }
    }

    #[test]
    fn a_wiring_script_that_is_an_adapter_may_type_its_own_class_with_another() {
        let lines = |value: &str| {
            wiring_lines(&format!(
                "class_name Main\nextends File\nfunc f(own: Main, port: Storage):\n\tvar a: File = {value}\n"
            ))
        };
        assert_eq!(lines("own"), [0; 0]);
        assert_eq!(lines("port"), [4]);
    }
}
