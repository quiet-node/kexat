#!/bin/bash
# Builds the driver and reads the stand-in crates and the workspace with it. Trial only.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); tool="+$NIGHTLY"; out=$(mktemp -d); target=aarch64-apple-darwin
root=$(rustc "$tool" --print sysroot)
rustc "$tool" --edition 2024 -O "$here/driver.rs" -o "$out/driver" -C link-arg=-Wl,-rpath,"$root/lib"
cd "$out"; mkdir records
common=(--edition 2024 -O --target "$target" --emit=metadata --sysroot "$root" -L "$out" -Awarnings)
rustc "$tool" "${common[@]}" --crate-type rlib --crate-name hybrid_array "$here/standins/array.rs"
rustc "$tool" "${common[@]}" --crate-type rlib --crate-name subtle --extern hybrid_array=libhybrid_array.rmeta "$here/standins/subtle.rs"
for name in use use2 use3 use4; do
  echo "== $name"
  ITEM_CHECK_OUT="$out/records" ./driver "${common[@]}" --crate-type lib --crate-name "s_$name" --extern subtle=libsubtle.rmeta "$here/standins/$name.rs" || echo "driver failed: $name"
  cat "$out/records/s_$name.lib.txt" || true
done
echo "== workspace"
cd "$here/../.."; mkdir "$out/run"; bash "$here/run.sh" "$out/run"
echo "== refused in the stand-ins"
mapfile -t names < <(cd "$out/records" && ls | sed "s/\.txt$//")
python3 -I -B "$here/check_items.py" "$here/list.toml" "$out/records" "${names[@]}" | tail -n 1
