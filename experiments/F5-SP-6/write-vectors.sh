#!/bin/bash
# F5/SP-6: writes candidate vectors for the derivation, from synthetic recovery keys only. Runs only in a disposable macOS guest, after build.sh.
# A line is written only when the derivation script, the Rust side and the Go reference agree.
HERE=$(cd "$(dirname "$0")" && pwd) || exit 2
# shellcheck source=lib.sh
. "$HERE/lib.sh"
require_guest
new_output
prepare

{
    echo "# THROWAWAY test vectors of F5/SP-6, made from synthetic recovery keys. Never use one of these keys."
    printf '# label reading\trecovery key\tseed\tidentity\trecipient\n'
} >"$OUT/vectors.tsv" || stop "cannot write the vectors"
for reading in raw terminated; do
    for key in $SYNTHETIC_KEYS; do
        derivation_agrees "$key" "$reading" || stop "the implementations do not agree, so no vector is valid"
        printf '%s\t%s\t%s\t%s\t%s\n' "$reading" "$key" "$(derive "$key" "$reading" check | head -n 1)" \
            "$(derive "$key" "$reading" identity)" "$RECIPIENT" >>"$OUT/vectors.tsv" || stop "cannot write the vectors"
    done
done
echo "Vectors: $OUT/vectors.tsv"
