#!/bin/bash
# F5/SP-6: writes candidate vectors for the derivation, from synthetic recovery keys only. Runs only in a disposable macOS guest, after build.sh.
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
    printf '# label reading\trecovery key\tseed\tidentity\trecipient\n'
} >"$OUT/vectors.partial" || stop "cannot write the vectors"
for reading in raw terminated; do
    for key in $SYNTHETIC_KEYS; do
        derivation_agrees "$key" "$reading" || stop "the implementations do not agree, so no vector is valid"
        identity=$(derive "$key" "$reading" identity) || stop "the derivation script failed"
        script_check=$(derive "$key" "$reading" check) || stop "the derivation script failed"
        # The first line of the check output is the seed.
        printf '%s\t%s\t%s\t%s\t%s\n' "$reading" "$key" "${script_check%%$'\n'*}" \
            "$identity" "$RECIPIENT" >>"$OUT/vectors.partial" || stop "cannot write the vectors"
    done
done
mv "$OUT/vectors.partial" "$OUT/vectors.tsv" || stop "cannot write the vectors"
echo "Vectors: $OUT/vectors.tsv"
