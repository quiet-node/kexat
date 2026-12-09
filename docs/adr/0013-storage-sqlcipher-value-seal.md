# ADR 0013: Storage: SQLCipher 4.21.x plus per-value ChaCha20-Poly1305 seal

## Status

Accepted 2026-12-07 (decision panel F5). Pending spikes F5/SP-1, F5/SP-2, F5/SP-3. Amended 2026-12-09 (PD-50, PD-51, see Amendment): SQLCipher through `rusqlite` `bundled-sqlcipher`; seal with the `chacha20poly1305` crate.

## Date

2026-12-07

## Context and problem

Kexat stores items, versions (all kept, PD-21), places, sessions, a hash-chained log and settings, must hide Never-secret names and places from files and Time Machine copies (PD-10 intent), and must survive crashes and power loss. The core cannot use the keychain (ADR 0008).

## Requirements and constraints

- PD-10, PD-21, PD-04, FS-05, FS-06, FS-17, NFR-06 (vault id in every derivation), NFR-08.
- R6 R-3 and project rule: no custom cryptography.

## Options considered

| Option | Summary | Outcome |
|---|---|---|
| S-A | SQLCipher only | Leaves every value in plaintext in the page cache and in each per-minute backup export |
| S-B | Plain SQLite with per-record AEAD | More of our own crypto than one maintained dependency; fails PD-10 intent if metadata is plain |
| S-C | SQLCipher plus a per-value ChaCha20-Poly1305 seal | **Chosen** (R5 8.3 C2) |
| S-D | Single encrypted file (KDBX style) | Rewrites a growing file on every change; wrong shape under PD-21 |
| S-E | File per item | No atomic multi-item update; leaks counts |
| S-F | macOS keychain | Only the file-based keychain is available to a daemon (on a deprecation road); no versions or log |

## Trade-off analysis

Two layers cost one small, dependency-free record format and a second key (K_val), and in return values are not in the page cache or in an export in plaintext, and a SQLCipher spill exposes only sealed payloads. SQLCipher gives page HMAC authentication and encrypts names and places, which S-B would need keyed indexes to hide. SQLCipher 4.21.x is built from vendored C source with `SQLITE_TEMP_STORE=3` and the CommonCrypto provider because the official Swift package is a prebuilt binary with no way to set C defines.

## Security and operational implications

- Raw 256-bit key K_db = HKDF(VMK, vault id, `sqlcipher-key/v1`). WAL, `synchronous=FULL`, `fullfsync=ON`, `secure_delete=ON`, `foreign_keys=ON`, `cipher_memory_security=ON` unless F5/SP-3 shows unacceptable cost.
- At every open the core asserts a non-empty `PRAGMA cipher_version` and the expected `cipher_provider`, else refuses to start (finding F5 RT-11, SQLCipher fail-open evidence).
- Value seal: ChaCha20-Poly1305 per version, random 12-byte nonce, AAD `item-payload/v1` || vault id || item id || version id, format byte `0x01`, under K_val.
- Clearing keeps a tombstone; the UI says "cleared", never "erased" (F5 RT-16).
- `data/` excluded from Time Machine as hygiene only; local APFS snapshots keep it for up to 24 hours (F5 RT-12). Moving to a new Mac always goes through restore.
- Whether SQLCipher 4.21.x is the current release is UNVERIFIED in this task (the release history page could not be fetched on 2026-12-07); the pinned version is re-checked at M0.

## Evidence

- Decision panel F5 (findings RT-11, RT-12, RT-16), as summarised in this ADR; [R5](../research/tech/R5-storage-crypto-backup-import.md); [SYSTEM_ARCHITECTURE 5.1 to 5.3](../architecture/SYSTEM_ARCHITECTURE.md); [SECURITY_ARCHITECTURE 5.1](../security/SECURITY_ARCHITECTURE.md)
- SQLCipher design: https://www.zetetic.net/sqlcipher/design/ ; source: https://github.com/sqlcipher/sqlcipher/blob/master/src/sqlcipher.c
- SQLite `temp_store`: https://sqlite.org/pragma.html#pragma_temp_store ; atomic commit: https://sqlite.org/atomiccommit.html ; serialize: https://sqlite.org/c3ref/serialize.html
- TN3137 (file-based keychain on the deprecation road): https://developer.apple.com/documentation/technotes/tn3137-on-mac-keychains

## Decision

Store all vault state in one SQLCipher 4.21.x database (`vault.db`, WAL) keyed by K_db, statically linked and built from vendored source with `SQLITE_TEMP_STORE=3`, plus a per-version ChaCha20-Poly1305 seal of every sensitive payload under K_val. Move to SQLCipher 5.x when a final release exists, by `sqlcipher_export`.

## Consequences and accepted compromises

- A second maintained C dependency in the core (SQLCipher).
- Vault metadata is plaintext in core memory during each export.
- Backup size grows without bound under PD-21 (ADR 0014, ADR 0028 bound the growth).
- Time Machine and Migration Assistant never carry the vault.

## Revisit conditions

- SQLCipher 5.0 final, or F5/SP-2 finds a plaintext spill in 4.21: plan the move to 5.x.
- Teams or multiple users (NFR-06): one database per vault id, shared nothing.
- A public monotonic counter or sealed-storage API for daemons appears: anchor rollback detection in hardware.

## Amendment (2026-12-09, PD-50, PD-51)

Read with ADR 0044 and ADR 0045. The storage design is unchanged: one SQLCipher database keyed by K_db, WAL, the pragmas above, the `cipher_version` and `cipher_provider` checks at every open that refuse to start on mismatch, and a per-version ChaCha20-Poly1305 seal under K_val.

- **Build.** SQLCipher is compiled from the source bundled with `libsqlite3-sys` through the `rusqlite` feature `bundled-sqlcipher`; this replaces "built from vendored source" with the vendored copy that crate ships, pinned and audited under ADR 0044. It is the only C compiled at build time (ADR 0045). Which SQLCipher version a given `libsqlite3-sys` release bundles, and whether it is 4.21.x, is UNVERIFIED until the pin is chosen at M0.
- **Crypto provider.** The `libsqlite3-sys` build script selects CommonCrypto (`-DSQLCIPHER_CRYPTO_CC`, linking the Security and CoreFoundation frameworks) on Apple hosts and targets when no OpenSSL is configured or vendored (VERIFIED from the build script source, https://raw.githubusercontent.com/rusqlite/rusqlite/master/libsqlite3-sys/build.rs , read 2026-12-09). The build must not enable `bundled-sqlcipher-vendored-openssl` or an OpenSSL path for the macOS release. The `cipher_provider` check at open stays and names the expected provider.
- **`SQLITE_TEMP_STORE=3`.** The same build script hard-codes `-DSQLITE_TEMP_STORE=2` for `bundled-sqlcipher` and appends defines from `LIBSQLITE3_FLAGS` without removing it (VERIFIED from the same source, 2026-12-09). Which value the compiler keeps when both are passed is UNVERIFIED. The build must prove the value is 3, for example from `PRAGMA compile_options` in a build check and an assertion at open that refuses to start otherwise; spike F5/SP-2 (plaintext spill scan) covers the result.
- **Export.** The backup export (`ATTACH ':memory:'` and `sqlite3_serialize`) is reached through `rusqlite`; whether its serialize API is available with `bundled-sqlcipher` is UNVERIFIED until M0.
- **Value seal.** The `chacha20poly1305` crate, with 12-byte random nonces from `getrandom`; format and AAD unchanged.
