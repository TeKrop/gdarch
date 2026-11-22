use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Deserializer};

use super::{
    Builtin, Example, Family, Field, Fix, FixtureFile, Glob, Meta, Preset, Rule, Setting, Source,
    Strength, declare_rule, is_kebab_case,
};
use crate::model::{Dependency, Level, Project, Violation};

mod examples;

use examples::{
    ALSO_USE, ALSO_USE_DIAGRAM, DEEPEST, DEEPEST_DIAGRAM, INDEPENDENT, INDEPENDENT_DIAGRAM, STACK,
    STACK_DIAGRAM,
};

/// The fixture's three layers, top to bottom. A link's id starts with its
/// mechanism group, which `docs/gdarch.css` colors. The flagged link goes up.
const DIAGRAM: &str = r#"flowchart TB
    subgraph board["Layer board"]
        hud["board/hud.gd"]:::script
    end
    subgraph model["Layer model, also_use board"]
        rules["model/rules.gd"]:::script
    end
    subgraph base["Layer base"]
        card["base/card.gd"]:::script
    end
    hud compile1@-->|class-ref| rules
    rules compile2@-->|class-ref| card
    card compile3@-.->|"class-ref (flagged)"| hud
"#;

declare_rule! {
    /// Flags a dependency that goes against the layers in `layers`. The list
    /// runs from the top layer to the bottom one. A file may depend on files
    /// in its own layer and in any layer listed after it. A dependency on a
    /// layer listed before it is flagged, unless the file's layer names that
    /// layer in `also_use`.
    ///
    /// Each layer is a `name` and the `paths` of its files. When the paths of
    /// two layers match a file, the deepest match wins, so `app/ui/debug`
    /// can sit in a lower layer than `app/ui`. A file in no layer is
    /// unrestricted, and gdarch doesn't follow paths through it. Every
    /// mechanism counts, `autoload` included, and each dependency is one
    /// violation.
    ///
    /// With `independent = true`, the items of a layer may not depend on each
    /// other, with no exception. Each `paths` entry is one item. An entry
    /// whose last segment is a glob gives one item per match: `app/features/*/`
    /// gives one per folder, and `app/features/*` also makes each loose file an
    /// item. Items may still depend on the layers listed after them.
    ///
    /// The rule passes when `layers` is empty.
    pub(crate) struct LayerDependency {
        #[serde(default, deserialize_with = "layers")]
        #[cfg_attr(test, schemars(extend("default" = [])))]
        layers: Vec<Layer>,
    }
    meta: Meta {
        id: "layer-dependency",
        family: Family::Boundaries,
        presets: &[(Preset::Recommended, Level::Error), (Preset::Strict, Level::Error)],
        settings: &[Setting {
            name: "layers",
            default: "[]",
            doc: "The layers from top to bottom, each a `[[rules.layer-dependency.layers]]` \
                  table with the fields below. A path that matches no project file, two \
                  layers matching a file at the same depth, and an independent layer with \
                  fewer than two items are config errors. An `also_use` entry that no \
                  dependency uses gives a config warning.",
            fields: &[
                Field {
                    name: "name",
                    default: None,
                    doc: "A kebab-case name, unique among the layers.",
                },
                Field {
                    name: "paths",
                    default: None,
                    doc: "Project-relative globs of the layer's files, in gitignore syntax. \
                          They are anchored at the project root, so `ui` matches the \
                          folder `ui` and never `app/ui`. Each entry is one item of an \
                          independent layer.",
                },
                Field {
                    name: "also_use",
                    default: Some("[]"),
                    doc: "Names of layers listed before this one that its files may \
                          depend on anyway. Naming the layer itself or a layer after it \
                          is a config error.",
                },
                Field {
                    name: "independent",
                    default: Some("false"),
                    doc: "`true` forbids dependencies between the layer's items. Files \
                          of one item may still depend on each other.",
                },
            ],
        }],
        examples: &[
            Example {
                title: "A stack of layers",
                prose: "Three layers, top to bottom. `ui` may use `gameplay` and `data`, \
                        `gameplay` may use `data`, and `data` may use neither.",
                config: STACK,
                diagram: STACK_DIAGRAM,
            },
            Example {
                title: "A lower layer that uses an upper one",
                prose: "`gameplay` names `ui` in `also_use`, so `gameplay/level.gd` may \
                        open `ui/pause_menu.gd`. `data` has no such entry, so its \
                        dependency on `ui` is still flagged. Remove the entry once the \
                        code moves.",
                config: ALSO_USE,
                diagram: ALSO_USE_DIAGRAM,
            },
            Example {
                title: "Features that don't know each other",
                prose: "`features/*/` gives one item per folder under `features`. Each \
                        feature may use `shared`, below it, and no other feature.",
                config: INDEPENDENT,
                diagram: INDEPENDENT_DIAGRAM,
            },
            Example {
                title: "A folder in a lower layer than its parent",
                prose: "`ui/debug` matches deeper than `ui`, so its files sit in the \
                        `debug` layer. `ui` may use the debug overlay, and the overlay \
                        may not use the rest of `ui`.",
                config: DEEPEST,
                diagram: DEEPEST_DIAGRAM,
            },
        ],
        baseline: "One entry per dependency, keyed by its target's path, at the file \
                   that depends.",
        why: "Godot puts no boundary between folders: any script can name any \
              `class_name` or preload any path. import-linter's layers and \
              independence contracts check such boundaries for Python packages, and \
              gdarch applies them to Godot files. An ordinary layer is import-linter's \
              siblings separated by `:`, and an independent layer its siblings \
              separated by `|`. import-linter also follows indirect imports, and \
              gdarch checks direct dependencies only. Martin's Dependency Rule asks for \
              the same direction in his clean architecture.",
        diagram: Some(DIAGRAM),
        fix: Fix {
            prose: "Move the code the lower layer needs down into it, or let the upper \
                     layer pass it in. A [signal](https://docs.godotengine.org/en/4.7/getting_started/step_by_step/signals.html) \
                     lets a lower file announce an event without naming the file that \
                     handles it.\n\n\
                     Below, `base/card.gd` in the bottom layer types a variable with \
                     `Hud` from the top layer to refresh it. After the fix, `card.gd` \
                     emits a `flipped` signal, and `hud.gd` connects to it.",
            before: &[
                FixtureFile {
                    path: "gdarch.toml",
                    text: include_str!("../../../tests/fixtures/layer-dependency-fix/before/gdarch.toml"),
                },
                FixtureFile {
                    path: "base/card.gd",
                    text: include_str!("../../../tests/fixtures/layer-dependency-fix/before/base/card.gd"),
                },
            ],
            after: &[
                FixtureFile {
                    path: "base/card.gd",
                    text: include_str!("../../../tests/fixtures/layer-dependency-fix/after/base/card.gd"),
                },
                FixtureFile {
                    path: "board/hud.gd",
                    text: include_str!("../../../tests/fixtures/layer-dependency-fix/after/board/hud.gd"),
                },
            ],
        },
        since: "0.1.0",
        sources: &[
            Source {
                title: "import-linter, Layers contract",
                url: "https://import-linter.readthedocs.io/en/stable/contract_types/layers/",
                quote: "Layers contracts enforce a 'layered architecture', where higher \
                        layers may depend on lower layers, but not the other way around.",
                strength: Strength::Verified,
                note: Some("About Python packages. import-linter also checks indirect imports."),
            },
            Source {
                title: "import-linter, Independence contract",
                url: "https://import-linter.readthedocs.io/en/stable/contract_types/independence/",
                quote: "Independence contracts check that a set of modules do not depend on \
                        each other.",
                strength: Strength::Verified,
                note: Some("About Python packages."),
            },
            Source {
                title: "Robert C. Martin, The Clean Architecture",
                url: "https://blog.cleancoder.com/uncle-bob/2012/08/13/the-clean-architecture.html",
                quote: "This rule says that source code dependencies can only point inwards.",
                strength: Strength::Loose,
                note: Some("About concentric circles of an application, not configured layers."),
            },
        ],
    }
}

