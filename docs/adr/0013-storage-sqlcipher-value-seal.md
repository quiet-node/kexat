# ADR 0013: Storage: SQLCipher 4.21.x plus per-value ChaCha20-Poly1305 seal

## Status

Accepted 2026-12-07 (decision panel F5). Pending spikes F5/SP-1, F5/SP-2, F5/SP-3. Amended 2026-12-09 (PD-50, PD-51, see Amendment): SQLCipher through `rusqlite` `bundled-sqlcipher`; seal with the `chacha20poly1305` crate. Amended 2026-12-22 (see Amendment, value-seal nonce rule; Proposed): recommends XChaCha20-Poly1305 with a random 24-byte nonce for PRD OQ-109 and changes nothing until the maintainers rule.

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

## Amendment (2026-12-22): recommendation on the value-seal nonce rule, OQ-109 (Proposed)

**Status of this amendment: Proposed.** It decides nothing: OQ-109 stays open in PRD section 21 until the ADR 0042 review and the maintainers rule. Until then the text above stands unchanged.

**Context.** This ADR seals each item version with ChaCha20-Poly1305 under K_val and a random 12-byte nonce. ADR 0045 and ADR 0051 rule 2 repeat that rule, and ADR 0045 gives it to the inner slot D wrap (ADR 0008) too. No record states the nonce of the K_val wrap under K_bk (ADR 0016, amendment of 2026-12-13, rule 15). RFC 8439 says such a nonce must not be randomly generated. This amendment gives fresh evidence, the collision arithmetic, the options and a recommendation. No code and no sealed data exist, so no option needs a data migration today.

**Evidence.**

