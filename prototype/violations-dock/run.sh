#!/usr/bin/env bash
# PROTOTYPE. Copy a Godot project, add the dock to the copy and open it. The original is not touched.
# Usage: run.sh <project folder> [A|B|C]     GODOT=godot4.7 picks another editor.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
source=$(realpath "$1")
copy="$here/copies/$(basename "$source")"
godot=${GODOT:-godot4.8}
if [ ! -d "$copy" ]; then
	mkdir -p "$copy"
	rsync -a --exclude .git --exclude builds "$source/" "$copy/"
	python3 - "$copy/project.godot" <<'PY'
import re, sys
path = sys.argv[1]
text = open(path, encoding="utf-8").read()
ours = '"res://addons/gdarch_prototype/plugin.cfg"'
# Only our plugin, so the project's own ones can't get in the way.
text = re.sub(r'(?m)^enabled=PackedStringArray\(.*\)$', f'enabled=PackedStringArray({ours})', text)
if ours not in text:
    text += f'\n[editor_plugins]\n\nenabled=PackedStringArray({ours})\n'
open(path, "w", encoding="utf-8").write(text)
PY
	rsync -a "$here/addons/gdarch_prototype" "$copy/addons/"
	echo "First run: importing the assets, this can take a while."
	"$godot" --headless --path "$copy" --import >"$copy.import.log" 2>&1 || true
fi
rsync -a "$here/addons/gdarch_prototype" "$copy/addons/"
[ -n "${NO_OPEN:-}" ] || VARIANT=${2:-A} exec "$godot" --editor --path "$copy"
