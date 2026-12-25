#!/bin/bash
# F5/SP-6: writes the vectors of the derivation again, to compare them with the committed vectors.tsv, from synthetic recovery keys only. Runs only in a disposable macOS guest, after build.sh.
# vectors.tsv appears only when derivation_agrees in lib.sh accepts every key. A run that stops earlier leaves no vectors file.
HERE=$(cd "$(dirname "$0")" && pwd) || exit 2
# shellcheck source=lib.sh
. "$HERE/lib.sh"
require_guest
new_output
prepare

trap 'rm -f "$OUT/vectors.partial"' EXIT
{
    echo "# THROWAWAY test vectors of F5/SP-6, made from synthetic recovery keys. Never use one of these keys."
    echo "# The recipient column is UNVERIFIED until a run of F5/SP-6 is recorded as passed (PD-138)."
    printf '# recovery key\tseed\tSHA-256 of the identity text\trecipient\n'
} >"$OUT/vectors.partial" || stop "cannot write the vectors"
for key in $SYNTHETIC_KEYS; do
    derivation_agrees "$key" || stop "the implementations do not agree, so no vector is valid"
    vector=$(vector_of "$key") || stop "cannot make a vector"
    printf '%s\n' "$vector" >>"$OUT/vectors.partial" || stop "cannot write the vectors"
done
mv "$OUT/vectors.partial" "$OUT/vectors.tsv" || stop "cannot write the vectors"
echo "Vectors: $OUT/vectors.tsv"
