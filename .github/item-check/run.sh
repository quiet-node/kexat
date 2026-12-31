#!/bin/bash
# Reads every library and program of the workspace in the current folder with the reader and compares its uses of outside packages with the list (ADR 0045). It compiles for reading only: nothing it writes ships.
# Usage: run.sh <new empty folder>, with NIGHTLY set to the pinned toolchain.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
out=$1
target=aarch64-apple-darwin
[ -d "$out" ] && [ -z "$(ls -A "$out")" ] || { echo "::error::$out is not an empty folder."; exit 2; }
root=$(rustc "+$NIGHTLY" --print sysroot)
rustc "+$NIGHTLY" --edition 2024 -O "$here/driver.rs" -o "$out/driver" -C link-arg=-Wl,-rpath,"$root/lib"
mkdir "$out/records"
cargo "+$NIGHTLY" metadata --no-deps --format-version 1 --locked > "$out/metadata.json"
python3 -I - "$out" <<'P'
import json, pathlib, sys
out = pathlib.Path(sys.argv[1])
packages = json.loads((out / "metadata.json").read_text())["packages"]
featured = [package["name"] for package in packages if package["features"]]
if featured:
    sys.exit(f"::error::{featured} have features of their own, so one run does not read what each program is built from.")
own, targets = set(), set()
for package in packages:
    for target in package["targets"]:
        kinds = {"lib"} & set(target["kind"]) or {"bin"} & set(target["kind"])
        # Tests are not bound by the list. Every other kind of target would go unread.
        if not kinds and set(target["kind"]) - {"test", "example", "bench"}:
            sys.exit(f"::error::{package['name']} has a target that this check does not read: {target['kind']}")
        for kind in kinds:
            name = target["name"].replace("-", "_")
            targets.add(f"{name}.{kind}")
            if kind == "lib":
                own.add(name)
(out / "own").write_text(" ".join(sorted(own)))
(out / "targets").write_text("\n".join(sorted(targets)) + "\n")
P
export ITEM_CHECK_OUT="$out/records" ITEM_CHECK_OWN="$(cat "$out/own")" RUSTC_WORKSPACE_WRAPPER="$out/driver"
cargo "+$NIGHTLY" check --release --workspace --lib --bins --locked --target "$target" --target-dir "$out/target" >&2
mapfile -t targets < "$out/targets"
python3 -I -B "$here/check_items.py" "$here/list.toml" "$out/records" "${targets[@]}"