/// One `[[rules.layer-dependency.layers]]` table.
#[derive(Debug, Deserialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
struct Layer {
    /// A kebab-case name, unique among the layers.
    name: String,
    /// Project-relative globs of the layer's files.
    #[cfg_attr(test, schemars(with = "Vec<String>"))]
    paths: Vec<Glob>,
    /// Layers listed before this one that its files may use.
    #[serde(default)]
    also_use: Vec<String>,
    /// Whether the layer's items may not depend on each other.
    #[serde(default)]
    independent: bool,
}

/// The `layers` list, or the error for the first mistake that needs no
/// project files to find.
fn layers<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<Layer>, D::Error> {
    let layers = Vec::<Layer>::deserialize(deserializer)?;
    for (index, layer) in layers.iter().enumerate() {
        layer_error(&layers[..index], layer)
            .map_or(Ok(()), |message| Err(serde::de::Error::custom(message)))?;
    }
    Ok(layers)
}

/// The mistake in `layer`, whose name, paths and `also_use` need no project
/// files to check, given the layers listed `above` it.
fn layer_error(above: &[Layer], layer: &Layer) -> Option<String> {
    let name = &layer.name;
    if !is_kebab_case(name) {
        return Some(format!("layer name `{name}` isn't kebab-case"));
    }
    if above.iter().any(|other| other.name == *name) {
        return Some(format!("two layers are named `{name}`"));
    }
    if layer.paths.is_empty() {
        return Some(format!("layer `{name}` has no paths"));
    }
    let not_above = layer
        .also_use
        .iter()
        .find(|used| !above.iter().any(|other| other.name == **used))?;
    Some(format!(
        "layer `{name}` names `{not_above}` in `also_use`, which is no layer listed before it"
    ))
}

