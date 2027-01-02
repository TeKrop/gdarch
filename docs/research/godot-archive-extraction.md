# Extracting a gdarch archive inside Godot

Ticket: [#403](https://github.com/TeKrop/gdarch/issues/403), part of map [#402](https://github.com/TeKrop/gdarch/issues/402). Researched 2027-01-01 with gdarch 0.5.0, Godot `4.7-stable` and `4.8-stable`, and dist 0.33.1.

## Answer

Yes. Pure GDScript can extract a `.tar.gz` and a `.zip` of a gdarch release on 4.7 and 4.8, with no external tool.

- The Linux binary from the `.tar.gz` has the same SHA-256 as the original. It gets mode 755 and runs: `gdarch 0.5.0`, exit code 0.
- `gdarch.exe` from the Windows `.zip` has the same SHA-256 as the one `unzip` extracts. Linux can't run it.
- The work takes about 50 ms on this machine, including the SHA-256 check of the archive. On the main thread the longest frame was 46 to 57 ms. On a `Thread` it was 7 ms, the normal frame time.
- `decompress_dynamic` never returns when bytes follow the end of the gzip stream. An editor would freeze for good. Check the archive's SHA-256 before decompressing, or use `decompress` with a known size.
- In this repository, a switch to `.tar.gz` needs one new line in `dist-workspace.toml`, two edited lines in `itch.yml` and two edits in SPEC 16. The archives grow by 47 to 60 %, which is 0.9 to 1.0 MB each.

**Recommendation:** use `.tar.gz` on Linux and macOS, and keep `.zip` on Windows. Godot reads gzip but not xz, so `.tar.xz` needs an external `tar`. A `.zip` on every target also works in Godot, but dist's shell installer would then need `unzip` on the user's machine.

## Method

- I downloaded the v0.5.0 archives from the GitHub release and checked them against its `sha256.sum`.
- I extracted the four `.tar.xz` files and packed each folder again as `.tar.gz` with `axoasset` 2.0.1. That is the library version in dist 0.33.1's `Cargo.lock`, and `LocalAsset::tar_gz_dir` is the function dist calls. I pinned `flate2` 1.1.9, `tar` 0.4.46 and `miniz_oxide` 0.8.9, as that lock file does.
- I ran the scripts below with `godot --headless`, on the 4.8 stable build already installed and on the official 4.7 stable build. The 4.7 zip matched its line in the release's `SHA512-SUMS.txt`.
- `HOME` and the `XDG_*` variables pointed to a scratch folder.
- To see what a switch does, I set `unix-archive = ".tar.gz"` in a scratch clone and ran `dist plan`, `dist generate` and `dist build --artifacts=global` there.

## The layout of dist's archives

dist gives a tarball one root folder, named like the archive without its extension. A zip has no root folder (`cargo-dist/src/tasks.rs:1937-1944` at `v0.33.1`, and `book/src/artifacts/archives.md:29`). The code depends on zip or not zip, so `.tar.gz` and `.tar.xz` have the same layout. Both call the same function with the same arguments (`cargo-dist/src/lib.rs:799-818`, then `axoasset` 2.0.1 `src/compression.rs:74-146`).

```text
gdarch-x86_64-unknown-linux-gnu/
gdarch-x86_64-unknown-linux-gnu/gdarch         mode 755
gdarch-x86_64-unknown-linux-gnu/LICENSE
gdarch-x86_64-unknown-linux-gnu/CHANGELOG.md
gdarch-x86_64-unknown-linux-gnu/README.md
```

The order of the entries changes from one archive to the next. The binary is second in one release archive and fourth in another, so a reader must scan them all.

## Timings

Median of 15 runs, in milliseconds, on an Intel i7-8700K with an ext4 NVMe disk. The maximum is in parentheses. Other programs were running.

| Step | 4.7 | 4.8 |
|---|---|---|
| `.tar.gz`: read the 2.9 MB file | 0.7 (1.7) | 0.6 (1.5) |
| `.tar.gz`: SHA-256 of the archive | 14.0 (14.7) | 12.4 (20.0) |
| `.tar.gz`: `decompress_dynamic` to 7.3 MB | 33.3 (36.6) | 32.8 (37.0) |
| `.tar.gz`: read the tar and copy the binary out | 2.9 (5.9) | 2.6 (5.9) |
| `.tar.gz`: write the binary and `chmod` | 2.3 (2.7) | 2.3 (2.5) |
| `.zip`: open | 0.2 (0.3) | 0.2 (0.3) |
| `.zip`: `read_file` of `gdarch.exe`, 7.9 MB | 34.0 (39.0) | 32.9 (36.0) |
| `.zip`: write | 2.4 (3.0) | 2.3 (2.5) |

`PackedByteArray.decompress` takes the output size and was about 3 ms faster than `decompress_dynamic` (30.1 and 29.5 ms).

A second script measured the frames of a running main loop during one extraction, without the SHA-256 check. On the main thread, the longest frame was 57.0 ms on 4.7 and 46.4 ms on 4.8. On a `Thread`, it was 7.0 ms on both. The file written from the thread was identical to the original.

So blocking the editor is not a reason to reject the format. A slow disk, a slow CPU or an antivirus can make it longer, and a `Thread` removes the question.

## Hashes

| File | SHA-256, the same on 4.7, on 4.8 and outside Godot |
|---|---|
| `gdarch`, x86_64 Linux | `a86fb8c502685effe81e06c0be38762c68d67b08b468a422680403e81ef0c4b5` |
| `gdarch.exe`, x86_64 Windows | `2ab44784b43099e8bb3ba17e0abf30ad774fbc17252aba1c1dd5d07998ce98a6` |

## Errors and limits

4.7 and 4.8 gave the same result in every case. "Empty" means an empty `PackedByteArray`.

### `decompress_dynamic`

| Input | Result |
|---|---|
| Cut in half, or the last byte missing, or the 8-byte trailer missing | Empty, `Decompression failed.` |
| One byte changed in the middle, or in the CRC | Empty, `incorrect data check` |
| One byte changed in the length field | Empty, `incorrect length check` |
| An HTML page instead of an archive | Empty, `incorrect header check` |
| Empty file | Empty, `p_src_size <= 0` |
| `max_output_size` of -1, or exactly the tar size | Full output |
| `max_output_size` of the tar size minus 1, or 1,000,000, or 0 | Empty, `Decompression failed.` |
| **16 zero bytes after the gzip stream** | **Never returns.** I stopped it after 20 s |
| **A second gzip stream after the first** | **Never returns.** I stopped it after 20 s |

- A failure only logs an error and returns an empty array. The caller must test `is_empty()`.
- `max_output_size` has no default. 0 is a real limit, and -1 means no limit. The engine checks it after each 16 KiB chunk, so a small archive can't fill the memory when the limit is set.
- The endless loop comes from `while (strm.avail_out > 0 && strm.avail_in > 0)`. After the end of the stream, zlib's `inflate` keeps returning `Z_STREAM_END` and consumes nothing. Neither counter changes, and the `switch` has no case for `Z_STREAM_END`. This is a reading of the source that matches the test.
- dist writes one gzip stream with nothing after it, so a real archive doesn't trigger it. A SHA-256 check before decompressing rules out any other file.
- `decompress` with the exact size, or a larger one, handled the archive with 16 zero bytes after it. It rejected an archive cut in half, a changed CRC and a size one byte too small. The size can come from the last four bytes of the file (`decode_u32`), but only after the hash check, because Godot allocates that much at once.

### The tar reader

| Input | Result of the reader below |
|---|---|
| Real archive | The binary, 7,273,912 bytes |
| Tar cut in half | Empty, because the reader compares the entry size with what is left. `slice` alone would return a short file with no error |
| ustar, GNU or pax tar with a short path | Found. A pax header is an entry of another type, so the reader skips it |
| ustar tar with a 121-character folder | Found. The `prefix` field holds the folder, and the file name stays in `name` |
| GNU or pax tar with a 121-character folder | Not found. The header holds a cut name and the real one is in an extra entry |

The last row can't happen with gdarch's archives. The longest path is `gdarch-aarch64-unknown-linux-gnu/CHANGELOG.md`, 45 characters, and the `name` field holds 100. dist's `tar` crate writes an extra entry only when the path doesn't fit (`tar` 0.4.46 `src/builder.rs:851-896`), and it uses the GNU form, not pax. The reader doesn't need to support either.

The reader takes only the base name of an entry and never uses a path from the archive to write a file. A hostile path in the archive can't choose where the plugin writes.

### `ZIPReader`

| Input | Result |
|---|---|
| Cut in half, last byte missing, empty, or an HTML page | `open` returns `FAILED` |
| One byte changed in the middle | `open` returns `OK`, `read_file` returns empty with `CRC error` |

## Engine source

Lines are at `4.7-stable`, then `4.8-stable`.

| Behaviour | File | 4.7 | 4.8 |
|---|---|---|---|
| `decompress_dynamic` in GDScript, empty on error | `core/variant/variant_call.cpp` | 833-846 | 832-845 |
| gzip mode (`15 + 16`), chunk loop, size limit | `core/io/compression.cpp` | 292-369 | 310-387 |
| The loop that can run forever | `core/io/compression.cpp` | 331-349 | 349-367 |
| The size limit check | `core/io/compression.cpp` | 353-358 | 371-376 |
| Chunk size of 16,384 | `core/io/compression.h` | 45 | 43 |
| `inflate` returns `Z_STREAM_END` when done | `thirdparty/zlib/inflate.c` | 1111-1113 | 1111-1113 |
| `decompress` fails unless the stream ends | `core/io/compression.cpp` | 193-197 | 223-227 |
| `ZIPReader.open` | `modules/zip/zip_reader.cpp` | 37-45 | 37-45 |
| `ZIPReader.read_file`, CRC check at the end | `modules/zip/zip_reader.cpp` | 92-127 | 92-127 |
| minizip compares the CRC | `thirdparty/minizip/unzip.c` | 1981-1986 | 1981-1986 |
| `store_buffer` returns whether `fwrite` wrote it all | `drivers/unix/file_access_unix.cpp` | 334-340 | 334-340 |
| `set_unix_permissions` calls `chmod` | `drivers/unix/file_access_unix.cpp` | 429-438 | 429-438 |
| `set_unix_permissions` returns `ERR_UNAVAILABLE` on Windows | `drivers/windows/file_access_windows.cpp` | 533-535 | 533-535 |
| `FileAccess.get_sha256` | `core/io/file_access.cpp` | 988-1013 | 988-1013 |
| `OS.execute` waits for the process | `drivers/unix/os_unix.cpp` | 881-953 | 841-913 |
| `HTTPRequest` asks for gzip by default | `scene/main/http_request.h` | 80 | 80 |
| `HTTPRequest` decompresses only on a `Content-Encoding` header | `scene/main/http_request.cpp` | 335-346 | 333-344 |

The last two rows matter for a `.tar.gz`. If a server sent it with `Content-Encoding: gzip`, Godot would save a plain tar and the hash would not match. GitHub doesn't: asked with `Accept-Encoding: gzip, deflate`, it served this release's `source.tar.gz` as `application/octet-stream` with no `Content-Encoding`.

## Prior art

gdsuite's [`installer.gd`](https://github.com/q-rault/gdsuite/blob/abeb8703f1c69572bb40880bab1a43c8f910c3fd/editor/addons/gdsuite/installer.gd) uses the same approach. I read it and didn't run it.

It does three things worth keeping. It checks the archive's SHA-256 before unpacking, it writes to a `.part` file and renames it, and it runs `--version` before accepting the binary.

Two things to do differently:

- It passes -1 as the output limit. The hash check makes that safe, but a limit costs nothing.
- It ignores the results of `store_buffer` and `set_unix_permissions`, and its tar reader doesn't compare the entry size with what is left. A full disk could leave a short binary, which the `--version` run would probably catch.

## What a switch to `.tar.gz` changes here

| Place | Change |
|---|---|
| `dist-workspace.toml:17` | Add `unix-archive = ".tar.gz"` next to `installers` |
| `.github/workflows/itch.yml:36` | `-p 'gdarch-*.tar.xz'` becomes `-p 'gdarch-*.tar.gz'` |
| `.github/workflows/itch.yml:52` | `*.tar.xz)` becomes `*.tar.gz)`. The `tar -xf` command stays |
| `SPEC.md:1652` (16.6) | `gdarch-*.tar.xz` becomes `gdarch-*.tar.gz` |
| `SPEC.md:1621-1634` (16.4) | The copy of the dist settings gets the new line |

Without the two `itch.yml` edits, the next release would push only the Windows builds to itch.io: `gh release download` would match the zips alone, and the job would still pass. I read that from the workflow and didn't run it.

Nothing else needs an edit:

- `release.yml`: `dist generate --check` passes with the new setting, and `dist generate` changes no file.
- `itch.yml:38`: the target name parsing works on `.tar.gz`. I ran lines 38 and 52 on the four archives, and each gave a flat folder with the four files.
- `source.tar.gz`, which dist also publishes, doesn't match `gdarch-*.tar.gz`.
- The shell installer is generated at each release. With the setting it names `.tar.gz` archives, and its `tar xf` command is the same for both formats (`cargo-dist/templates/installer/installer.sh.j2:341-343`). The PowerShell installer is identical.
- `README.md:50`, `docs/src/getting-started.md:37`, `docs/src/llms-full.txt:39` and `RELEASING.md:8` say "archive" with no extension.

Outside the repository, a script that downloads a `.tar.xz` by name breaks, including one that uses `releases/latest/download/`. The `curl | sh` line doesn't change. The release notes should say so.

### Sizes

In bytes. `.tar.gz` is what dist's library writes at its default level, 6. The zip column is `zip` at its default level.

| Target | `.tar.xz` (released) | `.tar.gz` | Growth | `.zip` |
|---|---|---|---|---|
| aarch64 macOS | 1,632,584 | 2,617,720 | +60 % | 2,524,525 |
| aarch64 Linux | 1,676,288 | 2,680,994 | +60 % | 2,581,331 |
| x86_64 macOS | 1,916,376 | 2,828,695 | +48 % | 2,763,688 |
| x86_64 Linux | 1,979,256 | 2,910,869 | +47 % | 2,843,577 |

The Windows zips stay at 2,758,674 and 3,031,547 bytes. `gzip -9` saves about 3 % more, which isn't worth a setting.

## Not checked

- Windows and macOS. No Windows or Mac machine ran any of this. `gdarch.exe` was hashed, not started. Gatekeeper and quarantine on macOS are outside this ticket.
- arm64 binaries. I packed them but didn't extract or run them in Godot.
- A download through `HTTPRequest`. The archives were read from disk.
- The editor window. The scripts ran in the editor binary with `--headless`, not as an `EditorPlugin`.
- A full disk, a folder mounted `noexec`, and replacing a binary that is running.
- A slow machine, and memory use. The archive, the tar and the binary are all in memory at once, about 17 MB.
- A `.tar.gz` from a real dist release run. dist's library wrote these from the released files. The scratch clone ran `plan`, `generate` and the installer build, but didn't compile the archives.
- Whether the endless loop in `decompress_dynamic` is already reported to Godot. Two searches of its issues found no report, and I opened none.

## Test scripts

`unpack.gd`, the extraction:

```gdscript
extends RefCounted

const BLOCK := 512
const MODE_755 := 0x1ED


## The regular file called `wanted` in `tar`, whatever its folder. Empty when missing or cut short.
static func tar_file(tar: PackedByteArray, wanted: String) -> PackedByteArray:
	var at := 0
	while at + BLOCK <= tar.size() and tar[at] != 0:
		var name := tar.slice(at, at + 100).get_string_from_ascii()
		var size := tar.slice(at + 124, at + 135).get_string_from_ascii().strip_edges()
		var length := 0
		for digit in size:
			length = length * 8 + digit.to_int()
		var start := at + BLOCK
		if tar[at + 156] == 0x30 and name.get_file() == wanted:
			return tar.slice(start, start + length) if start + length <= tar.size() else PackedByteArray()
		at = start + ceili(length / float(BLOCK)) * BLOCK
	return PackedByteArray()


## Writes `bytes` to `path`, executable. Returns whether all of it worked.
static func write(bytes: PackedByteArray, path: String) -> bool:
	var file := FileAccess.open(path, FileAccess.WRITE)
	if file == null or not file.store_buffer(bytes):
		return false
	file.close()
	return OS.get_name() == "Windows" or FileAccess.set_unix_permissions(path, MODE_755) == OK
```

`bench.gd`, the timings, the hashes and the run:

```gdscript
extends SceneTree
# godot --headless --path PROJ -s bench.gd -- TAR_GZ ZIP OUT_DIR RUNS
const Unpack := preload("unpack.gd")
var lap := 0
var times := {}


func mark(step: String) -> void:
	var now := Time.get_ticks_usec()
	times.get_or_add(step, []).append((now - lap) / 1000.0)
	lap = Time.get_ticks_usec()


func _initialize() -> void:
	var args := OS.get_cmdline_user_args()
	var out := args[2]
	for run in int(args[3]):
		lap = Time.get_ticks_usec()
		var gz := FileAccess.get_file_as_bytes(args[0])
		mark("gz read file")
		var tar := gz.decompress_dynamic(64 << 20, FileAccess.COMPRESSION_GZIP)
		mark("gz decompress_dynamic")
		var fixed := gz.decompress(gz.decode_u32(gz.size() - 4), FileAccess.COMPRESSION_GZIP)
		mark("(alt) gz decompress")
		assert(fixed == tar)
		lap = Time.get_ticks_usec()
		var binary := Unpack.tar_file(tar, "gdarch")
		mark("gz tar_file")
		print_verbose(Unpack.write(binary, out + "/gdarch"))
		mark("gz write + chmod")
		FileAccess.get_sha256(args[0])
		mark("gz sha256 of archive")
		var zip := ZIPReader.new()
		zip.open(args[1])
		mark("zip open")
		var exe := zip.read_file("gdarch.exe")
		mark("zip read_file")
		zip.close()
		Unpack.write(exe, out + "/gdarch.exe")
		mark("zip write")
	print("Godot ", Engine.get_version_info().string)
	for step: String in times:
		var t: Array = times[step]
		t.sort()
		print("%-24s median %6.2f ms  max %6.2f ms" % [step, t[t.size() / 2], t[-1]])
	for name: String in ["gdarch", "gdarch.exe"]:
		print(FileAccess.get_sha256(out + "/" + name), "  ", name)
	print("mode %o" % FileAccess.get_unix_permissions(out + "/gdarch"))
	var output := []
	var code := OS.execute(out + "/gdarch", ["--version"], output, true)
	print("exit ", code, " ", output)
	quit()
```

The Rust program that packs a folder as dist does:

```rust
// pack SRC_DIR ROOT DEST: the call dist 0.33.1 makes for a `.tar.gz` (cargo-dist/src/lib.rs:807)
fn main() {
    let a: Vec<String> = std::env::args().collect();
    axoasset::LocalAsset::tar_gz_dir(&a[1], &a[3], Some(&a[2])).unwrap();
}
```