- **RFC 8439 section 2.6** is the rule in question. The section defines how the one-time Poly1305 key is generated from the ChaCha20 key and nonce: "The protocol will specify a 96-bit or 64-bit nonce. This MUST be unique per invocation with the same key, so it MUST NOT be randomly generated. A counter is a good way to implement this, but other methods, such as a Linear Feedback Shift Register (LFSR) are also acceptable." It reaches the AEAD because section 2.8 says "First, a Poly1305 one-time key is generated from the 256-bit key and nonce using the procedure described in Section 2.6." and then encrypts "using the same key and nonce". VERIFIED (https://www.rfc-editor.org/rfc/rfc8439.txt , fetched 2026-12-22).
- **The other RFC 8439 sentences on nonces ask for uniqueness and do not mention random generation.** Section 2.3: "Words 13-15 are a nonce, which MUST not be repeated for the same key." Section 2.8: "A 96-bit nonce -- different for each invocation with the same key". Section 4: "The most important security consideration in implementing this document is the uniqueness of the nonce used in ChaCha20. Counters and LFSRs are both acceptable ways of generating unique nonces, as is encrypting a counter using a block cipher with a 64-bit block size such as DES. Note that it is not acceptable to use a truncation of a counter encrypted with block ciphers with 128-bit or 256-bit blocks, because such a truncation may repeat after a short time." Section 4 therefore accepts ways other than a plain counter, but each one it accepts cannot repeat within its period, and it does not name random generation. Its last sentence counts against a random 96-bit nonce: it refuses a 96-bit value cut from a longer encrypted counter because such a value may repeat, and a random 96-bit value may repeat too. VERIFIED (same source and date).
- **Nonce sizes in RFC 8439.** Section 2.3: "the original ChaCha had a 64-bit nonce and 64-bit block count. We have modified this here". Section 2.8 leaves a protocol nonce of another length to the protocol document: "it is up to the protocol document to define how to transform the protocol nonce into a 96-bit nonce". VERIFIED (same source and date).
- **Cost of a repeated nonce.** Section 4: "If a nonce is repeated, then both the one-time Poly1305 key and the keystream are identical between the messages. This reveals the XOR of the plaintexts, because the XOR of the plaintexts is equal to the XOR of the ciphertexts." Section 2.5 makes the Poly1305 key a one-time key, so the two messages also lose the forgery protection that rests on it: an attacker who holds both can work out that key and forge other messages under the same nonce, with any AAD, so the binding to item and version fails there too. VERIFIED for the quotes (same source and date); the last sentence is this amendment's reading.
- **Errata.** None of the eight errata listed for RFC 8439 (five verified, one held, two rejected) changes a rule on nonce generation. VERIFIED (https://www.rfc-editor.org/errata/rfc8439 , fetched 2026-12-22).
- **The crate already contains XChaCha20-Poly1305.** `chacha20poly1305` 0.11.0 (published 2026-06-28, the latest stable release, not yanked) exports `XChaCha20Poly1305`, with a 24-byte nonce, behind no feature flag, and enables the `xchacha` feature of its dependency `chacha20` 0.10 unconditionally. The dependency tree is the same for both types, so no crate is added. The crate's test file runs Wycheproof vectors for both. VERIFIED (https://crates.io/api/v1/crates/chacha20poly1305 and the source at tag `chacha20poly1305-v0.11.0`, https://raw.githubusercontent.com/RustCrypto/AEADs/chacha20poly1305-v0.11.0/chacha20poly1305/ , fetched 2026-12-22). `chacha20` 0.10.0 and 0.10.1 are yanked and 0.10.2 is not, so the pin must resolve to 0.10.2 or later. The project gives the reason: "The yanked versions contain UB in SSE2 backend, see #580." (UB is undefined behaviour; SSE2 is an x86 instruction set, so an Apple silicon build does not contain that backend, which is this amendment's inference.) VERIFIED for the yanks (https://crates.io/api/v1/crates/chacha20 ) and the reason (https://github.com/RustCrypto/stream-ciphers/pull/583 ), both fetched 2026-12-22.
- **The crate's own nonce guidance** is the code comment "MUST be unique per message", beside a randomly generated nonce, for both types; the crate source and README read for this amendment give no limit for random 12-byte nonces. The `aead` crate, which it re-exports, does: the documentation of its `Nonce` type applies the limit of 2^32 messages per key of NIST SP 800-38D to random nonces, and names the 192-bit nonce of `XChaCha20Poly1305` as large enough to avoid the risk (`src/lib.rs` of the published `aead` 0.6.1, fetched from crates.io 2026-12-22). The `chacha20poly1305` changelog for 0.11.0 lists as removed the "`std` and `stream` features"; the counter-based STREAM helper is now a separate crate, `aead-stream`, which is outside the ADR 0045 set. VERIFIED (same tag; https://crates.io/api/v1/crates/aead-stream , fetched 2026-12-22).
- **Key residue in memory.** XChaCha20-Poly1305 runs HChaCha20 on K_val before each seal and each open. In `chacha20` 0.10.2 the function `hchacha` keeps its working state in a local array, and `XChaChaCore::new` keeps the derived subkey in a local value; neither is wiped, with or without the `zeroize` feature. HChaCha20 does not add the input state at the end, so its full final state can be run backwards to K_val. The `zeroize` feature of `chacha20poly1305` is off by default, for both types. When on, it wipes the cipher's own key copy, the cipher state kept in `ChaChaCore` and the temporary buffer that holds the one-time Poly1305 key. With either type, at least three more places stay unwiped: the authenticator state in `poly1305`, which holds the one-time key and is wiped only under that crate's own `zeroize` feature; the 64-byte keystream buffer of the stream wrapper in `cipher`, wiped only under the `zeroize` feature of `cipher`; and, on Apple silicon, the local copies of the NEON code in `chacha20`, which hold keystream and the key that ChaCha20 runs under: K_val itself with the 12-byte type, the derived subkey with XChaCha20. `chacha20poly1305` turns on neither of those two features. So both types can leave K_val, or a state that leads back to it, in memory. The full list of such places is the work of `F2/S-2`. VERIFIED for the source (`Cargo.toml`, `src/lib.rs`, `src/xchacha.rs` and `src/backends/neon.rs` of the published `chacha20` 0.10.2; `Cargo.toml`, `src/lib.rs` and `src/cipher.rs` of the published `chacha20poly1305` 0.11.0; `Cargo.toml` and `src/lib.rs` of the published `poly1305` 0.9.1; `Cargo.toml` and `src/stream/wrapper.rs` of the published `cipher` 0.5.3; `src/read.rs` of the published `block-buffer` 0.12.3; all fetched from crates.io 2026-12-22). Whether these values stay in memory in a compiled build is UNVERIFIED.
- **Audit.** The crate README says: "This crate has received one security audit by NCC Group, with no significant findings." (link markup removed). Its link is to a report post of 2020-02-26. VERIFIED for the statement and the link (same tag, fetched 2026-12-22). The report names its target as the `aes-gcm` and `chacha20poly1305` crates at commit `a15698fdba23ffb17b84d9ecaa2c9c80706ecf03` of the AEADs repository, where the version of `chacha20poly1305` is 0.3.0; it did not cover 0.11.0. That commit already contains `XChaCha20Poly1305` (`chacha20poly1305/src/xchacha20poly1305.rs`, behind a feature that was on by default), but the report text never mentions XChaCha. VERIFIED (report: https://web.archive.org/web/20200929011538/https://research.nccgroup.com/wp-content/uploads/2020/02/NCC_Group_MobileCoin_RustCrypto_AESGCM_ChaCha20Poly1305_Implementation_Review_2020-02-12_v1.0.pdf ; source: https://github.com/RustCrypto/AEADs/tree/a15698fdba23ffb17b84d9ecaa2c9c80706ecf03 ; both fetched 2026-12-22). Whether the reviewers examined the XChaCha code is UNVERIFIED, so this amendment does not count it as audited.
- **XChaCha20-Poly1305 has no RFC.** Its document is the CFRG draft `draft-irtf-cfrg-xchacha-03` (2020-01-10), whose page reads "Expired Internet-Draft (cfrg RG)", "This I-D is not endorsed by the IETF and has no formal standing in the IETF standards process." and "Dead IRTF Document". VERIFIED (https://datatracker.ietf.org/doc/draft-irtf-cfrg-xchacha/ , fetched 2026-12-22). The crate's documentation says the same: "No authoritative specification exists for XChaCha20Poly1305, however the construction has "rough consensus and running code" in the form of several interoperable libraries and protocols (e.g. libsodium, WireGuard)". VERIFIED (crate source, same tag).
- **What the draft says about random nonces.** Section 2.1: "The nonce used by the original ChaCha20-Poly1305 is too short to safely use with random strings for long-lived keys. XChaCha20-Poly1305 does not have this restriction." and "with XChaCha20-Poly1305, users can safely generate a random 192-bit nonce for each message and not worry about nonce-reuse vulnerabilities." and, on the limit, "A more conservative threshold (2^-32 chance of collision) still allows for 2^80 messages to be sent under a single key." and "As long as ChaCha20-Poly1305 is a secure AEAD cipher and ChaCha is a secure pseudorandom function (PRF), XChaCha20-Poly1305 is secure." Its section 3.1 carries the proof argument. Section 2.3 derives a subkey from the key and the first 16 nonce bytes with HChaCha20, then runs RFC 8439 ChaCha20 under that subkey with the other 8 bytes "prefixed by 4 NUL bytes". VERIFIED (https://www.ietf.org/archive/id/draft-irtf-cfrg-xchacha-03.txt , fetched 2026-12-22).
- **libsodium** says of the same construction: "Unlike other variants directly using the ChaCha20 cipher, generating a random nonce for each message is acceptable with this XChaCha20-based construction, provided that the output of the PRNG is indistinguishable from random data." VERIFIED (https://doc.libsodium.org/secret-key_cryptography/aead/chacha20-poly1305/xchacha20-poly1305_construction , fetched 2026-12-22).
- **NIST SP 800-38D section 8.3, an analogy only.** It is a rule for AES-GCM and does not bind ChaCha20-Poly1305. For randomly generated IVs of any length, "The total number of invocations of the authenticated encryption function shall not exceed 2^32, including all IV lengths and all instances of the authenticated encryption function with the given key." It shows that a standard for a comparable AEAD allows random 96-bit nonces under a hard limit per key, which RFC 8439 does not. VERIFIED (https://nvlpubs.nist.gov/nistpubs/Legacy/SP/nistspecialpublication800-38d.pdf , fetched 2026-12-22; the exponent is written as 2^32 here).

**Collision arithmetic.** For n random nonces of b bits under one key, the chance that any two are equal is about n(n-1)/2 divided by 2^b, so about n^2 / 2^(b+1): n^2 / 2^97 for 96 bits and n^2 / 2^193 for 192 bits. This is the birthday bound, worked out here, not a cited figure. It is an upper bound on the exact value. It assumes that `getrandom` returns uniform output.

| Seals under one key (n) | 96-bit nonce, n^2 / 2^97 | 192-bit nonce, n^2 / 2^193 |
|---|---|---|
| 10^3 | 6.3 x 10^-24 (2^-77) | 8.0 x 10^-53 (2^-173) |
| 10^4 | 6.3 x 10^-22 (2^-70) | 8.0 x 10^-51 (2^-166) |
| 10^6 | 6.3 x 10^-18 (2^-57) | 8.0 x 10^-47 (2^-153) |
| 2^27 (about 1.3 x 10^8) | 1.1 x 10^-13 (2^-43) | 1.4 x 10^-42 (2^-139) |
| 10^9 | 6.3 x 10^-12 (2^-37) | 8.0 x 10^-41 (2^-133) |
| 2^32 | 1.2 x 10^-10 (2^-33) | 1.5 x 10^-39 (2^-129) |

- **Value seals under one K_val.** At the first write limit of 200 agent writes a day (PD-38), ten years give 200 x 3,650 = 730,000 seals. ADR 0059 raises that limit for 0.1 to a number not set yet and gives imports their own cap, so the records fix no firm maximum. This amendment takes 2^27 seals under one K_val as its upper case, the count behind the 2^-43 of research note R5 finding F7, which puts a single-user vault below 10^8: about 2^-43 with 96 bits, 2^-139 with 192 bits. Over ten years 2^27 seals are about 36,800 a day. It is an assumption, not a recorded limit. K_val changes only at a full rotation, which in 0.1 happens only at a restore, so n does not restart in normal use; a restore seals every kept version again under the new K_val, so n then restarts at that number of versions.
- **K_val wrap under K_bk.** K_bk is used once, at setup, rotation or re-issue (SA 5.2), and each manifest carries a copy of the stored wrap, not a new one. So n is 1 for each K_bk and no two nonces meet under one key, with either size. If a later design wrapped again at every backup, 10^4 backups would give the 10^4 row.
- **Inner slot D wrap (0.2).** K_e is new at every unlock and seals once (ADR 0008), so n is 1 there too.

**Options.**

| Option | Correctness and RFC conformity | Crate | Storage | Migration | Failure modes |
|---|---|---|---|---|---|
| (a) Keep the random 12-byte nonce, add a seal limit per K_val, and record the deviation | Collision chance very small at the expected n, but it departs from a "MUST NOT" of the AEAD's own specification for as long as the format lives | In the set | 12 bytes per version | None | The limit has to be enforced at every seal, and a rolled-back database undercounts the seals already made; depends on `getrandom`. On Apple silicon each seal and open can leave a copy of K_val unwiped on the stack |
| (b) XChaCha20-Poly1305 with a random 24-byte nonce | Random nonces are the documented use of the construction. Uniqueness is still by probability. The specification is an expired draft, not an RFC | In the set, same crate, no new dependency or feature | 24 bytes per version, 12 more (about 12 MB for 10^6 versions, 1.6 GB for 2^27) | None before the first build | Depends on `getrandom`, as (a) does. Each seal and open can leave a state that leads back to K_val, and a subkey, unwiped on the stack, on every platform |
| (c) 12-byte nonce from a persisted counter | Follows RFC 8439 sections 2.6 and 4 to the letter, if the counter never goes back | In the set, but the counter is Kexat's own code | 12 bytes per version, plus the counter | None before the first build | A crash after a sealed value left the process and before the counter was committed, or a database file put back from a disk snapshot or a copy while K_val stays the same, repeats nonces with certainty, not by chance. A Kexat restore is safe because it makes a new K_val |
| (d) A key per value, HKDF from K_val with a random salt, then a fixed nonce | Each derived key seals once, so the nonce is unique for its key; uniqueness moves to the random salt | In the set | A salt of 16 to 32 bytes per version | None before the first build | Kexat would own the composition: salt size, label, info encoding, key lifetime |

- **On (d) and AGENTS.md section 3 rule 1.** HKDF with a salt is standard and deriving a key per message is a known pattern (R5 finding F10 records it in age). The exact combination here would still be Kexat's own, with a new registered label (ADR 0016) and no outside specification or vectors for the whole. It is close enough to a new construction that this amendment treats it as one. XChaCha20-Poly1305 applies the same idea, a subkey from the key and part of a long random nonce, in a published form with independent implementations.
- **On (c).** R5 recommendation R4 says "Never write nonce or counter code by hand", and the rollback case is the failure that a database restored outside Kexat would bring. The rollback is the stronger case: a crash repeats a nonce only if a sealed value left the process before the counter was committed.
- **Outside this comparison.** AES-GCM-SIV (RFC 8452, for nonce misuse) and XAES-256-GCM (C2SP, for random 192-bit nonces) are not in the ADR 0045 set, so each would need its own dependency decision. VERIFIED for what each is for (https://www.rfc-editor.org/rfc/rfc8452.txt and https://c2sp.org/XAES-256-GCM , fetched 2026-12-22).

**Recommendation: option (b).** Seal every item version with XChaCha20-Poly1305, `XChaCha20Poly1305` of the `chacha20poly1305` crate, with a fresh random 24-byte nonce from `getrandom` for each seal; if `getrandom` returns an error, the seal is refused. The crate's `zeroize` feature is on. K_val and the AAD fields of this ADR stay as they are; if the byte layout puts the format byte in the AAD, that byte takes the new value below.

1. It moves to a construction whose own specification covers random nonces, where RFC 8439 forbids them. The inner RFC 8439 call still receives 8 random nonce bytes, so the literal departure from the section 2.6 sentence remains; it is recorded here, and the draft's own argument covers it.
2. It keeps no state, so a crash, a rollback or a copied database cannot make a nonce repeat other than by chance. One case remains, as it does for (a): a virtual machine resumed twice from one memory snapshot may replay the state of the random generator (UNVERIFIED for macOS guests).
3. It adds 96 bits to the collision bound at every n, so no seal limit per key is needed at any volume a vault can reach.
4. It adds no crate and no nonce code of Kexat's own, and the type needs no feature flag; the `zeroize` feature is wanted with option (a) too. R5 recommendation R4 allowed XChaCha only if "a Rust or Go core already ships it as a library function"; the core is now Rust (ADR 0044) and the crate ships it.
5. Doing it before the first build costs no migration; later it costs a reseal of every version.

What speaks against it, for the review to weigh: its specification is an expired draft; the audit report does not mention it and covers version 0.3.0 only; the crate leaves the HChaCha20 state and the subkey unwiped, one more unavoidable sink for the list that `F2/S-2` owns (AGENTS.md section 7.2), beside the places that both options leave unwiped, among them a copy of K_val itself with option (a) on Apple silicon (turning on the `zeroize` features of `poly1305` and `cipher` would need direct dependencies on those crates, which is a separate decision, and would not reach the NEON copies); and the step from the draft to RFC 8439 passes random bytes in the inner nonce, so the recommendation does not meet the section 2.6 sentence literally but moves to a construction whose own argument covers that use. Option (a) has a collision chance of about 2^-43 at 2^27 seals, so if maintainers do not accept a construction without an RFC, (a) with a limit of 2^32 seals per K_val (2^-33) and the deviation written here is the fallback, not (c) or (d).

For the two wraps that seal once per key, either nonce size meets the uniqueness rule in practice. This amendment recommends the same rule for them, so that the vault has one AEAD and one nonce rule; the decision belongs to ADR 0016 and ADR 0008.

**What maintainers and the ADR 0042 review must rule on.**

- Whether option (b) replaces the nonce rule of this ADR (OQ-109).
- Whether XChaCha20-Poly1305 counts as a vetted construction under AGENTS.md section 3 rule 1 although its specification is an expired draft.

**What a ruling for (b) would change.**

- **Format byte.** A new value, `0x02`, for XChaCha20-Poly1305 with a 24-byte nonce. The decoder accepts only that value; `0x01` is retired and never reused, so no text or vector that carries `0x01` can be read as the new form. SEC 5.1 gives `0x01` to this seal today. The byte layout of the seal is separate work; whatever it fixes for a 12-byte nonce (format byte, lengths, vectors) changes with the ruling.
- **ADR 0045.** Its AEAD row, its requirement for the value seal and item 7 of its amendment on TOTP name XChaCha20-Poly1305 with 24-byte nonces, through an amendment of that ADR. The crate allowlist does not change.
- **ADR 0016.** The amendment that rule 15 already calls for states the K_val wrap's nonce, beside its associated data and label, and gives the wrap a new version value if a 12-byte form was fixed first. The cipher name in its amendment of 2026-12-09 and in the opening of its amendment of 2026-12-13, the vector line under its Evidence (F5/SP-10), and, in the amendment of 2026-12-13, the `0x01` format byte in rules 6 and 15, the last item of rule 15 and the item "The value-seal nonce and RFC 8439" (both treat the nonce rule as an open question, and the second states the 12-byte nonce) change too.
- **ADR 0008.** The inner slot D wrap takes the same rule, through an amendment before 0.2 builds it.
- **Dependents.** Each place that names the cipher, the nonce or the format byte of these seals:
  - ADR 0051 rule 2, and the title row of this ADR in the ADR index and in SA section 14.
  - SA 5.2, and the `slot_d.bin` row of SA 5.3.
  - SEC 5.1: the rows for the slot D inner layer, the values and the K_val wrap. SEC section 12: the row of the known-answer vectors (F5/SP-10).
  - THREAT_MODEL WA-05 and WA-06.
  - TESTING_STRATEGY, the known-answer tests item: RFC 8439 alone does not give an XChaCha20-Poly1305 vector.
  - IMPLEMENTATION_PLAN: the F5/SP-10 row (nonce size and AEAD vector), the crypto work package that lists slot D and the value seal, and the item version row of section 6.1.
  - RISK_REGISTER R-25, which names the seal.
  - TECHNICAL_RESEARCH, the storage bullet that names the per-value cipher.

  PRD OQ-109 and RISK_REGISTER R-98 close with the ruling.

**Consequences.**

- While this is Proposed, nothing changes: no value seal and no inner slot D wrap is built before the ruling (PRD OQ-109).
- If (b) is accepted: 12 more bytes per version and one more ChaCha-sized block computation per seal and open; the vault depends on a construction without an RFC; a broken random source still breaks the seal, as it does today.
- No claim changes: SEC section 11 carries no text that depends on this choice being made.
- Revisit if the review finds a flaw in the draft's proof argument, if the crate drops or gates `XChaCha20Poly1305`, if an RFC for an extended-nonce AEAD is published, or if the K_val wrap or K_e comes to seal more than once per key.
