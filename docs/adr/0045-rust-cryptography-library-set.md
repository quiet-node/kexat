# ADR 0045: Rust cryptography library set for the core

## Status

Accepted 2026-12-09 (maintainers; PRD PD-51). Replaces CryptoKit in the core (ADR 0003 superseded by ADR 0044). The no-custom-cryptography rule (AGENTS.md section 3 rule 1) and the review gate of ADR 0042 stand. Open checks listed under Evidence must close before M1. Amended 2026-12-11 (see Amendment, passkey signing and the courier): the passkey signing algorithm is an open gap that needs its own allowlist ADR before use; the courier's TLS crates come with the client-choice ADR. Amended 2026-12-12 (see Amendment, ADR 0050 and ADR 0052 accepted): ADR 0050 and ADR 0052 accepted (PRD PD-93), keeping their pending conditions; accepted with them: the amendment of 2026-12-11 "passkey signing and the courier". Amended 2026-12-13 (see Amendment, scope of the rejection; Proposed with ADR 0057 and accepted only with it): a proposed scope reading, not a clerical one; the rejection of `aws-lc-rs` and `ring` applies to the core, the helper and the CLI, as the Decision says; the courier's TLS cryptography is admitted by ADR 0057; this set is unchanged. Amended 2026-12-22 (see Amendment, TOTP for 0.1; Proposed): admits `hmac` and `sha1` for HOTP inside TOTP in the core only (ADR 0059 item 11); SHA-1 serves no other purpose; the seed never leaves the vault (PD-109); this amendment needs the ADR 0042 review before the TOTP code is built. Amended 2026-12-22 (see Amendment, byte layout of the TOTP seed record; its content is Proposed): byte layout of the TOTP seed record for release 0.1. Amended 2026-12-22 (see Amendment, facts on `ring` and `aws-lc-rs`; Proposed with ADR 0057 and accepted only with it): a 2020 audit that covers `ring` is recorded; the rejection of `aws-lc-rs` and `ring` for the core, the helper and the CLI stands, and the set is unchanged. Amended 2026-12-22 (see Amendment, corrections to the TOTP amendment; Proposed): the hash crates need their own `zeroize` features and a stack wipe, the seed lengths deviate from the RFCs, no division on the truncated value, and the full transitive crate list; no allowlist change. Amended 2026-12-24 (see Amendment, where the SQLCipher source comes from; accepted 2026-12-24 with the ADR 0013 amendment "the SQLCipher version and its source crate"): the SQLCipher source comes from the crate `sqlcipher-src`, with CommonCrypto as its only provider; the set is unchanged. Amended 2026-12-27 (see the note on base32 text in the amendment on the TOTP seed record; Proposed): how an `otpauth` address is read.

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
   - `secret` must be present exactly once. `algorithm`, `digits` and `period` may each be absent (the defaults of item 4 of the TOTP amendment above apply) or present once. A second one of these four is refused, also with the same value. These four names are compared without regard to ASCII letter case, so `Digits=8` is read and not passed over, and `secret` and `Secret` together are refused. Every other name is ignored, and its value is not kept.
   - `algorithm` is `SHA1`, `SHA256` or `SHA512`, compared without regard to ASCII letter case. `digits` is `6`, `7` or `8`, and `period` is `30` or `60`: these characters and no others, so `06` and an empty value are refused.
   - The cap of 256 bytes on the base32 text counts after percent-decoding.
   - Every refusal is a typed error that carries no byte of the address. In an import, a seed that is refused for any of these reasons is left out and the login is imported without it, as the ADR 0059 import rules say for a seed outside the 0.1 set.
   - Vectors for this step: `Digits=8`; `secret` together with `Secret`; a trailing `&`; a piece without `=`; an empty label; a `+` in the secret; `%3D` padding; a parameter given twice; an address of 4,096 bytes and one of 4,097.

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