/// Where a file sits: the index of its layer, and its item there.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Place<'l> {
    layer: usize,
    /// The `paths` entry, or the path it matched when its last segment is a glob.
    item: &'l str,
}

/// A dependency the layers forbid, or one that `also_use` allows.
enum Crossing {
    /// From the layer `from` up to the layer `to`.
    Up { from: usize, to: usize },
    /// Between two items of the independent layer `layer`.
    Items { layer: usize },
}

/// The place in `layer` of a file that `entry` matches at `prefix`.
fn place_in<'l>(layer: usize, entry: &'l Glob, prefix: &'l str) -> Place<'l> {
    let item = if ends_in_glob(&entry.text) {
        prefix
    } else {
        &entry.text
    };
    Place { layer, item }
}

impl Crossing {
    /// The layers a dependency up goes from and to.
    const fn up(&self) -> Option<(usize, usize)> {
        match *self {
            Self::Up { from, to } => Some((from, to)),
            Self::Items { .. } => None,
        }
    }
}

/// How many items of the layer `layer` hold a file in `places`.
fn item_count(places: &BTreeMap<&str, Place<'_>>, layer: usize) -> usize {
    let items = places.values().filter(|place| place.layer == layer);
    let items: BTreeSet<&str> = items.map(|place| place.item).collect();
    items.len()
}

/// Each `also_use` entry: the index of its layer, the index of the layer
/// it names, and the name.
fn also_use_entries(layers: &[Layer]) -> Vec<(usize, usize, &str)> {
    let mut entries = Vec::new();
    for (from, layer) in layers.iter().enumerate() {
        let named = layer.also_use.iter().filter_map(|name| {
            let to = layers.iter().position(|other| other.name == *name);
            Some((from, to?, name.as_str()))
        });
        entries.extend(named);
    }
    entries
}

/// Whether the last segment of `glob` is a glob, as in `app/features/*/`.
fn ends_in_glob(glob: &str) -> bool {
    let segment = glob
        .trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or(glob);
    segment.contains(['*', '?', '['])
}

impl LayerDependency {
    /// The place of `file` at the deepest match among the layers' paths, or
    /// an error when two layers match it at that depth.
    fn place<'p>(&'p self, file: &'p str) -> Result<Option<Place<'p>>, String> {
        let matches: Vec<(usize, Place<'p>)> = self
            .entries()
            .filter_map(|(layer, entry)| Some((layer, entry, entry.matched_prefix(file)?)))
            .map(|(layer, entry, prefix)| {
                (prefix.split('/').count(), place_in(layer, entry, prefix))
            })
            .collect();
        let deepest = matches.iter().map(|&(depth, _)| depth).max();
        let mut at_deepest = matches
            .into_iter()
            .filter(|&(depth, _)| Some(depth) == deepest);
        let Some((_, first)) = at_deepest.next() else {
            return Ok(None);
        };
        if let Some((_, other)) = at_deepest.find(|(_, other)| other.layer != first.layer) {
            let (a, b) = (
                &self.layers[first.layer].name,
                &self.layers[other.layer].name,
            );
            return Err(format!(
                "layers `{a}` and `{b}` both match `{file}` at the same depth"
            ));
        }
        Ok(Some(first))
    }

    /// Every `paths` entry, with the index of its layer.
    fn entries(&self) -> impl Iterator<Item = (usize, &Glob)> {
        let layers = self.layers.iter().enumerate();
        layers.flat_map(|(index, layer)| layer.paths.iter().map(move |entry| (index, entry)))
    }

    /// The place of every project file in a layer, or the first config error
    /// the project's files show.
    fn places<'p>(&'p self, project: &'p Project) -> Result<BTreeMap<&'p str, Place<'p>>, String> {
        if let Some(error) = self.unmatched(project) {
            return Err(error);
        }
        let found: Vec<Option<Place<'p>>> = project
            .files
            .iter()
            .map(|file| self.place(file))
            .collect::<Result<_, _>>()?;
        let files = project.files.iter().map(String::as_str);
        let places: BTreeMap<&str, Place<'p>> = files
            .zip(found)
            .filter_map(|(file, place)| Some((file, place?)))
            .collect();
        let mut layers = self.layers.iter().enumerate();
        let lone =
            layers.find(|&(index, layer)| layer.independent && item_count(&places, index) < 2);
        match lone {
            Some((_, layer)) => Err(format!(
                "independent layer `{}` has fewer than two items",
                layer.name
            )),
            None => Ok(places),
        }
    }

