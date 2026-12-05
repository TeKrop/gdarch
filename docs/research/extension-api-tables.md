# Engine name tables for Godot 4.6, 4.7 and 4.8

Research for [#251](https://github.com/TeKrop/gdarch/issues/251), part of the map [#179](https://github.com/TeKrop/gdarch/issues/179). Checked on 2026-12-05 against godot-cpp `master`, the `godotengine/godot-builds` releases and a throwaway build of gdarch 0.1.1.

## Answer

- **Source.** godot-cpp keeps one `extension_api.json` per Godot minor version on its `master` branch: `gdextension/extension_api-4-6.json`, `-4-7.json` and `-4-8.json`. `just engine-names` can fetch them from a raw GitHub URL pinned to a commit SHA and check a SHA-256. No Godot install is needed.
- **Differences.** They are small. From 4.6 to 4.7, 13 classes appear and the member names grow by 842 (3%). From 4.7 to 4.8, 33 classes appear and the member names grow by 608 (2%). No class disappears, and only 4 names per step disappear for real.
- **Size.** Each extra full table set adds about 620 KB to the 7.24 MB stripped release binary (+8.7%). Three full sets add 1.23 MB (+17%). Storing 4.6 and 4.8 as name patches against 4.7 adds 53 KB. Compressing with zstd shrinks the binary below today's size, but it needs a new dependency.
- **Startup.** Only the version a run uses is ever parsed, so extra plain sets cost nothing at run time. Decompressing one version takes about 1.5 to 2.5 ms. On a 372-script project, a whole `gdarch check` takes 91 ms, and every option stays within 7 ms of that, inside the noise of the measurement.

## Recommendation

1. **Fetch from godot-cpp, pinned by commit.** Use `https://raw.githubusercontent.com/godotengine/godot-cpp/<sha>/gdextension/extension_api-4-<minor>.json` and check its SHA-256 in the justfile. To check that the file matches the engine, use the godot-builds editor binary with `--dump-extension-api`. It is the same data, but it is a 66 to 76 MB download.
2. **Store plain full sets, one folder per version** (`src/engine/4.7/`, `src/engine/4.8/`), embedded with `include_str!` as today. Two versions cost +632 KB and need no new code beyond picking the folder. The text files stay readable in git, so a review of `just engine-names` output is a plain diff.
3. **If 4.6 joins too, or a fourth version later, switch to name patches, not compression.** A patch needs no dependency, adds about 26 KB per version, and costs about 0.5 ms at load. Generate the patches in `build.rs` from the plain text files, so git still holds readable full sets.

Compression only pays off with a single zstd stream that holds every version. That needs the `ruzstd` crate (about 130 KB of code) and decodes all three versions, 1.85 MB, on every run (about 9 ms). The binary is about 5% smaller than today, which is not worth a dependency and a slower start.

## Sources

### godot-cpp `master`

godot-cpp has no 4.6, 4.7 or 4.8 branch. Its branches stop at `4.5`, and its tags stop at `godot-4.5-stable`. Since `2f1695af` ("Add `api_version` build option to select the API JSON file", 2025-12-17), `master` keeps one file per minor version in `gdextension/`, from 4.3 to 4.8.

| File | Size | `header.version_full_name` | Last sync commit message | SHA-256 at `8f5fd84` |
| --- | ---: | --- | --- | --- |
| `extension_api-4-6.json` | 6,767,785 | `Godot Engine v4.6.stable.official` | upstream `89cea143` (4.6-stable) | `00a3ad6df2361ed3df6ef9bc8717fe0f49112012ee6e87a7b4cfb34465c9beed` |
| `extension_api-4-7.json` | 6,965,055 | `Godot Engine v4.7.stable.official` | upstream `5b4e0cb0` (4.7-stable) | `53d37f85be32b6d10fb2266ca51f6ef0c3a55728acdb7c8301b1458a93c00943` |
| `extension_api-4-8.json` | 7,116,089 | `Godot Engine v4.8.rc2.official` | upstream `5ba7e0ac` (4.8-rc2) | `08ba5f6e0b730a6d21b0eadfb16f4b828ecd8415edc7d868b45a28ce0c70ad48` |

These are the facts that make a pin necessary:

- `master` moves. `extension_api-4-8.json` has been rewritten at every 4.8 beta and RC, and godot-cpp will rewrite it again at 4.8-stable. Pin a commit SHA, never `master`. The measurements here use `8f5fd84de8d5f533c5f72bb438e9e5cb8b029137` (2026-12-04, the 4.8-rc2 sync).
- The godot-builds release `4.8-rc2` says it was "Built from commit 5ba7e0ac415f3c73859c42241a0c4c174f7d29a1", the same commit godot-cpp synced from.
- Patch releases don't change the names. The 4.7 tables built from godot-cpp's 4.7-stable file are byte-identical to the 4.7.2 tables in `src/engine/` today. So one file per minor version is enough, which matches the map's definition of **Godot version**.
- The files are dumps of the official editor with `--dump-extension-api`, as godot-cpp's `gdextension/README.md` describes.

### godot-builds releases

The releases ship no JSON file, only editor archives, export templates and `SHA512-SUMS.txt`. To use them, download `Godot_v<version>_linux.x86_64.zip` (71 MB for 4.6, 76 MB for 4.7, 66 MB for 4.8-rc2), check it against `SHA512-SUMS.txt`, then run `--headless --dump-extension-api`, as `just engine-names` does today. This works on Linux only, runs a binary, and costs a large download for a 7 MB file. It is the reference to check the godot-cpp copy against.

### Others checked

- `godot-rust/godot4-prebuilt` holds generated Rust code, not the JSON, and has no 4.8 branch.
- `godotengine/godot` commits no `extension_api.json`.

## How much the tables differ

The tables were built with the justfile's own jq filters from each godot-cpp file.

| Table | 4.6 | 4.7 | 4.8 | 4.6 to 4.7 | 4.7 to 4.8 |
| --- | ---: | ---: | ---: | --- | --- |
| `classes.txt` | 1,096 | 1,109 | 1,142 | +13 | +33 |
| `singletons.txt` | 39 | 41 | 42 | +2 | +1 |
| `virtual_methods.txt` | 1,144 | 1,165 | 1,175 | +21 | +10 |
| `globals.txt` | 626 | 642 | 643 | +16 | +1 |
| `members.txt` classes | 1,023 | 1,036 | 1,069 | +13 | +33 |
| `members.txt` names | 26,655 | 27,497 | 28,105 | +494 / -6 on 92 classes | +298 / -4 on 78 classes |
| Bytes, all five files | 598,531 | 618,305 | 633,037 | | |

Examples of what 4.7 adds: `AccessibilityServer`, `AreaLight3D`, `VirtualJoystick`, `INT32_MAX`. Examples of what 4.8 adds: `TextureStreaming`, `Trail3D`, `FuzzySearch`, the `Physics*Result2D`/`3D` classes, `PROPERTY_HINT_AUDIO_BUS`.

A name that disappears matters more than one that appears, because a project for the older version may still use it. Two of the 6 member removals from 4.6 to 4.7 are moves to a parent class (`ImageTexture.get_format`, `PortableCompressedTexture2D.get_format`), so `has_member` still finds them. These names are really gone:

- 4.6 to 4.7: `AudioEffectSpectrumAnalyzer.tap_back_pos` with its getter and setter, and `RichTextLabel.UPDATE_WIDTH_IN_PERCENT`.
- 4.7 to 4.8: `AnimationNodeBlendSpace2D.triangles`, and `codeLens`, `colorPresentation` and `foldingRange` of the editor class `GDScriptTextDocument`.
- One parent changes: `ScriptEditor` inherits `EditorDock` in 4.8 instead of `PanelContainer`. It loses no name a script could reach.

The 20 `@GDScript` names in `GDSCRIPT_GLOBALS`, which `extension_api.json` leaves out, are the same in `modules/gdscript/doc_classes/@GDScript.xml` at `4.6-stable`, `4.7-stable` and `5ba7e0ac` (4.8-rc2). That list needs no version split.

So a single union table would wrongly accept only 8 names. The map already chose one table set per version, picked at run time, and these numbers don't argue against it.

## Binary size

All builds use `--profile dist` (the release profile plus thin LTO, which dist ships) on Rust 1.100.0, x86_64 Linux. "Stripped" is after `strip`. Each variant reads the version from an environment variable at run time, so the compiler can't drop the unused sets. The "one" row is the same code as the others with only 4.7, so the rows compare storage and nothing else. It is 3.8 KB larger than gdarch 0.1.1 unchanged (7,235,744 bytes stripped).

| Variant | Embedded data | Binary | Stripped | Change, stripped |
| --- | ---: | ---: | ---: | ---: |
| one: 4.7 full | 618 KB | 9,331,552 | 7,239,544 | baseline |
| two: 4.7 and 4.8 full | 1,251 KB | 9,960,984 | 7,871,304 | +631,760 (+8.7%) |
| three: 4.6, 4.7 and 4.8 full | 1,850 KB | 10,562,840 | 8,471,416 | +1,231,872 (+17.0%) |
| 4.7 full, 4.6 and 4.8 as name patches | 651 KB | 9,386,808 | 7,292,256 | +52,712 (+0.7%) |
| three sets, one zstd stream, `ruzstd` | 120 KB | 9,018,592 | 6,874,368 | -365,176 (-5.0%) |
| three sets, one zstd blob each, `ruzstd` | 343 KB | 9,227,568 | 7,095,208 | -144,336 (-2.0%) |
| three sets, one gzip blob each, `flate2` (pure Rust `miniz_oxide`) | 430 KB | 9,208,496 | 7,111,320 | -128,224 (-1.8%) |
| three sets, one zstd blob each, `zstd` (C libzstd) | 343 KB | 9,497,880 | 7,377,240 | +137,696 (+1.9%) |

What these numbers mean:

- **A plain set costs what it weighs.** The 4.8 text is 633 KB, and it adds 632 KB.
- **Patches are small because they hold names, not lines.** A line-level `diff` of the tables is 377 KB for 4.6 and 417 KB for 4.8, because one new method rewrites a whole class line of `members.txt`, and `Node` or `Control` lines are long. A name-level patch (`m Node +new_method -old_method`) is 16 KB per version. A Python check applied both patches to the 4.7 tables and got the 4.6 and 4.8 tables back byte for byte, and the Rust loader produced the same tables as the full sets.
- **The decoder is code too.** Subtracting the data saved from the binary change gives the decoder's own size: about 130 KB for `ruzstd`, about 60 KB for `flate2`, and more for C libzstd than the compression saves.
- **zstd sees across versions, gzip doesn't.** zstd at level 19 looks back 8 MB, so a second and third version in the same stream cost only 6 KB (114 KB for 4.7 alone, 120 KB for all three). gzip looks back 32 KB, so it compresses each version on its own. Per-version blobs give up that sharing, which is why "one blob each" is much larger than "one stream".
- None of these crates is in `Cargo.lock` today, so any compression adds a dependency to vet with `cargo deny`. The C `zstd` crate also builds libzstd with a C compiler on each of dist's six targets.

Embedding a compressed blob has two forms: compress in `build.rs` at build time, so git keeps the readable `.txt` files, or commit the compressed blob. The measurements used blobs made with the `zstd` and `gzip` command line tools, which gives the same binary either way.

## Startup cost

gdarch parses the tables once, on first use, in a `LazyLock`. A plain set is parsed straight from the text in the binary. A compressed set is first decompressed into a `String` that lives for the rest of the run.

The timings come from a release-build test that loads each version 200 times. The machine had a load average of about 12 on 12 cores from other jobs, so treat them as rough.

| Step | Time per load |
| --- | ---: |
| Parse one plain set (today's code) | 1.2 to 2.0 ms |
| Apply a name patch after parsing | about 0.5 ms more |
| Decompress one version, `flate2` | about 1.6 ms more |
| Decompress one version, `ruzstd` | about 2.4 ms more |
| Decompress one version, C libzstd | about 2.3 ms more |
| Decompress the three-version zstd stream, `ruzstd` | about 9 ms more |

`hyperfine` on `gdarch check` of a 372-script project (teklondike), 60 runs after 5 warm-ups:

| Binary | Mean | Change |
| --- | ---: | ---: |
| gdarch 0.1.1 unchanged | 91.3 ± 3.7 ms | |
| three full sets | 91.7 ± 3.1 ms | +0.4% |
| name patches, 4.8 selected | 94.5 ± 5.3 ms | +3.4% |
| gzip, one blob each | 95.0 ± 4.6 ms | +4.0% |
| C libzstd, one blob each | 94.3 ± 3.6 ms | +3.2% |
| `ruzstd`, one blob each | 98.0 ± 8.2 ms | +7.4% |
| `ruzstd`, one stream | 98.3 ± 4.3 ms | +7.7% |

The patch run starts through `env`, which adds about 1 ms. Every difference is within about two standard deviations. On a project this size, the table load is a few percent of the run, and plain sets add nothing.

## Method

Everything ran from a scratch directory, outside the repo:

1. A script downloaded the three godot-cpp files at `8f5fd84` with `curl`.
2. A copy of the `engine-names` recipe, with the same five jq filters, wrote one table folder per version.
3. Python scripts compared the folders name by name, wrote the name patches and checked that they round-trip.
4. A copy of the repo had `src/engine.rs` rewritten so that a Cargo feature picks the storage. It added `ruzstd`, `flate2` and `zstd` as optional dependencies. Nothing from it is committed.
5. Each feature was built with `cargo build --profile dist`, and its engine tests and a timing test ran with `cargo test --release`. All five engine tests passed for every variant, and the table digests matched across variants.
