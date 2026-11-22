use std::collections::{BTreeMap, BTreeSet};

use super::{
    Builtin, Family, Fix, FixtureFile, Glob, Meta, Preset, Rule, Setting, Source, Strength,
    declare_rule, drop_repeats,
};
use crate::model::{Dependency, FileKind, Level, Mechanism, Project, Violation};

declare_rule! {
    /// Flags code that names an adapter of a declared port outside the
    /// adapter's own file. A port is a script that says what the game needs,
    /// such as saving and loading a score. An adapter is a script that
    /// `extends` the port, directly or through another adapter, and does the
    /// work with one technology. Code that names the port keeps working when
    /// the adapter changes, and code that names the adapter doesn't.
    ///
    /// A script names an adapter through its `class_name` in a type hint or
    /// a value, or through its path in `preload()` or `load()`. `X.new()` is
    /// allowed anywhere, because some file has to create the adapter, but
    /// `preload("adapter.gd").new()` names the path and is flagged. Using the
    /// adapter through an autoload name isn't flagged. An
    /// adapter that `extends` another adapter is an adapter itself, so
    /// `extends` is allowed too. Scenes and resources are no code, so a scene
    /// may attach an adapter.
    ///
    /// For example, with `ports = ["storage/storage.gd"]`, `game.gd` writing
    /// `var storage: FileStorage = FileStorage.new()` is flagged once, for the
    /// type hint. `var storage: Storage = FileStorage.new()` passes.
    ///
    /// The rule passes when `ports` is empty.
    pub(crate) struct PortOnlyUse {
        #[serde(default)]
        #[cfg_attr(test, schemars(with = "Vec<String>", extend("default" = [])))]
        ports: Vec<Glob>,
    }
    meta: Meta {
        id: "port-only-use",
        family: Family::Boundaries,
        presets: &[(Preset::Recommended, Level::Error), (Preset::Strict, Level::Error)],
        settings: &[Setting {
            name: "ports",
            default: "[]",
            doc: "Project-relative paths of the port scripts, such as \
                  `\"app/storage/storage.gd\"`. A path that matches no project file, or \
                  matches a file that isn't a `.gd` script, is a config error. A port that \
                  no script extends gives a config warning.",
        }],
        baseline: "One entry keyed by the adapter's path, at the file that names it.",
        why: "Godot lets any script name any `class_name`, so nothing stops game code \
              from reaching past a port to the adapter behind it. Cockburn's hexagonal \
              architecture keeps the application ignorant of what sits behind each \
              port, so an adapter can change without the application changing. In \
              GDScript a port is a base script and an adapter extends it, so gdarch \
              finds adapters through `extends`. Allowing `X.new()` anywhere is \
              gdarch's choice: the file that builds the adapter is the one place that \
              has to know it.",
        diagram: None,
        fix: Fix {
            prose: "Type the variable, parameter or return value with the port's \
                     `class_name`, and keep the adapter's name in the `.new()` call that \
                     creates it. The [GDScript reference](https://docs.godotengine.org/en/4.7/tutorials/scripting/gdscript/gdscript_basics.html#inheritance) \
                     shows how a script extends another, and how a value of the child \
                     class fits a variable typed with the parent.\n\n\
                     Below, `game.gd` types its `storage` variable with the adapter \
                     `FileStorage`. After the fix, it types it with the port `Storage`.",
            before: &[FixtureFile {
                path: "game.gd",
                text: include_str!("../../tests/fixtures/port-only-use-fix/before/game.gd"),
            }],
            after: &[FixtureFile {
                path: "game.gd",
                text: include_str!("../../tests/fixtures/port-only-use-fix/after/game.gd"),
            }],
        },
        since: "0.1.0",
        sources: &[Source {
            title: "Alistair Cockburn, Hexagonal architecture",
            url: "https://alistair.cockburn.us/hexagonal-architecture/",
            quote: "The application is blissfully ignorant of the nature of the input device.",
            strength: Strength::Verified,
            note: Some("Verified for ports and adapters. Allowing `.new()` anywhere is gdarch's choice."),
        }],
    }
}

/// Whether `d` names its target in code: a script's class name or path use,
/// not an `extends`, not a `.new()` and no scene's use.
fn names_in_code(d: &Dependency) -> bool {
    let mechanism = matches!(
        d.mechanism,
        Mechanism::ClassRef | Mechanism::Preload | Mechanism::Load
    );
    mechanism && !d.constructs && FileKind::of(&d.from) == Some(FileKind::Script)
}

impl PortOnlyUse {
    /// The project files `port` matches, or the config error when it matches
    /// none or a file that is no script.
    fn port_files<'p>(port: &Glob, project: &'p Project) -> Result<Vec<&'p str>, String> {
        let matched = project.files.iter().filter(|file| port.matches(file));
        let files: Vec<&str> = matched.map(String::as_str).collect();
        if let Some(file) = files
            .iter()
            .find(|file| FileKind::of(file) != Some(FileKind::Script))
        {
            return Err(format!(
                "port `{}` matches `{file}`, which is no script",
                port.text
            ));
        }
        if files.is_empty() {
            return Err(format!("port `{}` matches no project file", port.text));
        }
        Ok(files)
    }

    /// Every port file, or the config error of the first misconfigured port.
    fn all_port_files<'p>(&self, project: &'p Project) -> Result<Vec<&'p str>, String> {
        let mut files = Vec::new();
        for port in &self.ports {
            files.extend(Self::port_files(port, project)?);
        }
        files.sort_unstable();
        files.dedup();
        Ok(files)
    }
}

impl Rule for PortOnlyUse {
    fn id(&self) -> &str {
        Self::META.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        // `review` already reported a misconfigured port.
        let ports = self.all_port_files(project).unwrap_or_default();
        let adapters = adapters(project, &ports);
        let named = project.dependencies.iter().filter(|d| names_in_code(d));
        let found = named.filter_map(|d| Some((d, *adapters.get(d.to.as_str())?)));
        let mut found: Vec<Violation> = found.map(|(d, port)| violation(d, port)).collect();
        drop_repeats(&mut found);
        out.append(&mut found);
    }

    fn review(&self, project: &Project) -> Result<Vec<String>, String> {
        let ports = self.all_port_files(project)?;
        let adapters = adapters(project, &ports);
        let extended: BTreeSet<&str> = adapters.into_values().collect();
        let unextended = ports.into_iter().filter(|port| !extended.contains(port));
        Ok(unextended
            .map(|port| format!("no script extends the port `{port}`"))
            .collect())
    }
}

/// Each adapter, with the port it extends, directly or through other adapters.
fn adapters<'p>(project: &'p Project, ports: &[&'p str]) -> BTreeMap<&'p str, &'p str> {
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
        rule: PortOnlyUse::META.id,
        path: d.from.clone(),
        line: Some(d.line),
        message: format!(
            "names `{}`, an adapter of the port `{port}`, outside its own file",
            d.to
        ),
        key: vec![(d.from.clone(), d.to.clone())],
        ..Violation::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Confidence;

    fn extends(from: &str, to: &str) -> Dependency {
        Dependency {
            from: from.to_string(),
            line: 1,
            to: to.to_string(),
            mechanism: Mechanism::Extends,
            confidence: Confidence::Certain,
            constructs: false,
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
        let adapters = adapters(&project, &["port.gd"]);
        let found: Vec<(&str, &str)> = adapters.into_iter().collect();
        assert_eq!(found, [("cached.gd", "port.gd"), ("file.gd", "port.gd")]);
    }
}
