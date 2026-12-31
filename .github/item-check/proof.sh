#!/bin/bash
# Trial: reads the test programs with the driver and prints what each uses.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); out=$(mktemp -d)
root=$(rustc "+$NIGHTLY" --print sysroot)
rustc "+$NIGHTLY" --edition 2024 -O "$here/driver.rs" -o "$out/driver" -C link-arg=-Wl,-rpath,"$root/lib"
mkdir "$out/records"; cp -r "$here/proof" "$out/proof"; cd "$out/proof"
export ITEM_CHECK_OUT="$out/records" ITEM_CHECK_OWN=item_check_proof RUSTC_WORKSPACE_WRAPPER="$out/driver"
cargo "+$NIGHTLY" check --release --locked --target aarch64-apple-darwin
echo "== proof"
sed 's/^item_check_proof:://' "$out/records/item_check_proof.lib.txt"
echo "== end"
python3 -I -B "$here/check_proof.py" "$here/list.toml" "$out/records" "$here/proof/src"
