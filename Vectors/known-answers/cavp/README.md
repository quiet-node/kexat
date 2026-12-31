# SHA-256 vectors of NIST

Two files of the Cryptographic Algorithm Validation Program (CAVP) for SHA-256, unchanged and with their CR LF line ends. TESTING_STRATEGY 6.10 asks for published vectors for each primitive of ADR 0045.

- **Source:** the archive https://csrc.nist.gov/CSRC/media/Projects/Cryptographic-Algorithm-Validation-Program/documents/shs/shabytetestvectors.zip, fetched on 2026-12-31, with the SHA-256 `929ef80b7b3418aca026643f6f248815913b60e01741a44bba9e118067f4c9b8`.
- **Licence:** a work of NIST, an agency of the United States government. Such works have no copyright protection in the United States (title 17 of the United States Code, section 105); NIST provides them as a public service, without a warranty.

| File | SHA-256 | Tests |
|---|---|---|
| `SHA256ShortMsg.rsp` | `75e1cb83994638481808e225b9eb0c1ebd0c232d952ac42b61abce6363be283c` | 65, one for each length from 0 to 64 bytes |
| `SHA256Monte.rsp` | `29ea30c6bb4b84e425fb8c1d731c6bb852dac935825f2bd1143e5d3c4f10bfb9` | 100 results of one chain |

In `SHA256ShortMsg.rsp`, `Len` is the length in bits. For `Len = 0` the file still writes `Msg = 00`; the message is empty.

`SHA256Monte.rsp` is a chain. Each of the 100 steps starts with three copies of the seed. It then hashes the last three values together, 1,000 times, and each hash becomes the newest value. The last hash is the `MD` of the step and the seed of the next one.

The archive also has a file for long messages, `SHA256LongMsg.rsp` with 426,209 bytes. It is left out, because it is larger than one review of a change reads.
