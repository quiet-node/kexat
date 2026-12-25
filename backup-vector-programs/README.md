# Programs that made the backup key vectors

This branch is a backup of work material. It is not meant to be merged: `a.py` holds ML-KEM-768 and X25519 key generation, and PD-138 (d) keeps key generation code for tests out of the repository. The branch only preserves how the vectors were made (PD-138 (c)).

The programs compute the five lines of `experiments/F5-SP-6/vectors.tsv` from five public, synthetic recovery keys. Never use them with a real recovery key.

| File | What it is | SHA-256 |
|---|---|---|
| `a.py` | Implementation A, Python only | `38e20ce9d745193cdbea0a69c3aee170e982566a922d98fb9c50f9da47580384` |
| `b.sh` | Implementation B: the OpenSSL command line (with ML-KEM support), `bc`, `xxd`, and Node for the Bech32 text | `020f1e7f205c8525b3b897dead939eb871e630f430e174f3b4748248841c7bd3` |
| `spec.py` | Reads the file named as its argument, which holds an example identity and its recipient, and prints whether `a.py` gives the same two texts | `f0a190e862524171a8bee5cd779fda929defe4dc2f2f5f149f82ee2c47b457b1` |

Each of `python3 a.py` and `bash b.sh` prints the recovery key, the seed, the SHA-256 of the identity text and the recipient, separated by tabs. The recorded outputs of both programs were byte-identical, with the SHA-256 `404625e180cd332b289f2c34ba271fd32a50a6f238eb2e69c35fb76344837afa`. The recipients stay UNVERIFIED until spike `F5/SP-6` has run.
