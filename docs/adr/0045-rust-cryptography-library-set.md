# ADR 0045: Rust cryptography library set for the core

## Status

Accepted 2026-12-09 (maintainers; PRD PD-51). Replaces CryptoKit in the core (ADR 0003 superseded by ADR 0044). The no-custom-cryptography rule (AGENTS.md section 3 rule 1) and the review gate of ADR 0042 stand. Open checks listed under Evidence must close before M1. Amended 2026-12-11 (see Amendment, passkey signing and the courier): the passkey signing algorithm is an open gap that needs its own allowlist ADR before use; the courier's TLS crates come with the client-choice ADR. Amended 2026-12-12 (see Amendment, ADR 0050 and ADR 0052 accepted): ADR 0050 and ADR 0052 accepted (PRD PD-93), keeping their pending conditions; accepted with them: the amendment of 2026-12-11 "passkey signing and the courier". Amended 2026-12-13 (see Amendment, scope of the rejection; Proposed with ADR 0057 and accepted only with it): a proposed scope reading, not a clerical one; the rejection of `aws-lc-rs` and `ring` applies to the core, the helper and the CLI, as the Decision says; the courier's TLS cryptography is admitted by ADR 0057; this set is unchanged. Amended 2026-12-22 (see Amendment, TOTP for 0.1; Proposed): admits `hmac` and `sha1` for HOTP inside TOTP in the core only (ADR 0059 item 11); SHA-1 serves no other purpose; the seed never leaves the vault (PD-109); this amendment needs the ADR 0042 review before the TOTP code is built. Amended 2026-12-22 (see Amendment, byte layout of the TOTP seed record; its content is Proposed): byte layout of the TOTP seed record for release 0.1. Amended 2026-12-22 (see Amendment, facts on `ring` and `aws-lc-rs`; Proposed with ADR 0057 and accepted only with it): a 2020 audit that covers `ring` is recorded; the rejection of `aws-lc-rs` and `ring` for the core, the helper and the CLI stands, and the set is unchanged. Amended 2026-12-22 (see Amendment, corrections to the TOTP amendment; Proposed): the hash crates need their own `zeroize` features and a stack wipe, the seed lengths deviate from the RFCs, no division on the truncated value, and the full transitive crate list; no allowlist change. Amended 2026-12-24 (see Amendment, where the SQLCipher source comes from; accepted 2026-12-24 with the ADR 0013 amendment "the SQLCipher version and its source crate"): the SQLCipher source comes from the crate `sqlcipher-src`, with CommonCrypto as its only provider; the set is unchanged. Amended 2026-12-26 (see Amendment, exact versions of the set and of all that it depends on; items 1, 2 and 5 accepted 2026-12-31 for the first group, the rest Proposed): one version and one checksum for each crate of the set and for the 127 packages that they depend on, the features that Kexat asks for, three younger versions with their reasons, the rows of `libc` and `getrandom`, which the first group settles as `libc` 0.2.191 and `getrandom` 0.4.4, what an admission covers, and conditions for every build with the set; PRD OQ-183 stays open. Amended 2026-12-27 (see Amendment, what Kexat's code may call; accepted 2026-12-31 for the parts that the amendment on admission in groups names in its item 8, the rest Proposed): in 0.1 only `kexat-crypto`, `kexat-sys`, `kexat-backup` and the program `kexat` may name a package of the set, one function for each use; the list of items they may use, what the check of the build at M1 has to show, and seven rules for calls of `cpufeatures`, `subtle`, `zeroize`, `libc` and `rusqlite` that nothing else catches; no version and no allowlist entry changes, and the wider use of `zeroize`, an allowlist change for the maintainers to accept, is accepted 2026-12-31 for the accepted rows and stays proposed for the other rows. Amended 2026-12-27 (see the note on base32 text in the amendment on the TOTP seed record; Proposed): how an `otpauth` address is read. Amended 2026-12-30 (see Amendment, the AEAD of the value seal; accepted 2026-12-30, PRD PD-180): XChaCha20-Poly1305 with 24-byte nonces for the value seal, the K_val wrap and the inner slot D wrap; no package, version or feature changes. Amended 2026-12-30 (see Amendment, the clock range of a TOTP code; Proposed): every time from 1970 on that fits a u64 gives a code, and every other clock reading is refused with `clock_error`. Amended 2026-12-30 (see Amendment, the `libc` calls of the secret buffer; accepted 2026-12-30, in force since 2026-12-31): the eleven items of `libc` that `kexat-sys` may use for locked memory and against core dumps; no version, no feature and no allowlist entry changes. Amended 2026-12-30 (see Amendment, admission in groups; accepted 2026-12-31): the set is admitted in groups instead of all 140 packages at once; the first group holds the 23 packages that the vault needs, with `libc` 0.2.191 and with `hmac` for `hkdf` and the anchor MAC, which no longer waits for the TOTP amendments; `age`, `hpke`, `x25519-dalek`, `p256`, `ed25519-dalek` and `sha1` wait for later groups. Amended 2026-12-31 (see Amendment, limits of the secret buffer in plainer words; accepted 2026-12-31): six statements of the amendment on the `libc` calls are made more exact; no call is added. Amended 2026-12-31 (see Amendment, corrections before the secret buffer; accepted 2026-12-31): it says which notes on the calls are accepted, when a wipe does not run and that the Swift app needs its own rule on core dumps; no call, version or feature changes. Amended 2026-12-31 (see Amendment, a crate for tests only; accepted 2026-12-31): until `kexat-crypto` exists, the crate `kexat-known-answers` may name seven packages of the first group as dev-dependencies, to compare them with known answers; and it says how `Cargo.lock` is compared with the list of a group. Amended 2026-12-31 (see Amendment, what the known-answer test changes and puts together; accepted 2026-12-31): it says that the test changes the format byte in the associated data too, which refusals belong to the test, and what the test may put together; no package, feature or version changes. Amended 2026-12-30 (see Amendment, the `libc` items for opening a private file; accepted 2026-12-31 by the CTO session, PRD PD-112, PD-144): three more items of `libc` for `kexat-sys`; no version, no feature and no allowlist entry changes. Amended 2026-12-31 (see Amendment, three corrections to what the known-answer test may do; Proposed): the list of what the test may put together is the exception to the ban, nine published cases fail before the cipher, and the check of the HChaCha20 vector may flip one bit of the subkey; no package, feature or version changes. Amended 2026-12-31 (see Amendment, the `libc` items for the user id of a peer and for the clock; accepted by the CTO session, PRD PD-112, PD-144): `getpeereid` and `clock_gettime` for `kexat-sys`; no version, no feature and no allowlist entry changes. Amended 2026-12-31 (see Amendment, the item check and Kexat 0.0.1; accepted by the maintainers, PRD PD-186): merges of code for 0.0.1 do not wait for the check, its publication does. Amended 2026-12-31 (see Amendment, three uses that the item check found, and the size of the stack wipe; accepted by the CTO session, PRD PD-112, PD-144): `tv_sec` and `tv_nsec` for the clock, a row for the read of an access control list with `ENOENT`, `SQLITE_OK` for the start of SQLite, and 16,384 bytes for the stack wipe of `kexat-crypto`; no version, no feature and no allowlist entry changes. Amended 2027-01-01 (see Amendment, the known-answer test lives in `kexat-crypto` from the start; accepted by the maintainers): the crate `kexat-known-answers` is never made, and its test belongs to `kexat-crypto`; no package, feature or version changes. Amended 2027-01-01 (see Amendment, core dumps, and how `kexat` starts `kexatd`; Proposed until the CTO session's approval comment, PRD PD-112): `kexatd` ends when it cannot turn core dumps off, and `kexat` starts it without `fork`. Amended 2027-01-01 (see Amendment, the input of a password in `kexat`; points 1 to 5 and 7 Proposed until the CTO session's approval comment, PRD PD-112; the function of point 4 and all of point 6 allowed by the maintainers' decision of 2027-01-01, recorded on ticket #733): core dumps are off and `kexatd` is reached before the first byte of a password is read, the call for hidden input with its limits, the plain comparison of two typed entries, and the comparison of a saved name and username with `subtle`. Amended 2027-01-01 (see Amendment, Argon2id for the master password; the use of the package once it has been read accepted 2027-01-01 by the maintainers' decision of that day, recorded on ticket #744, the rest Proposed until the CTO session's approval comment, PRD PD-112): `argon2`, `blake2` and `base64ct` for the key file of 0.0.x, the calls that Kexat's code may make, the unlocked working memory, and the input of the master password in setup, add and list. Amended 2027-01-02 (see Amendment, the master password and the search of `kexat get`; Proposed until the CTO session's approval comment, PRD PD-112): the hidden input and the rule on core dumps hold for `kexat get` too, and so does the comparison of a saved name and username with `subtle`. Amended 2027-01-02 (see Amendment, the tool of the item check and its limits; Proposed until the CTO session's approval comment, PRD PD-112): it names the tool that finds each use of a listed package and what it does not see; no row of the list changes. Amended 2027-01-02 (see Amendment, uses that the item check found in 0.0.1; Proposed in the same way): steps with the working memory of Argon2id, one wipe, the owner of the home folder and the handling of results join the rows. Amended 2027-01-02 (see Amendment, the record of the compiler commands and the vectors in the release profile; Proposed in the same way): where the record lives, what it blocks, and `--print link-args`.

## Date

2026-12-09

## Context and problem

ADR 0044 moves the core, the parser helper and the CLI to Rust. The design's cryptography (ADR 0008, 0011, 0013, 0015, 0016) was specified with CryptoKit and the Security framework in the core. The core now needs Rust implementations of the same standard constructions, chosen from vetted crates, without inventing any primitive, mode, KDF, padding or MAC construction, and with the least build-time C.

## Requirements and constraints

- AGENTS.md section 3 rules 1 and 5; ADR 0044 dependency rule (pinned, reason, second reviewer, licence check, `cargo-deny`, `cargo-vet`, audited `build.rs` and proc macros).
- Constructions already fixed by accepted ADRs: ChaCha20-Poly1305 value seal and inner slot wrap (ADR 0008, ADR 0013), HKDF-SHA256 label registry and HMAC-SHA256 tags (ADR 0016), ECDSA P-256 verification of Secure Enclave approval signatures (ADR 0011), Ed25519 verification of the update manifest (ADR 0041), age v1 with the `mlkem768x25519` recipient (ADR 0015), HPKE where the registry uses it (ADR 0016), constant-time comparison of MACs, tags and tokens.
- Secrets held in zeroising types (AGENTS.md section 7.2).
- ADR 0042: test vectors checked against independent implementations plus a recorded internal adversarial review; a blocking internal finding blocks build and release.

## Options considered

1. **RustCrypto and dalek crates plus the Rust age crate and SQLCipher through `rusqlite` (chosen).**
2. **`aws-lc-rs`:** C build at build time; FIPS is not a requirement; HPKE support UNVERIFIED. Rejected.
3. **`ring`:** no published audit found; no HPKE. Rejected.
4. **Apple CryptoKit or Security framework through FFI from the Rust core:** adds unsafe FFI sites in the core for every primitive and is macOS-only. Rejected for the core; the Swift app keeps using Apple frameworks for its own Secure Enclave work.

## Trade-off analysis

The chosen set is pure Rust except SQLCipher, so the only C compiled at build time is the SQLCipher amalgamation bundled with `rusqlite`. It covers every construction the core needs except the gaps listed under Consequences. The cost is that several crates have no audit we have verified, and `p256` has no audit at all as far as we know; it is used only to verify signatures over public data, where a bug can cause a wrong accept or reject but cannot leak a secret key. That residual is stated, and the ADR 0042 vectors check it against independent implementations.

## Security and operational implications

| Use | Crate | Notes |
|---|---|---|
| AEAD (value seal, inner slot D wrap) | `chacha20poly1305` | ChaCha20-Poly1305, 12-byte nonces as ADR 0013 |
| KDF and MAC (label registry, name tags, manifest and anchor MACs) | `hkdf` with `sha2`; `hmac` pending confirmation | HKDF-SHA256. HMAC-SHA256 needs the RustCrypto `hmac` crate (whether `hkdf` already depends on it is UNVERIFIED); adding `hmac` as its own allowlist entry is pending confirmation at M0 |
| HPKE | `hpke` (rozbb), default features off; `x25519`, `chacha`, `getrandom` | Base mode `DHKEM(X25519, HKDF-SHA256)`, `HKDF-SHA256`, `ChaCha20-Poly1305` only |
| X25519 | `x25519-dalek` | Used by HPKE and age |
| Ed25519 | `ed25519-dalek`, verification with `verify_strict` | Update manifest (ADR 0041); owner-generated SSH Ed25519 keys (ADR 0022) |
| ECDSA P-256 verify | `p256` (verify only) | Approval signatures from the Secure Enclave key (ADR 0011); public data only; unaudited |
| Constant-time compare | `subtle` | MACs, tags, tokens; never `==` on secret bytes |
| Secret wiping | `zeroize` | Inside the one secret buffer type (AGENTS.md section 7.2) |
| Randomness | `getrandom` | OS CSPRNG only |
| Backups | `age` crate | Cross-checked against the pinned Go reference binary in tests (ADR 0015 amendment) |
| Database encryption | `rusqlite` with `bundled-sqlcipher` | SQLCipher; the only C at build time (ADR 0013 amendment) |

- Every derivation still uses a registered HKDF label (ADR 0016). No crate is used outside the constructions above.
- Every audit claim about these crates is UNVERIFIED unless a primary source is fetched and cited with a date. For example, the NCC Group audit of `chacha20poly1305` (2020) is UNVERIFIED here.
- Each crate is an allowlist entry under ADR 0044, with its transitive tree audited by `cargo-vet`.

## Evidence

- `age` crate 0.13.0, released 2026-12-01, adds native post-quantum recipient types `age::pq` (changelog https://raw.githubusercontent.com/str4d/rage/main/age/CHANGELOG.md , fetched 2026-12-09). The source on the main branch defines the stanza tag `mlkem768x25519` and builds it on `hpke::kem::XWingRejectNonContrib` (https://raw.githubusercontent.com/str4d/rage/main/age/src/native/pq.rs , fetched 2026-12-09). VERIFIED (source, 2026-12-09) that the crate names this stanza; interoperability with the Go reference binary is UNVERIFIED until the cross-check test passes.
- `rusqlite` `bundled-sqlcipher`: see ADR 0013 amendment (build script read 2026-12-09).
- Audits of `chacha20poly1305`, the dalek crates and `getrandom`: UNVERIFIED.
- Open checks before M1: the build script and build-dependencies of `curve25519-dalek` (to be audited), the audit status of the dalek crates, and `getrandom` behaviour on every target.

## Decision

The core, the helper and the CLI use only this set for cryptography: `chacha20poly1305`, `hkdf` with `sha2` (with `hmac` for HMAC-SHA256 pending confirmation at M0), `hpke` with default features off and `x25519`, `chacha`, `getrandom` (the `age` crate's post-quantum recipient needs a further X-Wing feature and an ML-KEM crate, which the M0 audit must confirm before the pin, see Consequences), `x25519-dalek`, `ed25519-dalek` with `verify_strict`, `p256` for verification only, `subtle`, `zeroize`, `getrandom`, the `age` crate cross-checked against the Go reference binary in tests, and `rusqlite` with `bundled-sqlcipher`. `aws-lc-rs` and `ring` are rejected. Anything outside the set needs an amendment to this ADR, under the ADR 0042 review gate.

## Consequences and accepted compromises

- `p256` is unaudited and verify-only. A wrong accept would let a forged approval pass; it is covered by vectors from independent implementations and the internal review (ADR 0042).
- The `age` crate's post-quantum recipient uses an X-Wing KEM from the `hpke` crate, which needs an HPKE feature beyond `x25519`, `chacha`, `getrandom` and an ML-KEM implementation in the tree. The exact features and the ML-KEM crate are part of the `cargo-vet` audit at M0.
- **Not covered by this set (open, each needs an amendment or a new ADR at M0):**
  - The outer seal of slot D to the app's Secure Enclave P-256 unlock key (ADR 0008, ADR 0009): ECIES cofactor X9.63 SHA-256 AES-GCM, or the HPKE `P256_SHA256_AES_GCM_256` fallback, needs P-256 key agreement and AES-GCM, which this set does not include. Assembling ECDH, a KDF and an AEAD by hand is custom cryptography and is not allowed.
  - Agent-usable ECDSA P-256, P-384 and P-521 SSH signing (ADR 0022), and verification of `session-bind` signatures by ECDSA P-384, P-521 or RSA host keys.
  - Bitwarden encrypted export decryption in the helper (key derivation and decryption crates).
- The no-custom-cryptography rule and the ADR 0042 gate are unchanged.

## Revisit conditions

- An audit of a crate in the set finds a blocking issue, or the crate becomes unmaintained.
- The `age` crate and the Go reference binary disagree on any test vector.
- One of the gaps above is closed: amend this ADR with the chosen crate.
- A platform enters scope where `getrandom` or SQLCipher's crypto provider behaves differently.

## Amendment (2026-12-11): passkey signing and the courier

- **Passkey signing gap (open).** ADR 0052 (proposed 2026-12-11) puts passkeys in the first release with the vault holding the key and signing. This set carries `p256` for verification of public data only and no ECDSA signing library; `ed25519-dalek` signs Ed25519. Which algorithms relying parties accept is UNVERIFIED. The gap joins the list under Consequences: before any passkey signing is built, an ADR amends this allowlist for the signing algorithm the passkey work needs, with test vectors from independent implementations and the internal review of ADR 0042. No custom construction.
- **Generated passwords.** Signup passwords (ADR 0052 (e)) are drawn from `getrandom`, already in the set; no new crate.
- **The courier.** The TLS and HTTP client chosen at M0 brings its own cryptography under its own ADR and is linked into the courier only (ADR 0050); this set for the core is unchanged, and the core links no TLS stack.

## Amendment (2026-12-12): ADR 0050 and ADR 0052 accepted

- On 2026-12-12 the maintainers accepted ADR 0050 and ADR 0052 (PRD PD-93), each keeping its pending conditions (its spikes, or design-only status, or open questions). Accepted with them, as tied to them: the amendment of 2026-12-11 "passkey signing and the courier" above; nothing in it that depends on a spike is claimed until it passes. Every other amendment above keeps its own status.

## Amendment (2026-12-13): scope of the rejection (ADR 0057)

The content of this amendment is Proposed with ADR 0057 and is accepted only with it. It changes no text above. It proposes, for maintainers to accept with ADR 0057, how two passages read together; because that reading decides whether the rejection of `aws-lc-rs` and `ring` reaches the courier, it is a proposed scope change, not a clarification.

- **The two passages.** The Decision reads: "The core, the helper and the CLI use only this set for cryptography: ... `aws-lc-rs` and `ring` are rejected. Anything outside the set needs an amendment to this ADR, under the ADR 0042 review gate." The amendment of 2026-12-11 reads: "The TLS and HTTP client chosen at M0 brings its own cryptography under its own ADR and is linked into the courier only (ADR 0050); this set for the core is unchanged, and the core links no TLS stack."
- **Reading.** The rejection of `aws-lc-rs` and `ring` applies to the core, the helper and the CLI. The courier's TLS cryptography is admitted by ADR 0057, under the dependency rule of ADR 0044 and the review gate of ADR 0042, and is linked into the courier only. Texts that state the rejection without that scope (SA 4.9.2, risk R-59, the ADR 0020 amendment of 2026-12-09) are read this way and corrected with ADR 0057.
- **Build-time C.** If maintainers choose a C provider for the courier under ADR 0057, the statement above that the only C compiled at build time is the SQLCipher amalgamation holds for the core's binaries, not for the workspace build that also builds the courier; ADR 0057 states the build-time controls for that provider.
- **Unchanged.** This set, its scope and every rule above. PRD PD-51 and NFR-13 scope the set to the core and do not change.

## Amendment (2026-12-22): TOTP for 0.1 (ADR 0059 item 11)

**Status of this amendment: Proposed.** It changes no decision text above; the Status section records it. Maintainers accept or reject it; the ADR 0042 internal cryptography review of it is recorded before it is accepted, and a blocking finding blocks it. No TOTP code is written before it is accepted (ADR 0059 item 11, PRD OQ-123, PD-109).

**Context.** ADR 0059 item 11 puts TOTP (time-based one-time codes, the six- or eight-digit codes of an authenticator app) in 0.1: the seed stays in the vault and an agent receives only the current code. TOTP (RFC 6238) is HOTP (RFC 4226) with a counter taken from the time: HOTP takes an HMAC of an 8-byte counter under the seed and cuts the result down to a few decimal digits. RFC 6238 names HMAC-SHA-1 as the base and allows HMAC-SHA-256 and HMAC-SHA-512. The set above names `hkdf` with `sha2` and lists `hmac` as pending confirmation; it has no SHA-1. ADR 0059 item 11 asks this amendment to confirm `hmac` as its own entry, to add `sha1`, to name HOTP and TOTP as constructions, and to check them against the RFC 6238 Appendix B vectors and an independent implementation.

**Requirements.** No custom cryptography (AGENTS.md section 3 rule 1): HOTP and TOTP are used exactly as RFC 4226 and RFC 6238 define them, over the crate's HMAC, with no change to the HMAC, the counter encoding or the truncation. The dependency rule of ADR 0044 for each crate. The code is computed in the core only (AGENTS.md section 3 rule 9). The seed never leaves the vault after it is saved, through `reveal` or any other path (PD-109). Fail closed on every parameter outside the accepted set (AGENTS.md section 3 rule 8). The wall time comes only from the named wall-time method of the clock interface, with no caller time or counter (ADR 0059, Consequences, M2).

**Options considered.**

1. **`hmac` and `sha1` from RustCrypto, with `sha2` already in the set (chosen).** One new crate, `sha1`, from the same project, release line and `digest` 0.11 traits as `sha2` and `hkdf`; `hmac` is already in the tree because `hkdf` 0.13.0 depends on it (Evidence).
2. **An all-in-one TOTP crate** (a crate that parses `otpauth` URIs and computes codes). Rejected: it brings URI and base32 parsing into the core, which ADR 0059 item 12 places in the `kexat` process, plus a new author and tree to audit, for a construction of about thirty lines over `hmac`.
3. **SHA-1 from another source** (`aws-lc-rs`, `ring`, or Apple CommonCrypto through FFI). Rejected: `aws-lc-rs` and `ring` are rejected for the core above, and FFI adds an `unsafe` site that needs its own ADR (AGENTS.md section 7.1).
4. **No SHA-1, only HMAC-SHA-256 and HMAC-SHA-512.** Rejected: SHA-1 is the RFC 6238 base and the default that `otpauth` URIs assume when no algorithm is given; without it most saved seeds would give no code (that most issuers use SHA-1 is UNVERIFIED).

**Trade-off analysis.** Option 1 adds one small `no_std` crate with no build script and no proc macro, and keeps every part of the construction inside the set. Its cost is a hash that is broken for collisions. HOTP does not rely on collision resistance: RFC 4226 Appendix A.5 analyses it on the assumption that HMAC-SHA-1 is a pseudorandom function, and Appendix B.2 notes that HMAC was designed so that collisions in SHA-1 do not give forgeries against HMAC (VERIFIED, Evidence); that no later attack breaks HMAC-SHA-1 as a pseudorandom function is UNVERIFIED, and the ADR 0042 review checks it. The parameter set trades reach for a smaller surface: SHA-256 and SHA-512 cost no new crate and have RFC vectors, so they are accepted; values outside the list below are refused, so a seed with an odd parameter gives no code rather than a wrong one.

**Decision.**

1. **Crates.** `hmac` is confirmed as its own allowlist entry (it closes the pending confirmation above). `sha1` is added, with default features off (no `alloc`, no `oid`) and the `zeroize` feature on; `hmac` is used with the `zeroize` feature on. Both are pinned at M1 by version and checksum in `Cargo.lock`, each with the reason, second reviewer and licence check of ADR 0044; their transitive crates are audited by `cargo-vet`. `sha1` is linked into the core only, never into the helper, the CLI, the courier or the bridge host. The `sha1` build uses its portable software backend (`--cfg sha1_backend="soft"`), set with the M1 workspace, so the hardware backends and their `unsafe` code are not compiled; speed does not matter for one HMAC per code.
2. **Constructions.** HOTP as RFC 4226 section 5.3 defines it (HMAC over the 8-byte big-endian counter, dynamic truncation, the result modulo 10 to the power of the digit count, left-padded with zeros), used only as the inner step of TOTP. The truncation offset is the low 4 bits of the last byte of the HMAC output, whatever its length, as the RFC 6238 Appendix A reference code applies it to HMAC-SHA-256 and HMAC-SHA-512; RFC 4226 section 5.3 states the same rule for the 20-byte HMAC-SHA-1 output (byte 19). TOTP as RFC 6238 section 4 defines it, with T0 = 0 and the counter T = floor(unix time / period) computed with checked arithmetic as a 64-bit value, so it stays correct beyond 2038 (RFC 6238 section 4). HOTP with a stored counter (`otpauth://hotp`) is not offered in 0.1.
3. **SHA-1 for TOTP only.** SHA-1 is used only as the hash inside HMAC-SHA-1 for HOTP and TOTP. It is never used for any other purpose: not for a fingerprint, an identifier, a name tag, an integrity check, a key derivation, a signature or a comparison. Any other use is a change to this ADR.
4. **Accepted parameters for 0.1.** Algorithm: HMAC-SHA-1, HMAC-SHA-256 or HMAC-SHA-512. Digits: 6, 7 or 8 (RFC 4226 section 5.3 and Appendix E.1). Period: 30 or 60 seconds. Seed: 10 to 64 bytes after base32 decoding (80 to 512 bits). The core's socket decoder requires all three parameters explicitly and refuses any other value with a typed error; defaults for a URI that omits a parameter (SHA-1, 6 digits, 30 seconds) are applied where the URI is parsed, in the `kexat` process (ADR 0059 item 12), never in the core. The seed floor is below the 128 bits that RFC 4226 section 4 requires of a shared secret: the issuing site chooses the seed, and refusing a shorter one would leave the agent without a code while protecting nothing; seeds under 80 bits are refused.
5. **Where the code is computed.** In the core only, from the core's own wall clock through the named wall-time method of the clock interface; the call takes no caller time, counter or step offset and returns only the code of the current time step. A clock read before the Unix epoch or out of range gives a typed refusal, never a code. Each code costs one bucket token (ADR 0059, Consequences, M2).
6. **The seed never leaves the vault.** After the agent saves it at 2FA setup, the seed is never returned: `reveal` shows the current code, never the seed, to an agent or to the owner (PD-109), and no hand-over, export or reply carries it. Backups carry it sealed, as every value (ADR 0015).
7. **Storage.** The seed and its three parameters are stored in the record's authenticator seed field (ADR 0051), sealed under the existing value seal (ChaCha20-Poly1305 under K_val with its AAD, ADR 0013, ADR 0045). This amendment adds no key, no HKDF label (ADR 0016), no AAD and no new storage layout.
8. **Secret handling.** The seed and the code are held only in the secret buffer type (AGENTS.md section 7.2); the HMAC state is wiped on drop through the `zeroize` feature. Neither the seed nor the code is logged, put in an error, or formatted (SEC 10). The dynamic truncation reads its four bytes with a constant-time selection over every possible offset using `subtle`, so the read does not depend on the secret-derived offset; every read is bounds-checked and no step can panic. The vault never verifies a code; if a later change compares codes, it compares them with `subtle` (SEC 5.5).
9. **Tests and review gate.** Before TOTP code merges: the RFC 4226 Appendix D HOTP values, the RFC 6238 Appendix B TOTP values for all three algorithms, the RFC 2202 HMAC-SHA-1 values, and further vectors (each digit count, both periods, seed lengths 10 and 64 bytes, a time after 2038, times on a step boundary) produced by an independent implementation, with that implementation and its version named in the vector file under `Vectors/`; refusal cases for every out-of-set parameter; the ADR 0042 internal review recorded with no blocking finding.

**Security and operational implications.** The core gains one crate and one construction. No guard changes, and no claim changes: SEC 11.3 already carries the conditional TOTP claim and its stated limits, and this amendment is the ADR 0045 amendment that claim's condition names. The seed stays a sealed value like a password; what an agent can do with a code (log in for one time step) is the stated limit of ADR 0059 item 11 and SEC 11.3, not changed here.

**Evidence.**

- RFC 6238 (May 2011): HMAC-SHA-1 base, HMAC-SHA-256 and HMAC-SHA-512 allowed (section 1.2), default period 30 seconds and T0 = 0 (section 4.1), a time value T larger than 32 bits required beyond 2038 (section 4.2), Appendix B vectors for SHA-1, SHA-256 and SHA-512 with 8 digits, and Appendix A reference code that takes the truncation offset from the last byte of the HMAC output for every algorithm. VERIFIED (https://www.rfc-editor.org/rfc/rfc6238.txt , fetched 2026-12-22).
- RFC 6238 Appendix B: the text names the 20-byte seed "12345678901234567890" for every mode, but the SHA-256 and SHA-512 values in its table match that seed repeated to 32 and 64 bytes, as its reference code sets them, and not the 20-byte seed. VERIFIED by recomputing the times 59 and 1111111109 with Python's standard `hmac` and `hashlib` (2026-12-22). The vector file states this.
- RFC 4226 (December 2005): a shared secret of at least 128 bits, 160 recommended (section 4); 6 digits at least, 7 and 8 possible (section 5.3); dynamic truncation and modulo (section 5.3); the security analysis of Appendix A.5 assumes HMAC-SHA-1 is a pseudorandom function, and Appendix B.2 states that HMAC was designed so that SHA-1 collisions do not yield forgeries against HMAC. VERIFIED (https://www.rfc-editor.org/rfc/rfc4226.txt , fetched 2026-12-22).
- `sha1` 0.11.0 (RustCrypto, repository `RustCrypto/hashes`), the latest stable release, published 2026-03-27, licence MIT OR Apache-2.0, minimum Rust 1.85, not yanked; dependencies `cfg-if`, `cpufeatures` 0.3, `digest` 0.11; features `alloc` and `oid` (default) and `zeroize`; no `build.rs` and no proc macro; `#![no_std]`; `unsafe` appears only in the hardware backends and their dispatch (9 occurrences in 4 files of `src/`); a `sha1_backend = "soft"` cfg selects the portable backend. VERIFIED (crates.io API and the published crate file, 2026-12-22).
- `hmac` 0.13.0 (RustCrypto, repository `RustCrypto/MACs`), the latest stable release, published 2026-03-29, licence MIT OR Apache-2.0, minimum Rust 1.85, not yanked; one dependency, `digest` 0.11.2 with its `mac` feature; a `zeroize` feature; no `build.rs`, no proc macro, no `unsafe` in `src/`. VERIFIED (crates.io API and the published crate file, 2026-12-22).
- `hkdf` 0.13.0 depends on `hmac` 0.13, so `hmac` is already in the core's tree; this closes the UNVERIFIED point above. VERIFIED (crates.io API, 2026-12-22).
- `digest` 0.11.2 implements its `mac` feature over `ctutils` (RustCrypto `utils`), and `cpufeatures` 0.3 uses `libc` on Apple aarch64; both are transitive crates for the `cargo-vet` audit. VERIFIED (crates.io API, 2026-12-22).
- Audits of `sha1` and `hmac`: UNVERIFIED (none fetched). That the portable SHA-1 and SHA-2 code and `hmac` run in constant time for a given input length: UNVERIFIED; the ADR 0042 review checks it. That the `zeroize` feature wipes the HMAC key state on drop: UNVERIFIED; the ADR 0042 review checks it. That most issuers use SHA-1, 6 digits and 30 seconds, and that some issue 80-bit seeds: UNVERIFIED.

**Consequences and accepted compromises.**

- The set grows by `sha1`, a hash that is broken for collisions, used only inside HMAC for TOTP. At M1 a lint (`disallowed-types` in `clippy.toml`, a harness path) is proposed that refuses `sha1` types outside the one TOTP module.
- Seeds from 80 to 127 bits are accepted although RFC 4226 asks for 128; the strength of the seed is the issuing site's choice.
- Parameters outside the accepted set give no code; such a seed can still be saved by the owner elsewhere, but not used through Kexat in 0.1.
- The gaps listed under Consequences above stay open; this amendment closes only the pending `hmac` confirmation.

**Revisit conditions.** A practical attack on HMAC-SHA-1 as a pseudorandom function; an audit finding in `sha1` or `hmac`; a request for HOTP with a stored counter, another period or digit count, or another algorithm; a seed issuer below 80 bits that the owner needs.

## Amendment (2026-12-22): byte layout of the TOTP seed record for release 0.1 (Proposed)

**Status of this amendment: Proposed.** Maintainers accept or reject it, after the ADR 0042 internal cryptography review of it is recorded with no blocking finding. It depends on the amendment of 2026-12-22 "TOTP for 0.1" above (the TOTP amendment below), also Proposed, and is not accepted before it. It changes no text above. The choices that wait for a ruling are PRD OQ-133 (h) and OQ-142 (b) and (c).

**Context.** Item 7 of the TOTP amendment stores the seed and its three parameters in the record's authenticator seed field (ADR 0051) under the existing value seal, and gives no bytes for them. ADR 0051 names the field and gives no encoding either. The ADR 0016 amendment of 2026-12-13 (Proposed) does not cover it: an AEAD plaintext is not a covered input (its rule 1), so its rule 15 does not list this field. Two builds could therefore store the same seed in different bytes. This amendment fixes the bytes and nothing else.

**Scope.** Release 0.1 (ADR 0059 item 11). The accepted algorithms, digit counts, periods and seed lengths are those of item 4 of the TOTP amendment, unchanged. HOTP with a stored counter is not offered in 0.1, so the record has no counter field. A later release that needs another field or value takes a new record version.

**Decision.**

1. **The record.** Construction: none of its own. It is plaintext inside the value seal of ADR 0013 (ChaCha20-Poly1305 under K_val), with the same associated data as every other payload (ADR 0013, amendment of 2026-12-22 on the byte layout of the value seal, Proposed). It adds no key, no label and no associated data. The byte order, the integer widths and the length prefix follow rules 5, 6 and 7 of the ADR 0016 amendment of 2026-12-13, by choice, so that Kexat has one way to write a number.

    | # | Field | Encoding (rule n) | Width or cap | Allowed values |
    |---|---|---|---|---|
    | 1 | Record version | u8 format version (rule 6) | 1 byte | 1 |
    | 2 | Algorithm | u8 closed enumeration (rule 6) | 1 byte | 1 = HMAC-SHA-1, 2 = HMAC-SHA-256, 3 = HMAC-SHA-512 |
    | 3 | Digits | u8 closed enumeration whose value is the digit count (rule 6; proposed choice, below) | 1 byte | 6, 7, 8 |
    | 4 | Period, in seconds | u64 big-endian duration (rules 5 and 6) | 8 bytes | 30, 60 |
    | 5 | Seed | u32 big-endian byte count, then the raw seed bytes after base32 decoding (rule 7) | 4 bytes, then 10 to 64 bytes | Any bytes |

    The record is 15 bytes plus the seed: 25 to 79 bytes.

    - **Proposed choices.** The field order, the algorithm numbers and the digit width are fixed by no other record. The algorithm value 0 is not assigned, so a zeroed byte is not a valid algorithm. The digit count is a u8 because it is one of a closed set of three values, not an open count.
    - **Every parameter is present.** The record always states all three parameters, as item 4 of the TOTP amendment requires of the socket decoder. There is no "default" marker.
    - **What is not stored.** The base32 text, the `otpauth` URI, and the issuer and account name that a URI can carry are not in the record. ADR 0051 names the seed, "`totp_uri` parsed in the helper as data"; in 0.1 the URI is parsed in the `kexat` process instead (ADR 0059 item 12), and only the parsed seed and its three parameters are stored (item 7 of the TOTP amendment).

2. **Encoding.** The core builds the record from the seed and the three explicit parameters of the socket frame (ADR 0059 item 12). It checks every value against the table first and refuses a value outside it with a typed error, so no invalid record is sealed. One set of values has exactly one encoding.

3. **Decoding: reject, do not repair.** The core decodes the record after the value seal has verified. It is given the exact bytes of the authenticator seed field and refuses, with a typed error and no code computed: a record version other than 1; an algorithm, digit count or period outside the table; a seed length under 10 or over 64, checked before any seed byte is read; a record under 15 bytes, checked before any field is read; fewer seed bytes than the length states; and any byte after the seed. It applies no default, rounds nothing and tries no other version. The error never carries a byte of the record. The record and the seed stay in the secret buffer type (item 8 of the TOTP amendment).

4. **Place in the payload.** A website login's payload can also hold a password, a username, notes and custom fields (ADR 0051). How those fields are joined is not recorded and is left to an amendment of ADR 0051 (ADR 0013, amendment of 2026-12-22, item 5). Whatever form it takes, it hands this record over as one delimited byte string. That amendment also states how a login with no seed is written. An empty byte string never stands for it: this record is at least 25 bytes, and its decoder refuses an empty one (item 3).

5. **The HMAC input, restated.** The HMAC key is the raw seed bytes of field 5, without the length prefix. The HMAC message is the time step T as exactly 8 bytes, most significant byte first, with T = floor(unix time / period) and T0 = 0 (items 2 and 5 of the TOTP amendment). RFC 4226 and RFC 6238 define this input, not Kexat, so it carries no label (ADR 0016 amendment of 2026-12-13, rule 1).

6. **Base32 text to seed bytes (proposed choice).** The base32 text of a seed, alone or as the `secret` of an `otpauth` URI, is decoded in the `kexat` process (ADR 0059 item 12), never in the core. The alphabet is that of RFC 4648 section 6, and an ASCII lowercase letter equals its uppercase letter. A base32 text over 256 bytes is refused first (proposed). Every space (U+0020) is then removed, because it only groups the text for display. Padding is either absent or exactly the padding of RFC 4648 section 6. Everything else is refused with a typed error that carries no byte of the text: any other character, a hyphen, a tab, `0`, `1` and `8` included (none is read as `O`, `I`, `L` or `B`); a final group of 1, 3 or 6 symbols; a final group whose unused bits are not all zero; and a result under 10 or over 64 bytes. So 16 to 103 symbols without padding are accepted, and one accepted text gives exactly one seed.

   Note (2026-12-27, Proposed), how an `otpauth` address is read before this step. How issuers write these addresses in practice is UNVERIFIED.
   - An address over 4,096 bytes is refused first. It must be `otpauth://totp/`, then a label, then `?` and the parameters. The label may be empty; it is neither decoded nor checked. The scheme and `totp` are compared without regard to ASCII letter case. `hotp`, a fragment (`#`) and an address without parameters are refused.
   - The part after the first `?` is split at each `&`, and each piece at its first `=`. An empty piece is skipped, and a piece without `=` is a name with an empty value. Only then is percent-encoding decoded, exactly once, in the name and in the value. A percent sign without two hexadecimal digits, and a result that is not valid UTF-8, are refused. A `+` stays a `+` and is never read as a space, so base32 text with a `+` is refused.
   - `secret` must be present exactly once. `algorithm`, `digits` and `period` may each be absent (the defaults of item 4 of the TOTP amendment above apply) or present once. Every other name may be present once; it is passed over, and its value is not kept. A name that is present twice is refused, whichever name it is and also with the same value. Names are compared after decoding and without regard to ASCII letter case, so `Digits=8` is read and not passed over, and `secret` and `Secret` together are refused.
   - `algorithm` is `SHA1`, `SHA256` or `SHA512`, compared without regard to ASCII letter case. `digits` is `6`, `7` or `8`, and `period` is `30` or `60`: these characters and no others, so `06` and an empty value are refused.
   - The cap of 256 bytes on the base32 text counts after percent-decoding.
   - Every refusal is a typed error that carries no byte of the address. In an import, a seed that is refused for any of these reasons is left out and the login is imported without it, as the ADR 0059 import rules say for a seed outside the 0.1 set.
   - Vectors for this step. Accepted, one each: `Digits=8`; capitals in the scheme, and the value `sha1`; a trailing `&`; a piece without `=` and an unknown name, both passed over; an empty label; no `algorithm`, `digits` and `period` (the defaults); an address of 4,096 bytes; 103 symbols and 153 spaces, which are 256 bytes after percent-decoding, with each space written as `%20`; exact padding written as `%3D`; `%26` in the value of an unknown name, which does not split it. Refused, one each: `secret` together with `Secret`; `secret` together with `%73ecret`; each of the four parameters given twice; an unknown name given twice, also in another letter case; a `+` in the secret; an address of 4,097 bytes; another scheme; `hotp` and another type; `otpauth://totp?secret=` without the slash; a fragment; no parameters; no `secret`; an unknown and an empty `algorithm`; `digits` of `5`, `06` and empty; `period` of `29`, `030` and empty; a percent sign with one and with no hexadecimal digit; a result that is not valid UTF-8; `%2541` in the secret, which decodes once to `%41`; base32 text of 257 bytes, made of 103 symbols and 154 spaces, which only the cap can refuse.

**Evidence.**

- RFC 4226 section 5.1: C is the "8-byte counter value, the moving factor"; section 5.2: HOTP(K,C) = Truncate(HMAC-SHA-1(K,C)), and "The Key (K), the Counter (C), and Data values are hashed high-order byte first." VERIFIED (https://www.rfc-editor.org/rfc/rfc4226.txt , fetched 2026-12-22).
- RFC 6238 section 4.2: "TOTP = HOTP(K, T)" and "T = (Current Unix time - T0) / X, where the default floor function is used in the computation"; section 4.1: the default T0 is 0. VERIFIED (https://www.rfc-editor.org/rfc/rfc6238.txt , fetched 2026-12-22).
- RFC 4648 section 3.2: padding is required "unless the specification referring to this document explicitly states otherwise"; section 3.3: characters outside the alphabet are rejected unless that specification states otherwise; section 3.4: a decoder by default should not read `0` as `O` or `1` as `I` or `L`; section 3.5: a decoder may reject nonzero unused bits. So padding, spaces, look-alike characters and unused bits each need a stated rule. VERIFIED (https://www.rfc-editor.org/rfc/rfc4648.txt , fetched 2026-12-22). The Google key URI format says the padding "is not required and should be omitted". VERIFIED (https://raw.githubusercontent.com/wiki/google/google-authenticator/Key-Uri-Format.md , fetched 2026-12-22). Whether some issuer emits text with nonzero unused bits: UNVERIFIED; such a seed is refused.

**Consequences.**

- **Reading of item 7 of the TOTP amendment.** Its "no new storage layout" is read as: no new table, column, file or seal. The bytes inside the field, which it leaves unstated, are the ones above.
- **Dependents at acceptance.** The authenticator seed row of ADR 0051 (fields per type) gains a pointer to this record, by a dated Amendment of that Accepted ADR. The record version joins the format versions of IMPLEMENTATION_PLAN 6.2, and the layout is published in the format document under `docs/format/`. The ADR index entry of this ADR is updated. IMPLEMENTATION_PLAN gates TOTP code on both the TOTP amendment and this one (the row that lists the cryptography crate and the work package that builds it).
- **Vectors needed, not written here.** They wait for M1, beside the TOTP vectors of item 9 of the TOTP amendment, with throwaway seeds: one record for each algorithm, digit count and period, and seeds of 10 and 64 bytes. Refusal cases: record version 0 and 2; algorithm 0 and 4; digits 5 and 9; period 0, 31 and 2^64-1; seed length 9 and 65; a length one more and one less than the bytes present; an empty input and a record of 14 bytes. Base32 text that decodes (item 6), each to the same bytes as its plain form: lower case, mixed case, with spaces, and with exact padding; and texts of 16 and 103 symbols. Base32 text that is refused: a hyphen, a tab, `0`, `1`, `8`, a character outside ASCII, padding that is too short, too long or in the middle, final groups of 1, 3 and 6 symbols, a final group with a non-zero unused bit, results of 9 and 65 bytes, an empty text and a text of 257 bytes. Both decoders join the fuzz gate as every decoder does (AGENTS.md section 7.3).
- **What stays open.** The serialization of a payload with several fields (item 4), and the value-seal nonce rule (PRD OQ-109), which this record inherits.
- No guard changes, and no security claim is added (SEC 11 unchanged).

## Amendment (2026-12-22): facts on `ring` and `aws-lc-rs` (ADR 0057)

The content of this amendment is Proposed with ADR 0057 and is accepted only with it.

- **An audit of `ring` exists.** Option 3 says that no published audit was found. A Cure53 report of 2020 on `rustls` covers the `ring` of that time and leaves its Poly1305 assembly unchecked (ADR 0057, amendment of 2026-12-22, Evidence).
- **The rejection stands.** Option 3 also rests on `ring` having no HPKE, which is unchanged. `aws-lc-rs` and `ring` stay rejected for the core, the helper and the CLI, and the set does not change.
- **Build-time C.** The note of the amendment of 2026-12-13 applies to either provider: both compile C and pre-generated assembly in the courier's build.

## Amendment (2026-12-22): corrections to the TOTP amendment

**Status of this amendment: Proposed.** It corrects four points of the amendment "TOTP for 0.1" above, whose text stays as written; where the two differ, this section applies. It is accepted or rejected with that amendment, after the ADR 0042 internal cryptography review. It changes no allowlist entry, no accepted parameter and no claim of SEC 11.

**Context.** Three statements of the TOTP amendment say more than the sources support: that the HMAC state is wiped through the `zeroize` feature (Decision item 8), that HOTP and TOTP are used exactly as their RFCs define them (Requirements), and which transitive crates the audit covers (Evidence). The fourth point is a gap: Decision item 8 gives a constant-time rule for the truncation read only, not for the steps after it. Each was checked against the published crate files and the primary sources on 2026-12-22.

**Decision.**

1. **Wiping of the HMAC and hash state (corrects Decision items 1 and 8).** The `zeroize` feature of `hmac` alone does not wipe the key state.
   - **Features.** The `zeroize` features of `sha1`, `sha2` and `hmac` are all on. `hmac`'s feature enables only `digest/zeroize`; the chaining state of each hash is wiped on drop only under that hash's own feature, and `sha2` has it off by default.
   - **What stays.** With every feature on, `hmac` 0.13.0 still leaves a stack block that holds the key XOR the outer pad, from which the key follows directly, and the hash code leaves copies of its state and message schedule. No feature removes them. `hkdf` 0.13.0 builds its HMAC the same way and also drops the pseudorandom key (the secret every derived key comes from) and its output blocks unwiped, so plain derived key bytes can stay on the stack, not only a key XOR a pad.
   - **Wipe strategy for M1.** The whole TOTP computation runs in one function marked `#[inline(never)]` that writes the code straight into the caller's secret buffer and returns no secret value, because a returned value can land in a frame the wipe does not reach. Its caller then calls `zeroize_stack::<N>()` of `zeroize` 1.9.0 or later, a safe function, so no new `unsafe` site is needed. `N` is set above the stack depth measured in the release build. The same pattern, output buffer included, applies to each HKDF call and each direct HMAC call in the core (HMAC-SHA256 under K_auth, K_name, K_opd and K_anchor, SEC 5.1). An HMAC or HKDF that another library runs inside its own call is not covered by this item; its copies stay with F2/S-2. HMAC is not written by hand to avoid the residue: that would be custom cryptography (AGENTS.md section 3 rule 1).
   - **Residual risk.** The wipe is best effort: `#[inline(never)]` is a hint, `N` depends on the build, and a stack wipe does not clear registers. The F2/S-2 row (IMPLEMENTATION_PLAN section 2) gains, Proposed with this amendment, a search, as canaries, for the values from which, alone or together, the seed, a key, an HMAC under it or the current code follows: the plain secrets, the padded key blocks, the hash states and message schedules of the secret blocks, the inner hash output of every HMAC computation (TOTP, HKDF-Extract, HKDF-Expand and direct HMAC), the TOTP HMAC output, the truncated value `x` with its first quotient, their two products with 3435973837 and ten times that quotient in the digit rule of item 3, and the code as digit values and as text, also in the byte order in which the hash code holds its words. The row holds the full list, which comes from reading the crate source; a value it does not name, for example the working variables between the rounds of a hash block, or the values of the later steps of the digit rule, which hold only part of the code, stays a residual risk. The dump is taken right after each operation and its wipes. Exactly three kinds of hit are not counted: the one live secret buffer of a value that a later step still needs, the caller's buffer with the code included; for K_db, K_auth and K_name only, the memory of SQLCipher itself, and for K_auth and K_name also the in-memory database export or decrypted snapshot that a running backup, restore or backup check still needs (SEC 6 lists these copies); and a chance match on the truncated value, its quotient, ten times that quotient or the code, which are short (a hit on one of the two 64-bit products always counts), shown to be one by two repeats with other seeds that find no such hit. The row states the exact rule for each; a TOTP seed found in any buffer after a TOTP computation counts. Before this amendment, the row named only the canary, K_db, the recovery key and the backup identity seed. For the added values no sink is accepted in the core, so a listed value that survives fails the spike and is escalated; it is not recorded as accepted here.
2. **What follows the RFCs and what does not (corrects Requirements and Decision items 2 and 4).** The computation follows RFC 4226 sections 5.1 to 5.3 and RFC 6238 sections 1.2 and 4; for HMAC-SHA-256 and HMAC-SHA-512, taking the truncation offset from the last byte of the output comes from the RFC 6238 Appendix A reference code, since RFC 4226 section 5.3 names only byte 19 of the 20-byte output. The accepted seed lengths do not follow the RFCs in full:
   - RFC 4226 section 4 (R6) says the shared secret MUST be at least 128 bits. Kexat accepts 80 to 127 bits. This is a deviation from a MUST, kept for the reason in Decision item 4: the issuing site chooses the seed.
   - RFC 6238 section 5.1 says keys SHOULD have the length of the HMAC output. Kexat accepts 10 to 64 bytes with every algorithm.
   - The left padding with zeros comes from the reference code (RFC 4226 Appendix C, RFC 6238 Appendix A), not from RFC 4226 section 5.3.
   - **M1 action.** Tests for each algorithm accept a seed of 10 bytes and one of 64 bytes, and refuse 9 bytes and 65 bytes with the typed error.
   - **Residual risk.** A few codes with their times are enough to test guesses of a seed offline, so only the search cost protects a short seed: for a uniformly random 80-bit seed, 2^79 HMAC computations on average, about 19,000 years at an assumed 10^12 per second. A seed that is not random has less protection, and Kexat cannot detect that. The 80-bit floor and the refusal below it do not change.
3. **Reduction and digit conversion (adds to Decision item 8).** The code is derived from the 31-bit truncated value `x`, which is seed-dependent, so the steps after the truncation read need a rule too.
   - **Rule.** No division operator, remainder operator or formatting routine is applied to `x` or to a value derived from it. Each digit, last digit first, comes from `q = (y * 3435973837) >> 35` in `u64` and the digit `y - 10 * q`, with `y` starting at `x` and then set to `q`, once per digit. The digit count is public and may be branched on. The result equals `x` modulo 10 to the power of the digit count, padded with zeros, for every 31-bit `x`: 3435973837 * 10 = 2^35 + 2, and the excess 2 is below the bound 2^4 that makes the quotient exact. This is integer arithmetic for the same function, not a change to the construction.
   - **M1 check.** The release binary is disassembled and must show no `udiv`, no `sdiv`, no division helper call, and no branch or memory address that depends on `x`, on the truncation offset or on the HMAC output in the TOTP path. The check is repeated after each change of toolchain or build profile. A failure blocks the TOTP code.
   - **Residual risk.** Rust gives no constant-time guarantee, so the binary check is the evidence, not the source. The Arm architecture promises data-independent timing for the instructions used here only while the DIT (data-independent timing) bit is set, and this amendment does not set it: Apple's function for it is an FFI call, which belongs in the one reviewed FFI crate and needs its own decision. The same holds for the HMAC. A leak in the division step would show, beyond the code itself, at most the quotient of `x`, about 11.1, 7.7 or 4.5 bits for 6, 7 or 8 digits, never the seed directly; whether it can be measured in practice is UNVERIFIED.
4. **Transitive crates and backends (corrects Evidence and Decision item 1).** `sha2` is used with default features off, as `sha1` is: its defaults are `alloc` and `oid`, and `oid` adds the crate `const-oid`. The tree of `hkdf`, `hmac`, `sha1` and `sha2` with the features above and those defaults off, resolved on 2026-12-22, has 15 crates on macOS arm64 (14 on Linux x86_64, without `libc`): `hkdf` 0.13.0, `hmac` 0.13.0, `sha1` 0.11.0, `sha2` 0.11.3, `digest` 0.11.3, `block-buffer` 0.12.3, `crypto-common` 0.2.2, `hybrid-array` 0.4.16, `typenum` 1.20.1, `ctutils` 0.4.9, `cmov` 0.5.4, `cfg-if` 1.0.5, `cpufeatures` 0.3.2 (M1 pins 0.3.1, see Build scripts), `libc` 0.2.192 and `zeroize` 1.9.2. The TOTP amendment left out `block-buffer`, `crypto-common`, `hybrid-array`, `typenum` and `cmov`. Only `sha1` is new against `hkdf` with `sha2`.
   - **Vet entries for M1.** Each of the 15 crates gets a `cargo-vet` entry at its pinned version, `cmov` and `ctutils` included, since they carry the constant-time code. The list is resolved again from `Cargo.lock` at M1; versions may differ, and an unlisted crate is audited before it is admitted.
   - **Build scripts.** `libc` 0.2.192 and `cpufeatures` 0.3.2 have a `build.rs`, and both run `rustc`: the one of `libc` reads the compiler version and sets cfg flags, the one of `cpufeatures` lists target features and generates macro rules. Each build script that M1 compiles is audited (AGENTS.md section 3 rule 5). `cpufeatures` 0.3.1 has no `build.rs` and satisfies the same version requirement, so M1 pins 0.3.1 unless a crate in the lock file needs a later one.
   - **Backends.** `--cfg sha1_backend="soft"` removes the hardware code of `sha1` only; `cpufeatures` and `libc` are still compiled, and `sha2` keeps its hardware backend and that backend's `unsafe` code, which the audit of `sha2` covers.
   - **Toolchain.** `sha2` 0.11.3 needs Rust 1.88 or later, so `rust-toolchain.toml` at M1 is not below it.
   - **Residual risk.** Whether a complete chain of public `cargo-vet` audits exists for these versions is UNVERIFIED, so the project's own audit carries the weight. Whether other crates of the core add features or second versions is UNVERIFIED until the lock file exists.

**Evidence.** All fetched or run on 2026-12-22.

- Wiping: `hmac` 0.13.0 `src/block_api.rs` (`new_from_slice` keeps the plain key block, then the padded one, in the local `buf`, and `finalize_fixed_core` the inner hash output in the local `hash`; neither is wiped) and `Cargo.toml` (`zeroize = ["digest/zeroize"]`); `sha1` 0.11.0 and `sha2` 0.11.3 `src/block_api.rs` (state wiped in `Drop` under `zeroize`; `sha1` finalizes from an unwiped copy); `hkdf` 0.13.0 `src/lib.rs` (`new` drops the pseudorandom key and `expand_multi_info` its output blocks unwiped) and `Cargo.toml` (no `zeroize` feature); `sha1` and `sha2` load their input as big-endian words; `zeroize` 1.9.2 documentation of `zeroize_stack` and, for registers, of the crate. VERIFIED (published crate files). What survives in a release binary: UNVERIFIED until F2/S-2 runs.
- RFCs: RFC 2104 section 4 (the stored hash states after the pad blocks need the same protection as secret keys); RFC 4226 sections 4 and 5.1 to 5.3 and Appendix C, RFC 6238 sections 1.2, 4 and 5.1 and Appendix A; erratum 2866 of RFC 6238 (status Verified) gives the Appendix B seeds as 20, 32 and 64 bytes, as the TOTP amendment found by recomputation. VERIFIED (rfc-editor.org). The search time is arithmetic on an assumed rate.
- Division timing: the Arm register description of DIT (version 2026-09) lists MADD, MSUB, UMADDL, UBFM and LSRV and does not list UDIV or SDIV; Apple's page "Writing ARM64 code for Apple platforms" advises enabling DIT and using only instructions that support it; the LLVM AArch64 backend prefers a division instruction when it optimises for minimum size (`isIntDivCheap`); the Rust documentation of `black_box` states that no mechanism in the language gives the guarantees constant-time cryptography needs; RUSTSEC-2025-0144 (`ml-dsa`) and KyberSlash are earlier leaks of this kind. VERIFIED (each source). Whether division time depends on the data on Apple silicon: UNVERIFIED.
- Digit conversion: the bound above, plus a comparison with `%` for 6, 7 and 8 digits on 100,006 values each. VERIFIED (own computation).
- Crate tree, features, build scripts and minimum Rust versions: the crates.io index and the published crate files, checksums matched. VERIFIED.

**Consequences and accepted compromises.** M1 gains the `zeroize` feature of `sha2` with its default features off, the stack wipe for TOTP, HKDF and direct HMAC, the added F2/S-2 search, the digit rule with its binary check, and 15 vet entries. The seed-length deviations and the best-effort wipe are stated limits of TOTP in 0.1, tracked in R-115.

**Revisit conditions.** A release of `hmac` or `hkdf` that wipes its key block; a copy found by F2/S-2; a decision to set the DIT bit in the core; a change of the resolved tree.

## Amendment (2026-12-24): where the SQLCipher source comes from (ADR 0013)

The content of this amendment is Proposed with the ADR 0013 amendment of 2026-12-24 and is accepted only with it.

- **Source.** The database encryption row stays `rusqlite` with `bundled-sqlcipher`. At the pinned versions (`rusqlite` `=0.44.0`, `libsqlite3-sys` `=0.41.0`) the SQLCipher amalgamation is no longer inside `libsqlite3-sys`: it comes from the crate `sqlcipher-src` `=421.0.0`, which holds SQLCipher 4.21.0.
- **Provider.** SQLCipher uses CommonCrypto on macOS and no other provider. The package also holds the source of LibTomCrypt, which is not compiled and does not join this set.
- **Unchanged.** The set of cryptography crates, and SQLCipher as the only C compiled at build time in the core's binaries.

## Amendment (2026-12-26): exact versions of the set and of all that it depends on

**Status.**

Items 1, 2 and 5 are accepted for the 23 packages of the first group (maintainers, 2026-12-31; amendment of 2026-12-30 on admission in groups, item 2). The rest is Proposed. It admits no crate. To admit one is to enter it in `third_party/ALLOWLIST.md`, `deny.toml` and `supply-chain/`; M1 makes those entries, and each needs the maintainers (AGENTS.md section 8). Because its subject is cryptography, a cryptography decision has to be recorded for it before the merge.

**Context and problem.**

This ADR names the crates of the set, but most of them without an exact version. AGENTS.md section 3 rule 5 asks for a pinned version of each crate. The code of `F5/SP-10` and of `SA/S-21` can be written only against fixed versions. A name alone also says too little about what would be admitted: the 13 crates below bring in 127 more, and 85 of all 140 are there only because of `age`.

**Requirements and constraints.**

- One exact version and one checksum for each crate, those that come along included.
- `cpufeatures` stays at 0.3.1 (corrections to the TOTP amendment, "Build scripts"). `rusqlite` and the SQLCipher packages keep the pins of ADR 0013 and are not part of this list.
- One version of `digest` and one of `rand_core`: a type that implements a trait of one version does not satisfy that trait of a second version.
- No open security notice for code that is compiled into the product.

**Options considered.**

1. **The newest version of everything on the day of the choice.** Rejected: many of the newest versions were less than three weeks old, which leaves little time for a harmful or broken release to be noticed.
2. **The versions in the lock file of `experiments/F2-S-5`.** Rejected for the same reason: 22 of its versions of packages in this list were too young. This list takes four of them too (item 2). It also has no `sha1`.
3. **The newest stable version that the crates asking for it accept and that is at least three weeks old, with a written reason for each exception.** Chosen. The day of the choice is 2026-12-26, so the limit is 2026-12-05. Two rows that item 2 of the decision names are chosen later.

**Trade-off analysis.**

- **Three weeks.** A longer wait catches more bad releases and leaves known faults in place longer. The rule therefore gives way when a version fixes a security fault. `hpke` stays at 0.15.2: 0.15.3 (2026-12-13) fixes a panic of an export-only mode with a SHAKE key derivation, which Kexat does not use. `ml-kem` stays at 0.3.4: the later versions fix faults on processors that Kexat does not run on and in parameter sets that it does not use. `module-lattice` stays at 0.2.4 for the first of these reasons: 0.2.6 removes timing that depends on secrets on processors that Kexat does not run on. `crypto-bigint` stays at 0.7.11: the change log of 0.7.12 lists under "Security" a fix in `BoxedMontyParams::new`, which exists only with the feature `alloc`, and that feature is off in this set.
- **The translated texts of `age`.** 46 of the 85 packages that only `age` needs serve its translated message texts (`i18n-embed`, `i18n-embed-fl`, `rust-embed` and what they bring in). `age` 0.13.0 has no feature that leaves them out. A copy of `age` without them would need its own upkeep for every release of a crate that handles backup keys, which is the larger risk.

**Security and operational implications.**

- **Notices.** On 2026-12-26 two packages of the list had an open notice. `basic-toml` 0.1.10 is no longer maintained (RUSTSEC-2026-0374, no fault named); only `age` brings it in, and it runs at build time only, on one file that is part of the `age` package. `smallvec` 1.16.6 can stop the program on a hostile length in the `bincode` format (GHSA-qh3p-ghwg-hcr4); that code belongs to the feature `impl_bincode`, which is off, so it is not compiled. In this list only `age` brings `smallvec` in, but `rusqlite` (ADR 0013) needs it too. 1.16.7 closes the notice, but it was one week old.
- **Licences.** All are permissive or offer a permissive choice. `self_cell` is Apache-2.0 OR GPL-2.0-only: Kexat takes Apache-2.0. `tinystr` (Unicode-3.0) and the tables in `unicode-ident` (Unicode-3.0 beside MIT OR Apache-2.0) need their notice in the licence file of a release.
- **Toolchain.** The set needs Rust 1.88 or later, and `rusqlite` needs 1.89 (ADR 0013).
- **Size of the trust.** 109 packages end up in the product. 71 run code during a build: 68 that build scripts and macros consist of, 37 of them also part of the product, and the build scripts of `curve25519-dalek`, `getrandom` and `num-traits`. Without `age` it would be 55 packages, 12 of them with code during a build.
- **Generated source files.** Twelve packages of the list hold source files that a program outside this repository wrote and that this target compiles, two of them (`mime_guess` and `serde_core`) only in part: both `syn`, `typenum`, `unicode-ident`, `unicase`, `intl_pluralrules`, `p521`, `curve25519-dalek`, `unic-langid-impl`, `memchr`, `mime_guess` and `serde_core`. AGENTS.md section 3 rule 5 does not allow them as it stands. No accepted record says how the rule applies to files that the maker of a published package generated, so the twelve wait for a decision of the maintainers. What was checked for these files, and by what means, is written in the audit record.
- **Threats and claims.** No threat of the threat model and no claim of SEC section 11 changes. R-60 and R-61 keep their scores.

**Evidence.**

- VERIFIED (index of crates.io, read on 2026-12-26): version, publication date, features, dependencies and SHA-256 of each package. The licences are those of the `Cargo.toml` of each published package, read by script on the same day. The list was resolved from these data for `aarch64-apple-darwin`.
- VERIFIED (the published packages, whose SHA-256 equals the index, read on 2026-12-26 and 2026-12-27): the build scripts, macros and generated files, as the [audit record](../../third_party/crypto-crates/AUDIT.md) states with its limits.
- VERIFIED (OSV database, api.osv.dev, and the advisories that the source repositories publish on GitHub, 2026-12-26): the security notices for the exact version of each of the 140 packages. The three `rust-embed` packages have their repository elsewhere, so only OSV covers them. The notices for `block-buffer` and `smallvec` were in the repositories only.
- VERIFIED (the change logs of `hpke` and `ml-kem` in their source repositories, read on 2026-12-27): what the versions after 0.15.2 and 0.3.4 fix.
- VERIFIED (by script on 2026-12-27, reading only) against `experiments/F2-S-5/Cargo.lock`, which Cargo wrote: 121 of the 140 packages are there with the same version and checksum, 18 with a younger version ("Consequences" names them) and `sha1` 0.11.0 is not there. Among the dependencies that the lock file gives the 121, seven names are not in the list: `curve25519-dalek-derive`, `fiat-crypto`, `r-efi`, `redox_syscall`, `winapi-util`, `windows-link` and `zerovec`, each named under "Full list" as not compiled for this target. The 12 packages that are named under "Full list" as not compiled are all there with the same version and checksum. This is a second method for those 121 and these 12 packages only. It compares the names of their dependencies, not the versions that they point to, and it shows neither the target nor the features.
- VERIFIED (GitHub Actions run [52169453120](https://github.com/quiet-node/kexat/actions/runs/52169453120) on `main` at `e1dba2ef`, 2026-12-27; its lock file compared by script with the full list): Cargo 1.100.1 accepts this list: the run's lock file holds the 140 packages and the 12 named below them, each at its listed version and checksum, and no other. Its job set versions by its input, so the run shows that Cargo accepts the list, not that it would choose it. It shows neither features nor licences.
- UNVERIFIED: that the set compiles and works with these versions and features (`F5/SP-10` and `SA/S-21` test that), and that the code these packages add to a program is sound as cryptography: the audit record covers code that runs during a build, and the product code of 67 packages was not read for it. The audit status of the dalek crates, the behaviour of `getrandom` on every target and the `cargo-vet` entries stay open (ticket [#427](https://github.com/quiet-node/kexat/issues/427)).

**Decision.**

1. **Versions and features of the set.** Kexat asks for each crate with its default features off and with these features only. Other crates of the list turn on more of them: `age`, for example, asks for `sha2` with its defaults. The checksums are in the full list. `sha1`, and `hmac` as a crate that Kexat calls itself, are listed on condition that the TOTP amendment of 2026-12-22 is accepted; accepting this amendment does not accept that one.

   | Crate | Version | Features | Published |
   |---|---|---|---|
   | `age` | `=0.13.0` | none | 2026-12-01 |
   | `chacha20poly1305` | `=0.11.0` | `alloc`, `zeroize` | 2026-06-28 |
   | `ed25519-dalek` | `=3.0.0` | `fast`, `zeroize` | 2026-07-06 |
   | `getrandom` | `=0.4.4` | none | 2026-12-07 |
   | `hkdf` | `=0.13.0` | none | 2026-03-30 |
   | `hmac` | `=0.13.0` | `zeroize` | 2026-03-29 |
   | `hpke` | `=0.15.2` | `chacha`, `getrandom`, `x25519` | 2026-11-26 |
   | `p256` | `=0.14.0` | `ecdsa` | 2026-07-03 |
   | `sha1` | `=0.11.0` | `zeroize` | 2026-03-27 |
   | `sha2` | `=0.11.3` | `zeroize` | 2026-11-30 |
   | `subtle` | `=2.6.1` | none | 2024-06-24 |
   | `x25519-dalek` | `=3.0.0` | `precomputed-tables`, `zeroize` | 2026-07-06 |
   | `zeroize` | `=1.9.2` | `alloc` | 2026-11-17 |

   **Two more names in the manifest.** Kexat's manifest also names `poly1305` `=0.9.1` and `cipher` `=0.5.2`, each with the feature `zeroize`, only to switch that feature on: no code of Kexat calls them, and both are among the 127 packages that the set depends on. Without the feature of `poly1305` the authenticator state, which holds the one-time key of a message, is not wiped when it is dropped (`src/lib.rs` :122-130 of the package), and the feature `zeroize` of `chacha20poly1305` does not turn it on (ADR 0013, amendment on the value-seal nonce rule of 2026-12-22, Proposed, which gives the list of the places that stay unwiped to `F2/S-2`). The source does not show whether the wipe takes effect in a built program. A memory search in `F2/S-2` can show whether the key that a message uses once is still there after the drop, run once with the feature and once without; the row of that spike in the implementation plan is to name this search when this amendment is accepted. The audit record names the features that it covers; a feature of this item that it does not name is added to it by its own pull request. The 64-byte buffer of the stream cipher can also keep all but the first byte of that key after the drop, unless `block-buffer` has its `zeroize`, which `chacha20poly1305` does not turn on and other crates of this set turn on only in some programs. The feature of `cipher` turns it on and has the compiler check that the buffer is wiped on drop (`Cargo.toml` :50-54 and `src/stream/wrapper.rs` :213-228 of `cipher`). Not taken: leaving the two features off, which needs no further name but can leave that key in memory until it is overwritten. In the same way the feature `zeroize` of `ed25519-dalek` does not turn on the wipe in `sha2`, so the `zeroize` of `sha2` in the table stays.

   These crates cover what the rows `F5/SP-10` and `SA/S-21` of the implementation plan name, apart from SQLCipher (ADR 0013), the HTTP and TLS client of the courier (ADR 0057, Proposed) and Kexat's own code. Kexat's FFI crate also calls `libc` itself (ADR 0044) and asks for it with its default features off.
2. **Younger versions, each with its reason.** `ecdsa` 0.17.1 (2026-12-09) and `p521` 0.14.1 (2026-12-10) fix RUSTSEC-2026-0662; 0.17.0 and 0.14.0 were withdrawn from crates.io. `block-buffer` 0.12.2 (2026-12-07) closes GHSA-5pq6-3fh2-3h7f: a function that reads memory without a check could be called from other crates without `unsafe`. The only change in its code is that the function is now marked `unsafe`. `libc` 0.2.192 (published 2026-12-20) and `getrandom` 0.4.4 (2026-12-07) close no security fault and did not meet the three-week rule on 2026-12-26, and no exception is asked for them. Both versions are three weeks old from 2027-01-10 on, and only an acceptance from that day on chooses their two rows. The index and the security notices are read again before that acceptance, and a notice or a better version found then reopens the row.
3. **One version of each crate.** The newest major versions agree with each other: the set needs one copy of `digest` (0.11.3) and one of `rand_core` (0.10.1). Three packages appear twice, all through `age` only, and none of them handles a secret:
   - `syn` 2.0.119 (asked for by `zeroize_derive`, `serde_derive`, `rust-embed-impl`, `i18n-embed-fl`, `i18n-embed-impl` and `thiserror-impl` 1.0.69) and 3.0.10 (asked for by `displaydoc`, `futures-macro`, `pin-project-internal`, `proc-macro-error3` and `thiserror-impl` 2.0.21). It runs at build time only. Without `age` only 2.0.119 is left.
   - `thiserror` and `thiserror-impl` 1.0.69 (asked for by `i18n-embed` and `i18n-config`) and 2.0.21 (asked for by `fluent-syntax`).
4. **What an admission covers.** An admission of this set covers exactly the 140 packages of the full list below, each at its version and checksum, with the features that item 1 lets Kexat ask for. A package more, a package less, another version, another checksum or another feature that Kexat or a crate outside this list asks for ends the admission until this ADR is amended again. The first lock file that Cargo writes for a product workspace is compared with this list, the 12 packages named below it, each at its version and checksum too, and the lists of other records (ADR 0013, for example). A lock file does not record features: they are read from the `Cargo.toml` files of Kexat and of the crates outside this list. Any other difference is settled by an amendment, not by a new lock file.
5. **Conditions for compiling this set in a build that a user gets.** "Consequences" gives the reasons. The mechanism comes with the first product build (M1).
   - **Before the build.** `RUSTUP_TOOLCHAIN` holds the version number of the root file `rust-toolchain.toml`, no command takes a `+toolchain` argument, and `cargo -vV` and `rustc -vV` report that version. Where there is already a record for this toolchain version, `rustc -vV` also reports the commit hash that it holds. No variable that the audit record lists under "Not set" is set, nor `MACOSX_DEPLOYMENT_TARGET`. `SOURCE_DATE_EPOCH` is a whole number of seconds. No variable or Cargo setting names a Rust compiler, a wrapper of it, a linker or a runner (the variables of the C compiler follow ADR 0013 and ADR 0044). The target folder is new and empty.
   - **The record.** At the first product build: the commit hash of `rustc -vV`, and for each released program the compiler commands of the packages of this set and of Kexat's own crates, as Cargo prints them when asked to be verbose. The record is made anew, and checked against the next point, when this list, a manifest or the lock file of Kexat, the profile or the toolchain changes. When it is made, the features in the commands for the packages of the set are compared with this amendment in both directions: none is on that the full list does not give for that package, and in the code that goes into the program, every `zeroize` feature that item 1 names for a package of it is on, with every `zeroize` feature that such a feature turns on in another package. The same comparison is made for the commands of the vector run below.
   - **What a recorded command may hold.** It starts the `rustc` of the pinned toolchain. It holds what Cargo adds on its own for its messages and bookkeeping, what it derives from the manifests, the profile, the target and the build scripts of the package and of the packages that it depends on, and beyond that only `--cfg sha1_backend="soft"` (TOTP amendment), which every command for `sha1` must hold, and `--remap-path-prefix` (IMPLEMENTATION_PLAN 3.5), whose value the record holds. `[profile.release]` in the root `Cargo.toml` writes out `opt-level = 3`, `debug-assertions = false` and `overflow-checks = false`, and no other profile table changes these for any package. Every command for code that goes into a released program shows `opt-level=3` and turns on neither debug assertions nor overflow checks.
   - **The comparison at a release.** A release compares its commands with the record, which must be the same, a missing or changed argument included, and the path of the program that each command starts included. The comparison skips the paths of the checkout, of the package folders and of the target folder. It also skips `--diagnostic-width`, whether a command has it or not, since it sets only how wide messages are.
   - **The vectors on what ships.** Before each release, the known-answer vectors of the constructions that this set serves pass on `aarch64-apple-darwin` with the release profile and the `--cfg` of this item. Step 2 of the release build (IMPLEMENTATION_PLAN 9.3) names this run.
   - **What Kexat's code may call.** The pinned crates hold calls that compile and that this ADR does not admit. A check of the build lets the code of Kexat that a released program links use only what a recorded list allows of the 140 packages, and fails on anything else. The list allows only what an accepted ADR admits, and nothing of `poly1305` or `cipher`. The list, and what the check has to show, are in the amendment of 2026-12-27 "what Kexat's code may call". Without the list and the check no such code is released.
   - **When the build stops.** It stops if any requirement in the points above fails, and making the first record gives no exception. An argument that this item does not name needs an amendment of this ADR before a command may hold it.
   - **Every other build** of a Kexat binary chooses no random source, no backend, no arithmetic implementation and no word size of a package of this set, by a `--cfg`, another compiler argument or an environment variable; `sha1_backend="soft"` is the one exception.

6. **What this does not decide.** PRD OQ-183 stays open. `age` turns on the features `alloc`, `mlkem`, `nistp` and `shake` of `hpke` and the feature `ecdh` of `p256`. So packages with further algorithms, `p384`, `p521` and `ml-kem` among them, are in the list and in the binary, although the Decision of this ADR does not admit them and no Kexat code may call them. PRD OQ-183 names all of them. The list shows what the use of `age` means; it does not permit it.

**Consequences and accepted compromises.**

- **Why the build conditions of item 5.** Six packages of the list hold a `rust-toolchain.toml` of their own, and Cargo starts the compiler in the folder of the package (audit record, "Findings"); `rustup` takes `RUSTUP_TOOLCHAIN` before any such file. A compiler argument that item 5 does not allow could, for example, replace the random source of macOS with a function of another crate (`getrandom_backend="custom"`), choose other arithmetic (`curve25519_dalek_backend`, `p384_backend`) or turn the settings of the profile back. With `debug-assertions` on, `age` reads its message texts at run time from the folder on the build machine where its package was unpacked, and stops the process when the folder is missing. The README of `crypto-bigint` 0.7.12 says that its constant-time behaviour assumes an optimized build with `debug-assertions = false` and `overflow-checks = false`, and that either option can introduce branches on secret values even when no assertion fails and no arithmetic overflows; that this holds for 0.7.11 too is an inference. `opt-level = 3` is the default of the release profile, and its being enough for "optimized" is an inference too. Without `SOURCE_DATE_EPOCH` the change and creation times of seven text files go into the code of `age`, and two builds of the same source can differ. `MACOSX_DEPLOYMENT_TARGET` is read by the compiler itself and shows in no argument. Unset, it leaves the oldest macOS of the C code to the installed SDK (the `cc` record says so); setting it needs that record extended and this ADR amended.
- **Overflow checks.** The condition changes nothing that a release build does without it: the release profile of Cargo has `overflow-checks = false` by default (Cargo book, "Profiles", read on 2026-12-27). Kexat's own calculations on input are to use checked operations (AGENTS.md section 7.3), which do not depend on a trap. Apart from the vector run of item 5, tests and fuzz runs keep the checks on, so that a missed overflow is found there. With the checks off, the lookup of `ctutils` 0.4.8 that the audit record names can give a wrong result where it would stop: no package of the set calls it, and Kexat must not either. Not taken: checks on everywhere, which the README above speaks against, and which turns a missed overflow into a panic, a denial of service for the whole vault (AGENTS.md section 7.3). Also not taken: checks on for Kexat's own crates and off for the cryptography packages alone, which Cargo allows per package. A plain operator in a crate with the checks off gets no check, wherever it is compiled, but a function of the standard library that is marked to take the setting of the crate that compiles it, such as the addition of the integer types through its trait, is checked when a generic or inline function of such a package is compiled inside a crate with the checks on (`rustc_mir_build/src/builder/mod.rs`, `rustc_codegen_ssa/src/mir/block.rs` and `core/src/ops/arith.rs` of Rust 1.100.1, read on 2026-12-27, not tried by a build). So the setting is not certain to hold for all the code of those packages.
- **What item 5 does not set.** Records set these parts of a product build: how the toolchain is installed (ADR 0054, tool table, row "Rust stable toolchain"); the commands of a release, its packages from `vendor/`, path remapping and the Xcode and SDK versions (IMPLEMENTATION_PLAN 3.5 and 9.3); the comparison of `vendor/` with the published crate files, and what must hold for the C code of SQLCipher (ADR 0013); the variables that the reading of the C code does not cover (`third_party/sqlcipher/AUDIT.md`). For every build of the core, ADR 0013 (amendment "the SQLCipher version and its source crate", item 3, "Closed inputs") closes the environment, the Cargo configuration and the command lines. No accepted record yet does so for the other released programs; ADR 0057 (amendment of 2026-12-22) proposes lists for the courier. That is work of M1, and nothing here covers it.
- The versions that earlier amendments name for the tree of `hkdf`, `hmac`, `sha1` and `sha2` are replaced: `block-buffer` 0.12.3 by 0.12.2, `ctutils` 0.4.9 by 0.4.8 and `hybrid-array` 0.4.16 by 0.4.15. The corrections amendment already said that the versions may differ. Two are settled there: `digest` 0.11.3, where the TOTP amendment still names 0.11.2, and the pin of `cpufeatures` 0.3.1.
- `getrandom` 0.2.17, which ADR 0044 names as downloaded with `ring` and never compiled, is not part of this set.
- The experiments keep the versions in their own lock files. `experiments/F2-S-5` has 18 packages of the list at a younger version. `experiments/F5-SP-6` has the same 18 at the same younger versions, and `sha2` 0.11.0 and `zeroize` 1.8.2, which are older. The 18 are `autocfg`, `block-buffer`, `cipher`, `cpufeatures`, `crypto-bigint`, `ctutils`, `hpke`, `hybrid-array`, `keccak`, `memchr`, `ml-kem`, `module-lattice`, `rand`, `rustc-hash`, `serde`, `serde_core`, `serde_derive` and `smallvec`. `experiments/F5-SP-1` has `libc` 0.2.191, which is older, and `smallvec` 1.16.7, which is younger. A result of these experiments therefore holds for those versions.
- The 46 packages for translated texts are accepted as the price of the maintained `age` crate, if the maintainers permit `age` as it is (PRD OQ-183).
- `hpke` 0.15.2 hands out X25519 private keys in clamped form (`src/dhkex/x25519.rs` :80-97 of the package), and the private keys printed in RFC 9180 A.2.1 are not clamped. A vector test therefore compares private keys after clamping, and public keys, `enc` and ciphertexts byte for byte.

**Revisit conditions.**

- A security notice for any package of the list.
- A decision on PRD OQ-183.
- A version of `age` with a feature that leaves the translated texts out, or without `basic-toml`.
- A crate that a later ADR admits needs another version of a package of the list.

**Full list.** The 140 packages that are compiled for `aarch64-apple-darwin`. "Used in" says whether a package is part of the product, runs during a build, or both. "Features in this build" lists every feature that is on for a package, with what `age` and the other packages ask for and with what item 1 names. They are resolved by script from the index of crates.io, not by Cargo, and taken together for the product and for the build; Cargo keeps the two apart, so one of the two uses can have fewer.

| Package | Version | Licence | Used in | Only through `age` | Features in this build | SHA-256 of the package |
|---|---|---|---|---|---|---|
| `aead` | 0.6.1 | MIT OR Apache-2.0 | product |  | `alloc` | `1973cfbc1a2daf9cf550e74e1f088c28e7f7d8c1e1418fb6c9dc5184b7e84c99` |
| `age` | 0.13.0 | MIT OR Apache-2.0 | product | yes | none | `95f35d5e320f07d2c0119da5394661991ec1044b79501ba52df3605b3da22b28` |
| `age-core` | 0.13.0 | MIT OR Apache-2.0 | product | yes | none | `4fec8d9af92971545a2b51441bc3d88350efc5ef4b66ab09217fb6837f44c577` |
| `arc-swap` | 1.9.5 | MIT OR Apache-2.0 | product and build | yes | none | `84a22b5d51209f6de83d37a0b33d320acb8da88823e42a94c075140708f032a5` |
| `autocfg` | 1.5.1 | Apache-2.0 OR MIT | build |  | none | `f2032f911046de80f0a198e0901378627c33f59ea0ac00e363d481118bd70a53` |
| `base16ct` | 1.0.0 | Apache-2.0 OR MIT | product |  | none | `fd307490d624467aa6f74b0eabb77633d1f758a7b25f12bceb0b22e08d9726f6` |
| `base64` | 0.23.1 | MIT OR Apache-2.0 | product | yes | `alloc`, `std` | `ac07cdecf99051d9a5238b80f35af32cdeba5b336e55d957b318b50137e18da5` |
| `base64ct` | 1.8.3 | Apache-2.0 OR MIT | product | yes | none | `2af50177e190e07a26ab74f8b1efbfe2ef87da2116221318cb1c2e82baf7de06` |
| `basic-toml` | 0.1.10 | MIT OR Apache-2.0 | build | yes | none | `ba62675e8242a4c4e806d12f11d136e626e6c8361d6b829310732241652a178a` |
| `bech32` | 0.12.0 | MIT | product | yes | `alloc`, `default`, `std` | `efbd3e1070bbdf4cd88a75264e18e8a26f7cb5c6949eadf0ceb85fb159cf08f8` |
| `block-buffer` | 0.12.2 | MIT OR Apache-2.0 | product and build |  | `zeroize` | `b0f73270c90b44a606fe795a9343b4dcdde2ba004e100a2657480afc6c70dfd7` |
| `cfg-if` | 1.0.5 | MIT OR Apache-2.0 | product and build |  | none | `4e7648175b45a9a48536d676f68d918270699102aa8dab5496df06904c914600` |
| `chacha20` | 0.10.2 | MIT OR Apache-2.0 | product |  | `cipher`, `rng`, `xchacha`, `zeroize` | `65c35e4b699c7e15ccbe7ee35c005e4fc0a278d22238a2857e6ce2dadeda1b06` |
| `chacha20poly1305` | 0.11.0 | Apache-2.0 OR MIT | product |  | `alloc`, `zeroize` | `9b89e1c441e926b9c82a8d023f6e1b7ae0adcfaa7d621814e4d60789bac751cb` |
| `cipher` | 0.5.2 | MIT OR Apache-2.0 | product |  | `alloc`, `block-buffer`, `stream-wrapper`, `zeroize` | `e8cf2a2c93cd704877c0858356ed03480ff301ee950b43f1cbe4573b088bfa6c` |
| `cmov` | 0.5.4 | Apache-2.0 OR MIT | product |  | none | `0c9ea0ac24bc397ab3c98583a3c9ba74fa56b09a4449bbe172b9b1ddb016027a` |
| `const-oid` | 0.10.3 | Apache-2.0 OR MIT | product and build |  | none | `be95d4a884358a21a199689323c29e9256b4a1b315e22f183d155422041d3a9a` |
| `cookie-factory` | 0.3.3 | MIT | product | yes | `async`, `default`, `futures`, `std` | `9885fa71e26b8ab7855e2ec7cae6e9b380edff76cd052e07c683a0319d51b3a2` |
| `cpubits` | 0.1.1 | MIT OR Apache-2.0 | product |  | none | `15b85f9c39137c3a891689859392b1bd49812121d0d61c9caf00d46ed5ce06ae` |
| `cpufeatures` | 0.3.1 | MIT OR Apache-2.0 | product and build |  | none | `5ca28b0ae3115b884660db4118d803791fd6756b6e88f39c0f3f7859060d7566` |
| `crypto-bigint` | 0.7.11 | Apache-2.0 OR MIT | product |  | `hybrid-array`, `rand_core`, `subtle`, `zeroize` | `914c195c4d7fbc5ed7f88d14cbf85914d5c664967658d43404b263913a477e82` |
| `crypto-common` | 0.2.2 | MIT OR Apache-2.0 | product and build |  | `rand_core`, `zeroize` | `ce6e4c961d6cd6c9a86db418387425e8bdeaf05b3c8bc1411e6dca4c252f1453` |
| `ctutils` | 0.4.8 | Apache-2.0 OR MIT | product |  | `subtle` | `261af4dc7a06ea8a527a8717d8cbba3417530d6ea14e1edb3de6b67806be474f` |
| `curve25519-dalek` | 5.1.0 | BSD-3-Clause | product and build |  | `digest`, `precomputed-tables`, `zeroize` | `94c1aa5a9b7626ed65ac0cf5ea9d4f1547af89017fbac20bd4de40022fff516f` |
| `der` | 0.8.3 | Apache-2.0 OR MIT | product |  | `oid`, `zeroize` | `6a996a108feb8b427a6e12fcf6af4aa83409b79d72c15337d7741368131ee004` |
| `digest` | 0.11.3 | MIT OR Apache-2.0 | product and build |  | `alloc`, `block-api`, `default`, `mac`, `oid`, `zeroize` | `f1dd6dbb5841937940781866fa1281a1ff7bd3bf827091440879f9994983d5c2` |
| `displaydoc` | 0.2.7 | MIT OR Apache-2.0 | build | yes | none | `c6232dd377dcc64799954cbd3a9bb882e9cdc1308ccd87b1c098f1fb2eaf82a8` |
| `ecdsa` | 0.17.1 | Apache-2.0 OR MIT | product |  | `algorithm`, `der`, `digest` | `b31635845eb6b8be1cc614f7362b617641f5cac177e88da15cc759461c832d53` |
| `ed25519` | 3.0.0 | Apache-2.0 OR MIT | product |  | none | `29fcf32e6c73d1079f83ab4d782de2d81620346a5f38c6237a86a22f8368980a` |
| `ed25519-dalek` | 3.0.0 | BSD-3-Clause | product |  | `fast`, `zeroize` | `6ebaa1a2bf1290ab3bfe5a7b771d050ebffab2711c19a81691c683a5144a25de` |
| `elliptic-curve` | 0.14.3 | Apache-2.0 OR MIT | product |  | `arithmetic`, `digest`, `ecdh`, `ff`, `group`, `sec1` | `900f37e7e18d74a2347389af6cd69e3a30d5cc9e697f40004865679aa75e9c7c` |
| `ff` | 0.14.0 | MIT OR Apache-2.0 | product |  | none | `a1f686ab92a9fb0eaf188f6c6c87b89490baa6fdb0db4544ba4dc47f7942489f` |
| `find-crate` | 0.6.3 | Apache-2.0 OR MIT | build | yes | none | `59a98bbaacea1c0eb6a0876280051b892eb73594fd90cf3b20e9c817029c57d2` |
| `fluent` | 0.17.0 | Apache-2.0 OR MIT | product and build | yes | none | `8137a6d5a2c50d6b0ebfcb9aaa91a28154e0a70605f112d30cb0cd4a78670477` |
| `fluent-bundle` | 0.16.0 | Apache-2.0 OR MIT | product and build | yes | `default` | `01203cb8918f5711e73891b347816d932046f95f54207710bda99beaeb423bf4` |
| `fluent-langneg` | 0.13.1 | Apache-2.0 OR MIT | product and build | yes | `default` | `7eebbe59450baee8282d71676f3bfed5689aeab00b27545e83e5f14b1195e8b0` |
| `fluent-syntax` | 0.12.0 | Apache-2.0 OR MIT | product and build | yes | `default` | `54f0d287c53ffd184d04d8677f590f4ac5379785529e5e08b1c8083acdd5c198` |
| `futures` | 0.3.34 | MIT OR Apache-2.0 | product | yes | `alloc`, `async-await`, `default`, `executor`, `futures-executor`, `std` | `9a31d2a3fbaaeb2af2368bbdd904aa8e812d3c04a1ee10d3171f52d556e5d0a3` |
| `futures-channel` | 0.3.34 | MIT OR Apache-2.0 | product | yes | `alloc`, `futures-sink`, `sink`, `std` | `b1f9e3d69d39e4862ffed03ed071a76f9a13ba1d9109d355b0f0aa6b15e393c4` |
| `futures-core` | 0.3.34 | MIT OR Apache-2.0 | product | yes | `alloc`, `std` | `92d699e522242e69e3003b94ecc1f960f3a5e015aa7c5d7486e65ad01dd94f5e` |
| `futures-executor` | 0.3.34 | MIT OR Apache-2.0 | product | yes | `std` | `031b47cf1a3c6cc8bc2fc76cd437f521619387907d469316e7c0bc278f1f5432` |
| `futures-io` | 0.3.34 | MIT OR Apache-2.0 | product | yes | `std` | `53c0fa8157de1303bfffdaa1cc2a673bfffb60102f76b0ef4441659124373fed` |
| `futures-macro` | 0.3.34 | MIT OR Apache-2.0 | build | yes | none | `9fb9654ba8355388abeb8dcb4fc62f511300867002afc858860463bdd9fe0c44` |
| `futures-sink` | 0.3.34 | MIT OR Apache-2.0 | product | yes | `alloc`, `std` | `1944426bf7d03f1d14f708785e4b33efd750b36d48a157b836b3efc15ede8e1d` |
| `futures-task` | 0.3.34 | MIT OR Apache-2.0 | product | yes | `alloc`, `std` | `cd417de3d1d015fc3bfd2b1ea46dfc7bab72ef86f1cc7cc9c78e728b34a6d1fd` |
| `futures-util` | 0.3.34 | MIT OR Apache-2.0 | product | yes | `alloc`, `async-await`, `async-await-macro`, `channel`, `futures-channel`, `futures-io`, `futures-macro`, `futures-sink`, `io`, `memchr`, `sink`, `slab`, `std` | `0d50a92467f8ba5dd6e3ee5d4bd04d73ab2e4e1c44474a0674821dfce14b79bc` |
| `getrandom` | 0.4.4 | MIT OR Apache-2.0 | product and build |  | `std`, `sys_rng` | `5f75376cdd048a779756122d303fbc591883b726d51683b0d6f681990d188f3f` |
| `group` | 0.14.0 | MIT OR Apache-2.0 | product |  | none | `7fd1a1c7a5206c5b7a3f5a0d7ccd3ff85d0c8f5133d62a02680255b0004af5f4` |
| `hkdf` | 0.13.0 | MIT OR Apache-2.0 | product |  | none | `4aaa26c720c68b866f2c96ef5c1264b3e6f473fe5d4ce61cd44bbe913e553018` |
| `hmac` | 0.13.0 | MIT OR Apache-2.0 | product |  | `zeroize` | `6303bc9732ae41b04cb554b844a762b4115a61bfaa81e3e83050991eeb56863f` |
| `hpke` | 0.15.2 | MIT OR Apache-2.0 | product |  | `alloc`, `chacha`, `getrandom`, `hkdfsha2`, `mlkem`, `nistp`, `shake`, `x25519` | `34d620bb85b79e01a3447fa82ac496a7b8e1c4e63d961c18593f0a80f2f4741b` |
| `hybrid-array` | 0.4.15 | MIT OR Apache-2.0 | product and build |  | `ctutils`, `extra-sizes`, `subtle`, `zeroize` | `27f864f10dfb56725ce5ce5472bc52252c8f93a4ab86327122cebf62c5f59a17` |
| `i18n-config` | 0.4.8 | MIT | build | yes | none | `3e06b90c8a0d252e203c94344b21e35a30f3a3a85dc7db5af8f8df9f3e0c63ef` |
| `i18n-embed` | 0.16.0 | MIT | product and build | yes | `arc-swap`, `default`, `filesystem-assets`, `fluent`, `fluent-syntax`, `fluent-system`, `i18n-embed-impl`, `parking_lot`, `rust-embed`, `walkdir` | `a217bbb075dcaefb292efa78897fc0678245ca67f265d12c351e42268fcb0305` |
| `i18n-embed-fl` | 0.10.1 | MIT | build | yes | none | `602e6bd30c3db2749e13e38b363a3d98d9d41de1d8de7a79c31bb69e45b47cda` |
| `i18n-embed-impl` | 0.8.4 | MIT | build | yes | `default`, `find-crate`, `fluent-system`, `i18n-config`, `quote` | `0f2cc0e0523d1fe6fc2c6f66e5038624ea8091b3e7748b5e8e0c84b1698db6c2` |
| `inout` | 0.2.6 | MIT OR Apache-2.0 | product |  | none | `3a580c13f0ffc335ef42dd3f6b1a41b726051c5e1656d9a3aa6fddb3c5dfbbf9` |
| `intl-memoizer` | 0.5.3 | Apache-2.0 OR MIT | product and build | yes | none | `310da2e345f5eb861e7a07ee182262e94975051db9e4223e909ba90f392f163f` |
| `intl_pluralrules` | 7.0.2 | Apache-2.0 OR MIT | product and build | yes | none | `078ea7b7c29a2b4df841a7f6ac8775ff6074020c6776d48491ce2268e068f972` |
| `io_tee` | 0.1.1 | MIT OR Apache-2.0 | product | yes | none | `4b3f7cef34251886990511df1c61443aa928499d598a9473929ab5a90a527304` |
| `keccak` | 0.2.2 | Apache-2.0 OR MIT | product | yes | none | `d8f198d1db720e4940b5a493201d199d9f24f568f8f746bd13706243a2f71598` |
| `kem` | 0.3.0 | Apache-2.0 OR MIT | product | yes | none | `01737161ba802849cfd486b5bd209d38ba4943494c249a8126005170c7621edd` |
| `libc` | 0.2.192 | MIT OR Apache-2.0 | product and build |  | `default`, `std` | `8cccbe505377e09edd634cc071be482879f2a2c6e8503a71693da34dba924308` |
| `lock_api` | 0.4.14 | MIT OR Apache-2.0 | product and build | yes | `atomic_usize`, `default` | `224399e74b87b5f3557511d98dff8b14089b3dadafcab6bb93eab67d3aace965` |
| `log` | 0.4.35 | MIT OR Apache-2.0 | product and build | yes | none | `5d15f86d12da44cd8d4ec3c73984537eb7f4cadcb9776a575a0a8a05ca11005c` |
| `memchr` | 2.8.3 | Unlicense OR MIT | product and build | yes | `alloc`, `default`, `std` | `cf8baf1c55e62ffcace7a9f06f4bd9cd3f0c4beb022d3b367256b91b87513d98` |
| `mime` | 0.3.18 | MIT OR Apache-2.0 | build | yes | none | `d5848f5a9e8117cf94f2f90faac24a87ff81600ff8628c1e3deaab572e76bfa1` |
| `mime_guess` | 2.0.5 | MIT | build | yes | `default`, `rev-mappings` | `f7c44f8e672c00fe5308fa235f821cb4198414e1c77935c1ab6948d3fd78550e` |
| `ml-kem` | 0.3.4 | Apache-2.0 OR MIT | product | yes | `alloc`, `default`, `hazmat`, `zeroize` | `84ca78b66f46050d49fa21693ae8adab2081d8101b65d8067316b6b70b64a0d1` |
| `module-lattice` | 0.2.4 | Apache-2.0 OR MIT | product | yes | `alloc`, `ctutils`, `zeroize` | `c4a1e412c8ee83a1c678f427806219c49c96b2511b9f07497514f0e43fb26155` |
| `nom` | 8.0.0 | MIT | product | yes | `alloc` | `df9761775871bdef83bee530e60050f7e54b1105350d6884eb0fb4f46c2f9405` |
| `num-traits` | 0.2.19 | MIT OR Apache-2.0 | product and build |  | none | `071dfc062690e90b734c0b2273ce72ad0ffa95f0c74596bc250dcfd960262841` |
| `p256` | 0.14.0 | Apache-2.0 OR MIT | product |  | `arithmetic`, `digest`, `ecdh`, `ecdsa`, `ecdsa-core`, `sha2`, `sha256` | `d2c9239b2dbc807adbbe147e8cf72ea7450c3a0aabe62cb8e75ff4ec22e1f72a` |
| `p384` | 0.14.0 | Apache-2.0 OR MIT | product | yes | `arithmetic`, `ecdh` | `d17b851e6b3e378ab4ecb07fa2ed23f4d15f075735f8fec9fa1e7bdce5f8301f` |
| `p521` | 0.14.1 | Apache-2.0 OR MIT | product | yes | `arithmetic`, `ecdh` | `8e6634cd83c1e13e476d1ffefb06c9c070ec60c3f556cd6f5191fe495759dc08` |
| `parking_lot` | 0.12.5 | MIT OR Apache-2.0 | product and build | yes | `default` | `93857453250e3077bd71ff98b6a65ea6621a19bb0f559a85248955ac12c45a1a` |
| `parking_lot_core` | 0.9.12 | MIT OR Apache-2.0 | product and build | yes | none | `2621685985a2ebf1c516881c026032ac7deafcda1a2c9b7850dc81e3dfcb64c1` |
| `pbkdf2` | 0.13.0 | MIT OR Apache-2.0 | product | yes | `default`, `hmac` | `112d82ceb8c5bf524d9af484d4e4970c9fd5a0cc15ba14ad93dccd28873b0629` |
| `pin-project` | 1.2.0 | Apache-2.0 OR MIT | product | yes | none | `a6c2123f4708bbd422630a6dae7c03f678b1ce1f1c99e4c4b3beac69c8174cc9` |
| `pin-project-internal` | 1.2.0 | Apache-2.0 OR MIT | build | yes | none | `358938fd6df944c1e44bb328b60fb275f13c804aac47ba26a1165d45a3f87756` |
| `pin-project-lite` | 0.2.19 | Apache-2.0 OR MIT | product | yes | none | `f120c8d5021b34abd2f2ffd7ee96687cbcd6c54a3e68d86b6169f4a5cd480ffe` |
| `poly1305` | 0.9.1 | Apache-2.0 OR MIT | product |  | `zeroize` | `6e2d0073b297041425c7c3df6eb4792d598a15323fe63346852b092eca02904c` |
| `primefield` | 0.14.0 | Apache-2.0 OR MIT | product |  | none | `c555a6e4eb7d4e158fcb028c835c3b8642206ddc279b5c6b202ef9a8bdb592f4` |
| `primeorder` | 0.14.0 | Apache-2.0 OR MIT | product |  | none | `5c9f42978c78a00e3d68f69fc03e57a234debae69da4020a4fb588fcdcd07b06` |
| `proc-macro-error-attr3` | 3.1.1 | MIT OR Apache-2.0 | build | yes | none | `9e564d14133360e1ae169ffde5da25881b5fa47261665b8e5713c212c27799da` |
| `proc-macro-error3` | 3.1.1 | MIT OR Apache-2.0 | build | yes | `default`, `syn3-error` | `8f0d4471b3436c22106b21913b1dda531558918ae9b7ec55d58aa84b43552233` |
| `proc-macro2` | 1.0.107 | MIT OR Apache-2.0 | build |  | `default`, `proc-macro` | `985e7ec9bb745e6ce6535b544d84d6cd6f7ad8bd711c398938ae983b91a766d9` |
| `quote` | 1.0.47 | MIT OR Apache-2.0 | build |  | `default`, `proc-macro` | `1fbf4db142a473a8d80c26bbf18454ed458bf8d26c8219c331daecfdbd079001` |
| `rand` | 0.10.4 | MIT OR Apache-2.0 | product | yes | `alloc`, `default`, `std`, `std_rng`, `sys_rng`, `thread_rng` | `8f6fa277c67e6ea590466f04c3fe82cb509f0864fe470643e5570de9514a9b11` |
| `rand_core` | 0.10.1 | MIT OR Apache-2.0 | product |  | none | `63b8176103e19a2643978565ca18b50549f6101881c443590420e4dc998a3c69` |
| `rfc6979` | 0.6.0 | Apache-2.0 OR MIT | product |  | none | `b4a459cddafb3fe76b31fd8f1108007566c40301feb64dc7b54656eb7388172b` |
| `rust-embed` | 8.14.0 | MIT | product and build | yes | none | `e98f580cf7a2863aeb6827800283f52cbe6fb3f3bb7c1843783f903c16dcb8ad` |
| `rust-embed-impl` | 8.14.0 | MIT | build | yes | none | `a93e2f69cf224a6c7df7509aa5ba4a23f56828ee41b040e92ac8762371eb9ba7` |
| `rust-embed-utils` | 8.14.0 | MIT | product and build | yes | none | `915e33dccbe7deb2b8a342dc4c517503fe85e0230ddbae40a4fb0220493dad9b` |
| `rustc-hash` | 2.1.4 | Apache-2.0 OR MIT | product and build | yes | `default`, `std` | `ca420ddf5554e546a707e0ecb8bd311d505ee00b40982a7064b8bdc48aa59336` |
| `rustc_version` | 0.4.1 | MIT OR Apache-2.0 | build |  | none | `cfcb3a22ef46e85b45de6ee7e79d063319ebb6594faafcf1c225ea92ab6e9b92` |
| `rustversion` | 1.0.23 | MIT OR Apache-2.0 | build | yes | none | `cf54715a573b99ac80df0bc206da022bcd442c974952c7b9720069370852e21f` |
| `salsa20` | 0.11.0 | MIT OR Apache-2.0 | product | yes | `zeroize` | `2f874456e72520ff1375a06c588eaf074b0f01f9e9e1aada45bd9b7954a6e42c` |
| `same-file` | 1.0.6 | Unlicense OR MIT | product and build | yes | none | `93fc1dc3aaa9bfed95e02e6eadabb4baf7e3078b0bd1b4d7b6b0b68378900502` |
| `scopeguard` | 1.2.0 | MIT OR Apache-2.0 | product and build | yes | none | `94143f37725109f92c262ed2cf5e59bce7498c01bcc1502d7b9afe439a4e9f49` |
| `scrypt` | 0.12.0 | MIT OR Apache-2.0 | product | yes | none | `d87af57419b594aa23fa95f09f0e06d80d84ba01c26148c43844cad6ff4485f0` |
| `sec1` | 0.8.1 | Apache-2.0 OR MIT | product |  | `ctutils`, `default`, `der`, `point`, `subtle`, `zeroize` | `d56d437c2f19203ce5f7122e507831de96f3d2d4d3be5af44a0b0a09d8a80e4d` |
| `secrecy` | 0.10.3 | Apache-2.0 OR MIT | product | yes | none | `e891af845473308773346dc847b2c23ee78fe442e0472ac50e22a18a93d3ae5a` |
| `self_cell` | 1.3.0 | Apache-2.0 OR GPL-2.0-only | product and build | yes | none | `2ab42ca02749e120097e328d91d415325bdf43b1c72c4c8badf37375fe40a813` |
| `semver` | 1.0.28 | MIT OR Apache-2.0 | build |  | `default`, `std` | `8a7852d02fc848982e0c167ef163aaff9cd91dc640ba85e263cb1ce46fae51cd` |
| `serde` | 1.0.228 | MIT OR Apache-2.0 | build | yes | `default`, `derive`, `serde_derive`, `std` | `9a8e94ea7f378bd32cbbd37198a4a91436180c5bb472411e48b5ec2e2124ae9e` |
| `serde_core` | 1.0.228 | MIT OR Apache-2.0 | build | yes | `result`, `std` | `41d385c7d4ca58e59fc732af25c3983b67ac852c1a25000afe1175de458b67ad` |
| `serde_derive` | 1.0.228 | MIT OR Apache-2.0 | build | yes | `default` | `d540f220d3187173da220f885ab66608367b6574e925011a9353e4badda91d79` |
| `sha1` | 0.11.0 | MIT OR Apache-2.0 | product |  | `zeroize` | `aacc4cc499359472b4abe1bf11d0b12e688af9a805fa5e3016f9a386dc2d0214` |
| `sha2` | 0.11.3 | MIT OR Apache-2.0 | product and build |  | `alloc`, `default`, `oid`, `zeroize` | `820083d430c52864bf834423fc988cbcf61685d6f9d22a765a64e3f6cfe3521c` |
| `sha3` | 0.12.0 | MIT OR Apache-2.0 | product | yes | `alloc`, `default`, `oid`, `zeroize` | `bc9bad02c26382724b2d2692c6f179285e4b54eeecd7968f52a50059c3c11759` |
| `shake` | 0.1.0 | MIT OR Apache-2.0 | product | yes | `zeroize` | `09057cb2149ad4cbd2da1e26b351f9a4c354219421229c69c3063e6f61947c4a` |
| `signature` | 3.0.0 | Apache-2.0 OR MIT | product |  | `digest`, `rand_core` | `28d567dcbaf0049cb8ac2608a76cd95ff9e4412e1899d389ee400918ca7537f5` |
| `slab` | 0.4.12 | MIT | product | yes | `std` | `0c790de23124f9ab44544d7ac05d60440adc586479ce501c1d6d7da3cd8c9cf5` |
| `smallvec` | 1.16.6 | MIT OR Apache-2.0 | product and build | yes | none | `3244542535d5de959d90ec55d1b5ff0fd2bb7b1310223907d5f11932847f7b59` |
| `sponge-cursor` | 0.1.0 | MIT OR Apache-2.0 | product | yes | `zeroize` | `3a0219bd7d979d58245a4f41f695e1ac9f8befdffadd7f61f1bae9e39abc6620` |
| `strsim` | 0.11.1 | MIT | build | yes | none | `7da8b5736845d9f2fcb837ea5d9e2628564b3b043a70948a3f0b778838c5fb4f` |
| `subtle` | 2.6.1 | BSD-3-Clause | product |  | `const-generics`, `default`, `i128`, `std` | `13c2bddecc57b384dee18652358fb23172facb8a2c51ccc10d74c157bdea3292` |
| `syn` | 2.0.119 | MIT OR Apache-2.0 | build |  | `clone-impls`, `default`, `derive`, `extra-traits`, `full`, `parsing`, `printing`, `proc-macro`, `visit` | `872831b642d1a07999a962a351ed35b955ea2cfc8f3862091e2a240a84f17297` |
| `syn` | 3.0.10 | MIT OR Apache-2.0 | build | yes | `clone-impls`, `default`, `derive`, `full`, `parsing`, `printing`, `proc-macro`, `visit-mut` | `4ae9ccbea3a7b0b09443036490c8f34a8b1b760fd345e5c0dae0aac718faea79` |
| `thiserror` | 1.0.69 | MIT OR Apache-2.0 | product and build | yes | none | `b6aaf5339b578ea85b50e080feb250a3e8ae8cfcdff9a461c9ec2904bc923f52` |
| `thiserror` | 2.0.21 | MIT OR Apache-2.0 | product and build | yes | `default`, `std` | `09e52cb86a36cede5cb101bf8908837b3e4c6e5e59fe7fd85c23fb56200d189e` |
| `thiserror-impl` | 1.0.69 | MIT OR Apache-2.0 | build | yes | none | `4fee6c4efc90059e10f81e6d42c60a18f76588c3d74cb83a0b242a2b6c7504c1` |
| `thiserror-impl` | 2.0.21 | MIT OR Apache-2.0 | build | yes | none | `fe5197923287db20a58125f0bc85c062f7f2c892de97b18c356f9efb14b28524` |
| `tinystr` | 0.8.5 | Unicode-3.0 | product and build | yes | `alloc`, `default` | `abc840c238154d58f9e86b2792261edfde565a17696e1cda1a449de27979801a` |
| `toml` | 0.5.11 | MIT OR Apache-2.0 | build | yes | `default` | `f4f7f0dd8d50a853a531c426359045b1998f04219d88799810762cd4ad314234` |
| `turboshake` | 0.7.1 | MIT OR Apache-2.0 | product | yes | `zeroize` | `f892c6904b0bd5a9241eac848347abcbbbd2b9f3892bad23ac3e6efab8d6f06a` |
| `type-map` | 0.5.1 | MIT OR Apache-2.0 | product and build | yes | none | `cb30dbbd9036155e74adad6812e9898d03ec374946234fbcebd5dfc7b9187b90` |
| `typenum` | 1.20.1 | MIT OR Apache-2.0 | product and build |  | `const-generics` | `b6f5e870be6c3b371b77fe0ee0bafb859fa4964b4404c27de1d380043c4dda20` |
| `unic-langid` | 0.9.6 | MIT OR Apache-2.0 | product and build | yes | `default`, `serde` | `a28ba52c9b05311f4f6e62d5d9d46f094bd6e84cb8df7b3ef952748d752a7d05` |
| `unic-langid-impl` | 0.9.6 | MIT OR Apache-2.0 | product and build | yes | `serde` | `dce1bf08044d4b7a94028c93786f8566047edc11110595914de93362559bc658` |
| `unicase` | 2.10.0 | MIT OR Apache-2.0 | build | yes | none | `357cc3acc6a036009fd6c973ed009037c732d60d0b4f6c673e9041497482a28f` |
| `unicode-ident` | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 | build |  | none | `a2c754d6c33795a1c324727428e5a7dedb5b06195f9890bdbcba760d3e246563` |
| `universal-hash` | 0.6.1 | MIT OR Apache-2.0 | product |  | none | `f4987bdc12753382e0bec4a65c50738ffaabc998b9cdd1f952fb5f39b0048a96` |
| `walkdir` | 2.5.1 | Unlicense OR MIT | product and build | yes | none | `b42e295b7452c4604982280d8586001fcad9b8b201cac67bca9771e7a7475403` |
| `wnaf` | 0.14.1 | Apache-2.0 OR MIT | product |  | none | `795ca18b3fdb5e62bf982199278341ddcf7ebf7d32e25e212ad05d496e95f6fa` |
| `x-wing` | 0.1.1 | Apache-2.0 OR MIT | product | yes | `hazmat`, `zeroize` | `01576e56599d01d75c5efcd5b30fa5de29e776f5a225e43fbf8c92c7302d4c8b` |
| `x25519-dalek` | 3.0.0 | BSD-3-Clause | product |  | `default`, `precomputed-tables`, `static_secrets`, `zeroize` | `e7e8131a03190127fb2263afc72b322ecadae46b6ff8c6f399ff5d02f5559af6` |
| `zeroize` | 1.9.2 | Apache-2.0 OR MIT | product |  | `alloc`, `default`, `zeroize_derive` | `85ccff8a4805aba1eaa4cd4afcd49f7557dd2cf5fd79ffc37f8959466effc5aa` |
| `zeroize_derive` | 1.5.0 | Apache-2.0 OR MIT | build |  | none | `3c50655cbb0fe3fc43170059e702f1ce5e19b84cec58dc87b037a09935c2f328` |

The resolution also gives 12 packages that a lock file would name and this target does not compile. They are not part of the set.

- Fetched, never compiled: `pkcs8` 0.11.0, `spki` 0.8.1, `zerovec` 0.11.9, `zerofrom` 0.1.8.
- In the lock file, never fetched for this target: `bitflags` 2.13.2, `curve25519-dalek-derive` 0.1.1, `fiat-crypto` 0.3.0, `r-efi` 7.2.0, `redox_syscall` 0.5.18, `winapi-util` 0.1.11, `windows-link` 0.2.1, `windows-sys` 0.61.2. `bitflags` is compiled when `rusqlite` is in the same workspace; no record admits it for that yet.

Their checksums:

| Package | Version | SHA-256 of the package |
|---|---|---|
| `pkcs8` | 0.11.0 | `451913da69c775a56034ea8d9003d27ee8948e12443eae7c038ba100a4f21cb7` |
| `spki` | 0.8.1 | `7ef958a98b9d5da290cfc78946e9f3e61e1e62a18db0d92cac0b83cc161491a9` |
| `zerovec` | 0.11.9 | `f58a2799cfe9a1670c7ea8edbd52ef8edb93cb37a7f83bf31ba9e35d9dae6a40` |
| `zerofrom` | 0.1.8 | `0ec05a11813ea801ff6d75110ad09cd0824ddba17dfe17128ea0d5f68e6c5272` |
| `bitflags` | 2.13.2 | `3ded4057c258ba199e2d26386d3af3780957ecaee6c4ef4041c6b4b8b97c0b06` |
| `curve25519-dalek-derive` | 0.1.1 | `f46882e17999c6cc590af592290432be3bce0428cb0d5f8b6715e4dc7b383eb3` |
| `fiat-crypto` | 0.3.0 | `64cd1e32ddd350061ae6edb1b082d7c54915b5c672c389143b9a63403a109f24` |
| `r-efi` | 7.2.0 | `985ede7b27e96936c369ba18787c9178af0ef38d130792fc88e936242a7071c4` |
| `redox_syscall` | 0.5.18 | `ed2bf2547551a7053d6fdfafda3f938979645c44812fbfcda098faae3f1a362d` |
| `winapi-util` | 0.1.11 | `c2a7b1c03c876122aa43f3020e6c3c3ee5c05081c9a00739faf7503aeba10d22` |
| `windows-link` | 0.2.1 | `f0805222e57f7521d6a62e36fa9163bc891acd422f971defe97d64e70d0a4fe5` |
| `windows-sys` | 0.61.2 | `ae137229bcbd6cdf0f7b80a31df61766145077ddf49416a728b02cb3921ff3fc` |

## Amendment (2026-12-27): what Kexat's code may call, and seven rules for calls that no crate protects

**Status.**

Accepted in part on 2026-12-31 (maintainers): the parts that item 8 of the amendment of 2026-12-30 on admission in groups names. The rest is Proposed. It changes no version, no feature and no allowlist entry, and it admits no crate. It touches how cryptography is called, so a cryptography decision is recorded for it before the merge. The parts that are still Proposed are for the maintainers to accept, together with the rest of the amendment of 2026-12-26 and the later groups: this amendment uses `zeroize` beyond the place that the table of this ADR names, and as that may be a change of the dependency allowlist, it is treated as one (AGENTS.md section 8).

**Context and problem.**

Item 5 of the amendment of 2026-12-26 asks for a list of what Kexat's code may use of the 140 packages, and for a check of the build that refuses everything else. The pinned crates also leave some callers unprotected: a call compiles, no message appears, and the program can be wrong or stop. The [audit record](../../third_party/crypto-crates/AUDIT.md) names four such places, the [reading of `rusqlite`](../../third_party/sqlcipher/rusqlite-0.44.0.md) three more, and the [reading of the product code of 25 crates](../../third_party/crypto-crates/PRODUCT_CODE.md) names the calls that Kexat must avoid.

**Requirements and constraints.**

- The list allows only what an accepted ADR admits, and only what release 0.1 needs (IMPLEMENTATION_PLAN 3.6).
- A rule is written only where a mistake would otherwise pass unnoticed, and it has a named check.
- No new third-party tool (ADR 0054) and no new security claim (SEC section 11).

**Options considered.**

1. **Every Kexat crate may name a package.** Rejected: more callers make a longer list, and a reviewer has to know each of them.
2. **Only a list of forbidden calls.** Rejected: a dangerous call that nobody listed passes.
3. **Four crates, one function for each use, and a list of the items it calls.** Chosen.

**Trade-off analysis.**

A thin layer of functions buys a short list, and the duties of a caller are met in one place. Rules 2 and 3 also forbid harmless uses, because a rule without exceptions is easier to check. Rule 1 can stop a build after a compiler update, which is better than a panic on the owner's Mac.

**Security and operational implications.**

No threat of the threat model and no claim of SEC section 11 changes.

**Evidence.**

- VERIFIED (the published packages at the pinned versions, read on 2026-12-27), the items of the list: `getrandom` `src/lib.rs` :37, :88; `hkdf` `src/lib.rs` :27, :94, :174; `hmac` `src/lib.rs` :20, :37; `crypto-common` `src/lib.rs` :169; `digest` `src/mac.rs` :17, `src/digest.rs` :19-35, `src/lib.rs` :98; `sha2` `src/lib.rs` :19, :36, :48; `hybrid-array` `src/lib.rs` :757-787; `subtle` `src/lib.rs` :138, :313, :348, :521; `chacha20poly1305` `src/lib.rs` :149, :189, :192; `aead` `src/lib.rs` :27, :225, :240; `inout` `src/inout_buf.rs` :18; `ed25519-dalek` `src/verifying.rs` :175, :367, `src/errors.rs` :104; `ed25519` `src/lib.rs` :327; `zeroize` `src/lib.rs` :253, `src/stack.rs` :49.
- VERIFIED (the same), the rules and the notes below the list: `cpufeatures` `src/aarch64.rs` :11-21, :121-127, :170-171; `sha2` `src/sha512.rs` :63; `keccak` `src/lib.rs` :18; `subtle` `src/lib.rs` :153-156, :207-209, :236-245, :513-526, :557-565; `zeroize_derive` `src/lib.rs` :60-71, :105-107; `zeroize` `src/lib.rs` :219; `hpke` `Cargo.toml` :250-253; `chacha20` `src/backends/neon.rs` :132-142; `inout` `src/inout.rs` :189-223; `ed25519-dalek` `src/signing.rs` :337, :657-671, :866, `src/hazmat.rs` :84-93; `libc` `src/unix/bsd/apple/mod.rs` :3455, :4620-4633, `src/unix/bsd/mod.rs` :539-564.
- VERIFIED (reading of `rusqlite` 0.44.0, 2026-12-27, findings 1, 2 and 7, with their lines): rules 5 to 7. What a bound `CString` stores was read and not run.
- VERIFIED (audit record, 2026-12-27): Rust 1.100.1 sets `sha3` for `aarch64-apple-darwin`.
- VERIFIED (Clippy book, "Lint Configuration", and the Clippy source of Rust 1.100.1, read on 2026-12-27): `disallowed-methods`, `disallowed-types` and `disallowed-macros` are lists of what is refused.
- UNVERIFIED: that any tool names every use of a listed package and of the three `rusqlite` calls; what macOS answers to the two queries of rule 1 from a role account or inside a sandbox (`SA/S-2` records it).

**Decision.**

1. **Four Kexat crates may name a package of the 140 in 0.1.** They are `kexat-crypto`, `kexat-sys`, `kexat-backup` and the program `kexat`. Every other Kexat crate names none in its manifest. Where it needs one of these uses, it calls a function of `kexat-crypto`, `kexat-sys` or `kexat-backup` that its row in IMPLEMENTATION_PLAN 3.6 lets it link.
   - Each use has one function of Kexat.
   - No public item of these four crates carries a type, a trait or an error of a listed package, and none is re-exported.
   - The packages that each may name. A name is allowed once the condition of a row in item 2 that uses it is met; `p256`, `hpke` and `x25519-dalek` need no row and no condition:

     | Crate | Packages |
     |---|---|
     | `kexat-crypto` | `chacha20poly1305`, `ed25519-dalek`, `getrandom`, `hkdf`, `hmac`, `sha1`, `sha2`, `subtle`, `zeroize`; with `chacha20poly1305` also `poly1305` and `cipher`, and `p256`, `hpke` and `x25519-dalek`, all five for their features only |
     | `kexat-sys` | `libc`, `zeroize` |
     | `kexat-backup` | `age` |
     | `kexat` | `sha2` |
2. **The list.** Each row is one function, with every item that it may use. An implementation of a standard trait counts as an item; dropping a listed type is always allowed. A row with a condition allows nothing until the condition is met. An item that is not here enters by an amendment of this ADR. Tests are not bound by the list.

   | Crate | Function | Items | Condition | What the function makes sure of |
   |---|---|---|---|---|
   | `kexat-crypto` | Random bytes | `getrandom::fill`, `getrandom::Error` | none | It refuses an empty buffer and returns the error; the buffer is not used after one |
   | `kexat-crypto` | Key derivation | `hkdf::Hkdf<sha2::Sha256>` with `new` and `expand`, `hkdf::InvalidLength` | none | It runs inside the wipe function below. Salt, input key and registered label (ADR 0016) have types of their own. The input key has its fixed length. The error is returned |
   | `kexat-crypto` | SHA-256 | `sha2::Sha256`; `new`, `update` and `finalize_into` of `sha2::Digest`; `From<&mut [u8; 32]>` for `&mut Array` | none | The result goes into the caller's array. It hashes a secret, or data that holds one, only inside the wipe function below |
   | `kexat-crypto` | HMAC-SHA256 | `hmac::Hmac<sha2::Sha256>`; `KeyInit::new_from_slice`, `Mac::update`, `digest::FixedOutput::finalize_into`; `digest::InvalidLength`; the conversion of the row above, all as `hmac` and `digest` hand them out | The amendment "TOTP for 0.1", which confirms `hmac`, is accepted | It runs inside the wipe function below. It refuses an empty key. The result goes into the caller's array |
   | `kexat-crypto` | Comparison of tags, tokens and digests | `ct_eq` of `subtle::ConstantTimeEq` on `[u8]`; `subtle::Choice`, only through `bool::from` | none | It takes two arrays of one fixed size, never slices |
   | `kexat-crypto` | Seal and open | `ChaCha20Poly1305` or `XChaCha20Poly1305` of `chacha20poly1305`, the one that the ruling names; `KeyInit::new_from_slice` with its `InvalidLength`; `encrypt_inout_detached` and `decrypt_inout_detached` of `AeadInOut`; `aead::inout::InOutBuf` from `&mut [u8]`; `Error`; the conversions between arrays and `Array` for nonce and tag | PRD OQ-109 is ruled on | It checks the length cap first, takes the associated data as a required argument with a type of its own, and works in place on the caller's buffer. It seals nothing when `getrandom` returns an error. It runs inside the wipe function below |
   | `kexat-crypto` | Signature of the update manifest | `VerifyingKey` with `from_bytes` and `verify_strict`, `Signature` with `from_bytes`, and `SignatureError`, all of `ed25519_dalek` | none | It takes the compiled-in key only (ADR 0041) and every byte after the signature |
   | `kexat-crypto` | TOTP code | The items of HMAC-SHA256, also with `sha1::Sha1` and `sha2::Sha512` and the conversions for their sizes; `ct_eq` of `subtle::ConstantTimeEq` on `u8`, and `conditional_assign` of `subtle::ConditionallySelectable` on `u8` with the `Choice` that `ct_eq` returned | The three TOTP amendments of 2026-12-22 are accepted | What those amendments say |
   | `kexat-crypto` | Wipe after a computation | `zeroize_stack` of `zeroize`; `Zeroize::zeroize` on `[u8]` | none | The computation runs in a function marked `#[inline(never)]` that writes its result into the caller's buffer and returns no secret; its caller then calls `zeroize_stack::<N>`. `N` is above the stack depth measured in the release build and fits the stack of the smallest thread that calls it |
   | `kexat-sys` | Drop of the secret buffer, and wipe of a borrowed `&mut [u8]` | `Zeroize::zeroize` of `zeroize` on `[u8]` | none | Rule 3. The second is for a buffer that another package owns: `kexat-store` overwrites `Data::Owned` of `rusqlite` with it before the drop, also after an error |
   | `kexat-sys` | Calls of macOS | `libc`: none settled. Each function, type and constant enters with the call of IMPLEMENTATION_PLAN 3.6 that needs it | The amendment that lists them | Rule 4 |
   | `kexat-backup` | Backup files | `age`: none settled. Its product code has not been read for this list | PRD OQ-183 is decided, and an amendment lists the items | Nothing yet |
   | `kexat` | SHA-256 of a backup file (ADR 0059 item 21) | The items of SHA-256 above | none | It hashes no secret. The hash of the import set covers secrets, and enters when ADR 0059 settles it |

   - **The wipe does not wait for the TOTP amendments.** The table of this ADR admits `zeroize` inside the secret buffer type. This amendment also admits it for the wipe row, for the wipe of a borrowed buffer in `kexat-sys`, for key derivation, sealing, opening and the hash of a secret. It only adds wiping.
   - **Why sealing and opening are wiped too.** On this target `chacha20` makes eight blocks of keystream to use one, the block with the one-time key among them, and wipes none, and `inout` passes the plaintext through local copies. The wipe is best effort, as for the others; the memory search, `SA/S-21` for 0.1 and `F2/S-2` for 0.2, shows what stays.
   - **Ed25519 signing has no row.** SSH is not in 0.1 (ADR 0059 item 17). When a row for it enters, loading the key runs inside the wipe function as signing does: each leaves the expanded key on the stack.
   - **`p256`, `hpke` and `x25519-dalek` have no row.** 0.1 has no approval signature, and no record gives Kexat's code a use of the other two in the first release. Like `poly1305` and `cipher`, the three stand in the manifest of `kexat-crypto` for their features only: the full list of the amendment of 2026-12-26 rests on those requests, `ecdsa` among its packages. Until their group is admitted, the three stand in no manifest (amendment of 2026-12-30, admission in groups, item 5).
3. **What the check at M1 must show.**
   - **Packages.** A script reads `cargo metadata` and compares the normal and build dependencies of every Kexat crate on the 140 packages, by the name of the package and not by an alias, with the pairs of the table of item 1 whose condition is met at that time. It fails on any other pair. Dependencies for tests only are left out.
   - **Items.** It covers every Kexat crate of each released program, not only the four. It runs for `aarch64-apple-darwin` with the features and the `--cfg` of that program's release build. It works from the list of item 2 and fails on every use of a listed package that is not in it: a function, a method with the type that it is called on, a type with its type arguments, an enum variant, a macro, an implementation of a trait, a constant, a static, a field, a module, a trait, whatever its kind. It fails in the same way on the calls of `rusqlite` that rules 5 to 7 name. A use with no name in the source counts too: `==`, an ordering, `{:?}`, `*` and a derived trait, where they call into a listed package. A use that the check cannot name fails too, and so does a listed item used outside the crate and function of its row.
   - **Proof.** For each call below, a small test program that makes it is refused, by the item check. So is a test program for each use with no name in the source that item 3 names. There is at least one such program for each kind of use that "Items" names, and one each for a listed item used in another function and in another of the four crates. One more test names a package from a crate that may not, and one a package whose condition is still open. The tests run again after each change of the toolchain. If one of them passes the check, no release is built.
   - **The calls to be refused.**
     - `chacha20poly1305`: `Aead::encrypt`, `Aead::decrypt`, `AeadInOut::encrypt_in_place`, `AeadInPlace`, the generic `ChaChaPoly1305` with another cipher.
     - `hkdf`: `SimpleHkdf`, `from_prk`, `expand_multi_info`.
     - `hmac`: `SimpleHmac`, `SimpleHmacReset`, `block_api`, `Mac::verify_slice`, `Mac::verify_truncated_left`, `Mac::verify_truncated_right`, `CtOutput::into_bytes`.
     - `sha1` and `sha2`: `block_api`, `SerializableState`, `Sha1` outside the TOTP function.
     - `ed25519-dalek`: every verification other than `verify_strict` of `VerifyingKey`: `Verifier` and `MultipartVerifier` on `VerifyingKey` and on `SigningKey`, and `SigningKey::verify`; also `VerifyingKey::default`, a `VerifyingKey` from an `EdwardsPoint`, and `SigningKey` as a whole.
     - `getrandom`: `u32`, `u64`, `SysRng`.
     - `subtle`: `Choice` from a `u8`, `unwrap_u8`, `CtOption`, `BlackBox`, `conditional_swap`.
     - `zeroize`: `Zeroizing`, `zeroize_flat_type`, both derives.
     - `hybrid-array`, reached through the others: `from_slice`, `from_mut_slice`, `clone_from_slice`.
     - `libc`: the four functions of rule 4.
     - `rusqlite`: `Connection::deserialize_read_exact`, `Connection::busy_handler`, and a `CString` or a `&CStr` given as a value to bind, its type written or inferred.
     - `poly1305`, `cipher`, `p256`, `hpke` and `x25519-dalek`: every item, with at least one test program for each of the five.
     - An amendment that admits another package adds its calls here.
4. **The tool for items is chosen at M1**, under ticket [#436](https://github.com/quiet-node/kexat/issues/436), by trying candidates against the tests of item 3. None has been tried.
5. **Clippy and review are not enough.** Item 5 of the amendment of 2026-12-26 asks for a check of the build that works from a list of what is allowed. The package check is one. For items, Clippy only knows what is refused, and a review is no check of the build. Without an item check that passes item 3, no code that calls these packages or `rusqlite` is released. Rules 2 to 7 rest on that check, and no rule rests on an entry of Clippy.
6. **Plain bytes.** AGENTS.md section 7.2 rules how secret bytes are compared, in every crate, and this amendment changes nothing in it. In the four crates a reviewer refuses `==`, an ordering, `{:?}` and the derives of `Debug`, `PartialEq` and `PartialOrd` on bytes of a secret, a tag or a digest, and the comparison function of item 2 is the only comparison. One exception: `kexat` compares the SHA-256 of a backup copy with `==`, since the hash of a ciphertext is public.
7. **Seven rules.**
   1. **`cpufeatures` 0.3.1: no Kexat program for Apple silicon is built without the compiler's `sha3` feature.** Without it, the first use of SHA-512 or Keccak asks macOS about the processor, and panics when macOS refuses the query or does not know the name.
      - **Rule.** `kexat-types`, which every program links, holds a compile-time check that stops the build when the target is Apple silicon and `target_feature = "sha3"` is not set. A build that stops there is raised as a question; the check is not removed.
      - **What nothing else catches.** A later compiler or another processor setting can drop the feature without a warning.
      - **Checked by.** Every build for Apple silicon. A test build for Apple silicon with `sha3` turned off fails with the message of the check, at M1 and after each change of the toolchain.
   2. **`subtle` 2.6.1: Kexat code never makes a `Choice` from a number.**
      - **Rule.** A `Choice` comes only from a `ct_eq` that the list names. `Choice::from(n)` and `n.into()` are not used.
      - **What nothing else catches.** The type accepts every `u8`, and only debug assertions look at the value. In a release build a `Choice` of 2 mixes the bits of both values in a selection and counts as true, and so does its negation. Between two `Ordering` values the selection can be undefined behaviour, without `unsafe` in the calling code.
      - **Checked by.** The item check, `Choice::from(n)` and an `n.into()` whose type is only inferred alike.
   3. **`zeroize` 1.9.2 and `zeroize_derive` 1.5.0: Kexat code uses neither `derive(Zeroize)` nor `derive(ZeroizeOnDrop)`.**
      - **Rule.** The secret buffer (AGENTS.md section 7.2) wipes its bytes in a `Drop` written by hand. Every other type keeps its secret in that buffer.
      - **What nothing else catches.** `derive(Zeroize)` alone writes no `Drop`, and the compiler says nothing. `derive(ZeroizeOnDrop)` writes one, but Kexat does not ask for the feature behind both macros: they are there because `hpke` turns it on.
      - **Checked by.** The item check for the two macros. A reviewer checks the `Drop` of the buffer.
   4. **`libc` 0.2.192: `kexat-sys` calls neither `CMSG_NXTHDR` nor `FD_SET`, `FD_CLR` and `FD_ISSET`.**
      - **Rule.** Code waits for descriptors with `poll`, not `select`. Code that receives a file descriptor over a socket (SA 4.2) is not in 0.1 (ADR 0060) and has no row in this list. It enters by an amendment of this ADR before it is written, which says how it reads the control messages without `CMSG_NXTHDR`, which message it accepts, and how every descriptor that arrives is closed, after a truncated or malformed message too.
      - **What nothing else catches.** A loop over control messages never ends at a stated length of 0, and the `FD_` functions panic for a negative descriptor and for one of 1024 or more, which many open connections can lead to. The ban on panics in AGENTS.md section 7.3 names Kexat's own calls, and this panic is inside `libc`.
      - **Checked by.** The item check.
   5. **`rusqlite` 0.44.0: Kexat code never calls `Connection::deserialize_read_exact`.**
      - **Rule.** The other two ways to load a database image, `deserialize` and `deserialize_bytes`, do not have the fault.
      - **What nothing else catches.** The function needs no `unsafe`, and hands uninitialized memory to the reader of its caller. That memory can hold old decrypted pages, and a reader that looks at it is undefined behaviour.
      - **Checked by.** The item check.
   6. **`rusqlite` 0.44.0: Kexat code never calls `Connection::busy_handler`.**
      - **Rule.** Waiting for a lock is set with `busy_timeout`.
      - **What nothing else catches.** The function needs no `unsafe`, and a handler that reaches its own connection can free itself while it runs, or be entered twice. Both are undefined behaviour.
      - **Checked by.** The item check.
   7. **`rusqlite` 0.44.0: Kexat code never binds a `CString` or a `&CStr`.**
      - **Rule.** Text is bound as `&str`, bytes as `&[u8]`.
      - **What nothing else catches.** The binding compiles and returns no error, and other text is stored.
      - **Checked by.** The item check. One test binds a `&str` and a `&[u8]` and reads both back unchanged.

**When this starts.** The functions of item 1, the package check, the item check and the check of rule 1 come with the first product build (M1), and each test with the code that it covers. This amendment writes none of them.

**Consequences and accepted compromises.**

- Five rows of the list wait for more than the acceptance of this amendment; each waits for the ruling or the amendment that its row names.
- Rules 5 to 7 are not all that the reading of `rusqlite` asks of the calling code. Its other conditions stay in that record.
- The rule on `==` and `{:?}` for plain bytes rests on a reviewer.

**Revisit conditions.**

- A new version of a package of the list or of `rusqlite`.
- No tool passes the tests of item 3.
- Release 0.2, which needs rows for the approval signature and SSH.
- Another crate of the list starts to ask `cpufeatures` for a feature that macOS has to answer.

## Amendment (2026-12-30): the AEAD of the value seal (PD-180)

PRD OQ-109 is answered (PRD PD-180, 2026-12-30): XChaCha20-Poly1305 with a fresh random 24-byte nonce from `getrandom`. It applies to the value seal, the K_val wrap and, in 0.2, the inner slot D wrap. The AEAD row of this ADR, item 7 of its TOTP amendment and item 1 of its amendment on the TOTP seed record are read with it. The type is `XChaCha20Poly1305` of the pinned `chacha20poly1305`. No package, version or feature changes, and HPKE and `age` keep their own ciphers. In the list of what Kexat's code may call (amendment of 2026-12-27, Proposed), the type that the ruling names is `XChaCha20Poly1305`; `ChaCha20Poly1305` is then not on the list. The bytes are in the ADR 0013 amendment of 2026-12-30.

## Amendment (2026-12-30): the clock range of a TOTP code (Proposed)

Item 5 of the amendment of 2026-12-22 on TOTP refuses a clock that is out of range and gives no number. This is the range.

- **In range.** Every whole number of seconds since 1970-01-01 00:00:00 UTC from 0 to the largest u64. The time step is that number divided by the period of 30 or 60 seconds, rounded down. It is never larger than the number itself, so it always fits the 8-byte counter, and no step of the calculation can overflow.
- **Whole seconds.** A reading with a fraction is rounded down, toward the past, before the check. Half a second before 1970 is then second -1 and out of range.
- **Refused with `clock_error`.** A reading before 1970, a reading that failed, and a reading that does not fit a u64. No code is made and no time step is guessed.
- **No smaller limit.** A clock that is wrong but in range gives a wrong code, which the website refuses. A limit such as a latest year would not find that error and could refuse a right clock.
- **Vectors.** Second 0 and the largest u64, each with both periods, give a code. Tests with a test clock, not vectors: a reading one second before 1970, one half a second before 1970 and a failed reading are each refused, and no code leaves the core; a reading of 59.5 seconds gives the code of second 59.

No construction, key or guard changes, and no security claim is added.

## Amendment (2026-12-30): the `libc` calls of the secret buffer

**Status.**

Accepted 2026-12-30 (an engineering matter, PRD PD-112), and in force since 2026-12-31, when the parts of the amendment of 2026-12-27 that it needs were accepted. It adds two rows to the list of that amendment. It changes no version, no feature and no allowlist entry of `libc`.

**Context and problem.**

The list of the amendment of 2026-12-27 settles no item of `libc`, and an item that is not on the list may not be called. The secret buffer of `kexat-sys` has to lock its memory (AGENTS.md section 7.2), and a program that holds a secret has to switch core dumps off. Without these rows neither can be written.

**Requirements and constraints.**

- Only what the first code of the vault needs. Every other call of macOS still waits for its own amendment.
- The same items work on macOS, where the product runs, and on Linux, where the T1 tests run.

**Options considered.**

1. **Pages of its own for each buffer, from `mmap`.** Chosen.
2. **Memory of the Rust allocator, aligned to a page, with `mlock` and `munlock`.** It needs fewer items of `libc`. Rejected: the code would have to know the page size of each system, and a failed `munlock` would leave locked memory in the hands of the allocator.
3. **`mlock` on ordinary heap memory.** Rejected: two secrets can share a page. On Linux one `munlock` ends every lock on that page, so the end of one buffer would unlock the other.

**Trade-off analysis.**

Option 1 has more names on the list but fewer calls that can fail at the end of a buffer: `munmap` gives the memory back and ends the lock in one step. The price is at least one page for each buffer, however short the secret is.

**Security and operational implications.**

No threat of the threat model and no claim of SEC section 11 changes. A lock is meant to keep the pages out of swap while the buffer lives. It does not cover the sleep image or copies elsewhere, and SEC section 11.1 rules out neither the swap file nor the sleep image. A child process that `fork` makes holds a copy of the memory without the lock until it starts its own program, and the wipe in the parent does not reach that copy; the list holds no `fork`. The core dump limit stops only the dump that the system writes. It does not stop a crash report, a debugger or root.

**Evidence.**

- VERIFIED (published packages `libc` 0.2.191 and 0.2.192, read on 2026-12-30): both hold every item, with the same values for macOS. The lines of 0.2.191: `src/unix/mod.rs` :98 (`rlimit` with its two fields), :1295 (`mlock`), :1305 (`mmap`), :1317 (`munmap`); for macOS `src/unix/bsd/mod.rs` :591 (`setrlimit`) and `src/unix/bsd/apple/mod.rs` :2353, :2354, :2384, :2386, :2503, :2771 (the constants); for Linux the same names in `src/unix/linux_like/`. `src/lib.rs` :232 hands on `c_void` from `core::ffi`.
- VERIFIED (manual pages of macOS in Apple's published xnu source, read on 2026-12-30): `mlock` rounds the length up to whole pages, and `munmap` unlocks (`mlock(2)`); `mmap` reports an error with `MAP_FAILED`, refuses a length of zero, and takes -1 as the file descriptor of anonymous memory (`mmap(2)`); a user may lower the hard limit but not raise it again, and the limits also hold for each process that the program creates (`getrlimit(2)`).
- VERIFIED (Linux man-pages 6.20, read on 2026-12-30): `munmap` removes a lock, locks do not stack, a child process does not inherit them, and suspending the computer writes its memory to disk regardless of them (`mlock(2)`); `munmap` can fail for lack of memory (`mmap(2)`); `MAP_ANON` is another name for `MAP_ANONYMOUS`, and portable code passes -1 and an offset of 0 with it (`mmap(2)`); the limit for core dumps is not enforced for a dump that is piped to a program (`core(5)`).
- UNVERIFIED: how much memory macOS lets a process of a role account lock. The manual page names a limit for the process and one for the system, and no number.

**Decision.**

These two rows join the list in item 2 of the amendment of 2026-12-27, under all of its rules. One point differs: the first row covers two functions, because `munmap` is needed when the constructor fails and in `Drop`. Its row "Calls of macOS" stays for every other call.

| Crate | Function | Items | Condition | What the function makes sure of |
|---|---|---|---|---|
| `kexat-sys` | Locked memory of the secret buffer: its constructor and its `Drop` | `libc::mmap`, `munmap`, `mlock`, `PROT_READ`, `PROT_WRITE`, `MAP_PRIVATE`, `MAP_ANON`, `MAP_FAILED` | none | It refuses a length of zero and one over its cap before any call. It asks for new memory only: a null address, -1 as the file descriptor, an offset of 0, and no flag or protection beyond the ones listed. It compares the result with `MAP_FAILED`, not with null. It hands the memory out only after `mlock` has succeeded. When `mlock` fails, it gives the memory back and returns an error, never an unlocked buffer. At the end it first wipes the whole length that was asked for, used or not, by the function of the row "Drop of the secret buffer", and calls `munmap` after that, with the address and length of the `mmap` call. When `munmap` fails, the wiped memory stays where it is: the code does not panic and does not use it again |
| `kexat-sys` | No core dump | `libc::setrlimit`, `rlimit` with its fields `rlim_cur` and `rlim_max`, `RLIMIT_CORE` | none | It sets the soft and the hard limit to 0 and returns an error when the call fails. Every Kexat program that can hold a secret calls it before it holds one, and does not go on after an error |

Three items are left out on purpose:

- **`munlock`**, because `munmap` ends the lock on both systems.
- **`getrlimit`**, because `setrlimit` reports a failure itself. A test may read the limit back: tests are not bound by the list.
- **`c_void`**, because `core::ffi::c_void` is the same type.

**Consequences and accepted compromises.**

- A program that Kexat starts inherits the limit of 0. On macOS it writes no core dump either.
- On Linux the limit does not stop a core dump that the system pipes to a program. The product does not run there; the tests that do hold only made-up values.
- When the system refuses to lock more memory, Kexat gets no buffer, and the operation that asked for it fails.

**Revisit conditions.**

- macOS refuses to lock the memory that the vault needs.
- A new version of `libc`.

## Amendment (2026-12-30): admission in groups, and the first group

**Status of this amendment: accepted 2026-12-31 (maintainers).** They approved the admission in groups and the first group on 2026-12-30, and what Kexat's code may call, the wider use of `zeroize` included, on 2026-12-31 (AGENTS.md section 8). Because its subject is cryptography, a cryptography decision is recorded for it before the merge. It admits nothing by itself: the entries in `third_party/ALLOWLIST.md`, `deny.toml` and `supply-chain/` do.

**Context and problem.** Item 4 of the amendment of 2026-12-26 on exact versions lets an admission cover only all 140 packages of its list. 85 of them come in through `age` alone, which serves the backup, and PRD OQ-183 on `age` is open. The vault itself, its keys, its value seal and its anchor, needs 23. As the text stands, the vault waits for a decision about the backup, and packages enter long before any code uses them.

**Options considered.**

1. **All 140 at once, as written.** Rejected: 117 packages without a use, and OQ-183 first.
2. **In groups, each with its own list.** Chosen. Less outside code at any time, and each approval is about something that is needed now.
3. **One package at a time.** Rejected: the packages of the first group depend on each other, and none of them is of use alone.

**Decision.**

1. **Groups.** The set is admitted in groups. An admission covers exactly the packages that its group lists, each at its version, checksum and features. One package more or less, another version, another checksum or another feature ends the admission of that group until this ADR is amended. This replaces, in item 4 of the amendment of 2026-12-26, the sentence that an admission covers exactly the 140 packages. A later group has its own list in an amendment of this ADR, which also names each package of an earlier group that gains a feature through it.
2. **The first group** is the table below: 10 packages that Kexat's manifests name, each with its default features off, and 13 that these bring in. For these 23 packages, items 1, 2 and 5 of the amendment of 2026-12-26 are accepted with this amendment, with the features of this table, and with `libc` and `getrandom` as item 3 says. For all other packages that amendment stays Proposed. The memory search that its item 1 asks for, on the key that a message uses once, runs in `SA/S-21` for 0.1 and in `F2/S-2` for 0.2.
3. **`libc` is 0.2.191**, not 0.2.192. It is the version that the rule of three weeks gave on the day of that choice, no fault is known in it, and its build script has [its own record](../../third_party/build-helpers/libc-0.2.191.md). `getrandom` stays at 0.4.4, which has been three weeks old since 2026-12-28.
4. **`hmac`** is in the first group for two uses: inside `hkdf`, which is built on it, and for the anchor MAC, HMAC-SHA256 as ADR 0016 defines it. This settles the pending confirmation of `hmac` for these two uses. For the anchor MAC, the condition of the row "HMAC-SHA256" in the amendment of 2026-12-27 on what Kexat's code may call counts as met. Every further use, one-time codes included, waits for its own record as before.
5. **Manifests.** Until their group is admitted, no manifest of Kexat names `age`, `ed25519-dalek`, `hpke`, `p256`, `sha1` or `x25519-dalek`, also not for a feature only. For `p256`, `hpke` and `x25519-dalek` this replaces what the amendment of 2026-12-27 says in item 1 (no condition, and the row of `kexat-crypto`) and in the note below its list: nothing in the first group needs them. `kexat-crypto` may name `chacha20poly1305`, `cipher`, `getrandom`, `hkdf`, `hmac`, `poly1305`, `sha2`, `subtle` and `zeroize`, with `poly1305` and `cipher` for their features only; `kexat-sys` may name `zeroize`, and `libc` for the calls that an accepted amendment lists; the program `kexat` may name `sha2` once its row in the amendment of 2026-12-27 is accepted. Each name still waits for the condition of its row there. No manifest names one of the other packages of the table.
6. **Lock file.** The first lock file of the product workspace that holds an outside package is compared with this table instead of the list of 140. It also names `r-efi` `=7.2.0`, which `getrandom` asks for on UEFI systems. It is never built, and its entry is on the list of packages that are never built (ADR 0013).
7. **Notices of the makers.** Before each admission, each change of a version and each release, the security notices that the source repository of every package publishes on GitHub are read, beside RustSec and OSV. Many of them never reach the other two.
8. **What Kexat's code may call.** Of the amendment of 2026-12-27 on what Kexat's code may call, these parts are accepted with this amendment: in item 1, everything for `kexat-crypto` and `kexat-sys`; in item 2, the rows "Random bytes", "Key derivation", "SHA-256", "HMAC-SHA256" for the anchor MAC only, "Comparison of tags, tokens and digests", "Seal and open", "Wipe after a computation" and "Drop of the secret buffer, and wipe of a borrowed `&mut [u8]`", each under its own condition, with the notes below the table that concern them; and items 3 to 7. The rows for the update manifest, for the TOTP code, for `kexat-backup` and for `kexat` stay Proposed, and so does the use of `zeroize` for them. The row "Calls of macOS" still allows nothing by itself: the calls of `libc` come with their own amendments. Rule 4 also holds for `libc` 0.2.191, which has the same four functions. The refused test programs of item 3 for a package of a later group are due when that group is admitted, since no manifest names the package before.

| Package | Version | Named by | Features | Key or secret | Licence | Published | SHA-256 of the package |
|---|---|---|---|---|---|---|---|
| `aead` | `=0.6.1` | `chacha20poly1305` | `alloc` | yes | MIT OR Apache-2.0 | 2026-06-17 | `1973cfbc1a2daf9cf550e74e1f088c28e7f7d8c1e1418fb6c9dc5184b7e84c99` |
| `block-buffer` | `=0.12.2` | `cipher`, `digest` | `zeroize` | yes | MIT OR Apache-2.0 | 2026-12-07 | `b0f73270c90b44a606fe795a9343b4dcdde2ba004e100a2657480afc6c70dfd7` |
| `cfg-if` | `=1.0.5` | `chacha20`, `getrandom`, `sha2` | none | no | MIT OR Apache-2.0 | 2026-09-16 | `4e7648175b45a9a48536d676f68d918270699102aa8dab5496df06904c914600` |
| `chacha20` | `=0.10.2` | `chacha20poly1305` | `cipher`, `xchacha`, `zeroize` | yes | MIT OR Apache-2.0 | 2026-08-27 | `65c35e4b699c7e15ccbe7ee35c005e4fc0a278d22238a2857e6ce2dadeda1b06` |
| `chacha20poly1305` | `=0.11.0` | Kexat | `alloc`, `zeroize` | yes | Apache-2.0 OR MIT | 2026-06-28 | `9b89e1c441e926b9c82a8d023f6e1b7ae0adcfaa7d621814e4d60789bac751cb` |
| `cipher` | `=0.5.2` | Kexat | `block-buffer`, `stream-wrapper`, `zeroize` | yes | MIT OR Apache-2.0 | 2026-05-19 | `e8cf2a2c93cd704877c0858356ed03480ff301ee950b43f1cbe4573b088bfa6c` |
| `cmov` | `=0.5.4` | `ctutils` | none | yes | Apache-2.0 OR MIT | 2026-05-28 | `0c9ea0ac24bc397ab3c98583a3c9ba74fa56b09a4449bbe172b9b1ddb016027a` |
| `cpufeatures` | `=0.3.1` | `sha2` | none | no | MIT OR Apache-2.0 | 2026-08-26 | `5ca28b0ae3115b884660db4118d803791fd6756b6e88f39c0f3f7859060d7566` |
| `crypto-common` | `=0.2.2` | `aead`, `cipher`, `digest`, `universal-hash` | `zeroize` | yes | MIT OR Apache-2.0 | 2026-05-19 | `ce6e4c961d6cd6c9a86db418387425e8bdeaf05b3c8bc1411e6dca4c252f1453` |
| `ctutils` | `=0.4.8` | `digest`, `universal-hash` | none | yes | Apache-2.0 OR MIT | 2026-11-02 | `261af4dc7a06ea8a527a8717d8cbba3417530d6ea14e1edb3de6b67806be474f` |
| `digest` | `=0.11.3` | `hmac`, `sha2` | `block-api`, `default`, `mac`, `zeroize` | yes | MIT OR Apache-2.0 | 2026-05-03 | `f1dd6dbb5841937940781866fa1281a1ff7bd3bf827091440879f9994983d5c2` |
| `getrandom` | `=0.4.4` | Kexat | none | yes | MIT OR Apache-2.0 | 2026-12-07 | `5f75376cdd048a779756122d303fbc591883b726d51683b0d6f681990d188f3f` |
| `hkdf` | `=0.13.0` | Kexat | none | yes | MIT OR Apache-2.0 | 2026-03-30 | `4aaa26c720c68b866f2c96ef5c1264b3e6f473fe5d4ce61cd44bbe913e553018` |
| `hmac` | `=0.13.0` | Kexat | `zeroize` | yes | MIT OR Apache-2.0 | 2026-03-29 | `6303bc9732ae41b04cb554b844a762b4115a61bfaa81e3e83050991eeb56863f` |
| `hybrid-array` | `=0.4.15` | `block-buffer`, `crypto-common`, `inout` | `zeroize` | yes | MIT OR Apache-2.0 | 2026-09-08 | `27f864f10dfb56725ce5ce5472bc52252c8f93a4ab86327122cebf62c5f59a17` |
| `inout` | `=0.2.6` | `aead`, `cipher` | none | yes | MIT OR Apache-2.0 | 2026-11-07 | `3a580c13f0ffc335ef42dd3f6b1a41b726051c5e1656d9a3aa6fddb3c5dfbbf9` |
| `libc` | `=0.2.191` | Kexat | none | no | MIT OR Apache-2.0 | 2026-10-16 | `65cd87c9a6d60536580b316ad985726104730a5151c99845f2490428ef91240a` |
| `poly1305` | `=0.9.1` | Kexat | `zeroize` | yes | Apache-2.0 OR MIT | 2026-07-08 | `6e2d0073b297041425c7c3df6eb4792d598a15323fe63346852b092eca02904c` |
| `sha2` | `=0.11.3` | Kexat | `zeroize` | yes | MIT OR Apache-2.0 | 2026-11-30 | `820083d430c52864bf834423fc988cbcf61685d6f9d22a765a64e3f6cfe3521c` |
| `subtle` | `=2.6.1` | Kexat | none | yes | BSD-3-Clause | 2024-06-24 | `13c2bddecc57b384dee18652358fb23172facb8a2c51ccc10d74c157bdea3292` |
| `typenum` | `=1.20.1` | `hybrid-array` | `const-generics` | no | MIT OR Apache-2.0 | 2026-05-29 | `b6f5e870be6c3b371b77fe0ee0bafb859fa4964b4404c27de1d380043c4dda20` |
| `universal-hash` | `=0.6.1` | `poly1305` | none | yes | MIT OR Apache-2.0 | 2026-02-27 | `f4987bdc12753382e0bec4a65c50738ffaabc998b9cdd1f952fb5f39b0048a96` |
| `zeroize` | `=1.9.2` | Kexat | `alloc` | yes | Apache-2.0 OR MIT | 2026-11-17 | `85ccff8a4805aba1eaa4cd4afcd49f7557dd2cf5fd79ffc37f8959466effc5aa` |

The table is for `aarch64-apple-darwin`. "Key or secret" is the mark of item 6 of the ADR 0044 amendment of 2026-12-30. The four without it: `cfg-if` is one macro that picks code at build time, `cpufeatures` asks the system what the processor can do, `typenum` holds numbers as types and is given no value of a key or a secret, and `libc` declares the calls of the system.

**Security and operational implications.** No guard, no threat and no claim of SEC section 11 changes. The group has no macro package. Two of its packages run code during a build, the build scripts of `libc` and `getrandom`; in the set of 140 it is 71. One package holds source files that a program wrote and that this build compiles: `typenum`; a script checked its long tables ([audit record](../../third_party/crypto-crates/AUDIT.md)). Which packages have been read in full, and what that reading did not check, is in the [reading record](../../third_party/crypto-crates/PRODUCT_CODE.md). A package with the mark that has no complete reading enters with an exemption, and its reading is due before the first real secret (ADR 0044).

**Evidence.** Read on 2026-12-30.

- VERIFIED: Cargo 1.100.1 resolves a manifest that names the 10 packages, together with `rusqlite` as ADR 0013 pins it, to these 23 packages, the 12 of that ADR and 10 that are never built, each with the checksum of the crates.io index. `cargo tree` gives the features of the table for `aarch64-apple-darwin`, and the same packages for `x86_64-unknown-linux-gnu`. Nothing was compiled.
- VERIFIED: no version of the table is yanked, and each published package has the checksum of the table.
- VERIFIED: neither RustSec (commit `55fbfd28`) nor OSV has an open notice for a version of the table.
- VERIFIED: of the notices in the source repositories, one describes code of a version in the table: `block-buffer` 0.12.2 ([pull request 1642](https://github.com/RustCrypto/utils/pull/1642)). It does not reach Kexat (reading record), so 0.12.2 stays, for the reason that the amendment of 2026-12-26 gives for `hpke`: 0.12.3 was 12 days old on 2026-12-30. The other notices for `block-buffer`, `cmov`, `inout` and `sha2` are fixed in the versions of the table.
- VERIFIED by reading: XChaCha20-Poly1305 is part of `chacha20poly1305` 0.11.0 without a feature of its own, so the table covers the cipher of PRD PD-180.
- UNVERIFIED: that the group compiles and gives the right results. The first build and the known-answer vectors show that.

**Consequences and accepted compromises.** The vault can be built while the questions on the backup, the update check and one-time codes are open. The maintainers are asked once for each group. A package that two groups share can gain features with the second one, so its reading may have to be extended then.

**Revisit conditions.** Those of the amendment of 2026-12-26, for the packages of the table.

## Amendment (2026-12-31): limits of the secret buffer in plainer words

**Status of this amendment: accepted 2026-12-31 (an engineering matter, PRD PD-112).** The amendment of 2026-12-30 on the `libc` calls of the secret buffer is accepted and keeps its text. Where one of the six points below is more exact, that point holds. No call, version, feature or allowlist entry changes, and no claim of SEC section 11 changes.

1. **Programs that Kexat starts.** That the list has no `fork` says something about `libc` only. The standard library starts a program with `posix_spawn` where it can and with `fork` in the other cases, among them a hook that runs before the start, another user or group, and a changed `PATH` with a program name that has no slash. After a `fork` the child holds an unlocked copy of the buffers until its program starts. How the code that starts programs deals with this is settled with that code.
2. **Who switches core dumps off.** The duty in the row "No core dump" is one of the Rust programs of Kexat that can hold a secret. The Swift app does not link `kexat-sys` (ADR 0044) and is not covered by that row.
3. **When the wipe runs.** Only `Drop` wipes. A process that ends without it, by an abort, a signal or `_exit`, leaves its buffers unwiped, and the memory goes back to the system as it is.
4. **Core dumps on macOS.** With the default settings of macOS, the limit of 0 stops the core dump of a program that Kexat starts too. macOS also has a setting, off by default, that hands dumps to the crash reporter instead of the kernel. Whether the crash reporter keeps to the limit is UNVERIFIED.
5. **Guard pages are left out on purpose.** The buffer has no pages without access before and after it, so `mprotect` is not on the list. The rest of the code is safe Rust, which checks its bounds, and no record asks for such pages. A read or a write past the end by faulty `unsafe` code would not be stopped by them here.
6. **Sleep on Linux.** The manual page speaks of the suspend mode of laptops and of some desktop computers, not of every computer.

**Evidence.** VERIFIED on 2026-12-31 by reading: the standard library of Rust 1.100.1, `library/std/src/sys/process/unix/unix.rs` :469-476 (point 1); Apple's published xnu source, `bsd/kern/kern_core.c` :94, `bsd/kern/kern_sig.c` :3131 and `bsd/kern/kern_exit.c` :856 (point 4). VERIFIED on 2026-12-30: `mlock(2)` of Linux man-pages 6.20 (point 6).

## Amendment (2026-12-31): corrections before the secret buffer

**Status of this amendment: accepted 2026-12-31 (an engineering matter, PRD PD-112).** The accepted amendments of 2026-12-30 on admission in groups and of 2026-12-31 on the limits of the secret buffer keep their text. Where a point below is more exact, that point holds. No call, version, feature or allowlist entry changes, no claim of SEC section 11 changes, and nothing Proposed becomes accepted.

1. **Which notes are accepted.** Item 8 of the amendment on admission in groups accepts "the notes below the table that concern them". Of the four notes below the list in item 2 of the amendment of 2026-12-27, these are the first two: the wipe does not wait for the TOTP amendments, and sealing and opening are wiped too. The note on Ed25519 signing stays Proposed. The note on `p256`, `hpke` and `x25519-dalek` is not accepted: item 5 of the amendment on admission in groups replaces it, and until their group is admitted, no manifest names them.
2. **What `kexat-crypto` may name.** Item 8 there accepts item 1 of the amendment of 2026-12-27 for `kexat-crypto`, and item 5 there limits its packages. Item 5 decides: only the nine packages that it lists.
3. **Older text on `hmac`.** Where another record calls `hmac` pending or names it as Proposed, among them the amendment of ADR 0016 that reads it with this ADR, that is settled for two uses, inside `hkdf` and for the anchor MAC. Every other use still waits.
4. **When the wipe does not run.** Point 3 of the amendment on the limits names an abort, a signal and `_exit`. `std::process::exit` belongs to them. Nor does the wipe run for a buffer that is leaked (`mem::forget`, `Box::leak`, `ManuallyDrop`) or held in a `static`. So no buffer of a secret is leaked or held in a `static`, and a program of Kexat that decides to end, by a return from `main` or by whichever call, first wipes the buffers that it holds, those of its other threads included. A panic, which ends the process in every shipped build (ADR 0055, item 9), a memory fault, any other abort that the program did not decide on and a signal that ends it are no such decision: after them the buffers stay unwiped, as point 3 there says. How far that goes when a thread hangs, and in which order the core and the courier do it, is a matter of ADR 0061 and ADR 0057, both Proposed.
5. **Core dumps of the Swift app.** Point 2 there says that the row "No core dump" does not cover the app. The app of 0.2 shows values and the recovery key, so it needs a rule of its own, which is set with the design of the app and before it holds a secret. Release 0.1 has no app.
6. **`fork` on macOS.** Point 1 there holds for macOS as for Linux: a lock on memory does not pass to the child.

**Evidence.** VERIFIED on 2026-12-31 by reading: Apple's page `mlock(2)` in its published xnu source (tag `xnu-12377.121.6`), `bsd/man/man2/mlock.2` :100-101, says that the child of a `fork` does not inherit locked mappings (point 6); the documentation of `std::process::exit` in Rust 1.100.1, `library/std/src/process.rs` :2503-2506, says that no destructor runs, and [the reading record](../../third_party/crypto-crates/PRODUCT_CODE.md) lists the same cases for `zeroize` (point 4).

## Amendment (2026-12-31): a crate for tests only may name seven packages

**Status.** Accepted 2026-12-31 (maintainers). The maintainers decide it, because it adds a name to the crates that may use a package of this ADR (amendment of 2026-12-27, item 1; amendment of 2026-12-30 on admission in groups, item 5). They accepted on 2026-12-31 that `kexat-known-answers` is the fifth name on the list of crates of the amendment of 2026-12-27, for tests only and never in a release, and that the packages of the first group may enter the repository step by step (item 7). On the same day they accepted that the crate names `cipher`, `poly1305` and `zeroize` for a feature alone (item 1), which the amendment of 2026-12-27 treats as a change of the allowlist for `zeroize` at a further place. Because the subject is cryptography, a cryptography decision is recorded for this amendment before the merge.

**Context and problem.** Known answers have to show that the admitted packages compute what they should, before any code of `kexat-crypto` exists. The ADR 0059 amendment of 2026-12-30 on PRD PD-177 (item 4) sets this order for the published vectors of the first group and for the ciphertext of the value seal and of the `K_val` wrap. ADR 0042 (amendment of 2026-12-30, item 4) adds that the verdict of the design pass on these two layouts stays provisional while the test of the two seals is not green, and `kexat-crypto` waits for that pass. The test calls `chacha20poly1305`, `hkdf`, `hmac` and `sha2`. Only `kexat-crypto` may name the first three, and it may not exist yet. So today the test has no place.

**Requirements and constraints.**

- The test runs before `kexat-crypto`, and every condition on `kexat-crypto` stays as it is.
- No package of this ADR gets into a program by a new way.
- The test does not grow into a second place for product cryptography.

**Options considered.**

1. **A crate of its own that holds the test and nothing else.** Chosen.
2. **`kexat-crypto`, begun early with tests only.** Rejected: PRD PD-174 (d) and ADR 0042 keep the whole crate behind the design pass, not only its functions.
3. **A crate under `experiments/`.** Rejected: a green run there is no evidence for the cryptography gate (ADR 0042, amendment of 2026-12-25).
4. **Wait for the design pass.** Rejected: the pass and the test would wait for each other.

**Trade-off analysis.** Option 1 adds one name to a short list, and a check has to hold its limits. The other three options loosen a gate, give no evidence or never end.

**Decision.**

1. **The crate.** `kexat-known-answers` in `crates/`. It may name `chacha20poly1305`, `hkdf`, `hmac` and `sha2`, which it calls, and `cipher`, `poly1305` and `zeroize`, which it names for a feature alone: `zeroize` of the first two and `alloc` of the third. No other package of the tree switches these on, and the first group lists them. Default features are off for all seven, and every package of the tree then has the version, checksum and features of that group, so that the test runs the code that the vault will use. All seven are under `[dev-dependencies]` only. It has no other dependency, inside or outside Kexat, and no build script.
2. **What it holds.** One test. It compares the output of the packages with published vectors and with the sealed bytes of `Vectors/known-answers/`. The inputs of the seals come from the files in `Vectors/0.1/` as finished bytes. Where a file gives a long input by a rule, such as one byte repeated, the test makes the bytes by that rule and compares their SHA-256 with the one in the file. Refusals belong to the test as well: the packages have to reject every case that a file marks as invalid and, for each seal, every changed input that `refused_changes` in `Vectors/known-answers/seals.json` describes. The format byte is not among them: a package never sees it. The library file is empty but for its description, `#![no_std]` and `#![forbid(unsafe_code)]`.
3. **What it does not hold.** No function builds associated data, a label, a nonce or a layout of Kexat, and none derives a key of Kexat. Besides a long input of item 2, the one thing the test puts together is the stored form of a seal, from the format byte, the nonce and the output of the package, because that is what ADR 0042 asks it to compare.
4. **Nobody depends on it, and it is never released.** No package and no program names it in any dependency table, and no release holds it.
5. **The check.** A check in CI holds one table for every Kexat crate: which outside packages its manifest may name, and in which dependency table. The entry of `kexat-known-answers` is the seven packages under `[dev-dependencies]`, and no manifest may name `kexat-known-answers` in any dependency table. The list of members in the root manifest names it. A row of this ADR that is still Proposed is not in the table. A test of the check plants a fault of each kind and expects a failure. The check is on `main` before the crate. An example, a benchmark, a program or a build script of this crate would be one more program, and the first two would get the packages. So the check also holds the list of its files: the manifest, the library file and the files in `tests/known_answers/`, which are the one test. Any other file fails. That the library file stays empty and that the manifest names no further target is for review.
6. **No gate opens by itself.** PRD PD-174 (d), as PRD PD-177 (d) changed it, and ADR 0042 keep their words. A green test takes away the word "provisional" from the verdict on the two layouts and nothing else.
7. **The list of a group and `Cargo.lock`.** These are two things, and items 1 and 6 of the amendment on admission in groups treat them apart. The list is what was approved. Whoever adds a line to it, drops one or alters one has a new list, and that needs an amendment. The `Cargo.lock` of the workspace is what its build takes. Each of its entries from outside the repository has to be in an approved list with the same version and checksum: the list of an admitted group, the packages of ADR 0013 or the packages that are never built. An entry that is in none of them is an error. `Cargo.lock` holds no features, so they are compared for the build itself: a package that has one more or one fewer than its line is an error too. A line of the list without an entry is no error: no crate uses that package yet. With `kexat-known-answers` as the first crate, `getrandom` and `subtle` are such lines, and 21 of the 23 have an entry. `r-efi`, which item 6 there names for the first lock file, has none either, because `getrandom` alone brings it. The change that adds one of these entries is compared in the same way and has the dependency checks of `F2/S-5` to pass (ADR 0059, amendment of 2026-12-30, item 3).
8. **Its end.** The first pull request that adds `kexat-crypto` moves the test, with every case, to `crates/kexat-crypto/tests/`. The same pull request deletes `kexat-known-answers`. What is left of it stands on paths that may not change together with a crate (AGENTS.md section 12): its entry in the check, which changes alone, and what IMPLEMENTATION_PLAN and SYSTEM_ARCHITECTURE say of it. Linked pull requests delete these and merge directly after the first one. From the merge of the first on, items 1 to 6 allow nothing, and no pull request may use the entry that is left; item 7 stays.

**Security and operational implications.** No guard, construction, key, version, feature or allowlist entry changes, and SEC section 11 gains no claim. Cargo does not build the dev-dependencies of a package for another package, and nothing depends on this one, so no program links more than before. The packages are compiled for the test on the machines of CI earlier than they would be otherwise; the checks on outside packages run before that, as for every other crate. One limit concerns features. A test run of the whole workspace gives each package the features that any member asks for, those for tests included. If another crate forgets to ask for `alloc`, such a run does not show it; a build of that crate alone does.

**Evidence.**

- VERIFIED (ADR 0042, amendment of 2026-12-30, items 3 and 4 and "Security implications"; ADR 0059, amendment of 2026-12-30 on PRD PD-177, items 3 to 5; PRD PD-174 (d) and PD-177 (d); read on 2026-12-31): the order and the two conditions that block each other.
- VERIFIED (Cargo Book, "Specifying Dependencies", read on 2026-12-31): dev-dependencies are used to compile tests, examples and benchmarks, and are not passed on to packages that depend on this one.
- VERIFIED (Cargo Book, "Dependency Resolution", read on 2026-12-31): a build of several packages of a workspace unifies the features that all of them ask for; separate builds avoid it.
- VERIFIED (resolved with Cargo on 2026-12-31 for `aarch64-apple-darwin` and `x86_64-unknown-linux-gnu`, nothing compiled): with these seven names, the lock file holds 21 packages, each at the version and checksum of the first group, and on `aarch64-apple-darwin` each has the features of that group.
- UNVERIFIED: that the packages give the expected bytes on x86-64 and on Apple silicon. The test shows it.

**Consequences and accepted compromises.** For a short time the list of crates that may name a package of this ADR has a fifth name, for tests only. The rows of `kexat-backup` and the program `kexat` on that list stay Proposed. The first pull request of `kexat-crypto` has one more thing to do.

**Revisit conditions.** `kexat-crypto` may begin before the test is on `main`; or a later group of packages needs its published vectors before the crate that uses it exists.

## Amendment (2026-12-31): what the known-answer test changes and puts together

**Status of this amendment: accepted 2026-12-31 (an engineering matter, PRD PD-112).** It takes effect with the merge of the pull request that adds it. The amendment of this date on a crate for tests only, which the maintainers accepted, keeps its text. Where a point below is more exact, that point holds. It allows the test nothing that item 2 of that amendment does not already ask for. No package, feature, version, allowlist entry or byte of a layout changes, and no claim of SEC section 11 changes. A cryptography decision is recorded for it before the merge.

**Context.** Two items of that amendment describe the test of `kexat-known-answers`. Set beside the files in `Vectors/`, three of their statements are wrong or leave something out: one would let a test skip a byte, one asks the packages for refusals that are not theirs, and one forbids what a correct test has to do.

**Decision.**

1. **The format byte (item 2).** ADR 0013 calls it the format version in the wrap. It stands in two places. As the first byte of the stored form it is for Kexat's own code to check, and no package gets it. So the test does not change it there. In the associated data of the value seal and of the `K_val` wrap it is one byte among the others (ADR 0013, amendment of 2026-12-30 on XChaCha20-Poly1305). There the test changes it as it changes each other byte, and the package has to refuse. The numbers in `refused_changes` of `Vectors/known-answers/seals.json` count this change.
2. **The cases marked as invalid (item 2).** This means the published files under `Vectors/known-answers/`. The refusals listed in `Vectors/0.1/` are rules of Kexat, for example that an identifier is not all zeros. No package knows these rules, so this test does not run those cases; the code that holds the rule is tested with them.
3. **What the test may put together (item 3).** The list is complete with these four, and anything else needs an amendment:
   - a long input that a file gives by a rule;
   - a changed input of a refusal, made from an accepted input by the changes that `refused_changes` describes;
   - the messages of a chain, where a published file defines each message by the results before it, as `SHA256Monte.rsp` does;
   - the stored form of a seal, to compare it.

   Where a published file lists a ciphertext and its tag apart, the test compares them apart. The first sentence of item 3 stays as it is: associated data, labels, nonces and layouts come as finished bytes from the files, and no key of Kexat is derived.

**Evidence.** VERIFIED on 2026-12-31 by reading the files of this repository: `Vectors/0.1/value_seal.py` lists the format byte as a field of the associated data of both layouts; the entry of the 3-byte seal in `seals.json` counts 142 refused changes, one for each byte of the key (32), the associated data (65), the nonce (24), the ciphertext (3) and the tag (16), and two for the length of the stored form; `Vectors/known-answers/cavp/README.md` describes the chain.

**Options considered.** Leaving the three statements to the pull request that brings the test. Rejected: its reviewers have to hold the test to item 3, and as written a correct test does not meet it.

**Consequences and accepted compromises.** The list of item 3 names more than the old sentence did, but nothing new: the first two entries stand in item 2, the chain is in a published file that item 2 has the test compare with, and the stored form was named before. The ban that keeps product cryptography out of the crate does not change.

**Revisit conditions.** A new vector file that needs something else put together; the end of the crate (item 8 of that amendment).

## Amendment (2026-12-30): the `libc` items for opening a private file

**Status.**

Accepted 2026-12-31 by the CTO session (PRD PD-112, PD-144); the ADR 0008 amendment of 2026-12-30 on access control lists says on what basis, and that the checks count only together with the ADR 0008 amendment of 2026-12-22, which is Proposed. It adds two rows to the list of the amendment of 2026-12-27. For `kexat-sys` that list is accepted (item 8 of the amendment on admission in groups). The lint levels that let `kexat-sys` hold `unsafe` code are in force (ADR 0047, amendment of 2026-12-31). It changes no version, no feature and no allowlist entry of `libc`.

**Context and problem.**

The core has to open the key file, `CURRENT` and their folders without following a link, and has to know that they belong to its own account (ADR 0008, amendments of 2026-12-22 and 2026-12-30; ADR 0016, amendment of 2026-12-30 on `CURRENT`). The Rust standard library offers a safe way to pass flags to an open call, but not the values of the flags, and it has no call for the own user id.

**Options considered.**

1. **Three items of `libc`, and the standard library for the rest.** Chosen.
2. **Calls relative to an open folder (`openat`, `renameat`).** Rejected: they guard against another account that swaps a folder in the path. Only the core's account and root can do that here, and neither is stopped by it. The standard library has such calls only in an unstable form.
3. **The numbers of the flags in Kexat's own code.** Rejected: they differ between macOS and Linux, and between two processors on Linux.

**Decision.**

These two rows join the list in item 2 of the amendment of 2026-12-27, under all of its rules.

| Crate | Function | Items | Condition | What the function makes sure of |
|---|---|---|---|---|
| `kexat-sys` | Open a private file or folder | `libc::O_NOFOLLOW`, `O_NONBLOCK` | none | It opens read-only through the standard library with both flags. It makes the checks of ADR 0008 on the open descriptor, in their order, and gives back the open file, the check that failed or a read error. It reads nothing through a second look at the path. Only after a failed open does it ask the standard library what kind of entry the path names (`symlink_metadata`), to tell a refused entry from a read error (ADR 0016) without the error numbers of each system |
| `kexat-sys` | Own account | `libc::geteuid` | none | It takes nothing and cannot fail. The result is only compared: with the owner of an open file, with the recorded user id of the core's account, or with the user id of the peer on a local socket |

The read of an access control list is not in `libc`. `kexat-sys` declares `acl_get_fd_np` and `acl_free` of macOS itself, with the number of `ACL_TYPE_EXTENDED`, as ADR 0008 asks. Both are OS calls without a safe binding, which ADR 0044 ("Unsafe and FFI sites") puts into the one reviewed crate. The list in AGENTS.md section 7.1 names both this read and `geteuid` since the acceptance. The function that reads the list takes an open file. Its only callers are the function of the first row and the code that creates `vault.key`, `CURRENT.tmp` and `g<n>/`. The checks of the ADR 0036 amendment of 2026-12-22 on the install identity files and the folders above them have to read the entries of a list; they get their own row with that amendment.

**Security and operational implications.**

No threat of the threat model and no claim of SEC section 11 changes. `O_NOFOLLOW` looks at the last part of the path only, and only without a slash at its end. `data/` and `g<n>/` are checked on their own (ADR 0008); the install root and the folders above it are the subject of the ADR 0036 amendment of 2026-12-22 (Proposed).

**Evidence.** Read on 2026-12-30.

- VERIFIED (`libc` 0.2.191; 0.2.192 has the same items with the same values): `src/unix/mod.rs` :1182 (`geteuid`); for macOS `src/unix/bsd/mod.rs` :275 and :276 (the flags); for Linux the values differ between `x86_64` and `aarch64` (`src/unix/linux_like/linux/gnu/b64/`).
- VERIFIED (Rust 1.100.1, `library/std/src`): a new file with a mode and without replacing one, `O_CLOEXEC` on every open, the facts of an open file from its descriptor, rename and flush are all in the standard library (`sys/fs/unix.rs` :1235, :1247, :1266-1278, :1884). `fs::Dir` is unstable (`fs.rs` :187).
- VERIFIED (macOS `open(2)`, `xnu` main branch, and Linux `open(2)`): with `O_NOFOLLOW` the open fails when the last part of the path is a symbolic link.

**Consequences and accepted compromises.**

- On Linux there is no such access control list. A test there checks owner, mode and links only; with an exact mode of 0600 or 0700 a POSIX list gives no other account access, because its mask shows in the group bits (`acl(5)`).

**Revisit conditions.**

- The standard library gets a stable way to open relative to a folder, or to read an access control list.
- A new version of `libc`.

## Amendment (2026-12-31): three corrections to what the known-answer test may do

**Status of this amendment: Proposed** until the CTO session accepts it under PRD PD-112, with an approval comment that names the head commit of the pull request that adds this section; accepted with that comment. It is read with the amendment of this date "what the known-answer test changes and puts together", called the earlier amendment here. No package, feature, version, allowlist entry or byte of a layout changes, and no claim of SEC section 11 changes. A cryptography decision is recorded for it before the merge.

**Context.** The last sentence of point 3 of the earlier amendment can be read as if it took back a part of the list above it. Point 2 asks the packages to reject every case that a published file marks as invalid, but nine of these cases never reach the cipher. And the check of the HChaCha20 vector (ADR 0013, amendment of this date) changes an input that the list does not name.

**Decision.**

1. **The list is the exception (point 3).** Associated data, labels, nonces and layouts come as finished bytes from the files, except where the list of point 3 names the opposite: the test makes the changed inputs of a refusal, and it puts the stored form together. No key of Kexat is derived, without exception.
2. **Cases that never reach the cipher (point 2).** In `Vectors/known-answers/wycheproof/xchacha20_poly1305_test.json`, nine invalid cases have a nonce that is not 24 bytes long. The package takes the nonce as a type of 24 bytes, so these bytes cannot be handed to the cipher. The test shows for each of the nine that the conversion to this type fails, and it states their number apart from the 60 cases that the cipher itself refuses. The nine say nothing about the cipher. One changed input in `Vectors/known-answers/seals.json` is of the same kind: the seal of no byte, shortened by one byte, leaves 15 bytes for the tag, and the package takes a tag of 16. Every other changed input reaches the cipher.
3. **One more entry of the list (point 3).** For the check of the HChaCha20 vector, the test may flip one bit of the published subkey. With this entry the list has five, and it is complete again.

**Evidence.** VERIFIED on 2026-12-31 by reading: the file of Wycheproof has 60 tests with the mark `ModifiedTag` and 9 with the mark `InvalidNonceSize` (`Vectors/known-answers/wycheproof/README.md`); `chacha20poly1305` 0.11.0 defines `XChaCha20Poly1305` with a nonce size of 24 bytes (`src/lib.rs` :192).

**Options considered.** Putting the changed subkey into the vector file as finished bytes. Rejected: a reader would have to compare it with the published one to see what changed, and the test shows it in one line.

**Consequences and accepted compromises.** None beyond those of the earlier amendment.

**Revisit conditions.** Those of the earlier amendment.

## Amendment (2026-12-31): the `libc` items for the user id of a peer and for the clock

**Status.**

Accepted 2026-12-31 by the CTO session (PRD PD-112, PD-144). It adds two rows to the list of the amendment of 2026-12-27, whose part for `kexat-sys` is accepted. It changes no version, no feature and no allowlist entry of `libc`.

**Context and problem.**

Both ends of a local socket have to know the user id of the other end before the first byte (ADR 0044; ADR 0059, item 12). And the time limits on a socket have to go on while the Mac sleeps, so they are measured with the clock that AGENTS.md section 7.1 names, `mach_continuous_time`. An item of `libc` that is not on the list may not be called, and the items for both are missing.

**Options considered.**

1. **`getpeereid` of `libc`.** Chosen. It is the call that both records already name.
2. **`UnixStream::peer_cred` of the standard library.** Rejected: it is not stable in the pinned toolchain.
3. **`clock_gettime` of `libc` with `CLOCK_MONOTONIC_RAW`.** Chosen for the clock. On macOS it reads `mach_continuous_time` and gives the result in seconds and nanoseconds.
4. **`mach_continuous_time` itself.** Rejected: `libc` does not declare it, so Kexat would have to write the declaration and the conversion of its unit by hand, for the same clock.
5. **`Instant` of the standard library.** Rejected: on macOS it stands still while the Mac sleeps.
6. **`CLOCK_MONOTONIC`.** Rejected: on macOS it is the wall clock minus the time of the start, not a clock of its own.

**Security and operational implications.**

The rows make a required check and a required clock possible and loosen nothing. The user id tells accounts apart, not programs: a peer that runs in the same account passes.

**Evidence.**

- VERIFIED 2026-12-31 (published package `libc` 0.2.191, SHA-256 as in the list of the first group): `src/unix/bsd/mod.rs` :627 declares `getpeereid` with a descriptor and two pointers, for the user id and the group id. The package declares it for no Linux target.
- VERIFIED 2026-12-31 (Rust 1.100.1, `library/std/src/os/unix/net/stream.rs` :277): `peer_cred` carries the mark of an unstable feature.
- VERIFIED earlier ([R1](../research/tech/R1-macos-isolation-ipc.md), F-14): on macOS the user id is the one from the time of the connection.

- VERIFIED 2026-12-31 (the same package): `src/unix/bsd/apple/mod.rs` declares `clock_gettime` (:4674) and `CLOCK_MONOTONIC_RAW` (:2225), and no `mach_continuous_time`; `src/unix/linux_like/mod.rs` declares `clock_gettime` (:1918) and `CLOCK_BOOTTIME` (:439).
- VERIFIED 2026-12-31 (Apple's open source `Libc`, commit `71bbe350ab79eef58113991d817ccc6165061a64`, `gen/clock_gettime.c` :115, :116 and :167): `CLOCK_MONOTONIC_RAW` reads `mach_continuous_time`. Lines 148 to 156 show the calculation behind `CLOCK_MONOTONIC`. That the released macOS is built from this source is UNVERIFIED. The way the clock goes on during sleep is not tested on a Mac yet either.

**Decision.**

These rows join the list in item 2 of the amendment of 2026-12-27, under all of its rules.

| Crate | Function | Items | Condition | What the function makes sure of |
|---|---|---|---|---|
| `kexat-sys` | User id of the peer of a connected Unix socket | `libc::getpeereid`, `uid_t`, `gid_t` | macOS only | It borrows the connected stream, so the descriptor stays open during the call. It gives back the user id only when the call reports success, and otherwise an error. On every other system it always gives back an error. The caller closes the connection after an error or another user id than the one it expects |
| `kexat-sys` | Time since a fixed point, for the clock interface | `libc::clock_gettime`, `timespec`; `CLOCK_MONOTONIC_RAW` on macOS, `CLOCK_BOOTTIME` on Linux | none | It passes a structure of its own and reads it only when the call reports success. A failed call, or a number that does not fit, is an error and never a time of zero. The caller ends the wait after an error. It is not the wall clock and serves no date |

**Consequences and accepted compromises.**

- The Linux tests cannot run the real check. They use the seam that stands for it, and the macOS job runs the call itself.

**Revisit conditions.**

- The standard library makes `peer_cred` stable, or gets a clock that goes on during sleep on macOS.
- A new version of `libc`.

## Amendment (2026-12-31): the item check and Kexat 0.0.1

**Status.**

Accepted 2026-12-31 by the maintainers (PRD PD-186): that code merges before a check of the build exists is theirs to decide. It covers Kexat 0.0.1 only (ADR 0059, amendment of 2026-12-31) and takes effect with the merge of the pull request that adds it.

**Context and problem.**

The amendment of 2026-12-27 on what Kexat's code may call says that the item check comes with the first product build, and that no code goes into a release without it. The check compares every call of a listed package with the list and is not written yet. Kexat 0.0.1 is the first build of product code, and it is published as a pre-release on GitHub. So the check is due before its publication by the text as it stands. With the first product build it would also have to be there before the code merges, and that would stop the work on 0.0.1.

**Decision.**

1. The check is no condition for a merge of code for 0.0.1.
2. No build is published, and none reaches the owner, before the item check has passed on the code that it is built from. The sentence of 2026-12-27 on releases stays whole.
3. The list and rules 1 to 7 bind this code from its first line. Until the check runs, Clippy and the review of each change look for calls outside the list, which is weaker and replaces nothing.
4. A call that the check finds in merged code is corrected before the programs go out. The list is not widened to let it pass.

**Security and operational implications.**

A forbidden call can be on `main` for some days. No program with such a call is published or runs on a Mac of the owner.

**Revisit conditions.**

- The check cannot be ready in time for 0.0.1. Then 0.0.1 comes later, not without the check.

## Amendment (2026-12-31): three uses that the item check found, and the size of the stack wipe

**Status of this amendment: accepted 2026-12-31 (CTO session, PRD PD-112, PD-144).** It completes the list of what Kexat's code may call where an accepted record already describes the call. It changes no package, no version and no feature.

**Context and problem.** Item 3 of the amendment of 2026-12-27 counts each field and each constant of a listed package as a use of its own. It also covers C functions that `kexat-sys` declares itself. The item check therefore refuses three uses that accepted records describe:

- The row "Time since a fixed point, for the clock interface" (amendment of 2026-12-31 on the user id of a peer and the clock) names the type `libc::timespec` without its fields.
- ADR 0008 (amendment of 2026-12-30, point 1) lets a file pass only when `acl_get_fd_np` answers with no list and the error `ENOENT`. The amendment of 2026-12-30 on opening a private file says that `kexat-sys` declares `acl_get_fd_np` and `acl_free` itself, but only in the text below its table. No row holds the two functions or the constant.
- ADR 0013 (amendment of 2026-12-26 on a failed first start) compares the result of `sqlite3_initialize` with `SQLITE_OK`. The ADR 0044 amendment of 2026-12-26 allows the call and does not name the constant.

The row "Wipe after a computation" (amendment of 2026-12-27) asks for a size above the measured stack depth, and no record says which size that is.

**Options considered.**

1. **Name each item for the one function that needs it.** Chosen. The row on core dumps names the fields of its type in the same way.
2. **Read a type as allowed with all its fields, and a package with all its constants.** Rejected: it would widen every row of the list at once.
3. **Write the numbers of the two constants into Kexat's own code.** Rejected: a number says less than its name, and the check would no longer show the use.

**Decision.**

1. **Clock.** The items of that row also include `tv_sec` and `tv_nsec`, the fields of `timespec`. The function sets both to zero before the call and reads them only after the call reports success. The rest of the row stays.
2. **No access control list.** This row joins the list in item 2 of the amendment of 2026-12-27, under all of its rules.

   | Crate | Function | Items | Condition | What the function makes sure of |
   |---|---|---|---|---|
   | `kexat-sys` | Read whether an open file has an access control list | `acl_get_fd_np(int, unsigned int) -> void *` and `acl_free(void *) -> int` of macOS, declared in this function; `libc::ENOENT` | macOS only; the comparison with `ENOENT` may be a function of its own, whose test runs on every system | It takes an open file and asks for the type `ACL_TYPE_EXTENDED`. Only the answer "no list" with the error `ENOENT` lets the file pass. Every list, an empty one too, and every other error is a refusal (ADR 0008). A list that it was given goes back once through `acl_free`, and nothing reads it |

   Who may call it stays as the amendment of 2026-12-30 says.

3. **Start of SQLite.** The one function of `kexat-sys` that calls `sqlite3_initialize` may also use `SQLITE_OK` of `libsqlite3-sys`, only to compare the result of that call with it. `libsqlite3-sys` is not among the 140 packages of the list, so this is no row of it. ADR 0013 and the ADR 0044 amendment of 2026-12-26 keep ruling on the call.
4. **Size of the stack wipe.** `N` is 16,384 bytes for `kexat-crypto`. The rule of the row stays: `N` is above the stack depth measured in the release build and fits the stack of the smallest thread that calls it. The first measurement gives 1,920 bytes for the deepest path (Evidence), so the size is large enough for key derivation, sealing and opening. It is no measurement of a finished program. The depth is measured again in the finished `kexatd` before a program goes out, and after a change of a package or of the release build.

**Security and operational implications.** No guard, no claim of SEC section 11 and no score of the threat model changes. The three uses hold a time, public numbers and the address of a list that nothing reads, and no secret. A size that is too small would leave parts of a key on the stack, which is why the measurement is repeated.

**Evidence.**

- VERIFIED (item check on code for `aarch64-apple-darwin`, 2026-12-31): it lists `tv_sec`, `tv_nsec`, `ENOENT`, `SQLITE_OK` and each function that `kexat-sys` declares itself as uses of their own.
- VERIFIED (check of the machine code of `kexat-crypto`, 2026-12-31, [run 52972119766](https://github.com/quiet-node/kexat/actions/runs/52972119766), jobs `linux` and `mac`, commit `937c414f`): a release build of the library alone, for `aarch64-apple-darwin`, compiled once on Linux and once on a hosted Mac with macOS 26. Both give the same depths. The deepest path is 1,920 bytes for key derivation, 1,712 for opening and 1,696 for sealing. The script adds up the stack along each path of calls and stops at a call that starts a panic, which ends the process. 1,024 of the 1,920 bytes are assumed for `bzero`, a function of the system, and not measured.
- UNVERIFIED: the stack of the smallest thread that will call `kexat-crypto`, because no merged program calls it yet.

**Consequences and accepted compromises.** Whoever keeps the list of the item check reads ADR 0013 and ADR 0044 for SQLite beside this record.

**Revisit conditions.** A measurement gives a depth near 16,384 bytes, a thread with a smaller stack calls `kexat-crypto`, or Kexat's code needs another call of `libsqlite3-sys`.

## Amendment (2027-01-01): the known-answer test lives in `kexat-crypto` from the start

**Status.** Accepted 2027-01-01 by the maintainers. It takes effect with the merge of the pull request that adds it. Because the subject is cryptography, a cryptography decision is recorded for it before the merge. "The earlier amendment" is the one of 2026-12-31 on a crate for tests only.

**Context.** The earlier amendment gave the known-answer test a crate of its own, `kexat-known-answers`, because the test had to be on `main` before any code of `kexat-crypto`. The ADR 0059 amendment of 2027-01-01 lets both arrive in one pull request, so the reason for that crate is gone.

**Decision.**

1. **No crate.** `kexat-known-answers` is never made. Items 1 to 6 and 8 of the earlier amendment allow nothing. What item 5 asks of the check for every other crate stays, and so does item 7; its count of entries was for that crate.
2. **The place.** The test is in `crates/kexat-crypto/tests/known_answers/` from the start, with every case. It uses only packages that the manifest of `kexat-crypto` names under `[dependencies]` anyway.
3. **The limits of the test.** What items 2 and 3 of the earlier amendment say about what the test holds and does not hold binds it at the new place, read with the two later amendments on it, "what the known-answer test changes and puts together" and "three corrections to what the known-answer test may do". The sentence of item 2 on an empty library file was about the crate and falls away. These limits are for the test, not for the library of `kexat-crypto`.

**Options considered.** Making the crate and moving its test afterwards, as item 8 of the earlier amendment planned. Not chosen: it takes several linked pull requests and ends with the same test in the same place.

**Security and operational implications.** One crate fewer may name a package of this ADR. No package, version, feature, allowlist entry or guard changes, and no claim of SEC section 11 changes.

**Evidence.** VERIFIED on 2027-01-01 by reading the manifest and the test in the pull request that adds this amendment: the test calls `chacha20poly1305`, `hkdf`, `hmac` and `sha2`, all four under `[dependencies]`, and the manifest has no `[dev-dependencies]`.

**Revisit conditions.** A later group of packages needs its published vectors before the crate that uses it exists.

## Amendment (2027-01-01): core dumps, and how `kexat` starts `kexatd`

**Status of this amendment: Proposed** until the CTO session accepts it under PRD PD-112, with an approval comment that names the head commit of the pull request that adds this section; accepted with that comment. It takes effect with the merge of the programs `kexat` and `kexatd`. It settles what two earlier amendments left to the code: the row "No core dump" of 2026-12-30, and point 1 of the amendment of 2026-12-31 on the limits of the secret buffer.

**Options considered.** A hook that runs in the child before the program starts: not chosen, because the standard library then uses `fork`. A start with fixed settings and no hook: chosen.

**Decision.**

1. **No core dump.** The call is now in `kexat-sys`, with the `libc` items of that row and no others. `kexatd` makes it before it opens anything, and ends if it fails. `kexat` of this change has one command, setup, which neither reads nor receives a secret, so it does not make the call. The first command of `kexat` that handles a secret brings it along.
2. **The start of `kexatd`.** `kexat` starts the file `kexatd` in the folder of its own program file, by absolute path and never by a search in `PATH`. The new process gets `HOME` as its whole environment and no input or output. `kexat` has no secret buffer, so a child could not inherit one even after a `fork`. With these settings there is no `fork` on macOS either. Numbers 0, 1 and 2 are replaced, which the tests with the real programs show: a pipe of the caller ends while `kexatd` runs on. A limit: another open file that the starter of `kexat` has not marked to close is passed on to `kexatd`. This is accepted, because the starter runs in the same account and holds that file already. A later command that holds a secret and starts a program judges this again.
3. **The smallest thread.** In `kexatd` only the main thread calls `kexat-crypto`. The depth of the stack is still to be measured in the finished `kexatd` before a program goes out.

**Security implications.** No call, package or feature is added to the lists of this ADR, and no security claim. `kexatd` holds the master key in memory as long as it runs. It has no stop command yet (ADR 0060, "the first two programs", point 3), so as a rule a signal ends it, and then nothing is wiped, as after an abort. That no core dump is written helps neither against a crash report nor against a debugger. Whoever can write into the folder of the two programs can replace `kexatd`. In 0.0.x that is every program of the owner's account if the folder belongs to it (PRD PD-186).

**Evidence.** VERIFIED 2027-01-01 by reading, not by a run: `library/std/src/sys/process/unix/unix.rs` of Rust 1.100.1 takes `posix_spawn` on macOS for an absolute path, an own process group and a changed folder when there is no hook, no other user and no other group.

**Revisit conditions.** The Rust version changes, or `kexat` starts another program.

## Amendment (2027-01-01): the input of a password in `kexat`

**Status of this amendment.** Points 1 to 5 and 7 are engineering matters and **Proposed** until the CTO session accepts them under PRD PD-112, with an approval comment that names the head commit of the pull request that adds this section; accepted with that comment. That the function of point 4 may be called in spite of its first limit in point 5, and all of point 6, are **accepted** 2027-01-01 by the maintainers' decision of 2027-01-01, recorded on ticket #733. The amendment takes effect with the merge of the command `kexat add`.

**Context.** `kexat add` is the first command of `kexat` that handles a secret. Two points of the amendment on core dumps and the start of `kexatd` wait for such a command: the call against core dumps, and whether a program that `kexat` starts could inherit a secret.

**Options considered.** For the order of point 2: to read the password first and start `kexatd` afterwards, which would need a proof that the started program inherits nothing; or to reach `kexatd` first. Chosen is the second, because there is then nothing to inherit. For the comparison of point 6: `subtle`, which would be one more direct package of `kexat`, or the comparison of the language. The options for the input are in ADR 0044, amendment of 2027-01-01 on hidden input.

**Decision.**

1. **No core dump.** `kexat add` makes the call of the row "No core dump" before it reads the first byte of a password, and ends without reading one if the call fails.
2. **The order.** `kexat add` connects to `kexatd`, and starts it if need be, before it makes a secret buffer. So no program that `kexat` starts can inherit a password, whichever way the standard library starts it. After that `kexat` starts no program.
3. **Where a password comes from.** The owner types it, or it comes from standard input with `--password-stdin`; never from an argument or from the environment, which other programs of the account may be able to see.
4. **The call for hidden input.** This row joins the list in item 2 of the amendment of 2026-12-27, under all of its rules.

   | Crate | Function | Items | Condition | What the function makes sure of |
   |---|---|---|---|---|
   | `kexat-sys` | Read a password at the terminal | `readpassphrase(const char *, char *, size_t, int) -> char *` of macOS and its flag `RPP_REQUIRE_TTY` (0x02), declared in this function; `libc::ENOTTY` | macOS only, and only for `kexat add` | It reads from the terminal and never from standard input. It allows one call at a time. It wipes the buffer and fills it with 0xFF before the call, and wipes it after every error. An entry of more than 1,000 bytes is an error, and so is every typed NUL. The system writes one NUL after what it keeps of the entry and nothing behind it, so a second NUL in the buffer was typed, or is left from what was typed before the program was stopped |

5. **Limits of hidden input.**
   - If macOS cannot switch the echo off, the function does not say so. The password then shows on the screen, and Kexat cannot tell the owner.
   - Once 1,024 bytes are typed, the terminal drops every further byte, Enter included. The owner has to erase some or press Ctrl-C. This is why the limit at the terminal is 1,000 bytes, while standard input and the message to `kexatd` take 1,024.
6. **Two typed entries.** `kexat add` asks for a password at the terminal twice and may compare the two entries with the comparison of the language, in one function that does nothing else. This holds for that check alone. A password from standard input is not compared with anything, and every other comparison of secrets or MACs uses `subtle`, as before.
7. **The saved name and username.** `kexat-store` compares them with those of the new login through one function of `kexat-crypto`, which uses `subtle` 2.6.1. The package is on the allowlist already, but it comes into `Cargo.lock` for the first time with this change. The row "Comparison of tags, tokens and digests" in item 2 of the amendment of 2026-12-27 takes only arrays of one fixed size, so this row joins that list, under all of its rules.

   | Crate | Function | Items | Condition | What the function makes sure of |
   |---|---|---|---|---|
   | `kexat-crypto` | Comparison of decrypted text | `ct_eq` of `subtle::ConstantTimeEq` on `[u8]`; `subtle::Choice`, only through `bool::from` | Only for the name and the username of a saved login | It takes two slices. With the same length every byte is compared. With different lengths the comparison ends at once, so the lengths are not hidden |

**Security implications.** A password given through standard input was in the program before `kexat` too, and Kexat does not control the copies there. In point 6 both entries come from one person and are in one process, so nobody can send guesses and measure the time. No security claim is added.

**Evidence.**

- VERIFIED 2027-01-01 by reading, not by a run: the call, its flag, the missing error of point 5, and the one NUL that is written after the entry (Apple's Libc 1752.120.2, `include/readpassphrase.h` and `gen/FreeBSD/readpassphrase.c`, there line 145, with the typed bytes written in lines 132 to 144); the 1,024 bytes (XNU 12377.121.6, `bsd/kern/tty.c` and `bsd/sys/syslimits.h`); that `libc` 0.2.191 does not declare the function.
- UNVERIFIED: that macOS 15, 26 and 27 all behave like these sources.

**Revisit conditions.** `kexat` starts a program after it has read a secret; `libc` declares the function; macOS reports that the echo stayed on; a second place wants to compare secrets without `subtle`.

## Amendment (2027-01-01): Argon2id for the master password

**Status of this amendment.** That the package for Argon2id may be used once it has been read is **accepted** 2027-01-01 by the maintainers' decision of that day, recorded on ticket #744, and so is that setup, add and list each ask for the master password. The rest is an engineering matter and **Proposed** until the CTO session accepts it under PRD PD-112, with an approval comment that names the head commit of the pull request that adds this section; accepted with that comment. Because the subject is cryptography, a cryptography decision is recorded for it before the merge. It holds for 0.0.x and admits nothing by itself: the entries in `third_party/ALLOWLIST.md`, `deny.toml` and `supply-chain/` do.

**Context.** The key file of 0.0.x is encrypted under a key made from the master password (ADR 0008, amendment "the key file under a master password"). A password is easier to guess than a random key, so each guess has to cost time and memory. Nothing in the set of this ADR does that for Kexat's own code.

**Options considered.** PBKDF2, for which the set has the parts already: not chosen, because it needs almost no memory, so a guess is cheap on special hardware. scrypt, which comes with `age`: not chosen, because the group of `age` is not admitted. Argon2id: chosen, the variant that RFC 9106 requires every implementation to support.

**Decision.**

1. **The construction.** Argon2id of RFC 9106 joins the set, for the key file of 0.0.x only. Its parameters and inputs are in the ADR 0008 amendment and are constants of the code.
2. **The packages.** This is a further group in the sense of item 1 of the amendment of 2026-12-30 on admission in groups.

   | Package | Version | Named by | Features | Key or secret | Licence | Published | SHA-256 of the package |
   |---|---|---|---|---|---|---|---|
   | `argon2` | `=0.6.0` | Kexat | `zeroize` | yes | MIT OR Apache-2.0 | 2026-08-27 | `134c52ddac6d63c576bef8168db10c83c49c26444ecbc68060fef078925a901c` |
   | `blake2` | `=0.11.0` | Kexat, `argon2` | `zeroize` | yes | MIT OR Apache-2.0 | 2026-08-26 | `5b5d4d889834ee8ecfc0f8426ad30faf7cdcb10f741a8e6d7224d95325479f6f` |
   | `base64ct` | `=1.8.3` | `argon2` | none | no | Apache-2.0 OR MIT | 2026-01-12 | `2af50177e190e07a26ab74f8b1efbfe2ef87da2116221318cb1c2e82baf7de06` |

   All have their default features off. `alloc`, `parallel`, `password-hash` and `kdf` of `argon2` stay off. No package of the first group changes its version.
3. **Names in a manifest.** `kexat-crypto` may name `argon2` and `blake2` beside the names of item 5 of that amendment. `blake2` is there for its feature only, like `cipher` and `poly1305`: the feature `zeroize` of `argon2` does not turn on that of `blake2`. Without it, the state of BLAKE2b is not wiped when it is dropped, and the first hash of Argon2id, from which the key follows without the password, could stay in memory. No code calls an item of `blake2`. No manifest names `base64ct`, and no other Kexat crate names one of the three.
4. **What Kexat's code may call.** These rows join the list in item 2 of the amendment of 2026-12-27, under all of its rules.

   | Crate | Function | Items | Condition | What the function makes sure of |
   |---|---|---|---|---|
   | `kexat-crypto` | Key from the master password | `argon2::Argon2` with `new` and `hash_password_into_with_memory`; `Algorithm::Argon2id`; `Version::V0x13`; `Params` with `new`; `Block` with `new`; `argon2::Error`; `Zeroize::zeroize` of `zeroize` on `Block` | Only for the key file of 0.0.x | It takes the password and the 16-byte salt and writes 32 bytes into the caller's array. The parameters are constants. It asks for the working memory of 65,536 blocks in a way that returns an error when there is none, and wipes every block before it gives the memory back, after an error too. It runs inside the wipe function of the row "Wipe after a computation". The error is returned |
   | `kexat-crypto` | Key derivation | The items of the row "Key derivation" | Also with the 32 bytes of Argon2id as input key and the label `key-file-wrap/v1` | As in that row; this input key has a type of its own |
   | `kexat-crypto` | Seal and open | The items of the row "Seal and open", with `XChaCha20Poly1305` | Also for MK in the key file | As in that row; key and associated data have types of their own |
   | `kexat-crypto` | Comparison of decrypted text | The items of that row in the amendment on the input of a password, point 7 | Also for the two entries of a new master password, in `kexatd` at setup only | As in that row: the lengths are not hidden |

   To the calls that item 3 of the amendment of 2026-12-27 refuses, each with a test program, come for `argon2`: `hash_password_into`, `fill_memory`, `new_with_secret`, `Argon2::default`, `Params::DEFAULT`, and the variants `Argon2d`, `Argon2i` and `V0x10`; and every item of `blake2` and `base64ct`.
5. **The comparison at setup.** `kexat` sends both entries to `kexatd` and compares nothing itself. `kexatd` compares them with `subtle`, by the fourth row. The exception of AGENTS.md section 7.2, by which `kexat add` may compare two entries without `subtle`, is not widened.
6. **The working memory is not locked.** The secret buffer takes at most 1,048,617 bytes, and systems limit how much memory a program may lock; Linux often allows 8 MiB. So the 64 MiB are ordinary memory. While Argon2id runs, the system can write parts of them to the disk, and the wipe does not reach such a copy. A small part is enough to do harm. The output follows from the last blocks of the four lanes alone, 4 KiB together, and with the vault id, which the key file holds in the open, it gives the wrapping key. One of the first two blocks of a lane, as the first pass writes them, is enough to test guesses of the password at the price of a few hashes each, without the memory and the time of Argon2id. The stack is not locked either: `argon2` and `blake2` leave copies of parts of the password, of the first hash and of the output there until the wipe function of point 4 ends. Only the lasting copies of the password, of the output and of every key are in locked memory, in the secret buffer. Both places join the list of places where a secret leaves the secret buffer (`F2/S-2`).
7. **One at a time.** Argon2id runs only on the one thread of `kexatd` that owns the vault. So parallel requests wait for each other and never use more than one working memory.
8. **The input of the master password in `kexat`.** Points 1, 2, 4 and 5 of the amendment on the input of a password hold for the master password too, in setup, add and list, as far as this point says nothing else.
   - **No core dump.** Each of the three commands makes the call of the row "No core dump" before it reads the first byte of a password, and ends without reading one if the call fails. For setup this replaces the last two sentences of point 1 of the amendment on core dumps.
   - **The order.** Each command connects to `kexatd`, and starts it if need be, before it makes a secret buffer.
   - **The row "Read a password at the terminal"** holds for setup, add and list instead of add only.
   - **Where it comes from.** From the terminal with hidden input only: never from standard input, an argument or the environment. `--password-stdin` of `kexat add` gives the password of the login and never the master password; the master password is then still asked for at the terminal. Without a terminal the command ends and changes nothing.
   - **The limits of point 5** hold here too. If macOS cannot switch the echo off, the master password shows on the screen and Kexat cannot tell the owner.
   - The allowed characters and lengths are in the ADR 0060 amendment "the master password in the messages of 0.0.1".

**Security and operational implications.** The set grows by one construction and three packages; no version of another package changes. No guard is loosened and no claim of SEC section 11 is added. Two limits are in points 6 and 8. A program of the owner's account can pose as `kexat` or `kexatd` and catch the typed password.

**Evidence.**

- VERIFIED 2027-01-01 (RFC 9106, https://www.rfc-editor.org/rfc/rfc9106.txt): section 1 says that every implementation has to support Argon2id; section 4 gives the parameters used here as its second recommended option and advises to turn on the wiping of memory when side channels are a concern or one is not sure.
- VERIFIED 2027-01-01 by reading the published packages, not by a run: `argon2` 0.6.0, `src/lib.rs` :307-329 (the call with memory of the caller, which it does not wipe), :389-390 and :570-574 (the values that it wipes itself), and `src/block.rs` :152-155 (`Zeroize` for a block); `blake2` 0.11.0, `src/macros.rs` :251-256 (the wipe at the drop, only with the feature `zeroize`); the crates.io index for the dependencies and features of both, and SHA-256 of the three files.
- UNVERIFIED: that the group compiles and gives the right results, and how deep its stack goes. The first build and the vectors of the ADR 0008 amendment show the first. The depth of the stack is measured with Argon2id in the release build before the code for the master password merges, because the 16,384 bytes of the stack wipe were chosen without it (amendment of 2026-12-31 on the size of the stack wipe). If they do not cover it, that code does not merge until they do.

**Consequences and accepted compromises.** `base64ct` is compiled although nothing uses it, because `argon2` asks for it without a choice. Each command needs 64 MiB for a moment.

**Revisit conditions.** A new version of one of the three packages; a release of `argon2` that turns on the wipe of `blake2` itself; a measured stack depth near 16,384 bytes; a second use of Argon2id; the first real secret, for point 6.

## Amendment (2027-01-02): the master password and the search of `kexat get`

**Status of this amendment: Proposed** until the CTO session accepts it under PRD PD-112, with an approval comment that names the head commit of the pull request that adds this section; accepted with that comment. It is an engineering matter. Because the subject is cryptography, a cryptography decision is recorded for it before the merge. It holds for 0.0.1 and the builds that correct it.

**Context.** `kexat get` (ADR 0059, "what `kexat get` shows") asks for the master password and looks for a login by its name. Two points above name only the commands and the comparison that were there before it.

**Decision.**

1. **The input.** Point 8 of the amendment "Argon2id for the master password" holds for `kexat get` as it does for the list: no core dump, the order, the one call for hidden input with its limits, and the terminal as the only source.
2. **The comparison.** The function of point 7 of the amendment on the input of a password may also compare the name and the username of each saved login with those that `kexat get` asks for. Without a username in the request only the name is compared. The function stays the same, and its rules too.

**Security implications.** No package, feature, version or call is new, no guard is loosened, and no security claim is added. As before, the comparison does not hide the lengths.

**Evidence.** VERIFIED 2027-01-02 by reading the repository, not by a run: `crates/kexat/src/get.rs` and `main.rs` (core dumps off and the connection made before the first secret buffer, then the same question as for the list), and `crates/kexat-store/src/login.rs` (one function compares for the save and for the search).

**Revisit conditions.** Another command asks for the master password; another value is compared.

## Amendment (2027-01-02): the passwords and the search of `kexat change` and `kexat delete`

**Status of this amendment: Proposed** until the CTO session accepts it under PRD PD-112, with an approval comment that names the head commit of the pull request that adds this section; accepted with that comment. It is an engineering matter. Because the subject is cryptography, a cryptography decision is recorded for it before the merge. It holds for 0.0.1 and the builds that correct it.

**Context.** The two commands (ADR 0059, "`kexat change` and `kexat delete`") ask for the master password, look for a login by its name, and one of them asks for a new password and seals it. The points above name the commands and comparisons that were there before.

**Decision.**

1. **The input.** Point 8 of the amendment "Argon2id for the master password" holds for both commands as it does for the list. The new password of `kexat change` is asked by the same call for hidden input, with the limits that a typed password of `kexat add` has: 1 to 1,000 bytes. It is asked before the master password.
2. **The two entries.** `kexat` sends both entries of the new password, and `kexatd` compares them with the function on top of `subtle` that compares the two entries of the master password at setup. Only their lengths can show. This adds one use to the row on the comparison of decrypted text in the table of "Argon2id for the master password", point 4, which allows two entries of a password at setup only: the two entries of the new password of a login, in `kexatd`, for `kexat change`. So the exception for the two entries at `kexat add` stays as narrow as it is. `kexat` ends only for an empty entry, which it knows from the length.
3. **The search.** The function of point 7 of the amendment on the input of a password may also compare the name and the username of each saved login with those of the login to change or to delete. The function and its rules stay the same.
4. **The seal.** A changed login is sealed by the same function, key and layout as a new one, with a new random version id, which the additional data holds, and a new random nonce. No seal is changed in place, and no nonce is used again.

**Security implications.** No package, feature, version, label or layout is new, no guard is loosened, and no security claim is added. As before, the comparison of the search does not hide the lengths.

**Evidence.** VERIFIED 2027-01-02 by reading the repository, not by a run: `crates/kexat/src/edit.rs` (the order, and the questions shared with `kexat add`), `crates/kexatd/src/vault.rs` (one function compares two entries, for the setup and for the change) and `crates/kexat-store/src/login.rs` (one function compares for the save, the search and the change, and one function seals).

**Revisit conditions.** Another command asks for a password; another value is compared; earlier versions are kept.

## Amendment (2027-01-02): the tool of the item check and its limits

**Status of this amendment: Proposed** until the CTO session accepts it under PRD PD-112, with an approval comment that names the head commit of the pull request that adds this section; accepted with that comment. It is an engineering matter. Because the subject is cryptography, a cryptography decision is recorded for it before the merge. The amendment changes no row of the list, admits no package and replaces no sentence of items 2 and 3 of the amendment of 2026-12-27.

**Context and problem.** Item 3 of the amendment of 2026-12-27 says what the check has to refuse. It does not say with which tool, how a use is written down, or what the check cannot see. A reader of a green job has to know the last of these most of all.

**What a green run says.** Rules 2 to 7 of the amendment of 2026-12-27 rest on this check (item 5 there), so its reach has to be clear. Item 3 there stays the measure in full: a use that it names and that the check passes is a defect of the check, and until the defect is closed the check does not pass that item. A green run says that each use that the tool found in Kexat's crates is in a row for that crate and that function, is a use of `rusqlite` in `kexat-store` that rules 5 to 7 do not refuse, belongs to the start of SQLite in `kexat-sys` (item 2 below), or only drops a value of a listed type, which item 2 of that amendment always allows. It says nothing about what is no use of a package, or no longer one; the known cases stand below under "What the check does not see". As with the lint levels of the workspace, source written to evade the check is also a matter for review (AGENTS.md section 4). A green run is no review of the cryptography, which keeps its own gate (ADR 0042).

**Decision.**

1. **The tool.** A program of this repository that runs inside the compiler, after the compiler has checked the types of a crate and before it makes code. It writes down each use of an outside package with the function that holds the use. For a macro of a package, that is the function whose source text holds the macro call. A call that a macro of Kexat hides counts for the function that holds the outer call, and when the outer call writes several functions, for each of them. A macro of a package that stands outside every function, a derive for example, and an `include!` are recorded with their line, and no line of the list can allow them. What a macro writes into a function is read there like any other code. A script compares these records with the list. ADR 0054 (amendment of 2027-01-02, "a nightly compiler for the item check") admits the compiler that it needs.
2. **The list.** `.github/item-check/list.toml` holds the rows that this ADR gives, as the compiler writes the items, and for each row the crate and the functions that it is for. This ADR decides what is allowed, and the file repeats it. A line of the file that no row covers is a defect of the file, and a pull request that adds or changes a line names the row that covers it. The path of an item counts as named where the item itself is: in the functions of its row, and in an import of that crate that is not public. To write a path runs nothing, and the use of what it names has a record of its own. The check of a pull request takes the file from the base commit, and a push to `main` takes that of the pushed commit (ADR 0054, the amendment named in item 1). A line may name a function that does not exist yet. A line names a library or a program, so it does not hold for a program that shares the crate name of a library. `rusqlite` has no rows in this ADR: rules 5 to 7 name the calls that are refused. The file therefore opens this one package to the library `kexat-store`, apart from those calls, and to no other crate. `libsqlite3-sys` has no rows either: for the one function of `kexat-sys` that starts SQLite, the file names `sqlite3_initialize` (ADR 0044, amendment of 2026-12-26) and `SQLITE_OK` (item 3 of the amendment on three uses that the item check found), and nothing else of that package.
3. **What is written down.** Calls, methods with the type that they are called on, types with their arguments, variants, fields, constants, statics, macros, implementations, imports, and the traits that a type must have when it is given to a generic function. An operator and a derived trait count as the call that they stand for. A function of C that Kexat declares itself counts under the name that the linker looks for and with its signature, where it is declared and in each function that uses it. A library that a `#[link]` line names is written down too, with or without a declaration in its block.
4. **What no row can allow.** A listed type or trait in a public signature, in the bounds of a public item or behind a public type alias, a public re-export of a listed item (`pub use`, one with `*` or `pub extern crate`), a macro of a package outside every function, a file taken in with `include!`, assembler code, and a use that the tool cannot name.
5. **Two builds of one library.** Cargo merges the features of all that it builds together. So the check reads each package of the workspace alone, with its libraries, as the release builds its programs. It refuses a package that holds a program and has features of its own, and a crate of Kexat that has the name of another crate.
6. **When it runs.** In the job `programs` of the harness workflow, for each pull request that changes more than documents and for each push to `main`. A use that it refuses makes the job red, and a red required job stops a merge. A release takes its programs from the run on `main` for the tagged commit, with the check and the file as that commit has them, and only when that run is green; no earlier run stands in for it. The exception for merges in the amendment on the item check and Kexat 0.0.1 (item 1 there) was for the time without a check, and ends with it. Each run also reads the test programs, and the job is red when one of them is not judged as it should be.

**What the check does not see.**

- *Who calls, and with what.* It sees that a listed function holds a listed call. It does not see who starts the function, which bytes go in, or in which order the calls stand. Whether a nonce is new or a result is looked at is for the tests and the review.
- *What touches no package.* The standard library, and a computation that Kexat's own code makes, leave no record. So a cipher written by hand is not found, nor is the comparison, the printing or the silent copy of an array that once was a listed type. The value of a constant that Kexat defines itself, for a call of macOS for example, leaves no record either.
- *The copy of a value by a plain assignment.* A type that is `Copy`, such as `Choice` or an `Array` of bytes, is copied without a call. The check records the type in the function and not the copy.
- *A value behind `Box<dyn Any>`.* Whoever gets one no longer sees the type in it, and neither does the check. It does record that a listed type goes in.
- *Where a closure ends up.* A closure that a listed function makes can be started in another function. The check reads its body as part of the function that made it.
- *A function that takes the place of another.* A function of Kexat with `#[no_mangle]` or `#[export_name]` can stand in for a function of the system under the same name, and leaves no record. Both count as `unsafe` code, which only `kexat-sys` may hold, so the review of that crate has to look for them.
- *Code that this build leaves out.* Code behind a feature that no program turns on, behind another target, or behind a `--cfg` or a compiler flag that only the release sets. The release build therefore sets none that the check does not set.
- *The compiler that ships.* The check reads with another version (ADR 0054, the amendment named in item 1).
- *The inside of the packages.* What a listed function does in its own package is for the review of that package.
- *A package that a crate names and does not use.* It leaves no record. The package check is for that: it compares the packages that each manifest names with the pairs of item 1 of the amendment of 2026-12-27 (`MAY_NAME` in `.github/scripts/check_allowlist.py`).

**Programs with a stand-in.** `SysRng` of `getrandom`, `hash_password_into` of `argon2` and both derives of `zeroize` stand behind features that no crate of Kexat turns on and that bring packages or code with them that the list of packages does not admit. `rusqlite` and `libsqlite3-sys` would compile SQLCipher only to be read. Small crates of this repository under `proof/stand-ins/` carry the names of these parts, and the test programs for them use those. That shows that the check refuses the names; it does not show how the real package is built.

**Names that could stand for something else.** The check compares text, so it stops where one text could mean two things.

- The compiler writes `f::g` for a function in the module `f` and for one inside the function `f`. A use in code that stands inside other code, or in the second of two pieces of code with one path, fits no row.
- The name that the linker looks for is free text in the source. It is compared as it stands there, and one with other signs than letters, digits, `_`, `$` and `.` is refused.
- The reader passes over the crates of Rust and knows each crate by its name. So the check stops when an outside package has a library with the name of a crate of Rust, and when two packages have libraries of one name.

**What item 3 still asks for.** A refused program for each call that it names of `sha1` and `ed25519-dalek`, and at least one for each of `p256`, `hpke` and `x25519-dalek`. They come with the change that admits the package. Until then the package check refuses a crate that names one of them.

**Options considered.** ADR 0054, in the amendment named in item 1, compares the ways to read the code. For the list, one more was looked at: lines that a script writes from the code as it is. Rejected, because the list would then allow whatever the code does.

**Evidence.**

- VERIFIED 2027-01-02 on a branch that is not merged, runner `macos-26`: in run 53265429970, 144 forbidden and 21 allowed test programs, each judged as it should be, and the nine libraries and programs of Kexat, as `main` had them at commit `2308f50c` but with the version number 0.0.2, with no refused use; before that, in run 53260912887, the nine libraries and programs of Kexat, as `main` had them at commit `2308f50c`, with no refused use. That run ended red at its later step for the test programs, whose lock file was wrong then. Before the amendment "uses that the item check found in 0.0.1" the same code had refused uses, which that amendment names.
- VERIFIED 2027-01-02, the source of the versions on the list of item 2: `SysRng` stands behind the feature `sys_rng` (`getrandom` 0.4.4, `src/lib.rs`:30-35), both derives behind `zeroize_derive` (`zeroize` 1.9.2, `src/lib.rs`:218-219), and `hash_password_into` behind `alloc` (`argon2` 0.6.0, `src/lib.rs`:284-285), which also brings the packages `password-hash` and `phc`.
- UNVERIFIED: that no use of item 3 gets past the check. Those that were found while it was built are refused now, and each has a test.

**Consequences and accepted compromises.** A new use of a listed package needs two pull requests, the list first, because `.github/` is a rules path. A harmless call is refused too when no row names it, such as another method of `Result` on a listed value. Then the code is written in another way, or this ADR is amended first.

**Revisit conditions.** The check passes a use that item 3 names and that has no row; a package offers its own way to forbid the calls; the compiler opens its interfaces on the stable toolchain.

## Amendment (2027-01-02): uses that the item check found in 0.0.1

**Status of this amendment: Proposed** until the CTO session accepts it under PRD PD-112, with an approval comment that names the head commit of the pull request that adds this section; accepted with that comment. It is an engineering matter. Because the subject is cryptography, a cryptography decision is recorded for it before the merge. It changes no package, no version, no feature and no code.

**Context and problem.** The first run of the item check over the code of Kexat 0.0.1 refused uses that no row names. None of them is an item that the records refuse in every function. One of them, the wipe in `read_hidden`, is a listed item outside the functions of its row, and item 3 of the amendment of 2026-12-27 does refuse that. Accepted records describe what the functions do and leave some of the steps out: how the working memory of Argon2id is made, how the buffer for a typed password is wiped, and how the result of a package call is passed on. Item 4 of the amendment on the item check and Kexat 0.0.1 says that a call found in merged code is corrected and that the list is not widened to let it pass. This amendment adds lines after such a find, so it departs from that sentence, and says so openly. By the owner's decision of 2027-01-02, the list is completed before the next publication. For the working memory, the results and the user id, the row already gives the work to the function and left steps of it out. The wipe of a typed password is different: `read_hidden` was in no row for `zeroize`, so item 2 gives that function a new line. It fits because the call only wipes a buffer that holds a typed password, which the rules on secrets ask for. This holds for the finds of that first run alone. For every later find item 4 stays as it is: the code is corrected, and the list is not widened. One more point concerns no item but the condition on a row: both programs compare their user id with an owner that the row "Own account" does not mention.

**Options considered.**

1. **Name each use in the row of its function.** Chosen.
2. **Let the check pass what it can tell to be harmless, such as every method of `Result`.** Rejected: the reader of a green run would then need a second list, of what was passed over.
3. **Write the code in another way.** Rejected: a loop with an index or a hand-written `match` does the same and is harder to read, and the code of 0.0.1 has passed its review as it is.

**Decision.** All rules of the amendment of 2026-12-27 hold for these uses too.

1. **Key from the master password.** The row of point 4 of the amendment "Argon2id for the master password" also holds what the function does with the list of blocks that is the working memory: `Vec::new`, `try_reserve_exact` and `resize` on a list of `argon2::Block`, with the copy of a block (`Clone`) that `resize` asks for; the view of that list as a slice (`AsMut`), which `hash_password_into_with_memory` asks for; and the loop over the blocks (`IntoIterator` and `next`) in which each block is wiped. `resize` fills the list with empty blocks before the computation. The code copies no filled block, and a test program that copies one outside `resize` is refused. The line itself does not show which block `resize` copies: a call that hands it a filled one would pass the check, so a change of this function is read with that in mind.
2. **Wipe of a buffer.** This line is new, not a step of an older one. `Zeroize::zeroize` on a byte slice may also be called by the function of `kexat-sys` that reads a typed password. It wipes the whole buffer before the read, and again after a read that failed or an entry that is too long.
3. **Own account.** The result of `geteuid` may also be compared with the owner of the home folder that the variable `HOME` names. `kexat` and `kexatd` look the folder up by its path and stop when it belongs to another account. Without that, a start through `sudo` with the variable of the person would leave a vault that the person cannot open. The comparison grants nothing: what the programs open later goes through the row "Open a private file or folder".
4. **Results of listed calls.** A row that holds a call also holds these steps with its result, and only in the functions of the row:
   - Random bytes: `Result::map_err`.
   - Key derivation: `Result::ok`.
   - Seal: `Result::ok`, and `?` on an `Option` that holds the cipher or the tag.
   - Open: `Result::ok`, and `?` on an `Option` that holds the cipher.
   - Key from the master password: `Result::map_err`, `Result::ok`, and `?` on the result that holds the parameters.

   Each of them leaves the function with an error when the call has failed, or puts an error of Kexat in the place of that of the package. Another method, such as one that puts a default value in the place of an error, is refused.

**Security implications.** No guard is loosened and no claim is added. The rows get longer by steps that the code of 0.0.1 already takes. One function, `read_hidden`, gets a call into a package that no row gave it, the wipe of item 2.

**Evidence.** VERIFIED 2027-01-02: run 53260134900 on `macos-26` printed the uses of item 4 as refused, and run 53260912887 refused nothing with the lines of all items in the list. The other uses come from a run of the same check on commit `2308f50c` of the same day (run 53256916639). What the functions do was read in `crates/kexat-crypto/src/password.rs`, `crates/kexat-sys/src/hidden_input.rs`, `crates/kexat/src/main.rs` and `crates/kexatd/src/main.rs` at that commit.

**Consequences and accepted compromises.** A change of how one of these functions passes a result on can need a line of the list first.

**Revisit conditions.** One of the named functions changes; a version of `argon2` offers a call that wipes its working memory itself.

## Amendment (2027-01-02): the record of the compiler commands and the vectors in the release profile

**Status of this amendment: Proposed** until the CTO session accepts it under PRD PD-112, with an approval comment that names the head commit of the pull request that adds this section; accepted with that comment. It is an engineering matter. Because the subject is cryptography, a cryptography decision is recorded for it before the merge.

**Context and problem.** Item 5 of the amendment of 2026-12-26 asks for a record of the compiler commands of each released program, for its comparison at a release, and for a run of the known-answer vectors with the release profile. It does not say where the record lives or which step compares it. The build also holds one argument that the item does not name. `SOURCE_DATE_EPOCH`, for which it asks for a whole number, was not set.

**Options considered.**

1. **The record as a file of this repository, compared in each run of CI.** Chosen.
2. **The record as a file of the release, compared with the release before.** Rejected: nobody reviews a change of it before the release is out.
3. **Fail each pull request whose commands differ from the record.** Rejected: the record lives on a rules path, and a pull request that changes a manifest or the lock file may not change a rules path. Every such change would be blocked for good.

**Decision.**

1. **Place.** `.github/compiler-commands.txt` holds the version and the commit hash of the compiler and, for `kexat` and for `kexatd`, every command of the compiler that builds them, sorted, since Cargo starts them in no fixed order. Beside the three folders that the item names, the record leaves out the arguments `--out-dir` and `-L dependency=`, which hold nothing but a path of the target folder.
2. **What fails every run.** `.github/scripts/check_compiler_commands.py` reads the output of the builds in the job `programs`. The job fails when a command holds an argument that the item or this amendment does not name, a variable that is none of those that Cargo sets itself, or a path with `..`, when the features of an outside package are not those of its row in `third_party/ALLOWLIST.md`, which carries the lists of this ADR, when code that goes into a program is not built with `opt-level=3`, when the compiler is not the pinned one or has another commit hash than the record gives for its version, and when the record is missing or cannot be read.
3. **What fails a release.** When the commands are allowed but not equal to the record, the run names each difference as a warning and prints the new record. The release workflow publishes only from a run on `main` that also holds the step that says that they are equal. After a change of a manifest, of the lock file, of the version of Kexat or of the toolchain, a pull request with the new record comes before the release.
4. **One more argument.** The command of the program `kexatd` holds `--print link-args`. It makes the compiler print the command of the linker, which the proof of ADR 0013 (amendment of 2026-12-24, item 3) reads, and it changes nothing in the program.
5. **`SOURCE_DATE_EPOCH`** is 1798761600, the first second of 2027 in UTC. `.github/scripts/start_cargo.sh` sets it, and every build of Kexat and of its tests in CI starts Cargo through that script. The item check starts Cargo by itself and does not set it: nothing that it makes goes out. It is a fixed number and not the date of the commit, so two builds of the same code do not differ by it.
6. **The vectors.** The job `programs` builds the tests of `kexat-crypto`, `kexat-files`, `kexat-store` and `kexat-wire` that read a file with known answers with the release profile on `aarch64-apple-darwin`, checks the commands of that build as in item 2, and runs them after the archive with the programs is stored. These four hold every test with known answers of the constructions in the two programs. A failure makes the run red, and nothing is released from a red run. The step also counts, by their names, the passed tests that compare with known answers, and fails below 39, their number on 2027-01-02. So a build that lost some of them is not taken for a success, however many other tests it has. In one point these tests are not built as the programs are: Cargo builds tests without `panic=abort`, so they show the results of the code and not what a panic does.
7. **The commit of a release tag.** CI takes its scripts from the commit before a merge. The first run on `main` after the merge of this amendment therefore still starts Cargo with the old `start_cargo.sh`, without `SOURCE_DATE_EPOCH`. The tag v0.0.2 goes on the later commit that brings the version number 0.0.2, and never on the merge of this amendment.

**Security implications.** No guard is loosened and no claim is added. The check reads what Cargo prints, so it trusts Cargo and the machine of the job. It cannot see an argument that Cargo does not print.

**Evidence.**

- VERIFIED 2027-01-02: the commands of `kexatd` were the same in the runs 53254453964, 53255562670 and 53260134900 on `macos-26`. In run 53260912887 the commands of both programs were equal to the record made from run 53260134900, and the vectors passed with the release profile. The record in the repository comes from run 53267273135, which built the same code with the version number 0.0.2. It differs from the first one in two values of `-C metadata`, those of `kexat` and `kexatd`, because Cargo works the version into that value, and in the arguments on warnings of two packages in `kexat`: the build of `kexat` now runs with `-vv` too, so that its variables are seen, and Cargo then shows the warnings of outside packages. No argument that shapes the program changed. So the run of `main` equals the record once `main` has the version 0.0.2.
- VERIFIED 2027-01-02, output of run 53260134900: each outside package was built with exactly the features of its row, in both programs and in the build of the vectors.

**Consequences and accepted compromises.** A change of a dependency and the new record are two pull requests, and between them nothing can be released from `main`. The record shows every argument, so it is long; its review looks at the lines that change.

**Revisit conditions.** Cargo changes the form of its output; a program is added to the release; a package brings a build script that hands an argument on that this ADR does not name.
