# Running a gdarch binary from the Godot editor

Research for [#404](https://github.com/TeKrop/gdarch/issues/404), part of the map [#402](https://github.com/TeKrop/gdarch/issues/402). Checked on 2027-01-01 with gdarch 0.5.0, the engine source at `4.7-stable` and `4.8-stable`, and both official Linux editors. Nothing here ran on macOS or Windows. Those parts come from source and documentation.

## Answer

- **Bare name.** All three calls search `PATH` for a bare `gdarch`, on Linux, macOS and Windows. Windows searches the folder of the Godot executable and the current folder first.
- **Call to use.** `OS.execute_with_pipe(path, args, false)`, polled once per frame, with `check --format json --quiet -o <file>`. The JSON goes to the file, stderr has its own pipe, the exit code comes from `OS.get_process_exit_code`, and the editor keeps drawing.
- **Call to avoid.** `OS.execute` blocks its thread. On Linux and macOS it also passes the command line through `sh` without escaping it, so a `$` or a backtick in a project path gets expanded.
- **PATH.** On macOS, the editor loads the user's zsh files when it starts from the Dock, so `~/.cargo/bin` is often there. On Linux it depends on the desktop session. On Windows it's the user's `PATH` from the registry. None of them is certain, so the plugin should look in `$CARGO_HOME/bin` and `~/.cargo/bin` itself.
- **Gatekeeper.** It should not block the download. Godot never sets the quarantine attribute, and the arm64 binary already has the ad hoc signature that Apple silicon requires. Nobody tested this on a Mac.
- **SmartScreen.** It should not block the download either. Godot writes no Mark of the Web and starts processes with `CreateProcessW`, which doesn't trigger the SmartScreen prompt. Smart App Control on Windows 11 can still block the unsigned binary. Nobody tested this on Windows.
- **Flatpak, Snap, Steam.** In the Flatpak, a bare name fails and `~/.cargo/bin/gdarch` should work. In the Snap, only a downloaded copy should work. Steam changes the library path, which should not matter to gdarch. Nobody tested any of them.

## Recommendation

Find the binary in this order, and keep an absolute path:

1. The path in the editor setting, when the user set one.
2. `$CARGO_HOME/bin/gdarch`, else `~/.cargo/bin/gdarch`. Add `.exe` and use `USERPROFILE` on Windows.
3. Each folder of `OS.get_environment("PATH")`, tested with `FileAccess.file_exists`.
4. The copy the plugin downloaded.

Step 3 splits `PATH` in GDScript instead of passing a bare name. The plugin can then show which binary it uses. It can tell "not found" from "failed to start". On Windows it also never runs a `gdarch.exe` that sits in the current folder.

Then probe the binary with `gdarch --schema-version`. It prints only the number, and the same runner reads it. Any exit code but 0 means "this binary doesn't work", with the reason in stderr.

Run a check like this:

1. Delete the old result file.
2. Call `execute_with_pipe` in non-blocking mode with `check --format json --quiet -o <file> <project>`. `<file>` is an absolute path outside the project.
3. Each frame, drain both pipes until `OS.is_process_running(pid)` is false, then drain them once more.
4. On exit code 0 or 1, read the file. On 2, show stderr. Anything else means the binary didn't run.

`init` and `baseline` can go through the same function later. `OS.kill(pid)` cancels a run, which a `Thread` around `OS.execute` can't do.

## How the three calls behave

### PATH lookup

| Call | Linux and macOS | Windows |
| --- | --- | --- |
| `execute` | `popen`, so `sh` searches `PATH` | `CreateProcessW` |
| `execute_with_pipe` | `execvp`, which searches `PATH` | `CreateProcessW` |
| `create_process` | `execvp`. macOS first checks for an `.app` bundle | `CreateProcessW` |

| Source | `4.7-stable` | `4.8-stable` |
| --- | --- | --- |
| `drivers/unix/os_unix.cpp`, `execute` with `popen` | 888-898 | 848-858 |
| same file, `execute_with_pipe` with `execvp` | 794 | 754 |
| same file, `create_process` with `execvp` | 982 | 942 |
| `platform/macos/os_macos.mm`, `create_process` falls back to the Unix one | 871 | 860 |
| `platform/windows/os_windows.cpp`, `execute_with_pipe` | 1383 | 1390 |
| same file, `execute` | 1489 | 1506 |
| same file, `create_process` | 1588 | 1615 |

`OS.execute` in GDScript always asks for the output, even when the caller passes no array (`core/core_bind.cpp:413` at `4.7-stable`, `:418` at `4.8-stable`). So it always takes the `popen` branch on Linux and macOS, never the `execvp` branch further down in the same function. macOS overrides neither `execute` nor `execute_with_pipe`.

On Windows, Godot passes `nullptr` as the application name. [Microsoft documents](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-createprocessw) the search order for that case: the folder of the calling application, the current folder, the system folders, the Windows folder, then `PATH`. It appends `.exe` to a name with no extension and no path. With a path it appends nothing, so an absolute path must end in `.exe`.

### Output and exit code

| | stdout | stderr | Exit code |
| --- | --- | --- | --- |
| `execute` | One string in the array | Dropped, or mixed into the same string with `read_stderr` | The return value |
| `execute_with_pipe` | `stdio` pipe | `stderr` pipe | `OS.get_process_exit_code(pid)` |
| `create_process` | Not captured | Not captured | `OS.get_process_exit_code(pid)` |

Only `execute_with_pipe` keeps the two streams apart. `execute` appends `2>&1` or `2>/dev/null` (`os_unix.cpp:893-895` at `4.7-stable`, `:853-855` at `4.8-stable`), or gives both streams the same handle on Windows (`os_windows.cpp:1441` and `:1448`).

There is a way around it. With `--quiet -o <file>`, gdarch writes nothing to stdout, so the mixed string is stderr alone. That worked in the tests. `OS.execute` still has the shell problem below.

### Missing binary

| | Linux and macOS | Windows, from source |
| --- | --- | --- |
| `execute` | 127, and `sh: 1: ...: not found` when it reads stderr | -1 |
| `execute_with_pipe` | A normal dictionary. The exit code is then 9 and stderr says `Could not create child process: <path>` | An empty dictionary |
| `create_process` | A normal pid, then exit code 9 | -1 |

On Unix the fork succeeds and the child kills itself with `SIGKILL` after `execvp` fails (`os_unix.cpp:794-797` at `4.7-stable`, `:754-757` at `4.8-stable`). The 9 is the raw signal status (`:867` and `:827`). gdarch itself only exits with 0, 1 or 2. On Windows, `CreateProcessW` fails at once (`os_windows.cpp:1383-1386` and `:1390-1393`).

A file without the execute bit gives the same 9, or 126 from `execute`.

### The shell problem in OS.execute

On Linux and macOS, `execute` puts double quotes around each argument and escapes nothing (`os_unix.cpp:888-890` at `4.7-stable`, `:848-850` at `4.8-stable`). `sh` still expands `$`, backticks and `\` inside double quotes, and a `"` ends them. A project folder named ``we$HOME`id -u`ird`` showed it: `sh` replaced `$HOME` and ran `id`. gdarch then got a path that doesn't exist and exited with 2. `execute_with_pipe` passed the same path unchanged.

This is also a code execution risk. A cloned project whose folder name holds a command would run it. `execvp` has no shell in between.

On Windows, `_quote_command_line_argument` adds quotes only when it sees certain characters, and escapes nothing (`os_windows.cpp:1016` and `:1014`). A Windows path can't hold a `"`. From reading the code, a quoted path that ends in `\` would escape its closing quote, so pass folders without a trailing separator.

### What blocks

- `execute` blocks its thread until the process exits. It reads to the end of the output (`os_unix.cpp:898-915` and `:858-875`), then waits (`os_windows.cpp:1539` and `:1556`).
- `execute_with_pipe` and `create_process` return at once. With `blocking = false`, a read returns what is there, possibly nothing (`drivers/unix/file_access_unix_pipe.cpp:60-63`, `drivers/windows/file_access_windows_pipe.cpp:48-52`, same lines in both versions). With the default `blocking = true`, a read waits for data.
- `get_process_exit_code` returns -1 while the process runs. It doesn't wait.

### Large output and deadlocks

`execute` can't deadlock, because it reads one pipe until it closes.

With `execute_with_pipe`, a process that fills a pipe nobody reads waits forever. The tests reproduced it: with no reader, gdarch was still running after 3 seconds, on the 78 KB document of a real project and on a 2.9 MB one. The Linux pipe buffer holds 64 KB by default. Windows uses its default size, because Godot passes 0 to `CreatePipe` (`os_windows.cpp:1325-1330` at `4.7-stable`, `:1323-1328` at `4.8-stable`), and [Microsoft](https://learn.microsoft.com/en-us/windows/win32/api/namedpipeapi/nf-namedpipeapi-createpipe) says a write to a full pipe waits for a reader.

`-o <file>` removes most of that. gdarch then writes the document with `std::fs::write` and sends only the summary to stdout, and `--quiet` drops the summary (`report` in `src/main.rs`, `Outcome::write_to` in `src/lib.rs`). Warnings still go to stderr, one line each, so the plugin must still drain stderr. Polling both pipes each frame covers that.

`-o` also makes the time independent of the polling rate. A reader that polls every 100 ms took 310 to 518 ms to get 2.9 MB through the pipe, and 207 ms with `-o`. A smaller pipe buffer on Windows would widen that gap.

Read pipes with `get_buffer`. `get_length` works on Linux, but on Windows it logs an engine error once the writer has closed an empty pipe, because `PeekNamedPipe` fails (`file_access_windows_pipe.cpp:110` in both versions). That is from reading the source.

## Tests on Linux

Ubuntu 24.04, `--headless`, throwaway `HOME` and `XDG_*`. Godot 4.8 stable was the installed one. Godot 4.7 stable came from the GitHub release, and its SHA-512 matches the published sums. Both versions gave the same results.

| Case | `execute` | `execute_with_pipe` | `create_process` |
| --- | --- | --- | --- |
| Bare `gdarch`, on `PATH` | 0 | 0 | 0 |
| Absolute path | 0 | 0 | 0 |
| Missing binary | 127 | 9 | 9 |
| Clean project | 0 | 0 | |
| One violation | 1 | 1 | |
| Broken `gdarch.toml` | 2 | 2, message in `stderr`, `stdio` empty | |
| Path with `$` and backticks | 2, wrong path | 0, right path | |

Time and frames drawn during one check, with 4.8 stable:

| Project | `execute` on the main thread | `execute_with_pipe` | `execute` on a `Thread`, with `-o` |
| --- | --- | --- | --- |
| Real project, 516 files, 78,250 bytes | 233 ms, 0 frames | 253 ms, 38 frames | 225 ms, 33 frames |
| 6,000 generated scripts, 2,950,209 bytes | 239 ms, 0 frames | 286 ms, 28 frames | 147 ms, 23 frames |

These are single runs, so read them as orders of magnitude. The JSON parsed in every case.

A test `EditorPlugin` in a headless editor, in both versions, with `PATH=/usr/bin:/bin`:

- Bare `gdarch` failed with code 9. The absolute path worked.
- The recommended call took 132 to 230 ms, and the editor processed 19 to 33 frames meanwhile.
- `HTTPRequest` with `download_file` fetched the gdarch binary from a local server. The file had no execute bit and no extended attribute, and did not start. After `FileAccess.set_unix_permissions` it ran.

### Test script

This short version ran on both Godot versions with the results above.

```gdscript
extends SceneTree
# GDARCH=<absolute path> OUT=<file> godot --headless --path <empty project> --script short.gd -- <project>...

func _initialize() -> void:
	var bin := OS.get_environment("GDARCH")
	var file := OS.get_environment("OUT")
	print("bare     ", await run("gdarch", ["--schema-version"]))
	print("absolute ", await run(bin, ["--schema-version"]))
	print("missing  ", await run("/no/such/gdarch", ["--schema-version"]))
	for project in OS.get_cmdline_user_args():
		DirAccess.remove_absolute(file)
		var args := ["check", "--format", "json", "--quiet", "-o", file, project]
		print(project.get_file(), " ", await run(bin, args))
		var json: Variant = JSON.parse_string(FileAccess.get_file_as_string(file)) if FileAccess.file_exists(file) else null
		print("  violations: ", json.violations.size() if json else "no document")
	quit()

## Runs `path` without blocking, and returns its exit code, stdout and stderr.
func run(path: String, args: PackedStringArray) -> Dictionary:
	var process := OS.execute_with_pipe(path, args, false)
	if process.is_empty():
		return {"code": -1, "out": "", "err": "can't start " + path}  # Windows
	var out := PackedByteArray()
	var err := PackedByteArray()
	while OS.is_process_running(process.pid):
		drain(process.stdio, out)
		drain(process.stderr, err)
		await process_frame
	# The process may have written between the last read and its exit.
	drain(process.stdio, out)
	drain(process.stderr, err)
	return {
		"code": OS.get_process_exit_code(process.pid),
		"out": out.get_string_from_utf8(),
		"err": err.get_string_from_utf8(),
	}

func drain(pipe: FileAccess, into: PackedByteArray) -> void:
	while true:
		var chunk := pipe.get_buffer(65536)
		if chunk.is_empty():
			return
		into.append_array(chunk)
```

## Which PATH the editor gets

**Linux.** Godot's desktop file runs `godot %f` with no shell (`misc/dist/linux/org.godotengine.Godot.desktop`), so the editor gets the `PATH` of the desktop session. Whether the session read `~/.profile` depends on the distribution, the login manager and the shell. On the test machine (Ubuntu), the systemd user session has `~/.cargo/bin`, and `~/.profile` mentions cargo. The gdarch installer writes to `.profile`, among others. A user of another shell or session may not get it, and a fresh install needs a new login.

**macOS.** Apps started from the Dock don't inherit the shell's environment. Godot works around it. The editor and the project manager always call `load_shell_environment` (`main/main.cpp:2760-2767` at `4.7-stable`, `:2778-2785` at `4.8-stable`). It runs zsh with `/etc/zshrc`, `/etc/zprofile`, `~/.zshenv`, `~/.zshrc` and `~/.zprofile`, then copies the variables, `PATH` included (`platform/macos/os_macos.mm:290-314` and `:279-303`). It does nothing when `TERM` is set, since the editor then comes from a terminal. The gdarch installer writes to `.zshrc` or `.zshenv`, so a bare name should work after an editor restart. A user who sets `PATH` only for bash or fish gets nothing. Nobody tested this.

**Windows.** A process [inherits its parent's environment](https://learn.microsoft.com/en-us/windows/win32/procthread/environment-variables), so the editor gets the one of the Windows shell. The gdarch installer adds its folder to `HKEY_CURRENT_USER\Environment` and triggers the change message that the shell listens to (`gdarch-installer.ps1:558-584` in v0.5.0). An editor started after that should see it. One that was already open won't, and neither will one started by a launcher that was already open. Nobody tested this.

So the explicit look in `$CARGO_HOME/bin` and `~/.cargo/bin` is needed. `CARGO_HOME` itself is missing in the same cases as `PATH`. A user with a custom one may need the editor setting.

## macOS Gatekeeper

Nobody tested this section.

**Godot doesn't quarantine what it writes.** Apple describes [`LSFileQuarantineEnabled`](https://developer.apple.com/documentation/bundleresources/information-property-list/lsfilequarantineenabled) as "whether the files this app creates are quarantined by default". Godot's `misc/dist/macos_tools.app/Contents/Info.plist` doesn't have the key, and its entitlements don't turn on the App Sandbox (`misc/dist/macos/editor.entitlements`). A search of both source trees finds "quarantine" only in the `EditorPaths` class reference and its translations, not in code. `HTTPRequest` opens the file with a plain `FileAccess` (`scene/main/http_request.cpp:444` at `4.7-stable`, `:443-448` at `4.8-stable`). Howard Oakley [writes](https://eclecticlight.co/2025/12/08/who-decides-to-quarantine-files/) that files from an app outside the sandbox get no quarantine attribute by default, but that a system list, `Exceptions.plist`, can override this per app. Nobody checked that list for Godot.

**Gatekeeper's prompt is for quarantined files.** Apple engineers say on the developer forum that `curl` and `scp` don't quarantine their downloads, and recommend them to move test builds around. I read that in search results only, because the forum refused the page. A download by Godot is the same case. Apple's [security guide](https://support.apple.com/guide/security/gatekeeper-and-runtime-protection-sec5599b66df/web) adds that macOS checks all software for known malware the first time it opens.

**Apple silicon needs a signature, and the binary has one.** From the [macOS 11.0.1 release notes](https://developer.apple.com/documentation/macos-release-notes/macos-big-sur-11_0_1-universal-apps-release-notes): "any executable must be signed before it's allowed to run", and "a simple ad-hoc signature is sufficient". The linker adds it. The rule doesn't cover Intel Macs or x86_64 code under Rosetta. I parsed the v0.5.0 release binaries. `gdarch-aarch64-apple-darwin` has a code signature with flags `0x20002`, ad hoc and linker-signed. `gdarch-x86_64-apple-darwin` has none, which the rule allows.

Two consequences for the plugin:

- It must write the binary byte for byte. Any change breaks the signature.
- A binary the user downloaded with a browser is quarantined. Apple says that ad hoc signed binaries "cannot pass through Gatekeeper". If the user points the setting at such a file, it may not start, and the message should say so.

## Windows Mark of the Web and SmartScreen

Nobody tested this section.

- **No mark.** The mark is a `Zone.Identifier` stream that the downloading program adds. Neither source tree contains `Zone.Identifier` or `IAttachmentExecute`. Godot opens the file with `_wfsopen` (`drivers/windows/file_access_windows.cpp:218` in both versions).
- **No SmartScreen prompt.** Eric Lawrence, a Microsoft engineer, [writes](https://textslashplain.com/2023/08/23/smartscreen-application-reputation-in-pictures) that the checks live in `ShellExecuteEx` and that `CreateProcess` doesn't trigger them, even for a marked file. Godot uses `CreateProcessW`. I found no Microsoft Learn page that says it. So even a binary from a browser download should start from the plugin.
- **Smart App Control can block it.** [Microsoft](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation) says it blocks unsigned files with no good reputation, and that it covers "all executable files, not just those downloaded from the Internet". dist doesn't sign the Windows builds. Each release starts again with no reputation. Only some Windows 11 machines have the feature on.
- **Antivirus** can also block a fresh unsigned binary. I didn't research it.

## Flatpak, Snap and Steam

Nobody tested this section.

**Flatpak** (`org.godotengine.Godot`, [manifest](https://github.com/flathub/org.godotengine.Godot/blob/66d927a1157aa227eeec2a7e187a96d8311821d0/org.godotengine.Godot.yaml)). The sandbox sets `PATH` to `/app/bin:/usr/bin` ([`flatpak-run.c:664`](https://github.com/flatpak/flatpak/blob/7f83d9ed987b3bc00aeff005cca4ff7df09f635a/common/flatpak-run.c#L664)), so a bare `gdarch` fails. The manifest grants `--filesystem=host`, which includes the home folder, so `~/.cargo/bin/gdarch` should be visible and start inside the sandbox. gdarch needs glibc 2.34 and `libgcc_s`, which the 26.08 runtime should have. A gdarch installed in the host's `/usr/bin` isn't on that path. The manifest also allows `flatpak-spawn --host`, but the plugin shouldn't need it.

**Snap** (`godot-4` 4.8, strict confinement, published by Ken VanDine). The snap sets `HOME` to `$SNAP_USER_COMMON`, so `~/.cargo/bin` points inside the snap's own folder. The real one is out of reach, because the [`home` interface](https://snapcraft.io/docs/reference/interfaces/home-interface/) covers only non-hidden files. The snap's own folder allows execution (`mrkix` in snapd's [AppArmor template](https://github.com/snapcore/snapd/blob/d0b0555ad2209da2ca42d570da1bee6fc1320eb1/interfaces/apparmor/template.go#L351)), so a copy the plugin downloaded there should run. The store has other Godot snaps, and I didn't read them.

**Steam.** The class reference says the Steam release uses self-contained mode (`EditorPaths.xml:70` in both versions), so its data folder is `editor_data/` next to the editor binary. A download lands in the Steam library folder. On Linux, Steam's `scout` runtime puts its own libraries first with `LD_LIBRARY_PATH` ([README](https://github.com/ValveSoftware/steam-runtime/blob/master/README.md)), and child processes inherit that. gdarch links only to glibc and `libgcc_s`, so the risk looks small. I didn't find which runtime the Godot entry on Steam uses.

## Not checked

- Anything on a Mac: the Dock `PATH`, the quarantine attribute, the first start of a downloaded binary, and `Exceptions.plist`.
- Anything on Windows: the search order, the pipes, exit codes, the speed through a pipe, Mark of the Web, SmartScreen, Smart App Control and antivirus.
- A real Flatpak, Snap or Steam install of the editor.
- An editor with a window. The tests used `--headless`, including the one with a plugin. Frames may come more slowly when the window has no focus.
- A start from a real Linux desktop launcher. I read the session's `PATH` and ran the editor with a minimal one.
- Extracting the release archive in GDScript. The download test used the bare binary.
