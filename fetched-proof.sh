#!/usr/bin/env bash
# Trial only: shows that check_fetched.py passes every package of Cargo.lock as published and refuses a changed line of the index, a published file with something in it or after it that Cargo does not write, and a changed byte of an unpacked file. The commands are those of the job, with its scripts unchanged.
# Run in the root of the checkout on a GitHub-hosted machine, Bash, with the pinned toolchain installed and an outside package in Cargo.lock.
set -euo pipefail
home="$RUNNER_TEMP/cargo-home" # The folder that start_cargo.sh gives to Cargo.
scripts="$RUNNER_TEMP/scripts"
mkdir "$home" "$scripts" # Stops when one is there.
cp .github/scripts/{check_allowlist.py,check_fetched.py,log_text.py,start_cargo.sh} "$scripts"
CARGO_NET_OFFLINE=false bash "$scripts/start_cargo.sh" cargo fetch --locked --manifest-path Cargo.toml
export CARGO_NET_OFFLINE=true
src=("$home"/registry/src/*)
files() { python3 -I "$scripts/check_fetched.py" "${src[@]}"; }
graph() { bash "$scripts/start_cargo.sh" cargo metadata --locked --all-features --format-version 1 --manifest-path Cargo.toml | python3 -I "$scripts/check_fetched.py" graph "${src[@]}"; }
# Requires a refusal with an exit code (1: a rule is broken, 2: the check cannot decide) and a text in the output of a check.
refused() {
  local code=0 said want=${3:-1}
  said=$("$1") || code=$?
  printf '%s\n' "$said"
  [ "$code" = "$want" ] && grep -qF "$2" <<< "$said" || { echo "::error::$1 did not refuse the change"; exit 1; }
}

echo "== as published"
files
graph

echo "== one changed line of the index"
python3 -I - "$home" <<'PY'
import sys, tomllib
from pathlib import Path

package = next(package for package in tomllib.loads(Path("Cargo.lock").read_text())["package"] if "source" in package)
[file] = [file for file in Path(sys.argv[1]).glob("registry/index/*/.cache/**/*") if file.is_file() and file.name == package["name"].lower()]
content = file.read_bytes()
Path(sys.argv[1], "line.saved").write_bytes(content)
at = content.index(b"\0" + package["version"].encode() + b"\0")
start = content.index(b'"features":{', at) + len(b'"features":{')
more = b'"changed":[]' + (b"" if content[start:start + 1] == b"}" else b",")
file.write_bytes(content[:start] + more + content[start:])
Path(sys.argv[1], "line.path").write_text(str(file))
PY
refused graph "the line of the crates.io index differs from the manifest of the package"
cp "$home/line.saved" "$(cat "$home/line.path")"
graph

crate=$(find "$home"/registry/cache -name '*.crate' | sort | sed -n 1p)
cp "$crate" "$home/crate.saved"
damage() { python3 -I damage.py "$crate" "$1"; }
other='holds an entry that Cargo does not write, or two with one name'
later='holds data after its last entry'
whole='is not one whole gzip file of at most 134217728 unpacked bytes'
while IFS='|' read -r kind words; do
  echo "== the published file: $kind"
  damage "$kind"
  refused files "$words" 2
  cp "$home/crate.saved" "$crate"
done <<LIST
folder with data|$other
symbolic link|$other
hard link|$other
sparse file|$other
extended header|$other
global header|$other
two entries with one name|$other
name with a slash at its end|$other
name with two slashes|$other
name with a dot in front|$other
checksum with a plus sign|$other
plain data after the end mark|$later
packed data after the end|$whole
bytes after the end|$whole
one byte short|$whole
LIST
files

echo "== one changed byte of an unpacked file"
file=$(find "${src[@]}" -name '*.rs' -size +0 | sort | sed -n 1p)
chmod u+w "$file"
python3 -I -c 'import sys; f = open(sys.argv[1], "r+b"); b = f.read(1); f.seek(0); f.write(bytes([b[0] ^ 1]))' "$file"
refused files "the unpacked files are not those of the published package"
echo "Proof passed."