    /// The error for the first `paths` entry that matches no project file.
    fn unmatched(&self, project: &Project) -> Option<String> {
        let matches_none = |entry: &Glob| !project.files.iter().any(|file| entry.matches(file));
        let (layer, entry) = self.entries().find(|(_, entry)| matches_none(entry))?;
        Some(format!(
            "layer `{}` path `{}` matches no project file",
            self.layers[layer].name, entry.text
        ))
    }

    /// Every dependency between two layered files that goes up or between
    /// items of an independent layer, with what it crosses.
    fn crossings<'p>(
        &'p self,
        project: &'p Project,
        places: &'p BTreeMap<&'p str, Place<'p>>,
    ) -> impl Iterator<Item = (&'p Dependency, Crossing)> + 'p {
        let dependencies = project.dependencies.iter();
        dependencies.filter_map(move |d| Some((d, self.crossing_of(places, d)?)))
    }

    /// What `d` crosses, if both its files sit in a layer.
    fn crossing_of(&self, places: &BTreeMap<&str, Place<'_>>, d: &Dependency) -> Option<Crossing> {
        let from = places.get(d.from.as_str())?;
        let to = places.get(d.to.as_str())?;
        self.crossing(from, to)
    }

    /// What a dependency from `from` to `to` crosses, if anything.
    fn crossing(&self, from: &Place<'_>, to: &Place<'_>) -> Option<Crossing> {
        if to.layer < from.layer {
            return Some(Crossing::Up {
                from: from.layer,
                to: to.layer,
            });
        }
        let independent = self.layers[from.layer].independent;
        (to.layer == from.layer && independent && to.item != from.item)
            .then_some(Crossing::Items { layer: from.layer })
    }

    /// Whether the layer `from` names the layer `to` in `also_use`.
    fn also_uses(&self, from: usize, to: usize) -> bool {
        self.layers[from].also_use.contains(&self.layers[to].name)
    }

    /// The violation message for `d`, or `None` when `also_use` allows it.
    fn message(&self, d: &Dependency, crossing: &Crossing) -> Option<String> {
        let (from, to) = (&d.from, &d.to);
        match *crossing {
            Crossing::Up {
                from: low,
                to: high,
            } if !self.also_uses(low, high) => Some(format!(
                "{from} depends on {to}, but layer \"{}\" must not depend on layer \"{}\" above it",
                self.layers[low].name, self.layers[high].name
            )),
            Crossing::Up { .. } => None,
            Crossing::Items { layer } => Some(format!(
                "{from} depends on {to}, but the items of layer \"{}\" must not depend on each other",
                self.layers[layer].name
            )),
        }
    }
}

impl Rule for LayerDependency {
    fn id(&self) -> &str {
        Self::META.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        // `review` already reported a config error.
        let Ok(places) = self.places(project) else {
            return;
        };
        let crossings = self.crossings(project, &places);
        let flagged = crossings.filter_map(|(d, crossing)| Some((d, self.message(d, &crossing)?)));
        out.extend(flagged.map(|(d, message)| Violation {
            rule: Self::META.id,
            path: d.from.clone(),
            line: Some(d.line),
            message,
            key: vec![(d.from.clone(), d.to.clone())],
            ..Violation::default()
        }));
    }

