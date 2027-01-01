# SHA-256 vectors of NIST

Two files of the Cryptographic Algorithm Validation Program (CAVP) for SHA-256, unchanged and with their CR LF line ends. The known-answer test in `crates/kexat-crypto/tests/known_answers/` compares the `sha2` package with both: the 65 messages of the first file and the 100 steps of the second. `../README.md` says what is still missing.

- **Source:** the archive https://csrc.nist.gov/CSRC/media/Projects/Cryptographic-Algorithm-Validation-Program/documents/shs/shabytetestvectors.zip, fetched on 2026-12-31, with the SHA-256 `929ef80b7b3418aca026643f6f248815913b60e01741a44bba9e118067f4c9b8`.
- **Licence:** the National Institute of Standards and Technology (NIST), an agency of the United States government, made these files and is their source. Its works have no copyright protection in the United States (title 17 of the United States Code, section 105) and may have one in other countries. For that case NIST grants everybody the right to print, publish, change and distribute the data, royalty-free and throughout the world. It makes the permission depend on two things: the acceptance of its terms, and an appropriate acknowledgment that NIST made the data. It also asks for a statement with every distribution. `NIST-STATEMENT.txt` is that statement with its terms, word for word, and has to stay beside the two files wherever they are passed on. A changed copy should say what was changed and when; these copies are unchanged. Source of the statement: https://www.nist.gov/open/copyright-fair-use-and-licensing-statements-srd-data-software-and-technical-series-publications, read on 2026-12-31.

| File | SHA-256 | Tests |
|---|---|---|
| `SHA256ShortMsg.rsp` | `75e1cb83994638481808e225b9eb0c1ebd0c232d952ac42b61abce6363be283c` | 65, one for each length from 0 to 64 bytes |
| `SHA256Monte.rsp` | `29ea30c6bb4b84e425fb8c1d731c6bb852dac935825f2bd1143e5d3c4f10bfb9` | 100 results of one chain |

In `SHA256ShortMsg.rsp`, `Len` is the length in bits. For `Len = 0` the file still writes `Msg = 00`; the message is empty.

`SHA256Monte.rsp` is a chain. Each of the 100 steps starts with three copies of the seed. It then hashes the last three values together, 1,000 times, and each hash becomes the newest value. The last hash is the `MD` of the step and the seed of the next one.

The archive also has a file for long messages, `SHA256LongMsg.rsp` with 426,209 bytes. It is left out, because it is larger than one review of a change reads.
