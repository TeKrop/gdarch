# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.5.2](https://github.com/TeKrop/gdarch/compare/v0.5.1...v0.5.2) - 2027-01-02

### Added

- *(editor-plugin)* Run gdarch from a first dock in Godot ([#456](https://github.com/TeKrop/gdarch/pull/456))
- Ship Linux and macOS archives as .tar.gz ([#454](https://github.com/TeKrop/gdarch/pull/454))
- Give the editor plugin its data in schema_version 3 ([#453](https://github.com/TeKrop/gdarch/pull/453))
- Explain each rule in plain words ([#451](https://github.com/TeKrop/gdarch/pull/451))

## [0.5.1](https://github.com/TeKrop/gdarch/compare/v0.5.0...v0.5.1) - 2027-01-02

### Added

- Count set() with an index as a write in [[forbid]] ([#431](https://github.com/TeKrop/gdarch/pull/431))
- Add the load matcher to [[forbid]] ([#430](https://github.com/TeKrop/gdarch/pull/430))
- Add the func and var matchers to [[forbid]] ([#428](https://github.com/TeKrop/gdarch/pull/428))
- Add the write matcher to [[forbid]] ([#426](https://github.com/TeKrop/gdarch/pull/426))

### Other

- *(deps)* bump the cargo group with 2 updates ([#425](https://github.com/TeKrop/gdarch/pull/425))
- Show the roadmap from the roadmap label ([#423](https://github.com/TeKrop/gdarch/pull/423))
- Tell agents to put a convention in gdarch.toml first ([#416](https://github.com/TeKrop/gdarch/pull/416))
- Say how to choose a fix on the cycle rule pages ([#400](https://github.com/TeKrop/gdarch/pull/400))

## [0.5.0](https://github.com/TeKrop/gdarch/compare/v0.4.1...v0.5.0) - 2026-12-28

### Added

- [**breaking**] Make [[require]] ask for a call, and rename its old form [[companion]] ([#396](https://github.com/TeKrop/gdarch/pull/396))

## [0.4.1](https://github.com/TeKrop/gdarch/compare/v0.4.0...v0.4.1) - 2026-12-26

### Added

- Flag a cast to an adapter and an is test in a wiring script ([#391](https://github.com/TeKrop/gdarch/pull/391))
- Add flag-unknown-receivers to member-by-name ([#388](https://github.com/TeKrop/gdarch/pull/388))

## [0.4.0](https://github.com/TeKrop/gdarch/compare/v0.3.2...v0.4.0) - 2026-12-26

### Added

- Let test files use private members ([#384](https://github.com/TeKrop/gdarch/pull/384))
- Flag an adapter that types what a wiring script keeps ([#383](https://github.com/TeKrop/gdarch/pull/383))
- Do not flag a private static var ([#382](https://github.com/TeKrop/gdarch/pull/382))
- [**breaking**] Replace fan-in and fan-out with overloaded-script ([#381](https://github.com/TeKrop/gdarch/pull/381))
- Match the node types of a scene with the class matcher of [[forbid]] ([#379](https://github.com/TeKrop/gdarch/pull/379))

### Fixed

- Flag a string call() on a typed element and a resolved member chain ([#380](https://github.com/TeKrop/gdarch/pull/380))

### Other

- Say that the config page's file sets top-level defaults only
- Say that a warn violation above its baseline does not fail the run
- *(deps)* bump the cargo group with 2 updates ([#370](https://github.com/TeKrop/gdarch/pull/370))

## [0.3.2](https://github.com/TeKrop/gdarch/compare/v0.3.1...v0.3.2) - 2026-12-22

### Added

- Do not count an override of a project base class in public-interface ([#369](https://github.com/TeKrop/gdarch/pull/369))
- Raise the default max of fan-out to 15 ([#368](https://github.com/TeKrop/gdarch/pull/368))
- Skip instances in fan-out, and count a scene and its root script as one target ([#367](https://github.com/TeKrop/gdarch/pull/367))
- Flag a file that only test files reach in unused-file ([#365](https://github.com/TeKrop/gdarch/pull/365))
- Add a test-files key, so test folders stay in the project ([#363](https://github.com/TeKrop/gdarch/pull/363))
- Resolve a user:// path to nothing, not to an unresolved reference ([#361](https://github.com/TeKrop/gdarch/pull/361))

## [0.3.1](https://github.com/TeKrop/gdarch/compare/v0.3.0...v0.3.1) - 2026-12-20

### Added

- Let Format say whether it writes a document ([#354](https://github.com/TeKrop/gdarch/pull/354))

### Other

- *(deps)* bump jsonschema from 0.64.1 to 0.65.0 in the cargo group ([#356](https://github.com/TeKrop/gdarch/pull/356))
- Compare each rule setting default with the config schema ([#355](https://github.com/TeKrop/gdarch/pull/355))
- Move OnDisk into graph::build instead of patching disk_files after it ([#353](https://github.com/TeKrop/gdarch/pull/353))
- Build graph tests through the real pipeline in memory ([#352](https://github.com/TeKrop/gdarch/pull/352))
- Hold each script's facts whole in Project instead of a Script mirror ([#351](https://github.com/TeKrop/gdarch/pull/351))
- Check rule tests through the real pipeline in memory ([#349](https://github.com/TeKrop/gdarch/pull/349))

## [0.3.0](https://github.com/TeKrop/gdarch/compare/v0.2.2...v0.3.0) - 2026-12-13

### Added

- Flag a string call() on a variable declared with no type ([#340](https://github.com/TeKrop/gdarch/pull/340))
- [**breaking**] Remove the regex from [[forbid]] ([#339](https://github.com/TeKrop/gdarch/pull/339))
- Add the scene_property matcher to [[forbid]] ([#338](https://github.com/TeKrop/gdarch/pull/338))
- Add the class matcher to [[forbid]] ([#337](https://github.com/TeKrop/gdarch/pull/337))
- Add the emit matcher to [[forbid]] ([#336](https://github.com/TeKrop/gdarch/pull/336))
- Add the call matcher to [[forbid]] beside the regex ([#334](https://github.com/TeKrop/gdarch/pull/334))

### Other

- Keep the pinned release in the GitHub Actions workflow up to date ([#341](https://github.com/TeKrop/gdarch/pull/341))

## [0.2.2](https://github.com/TeKrop/gdarch/compare/v0.2.1...v0.2.2) - 2026-12-12

### Added

- Add the forbidden-use rule ([#308](https://github.com/TeKrop/gdarch/pull/308))

### Fixed

- Read scene values as Godot's VariantParser does ([#323](https://github.com/TeKrop/gdarch/pull/323))
- *(deps)* Bump gdsyntax to 0.3.0 for Godot 4.8 identifiers ([#322](https://github.com/TeKrop/gdarch/pull/322))
- Re-pin Godot 4.8 at 4.8-stable ([#320](https://github.com/TeKrop/gdarch/pull/320))
- Point each config warning at the setting it names ([#307](https://github.com/TeKrop/gdarch/pull/307))
- Say why a [[require]] glob reads nothing ([#306](https://github.com/TeKrop/gdarch/pull/306))
- *(deps)* Bump serde to 1.0.230, since 1.0.229 is yanked
- Say why a [[forbid]] paths entry reads nothing ([#305](https://github.com/TeKrop/gdarch/pull/305))

### Other

- *(deps)* bump the cargo group with 3 updates ([#319](https://github.com/TeKrop/gdarch/pull/319))
- Say what forbidden-use covers that layers don't
- Say that model imports GodotVersion from engine

## [0.2.1](https://github.com/TeKrop/gdarch/compare/v0.2.0...v0.2.1) - 2026-12-07

### Added

- Add a [[require]] kind for project rules ([#293](https://github.com/TeKrop/gdarch/pull/293))
- Add the root-attach rule ([#291](https://github.com/TeKrop/gdarch/pull/291))
- Add an exempt setting to the cycle rules ([#289](https://github.com/TeKrop/gdarch/pull/289))
- Add the member-by-name rule ([#287](https://github.com/TeKrop/gdarch/pull/287))
- Add the unused-file rule ([#286](https://github.com/TeKrop/gdarch/pull/286))

### Fixed

- Escape control characters from project text in terminal output ([#290](https://github.com/TeKrop/gdarch/pull/290))

### Other

- Drop the autoload-invades item from the roadmap
- Drop the export-preload-default rule
- Rule out a file-name case rule in SPEC 1

## [0.2.0](https://github.com/TeKrop/gdarch/compare/v0.1.1...v0.2.0) - 2026-12-06

### Added

- Report a node without a name as unparsed at Godot 4.8 ([#279](https://github.com/TeKrop/gdarch/pull/279))
- Refuse an extends uid path at Godot 4.8 ([#278](https://github.com/TeKrop/gdarch/pull/278))
- Add Godot 4.8 at 4.8-rc2 ([#277](https://github.com/TeKrop/gdarch/pull/277))
- Generate the engine name tables from godot-cpp ([#276](https://github.com/TeKrop/gdarch/pull/276))
- [**breaking**] Resolve the target Godot version and report it in JSON ([#272](https://github.com/TeKrop/gdarch/pull/272))

### Fixed

- Report a scene connection that lacks one of its four fields ([#282](https://github.com/TeKrop/gdarch/pull/282))

### Other

- Drop the closed fact cache item from the roadmap
- Drop the closed Godot 4.8 item and the version from the roadmap
- Cite every supported Godot version and pin the link version ([#280](https://github.com/TeKrop/gdarch/pull/280))
- Build release binaries with fat LTO and stripped symbols ([#275](https://github.com/TeKrop/gdarch/pull/275))
- [**breaking**] Pass check's run options as one CheckOptions struct ([#274](https://github.com/TeKrop/gdarch/pull/274))
- Move the docs style and /implement rules into project skills
- Add GodotVersion with Godot 4.7 as its only variant ([#271](https://github.com/TeKrop/gdarch/pull/271))
- Add the itch.io badge and pin gdarch 0.1.1 in the docs

## [0.1.1](https://github.com/TeKrop/gdarch/compare/v0.1.0...v0.1.1) - 2026-12-05

### Added

- Add a --color flag ([#167](https://github.com/TeKrop/gdarch/pull/167)) ([#243](https://github.com/TeKrop/gdarch/pull/243))
- Add a SARIF output format ([#169](https://github.com/TeKrop/gdarch/pull/169)) ([#239](https://github.com/TeKrop/gdarch/pull/239))
- Add --statistics to check ([#166](https://github.com/TeKrop/gdarch/pull/166)) ([#233](https://github.com/TeKrop/gdarch/pull/233))
- Add an AI agents guide, llms.txt and an Agent Skill ([#177](https://github.com/TeKrop/gdarch/pull/177)) ([#228](https://github.com/TeKrop/gdarch/pull/228))
- Add rule level flags and --min-level to check ([#227](https://github.com/TeKrop/gdarch/pull/227))
- Add --quiet to check to hide the summary ([#226](https://github.com/TeKrop/gdarch/pull/226))
- Add shell completion with gdarch completions <shell> ([#225](https://github.com/TeKrop/gdarch/pull/225))
- Follow load() and preload() of a constant to its string ([#217](https://github.com/TeKrop/gdarch/pull/217))

### Other

- Drop the published itch.io tool from the roadmap ([#178](https://github.com/TeKrop/gdarch/pull/178))
- Drop the finished docs review from the roadmap ([#180](https://github.com/TeKrop/gdarch/pull/180))
- Tag the docs and remove repeated tables ([#244](https://github.com/TeKrop/gdarch/pull/244)) ([#245](https://github.com/TeKrop/gdarch/pull/245))
- Show a GitHub Actions workflow instead of planning an Action ([#242](https://github.com/TeKrop/gdarch/pull/242))
- Carry a built-in's summary, help and family in RuleOrigin::BuiltIn ([#241](https://github.com/TeKrop/gdarch/pull/241))
- *(deps)* bump gdsyntax from 0.1.5 to 0.1.6 in the cargo group ([#238](https://github.com/TeKrop/gdarch/pull/238))
- *(deps)* bump the cargo group with 4 updates ([#231](https://github.com/TeKrop/gdarch/pull/231))
- Move Family into model and share the ANSI strip step ([#235](https://github.com/TeKrop/gdarch/pull/235))
- Drop closed issues from the roadmap
- Group the extracted facts passed to graph::build ([#222](https://github.com/TeKrop/gdarch/pull/222))
- Add release notes and roadmap pages ([#221](https://github.com/TeKrop/gdarch/pull/221))
- Keep each subscene's composed tree and splice it again ([#216](https://github.com/TeKrop/gdarch/pull/216))
- Cut copies and serial work on the main thread ([#213](https://github.com/TeKrop/gdarch/pull/213))
- Fix the README links to the sources, presets and config pages
- Mention the release binaries and installers in the README
- Skip the numbers of a packed number array when parsing scenes ([#211](https://github.com/TeKrop/gdarch/pull/211))

## [0.1.0](https://github.com/TeKrop/gdarch/releases/tag/v0.1.0) - 2026-11-29

### Added

- Add dropped-scene-child, split from editable-children ([#199](https://github.com/TeKrop/gdarch/pull/199)) ([#206](https://github.com/TeKrop/gdarch/pull/206))
- Add wiring-scripts and skip event buses in fan-in ([#194](https://github.com/TeKrop/gdarch/pull/194)) ([#204](https://github.com/TeKrop/gdarch/pull/204))
- Put allowed-autoloads in strict and list alternatives to global state ([#197](https://github.com/TeKrop/gdarch/pull/197))
- Split class-ref cycles out of dependency-cycle ([#190](https://github.com/TeKrop/gdarch/pull/190)) ([#200](https://github.com/TeKrop/gdarch/pull/200))
- Name the file a res:// path matches except for case
- Write the check output to a file with -o ([#182](https://github.com/TeKrop/gdarch/pull/182))
- Print a help line under each violation in full ([#181](https://github.com/TeKrop/gdarch/pull/181))
- Record real columns for violations ([#172](https://github.com/TeKrop/gdarch/pull/172))
- Bring the check output closer to ruff, clippy and eslint ([#171](https://github.com/TeKrop/gdarch/pull/171))
- Add the baseline and gdarch baseline ([#153](https://github.com/TeKrop/gdarch/pull/153))
- Add inline allows and per-rule exclude ([#151](https://github.com/TeKrop/gdarch/pull/151))
- Add forbid variables and the backtrack limit ([#150](https://github.com/TeKrop/gdarch/pull/150))
- Make match and no_match optional in [[forbid]] rules ([#149](https://github.com/TeKrop/gdarch/pull/149))
- Add [[forbid]] project rules ([#148](https://github.com/TeKrop/gdarch/pull/148))
- Infer signal receiver types to resolve signal-connect ([#144](https://github.com/TeKrop/gdarch/pull/144))
- Add signal connections, signal flows, signal-bubbling and local-bus-signal ([#142](https://github.com/TeKrop/gdarch/pull/142))
- Make concise one line and add a regular default format ([#141](https://github.com/TeKrop/gdarch/pull/141))
- Add missing-resource-path ([#137](https://github.com/TeKrop/gdarch/pull/137))
- Resolve a %Name segment anywhere in a node path ([#136](https://github.com/TeKrop/gdarch/pull/136))
- Resolve node paths against the composed scene tree ([#134](https://github.com/TeKrop/gdarch/pull/134))
- Add node path dependencies and scene tree rules ([#132](https://github.com/TeKrop/gdarch/pull/132))
- Add inheritance depth rules ([#130](https://github.com/TeKrop/gdarch/pull/130))
- Add script structure rules ([#129](https://github.com/TeKrop/gdarch/pull/129))
- Add foreign-node-access rule ([#128](https://github.com/TeKrop/gdarch/pull/128))
- Add node access rules ([#127](https://github.com/TeKrop/gdarch/pull/127))
- Add folder-cycle rule ([#126](https://github.com/TeKrop/gdarch/pull/126))
- Add protected-use rule ([#125](https://github.com/TeKrop/gdarch/pull/125))
- Add layer-dependency and port-only-use rules ([#123](https://github.com/TeKrop/gdarch/pull/123))
- Add a How to fix section with before and after code to each rule page ([#117](https://github.com/TeKrop/gdarch/pull/117)) ([#120](https://github.com/TeKrop/gdarch/pull/120))
- Skip the script templates folder in discovery ([#111](https://github.com/TeKrop/gdarch/pull/111)) ([#115](https://github.com/TeKrop/gdarch/pull/115))
- Read ResourceLoader.load and load_threaded_request as load dependencies ([#110](https://github.com/TeKrop/gdarch/pull/110)) ([#114](https://github.com/TeKrop/gdarch/pull/114))
- fan-out, fan-in and allowed-autoloads ([#53](https://github.com/TeKrop/gdarch/pull/53)) ([#107](https://github.com/TeKrop/gdarch/pull/107))
- Diagram theme, colored help, rule rationale and the Domain 3 split ([#103](https://github.com/TeKrop/gdarch/pull/103)) ([#104](https://github.com/TeKrop/gdarch/pull/104))
- Add just exec and a release profile to just build
- Rule diagrams, config examples, styled help and terminal rule pages ([#101](https://github.com/TeKrop/gdarch/pull/101)) ([#102](https://github.com/TeKrop/gdarch/pull/102))
- Rule docs, gdarch rule and the docs drift test ([#51](https://github.com/TeKrop/gdarch/pull/51)) ([#100](https://github.com/TeKrop/gdarch/pull/100))
- Drop unresolved items in external files ([#98](https://github.com/TeKrop/gdarch/pull/98)) ([#99](https://github.com/TeKrop/gdarch/pull/99))
- List GDExtension class names in gdarch.toml ([#97](https://github.com/TeKrop/gdarch/pull/97))
- Resolve inherited names in type and value position ([#91](https://github.com/TeKrop/gdarch/pull/91)) ([#92](https://github.com/TeKrop/gdarch/pull/92))
- Warn on parse errors and count unparsed files and unresolved references ([#90](https://github.com/TeKrop/gdarch/pull/90))
- Add custom presets, the merge order and the off-rule warning ([#89](https://github.com/TeKrop/gdarch/pull/89))
- Focus on project.godot checks the whole project ([#88](https://github.com/TeKrop/gdarch/pull/88))
- Report only what touches the focus on check ([#86](https://github.com/TeKrop/gdarch/pull/86))
- Add the json output format and its schema ([#85](https://github.com/TeKrop/gdarch/pull/85))
- Style terminal output like ruff, uv and hyperfine ([#84](https://github.com/TeKrop/gdarch/pull/84))
- Count file kinds and time the run in the summary ([#83](https://github.com/TeKrop/gdarch/pull/83))
- Add the full and github output formats, and color ([#80](https://github.com/TeKrop/gdarch/pull/80))
- Read gdarch.toml with presets, [rules] and exclude, and add init ([#77](https://github.com/TeKrop/gdarch/pull/77))
- Read project.godot for autoloads and treat addons/ as external ([#76](https://github.com/TeKrop/gdarch/pull/76))
- Add scenes and resources to the dependency graph ([#75](https://github.com/TeKrop/gdarch/pull/75))
- Report script dependency cycles end to end ([#72](https://github.com/TeKrop/gdarch/pull/72))

### Fixed

- Flag only node lookups in root-node-access ([#192](https://github.com/TeKrop/gdarch/pull/192)) ([#203](https://github.com/TeKrop/gdarch/pull/203))
- Stop flagging five false positives of missing-resource-path ([#201](https://github.com/TeKrop/gdarch/pull/201))
- Print stderr warning paths relative to the cwd ([#188](https://github.com/TeKrop/gdarch/pull/188))
- Match Godot 4.7 on autoload extends, the data folder and ext_resource ([#162](https://github.com/TeKrop/gdarch/pull/162))
- Drop the blank line above the summary when nothing precedes it
- Split the types section out of config_page for clippy
- Point check output to the rule's page ([#122](https://github.com/TeKrop/gdarch/pull/122))

### Other

- Install from crates.io, link the banner and drop the pre-0.1 note
- Add corpora tests, bench recipe and bench workflow ([#208](https://github.com/TeKrop/gdarch/pull/208))
- Add the release, publish and docs deploy workflows ([#189](https://github.com/TeKrop/gdarch/pull/189))
- Add the diagram to dropped-scene-child
- Quote the packer comment for dropped-scene-child
- Name the direct-connect fix on signal-bubbling and local-bus-signal ([#195](https://github.com/TeKrop/gdarch/pull/195))
- Match the preset criterion in SPEC and README to where rules sit ([#198](https://github.com/TeKrop/gdarch/pull/198))
- Remove the static-var allow setting ([#187](https://github.com/TeKrop/gdarch/pull/187))
- Show every quote from a source on the sources page
- Cite Godot's best practices pages in the rule sources
- Write the README
- Trim the crates.io package to release files
- Add SECURITY.md and CONTRIBUTING.md
- Move the research notes into docs/research ([#161](https://github.com/TeKrop/gdarch/pull/161))
- Seed .bin with a prebuilt cargo-binstall ([#160](https://github.com/TeKrop/gdarch/pull/160))
- *(deps)* bump the cargo group with 3 updates ([#157](https://github.com/TeKrop/gdarch/pull/157))
- Add PR checks, link check, Dependabot and RELEASING.md ([#155](https://github.com/TeKrop/gdarch/pull/155))
- Refresh How gdarch works and add a Node paths page
- Stop the editable-children diagram hiding its subgraph title
- Give each command its own page under Command line
- Hide the top-level icons in the mobile drawer
- Add GitHub and crates.io links to the footer
- Drop the footer version, the repo link shows it
- Fix the numbered steps in Add a rule
- Add the suppressions, output and contributor pages ([#154](https://github.com/TeKrop/gdarch/pull/154))
- Style the home page terminal like Xubuntu and color its output
- Remove the empty line under the home page banner
- Use callouts for asides and update the rule model page
- Add a Project rules page to the Rules tab
- Rename the first release from v1 to v0.1 in the spec
- Update the code layout page to match src/
- Add badges, Lucide icons and an animated sample run ([#147](https://github.com/TeKrop/gdarch/pull/147))
- Restructure the docs site into tabs and split How gdarch works
- Add the logo and banner to the README and docs site
- Move the docs site from mdBook to Zensical ([#146](https://github.com/TeKrop/gdarch/pull/146))
- Keep the editable-children schema description whole
- Add diagrams to the node access rule pages ([#139](https://github.com/TeKrop/gdarch/pull/139))
- Check the Godot source when unsure of engine behaviour
- Group rules by family and color rule levels ([#131](https://github.com/TeKrop/gdarch/pull/131))
- [**breaking**] Remove also_use and name dependency injection ([#124](https://github.com/TeKrop/gdarch/pull/124))
- Give help and sample run blocks a code block background
- Color the introduction's sample check run
- Add emoji to page titles, Before/After and notes
- Independent layers and protected-use from import-linter ([#109](https://github.com/TeKrop/gdarch/pull/109))
- Highlight GDScript code blocks
- Put user docs first and write a title page ([#116](https://github.com/TeKrop/gdarch/pull/116)) ([#119](https://github.com/TeKrop/gdarch/pull/119))
- Cite Godot scene organization for fan-out and archive Martin's metrics paper
- Split graph.rs and model.rs into module folders, and cap file length ([#105](https://github.com/TeKrop/gdarch/pull/105)) ([#106](https://github.com/TeKrop/gdarch/pull/106))
- Record the inner-class resolution limits as accepted ([#94](https://github.com/TeKrop/gdarch/pull/94))
- add codegraph gitignore
- Drop clippy lints the pedantic group already enables
- Extract long closures and limit functions to 40 lines ([#79](https://github.com/TeKrop/gdarch/pull/79))
- Move preset merging to the rules registry in SPEC §12.2
- Lower excessive-nesting-threshold to 3 ([#78](https://github.com/TeKrop/gdarch/pull/78))
- Add project instructions for Rust work with /implement
- Simplify the pipeline and sequence diagrams
- Move violation order onto Violation and count levels in one pass
- Explain how gdarch works ([#74](https://github.com/TeKrop/gdarch/pull/74))
- Check cognitive complexity and nesting ([#73](https://github.com/TeKrop/gdarch/pull/73))
- Type path errors and tidy cycle reporting
- *(spec)* Match the justfile recipes that work
- Keep just check from writing snapshots
- Add the package skeleton and tooling
- *(spec)* Add the v1 spec
- *(glossary)* Redefine folder group as a part of a folder
- *(glossary)* Add focus
- *(glossary)* Widen tangle to folder groups
- *(glossary)* Add tangle
- *(glossary)* Sharpen baseline, add stale entry
- *(glossary)* Add exclusion, sharpen suppression
- *(glossary)* Order layers in a stack
- *(glossary)* Add report and fact
- *(glossary)* Add subscene and inherited scene
- *(glossary)* Add level
- *(glossary)* Add folder group, widen violation
- *(glossary)* Add source strength
- *(glossary)* Add layer and event bus
- Add dependency graph terms to the glossary
- Add built-in rule and project rule to the glossary
- Add domain glossary
- Initial commit