    fn review(&self, project: &Project) -> Result<Vec<String>, String> {
        let places = self.places(project)?;
        let crossings = self.crossings(project, &places);
        let used: BTreeSet<(usize, usize)> = crossings
            .filter_map(|(_, crossing)| crossing.up())
            .collect();
        let entries = also_use_entries(&self.layers).into_iter();
        let unused = entries.filter(|&(from, to, _)| !used.contains(&(from, to)));
        Ok(unused
            .map(|(from, _, name)| {
                let layer = &self.layers[from].name;
                format!("layer `{layer}` names `{name}` in `also_use`, but no dependency uses it")
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(layers: &str) -> Result<LayerDependency, String> {
        toml::from_str(layers).map_err(|error| error.message().to_string())
    }

    fn project(files: &[&str]) -> Project {
        Project {
            files: files.iter().map(ToString::to_string).collect(),
            ..Project::default()
        }
    }

    /// Layer lists with a mistake that needs no files, and a part of the error.
    const MISTAKES: [(&str, &str); 6] = [
        (
            r#"[[layers]]
name = "Top"
paths = ["a"]"#,
            "isn't kebab-case",
        ),
        (
            r#"[[layers]]
name = "a"
paths = ["a"]
[[layers]]
name = "a"
paths = ["b"]"#,
            "two layers are named `a`",
        ),
        (
            r#"[[layers]]
name = "a"
paths = []"#,
            "has no paths",
        ),
        (
            r#"[[layers]]
name = "a"
paths = ["a"]
also_use = ["a"]"#,
            "no layer listed before it",
        ),
        (
            r#"[[layers]]
name = "a"
paths = ["a"]
also_use = ["b"]
[[layers]]
name = "b"
paths = ["b"]"#,
            "no layer listed before it",
        ),
        (
            r#"[[layers]]
name = "a"
paths = ["a"]
also-use = ["b"]"#,
            "unknown field",
        ),
    ];

    #[test]
    fn layer_mistakes_that_need_no_files_fail_to_deserialize() {
        for (text, expected) in MISTAKES {
            let error = rule(text).err().unwrap_or_default();
            assert!(error.contains(expected), "{text}: {error}");
        }
    }

    #[test]
    fn the_deepest_match_wins_and_a_tie_between_layers_is_an_error() {
        let rule = rule(
            r#"[[layers]]
name = "debug"
paths = ["app/ui/debug"]
[[layers]]
name = "ui"
paths = ["app/ui"]"#,
        )
        .unwrap();
        let files = project(&["app/ui/debug/fps.gd", "app/ui/hud.gd"]);
        let places = rule.places(&files).unwrap();
        assert_eq!(places["app/ui/debug/fps.gd"].layer, 0);
        assert_eq!(places["app/ui/hud.gd"].layer, 1);
        let tie = LayerDependency {
            layers: rule
                .layers
                .into_iter()
                .map(|mut layer| {
                    layer.paths = vec![toml::Value::String("*.gd".into()).try_into().unwrap()];
                    layer
                })
                .collect(),
        };
        let error = tie.places(&project(&["a.gd"])).unwrap_err();
        assert!(
            error.contains("both match `a.gd` at the same depth"),
            "{error}"
        );
    }

    #[test]
    fn a_path_that_matches_no_file_and_a_lone_item_are_errors() {
        let rule = rule(
            r#"[[layers]]
name = "features"
paths = ["app/features/*/"]
independent = true"#,
        )
        .unwrap();
        let none = rule.places(&project(&["app/x.gd"])).unwrap_err();
        assert!(none.contains("matches no project file"), "{none}");
        let one = rule
            .places(&project(&["app/features/map/map.gd"]))
            .unwrap_err();
        assert!(one.contains("fewer than two items"), "{one}");
        let two = project(&["app/features/a/a.gd", "app/features/b/b.gd"]);
        let places = rule.places(&two).unwrap();
        let items: Vec<&str> = places.values().map(|place| place.item).collect();
        assert_eq!(items, ["app/features/a", "app/features/b"]);
    }

    #[test]
    fn ends_in_glob_reads_the_last_segment() {
        assert!(ends_in_glob("app/features/*/"));
        assert!(ends_in_glob("app/features/*"));
        assert!(!ends_in_glob("app/*/shared"));
        assert!(!ends_in_glob("app/ui"));
    }
}
