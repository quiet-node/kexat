# ADR 0045: Rust cryptography library set for the core

## Status

Accepted 2026-12-09 (maintainers; PRD PD-51). Replaces CryptoKit in the core (ADR 0003 superseded by ADR 0044). The no-custom-cryptography rule (AGENTS.md section 3 rule 1) and the review gate of ADR 0042 stand. Open checks listed under Evidence must close before M1. Amended 2026-12-11 (see Amendment, passkey signing and the courier): the passkey signing algorithm is an open gap that needs its own allowlist ADR before use; the courier's TLS crates come with the client-choice ADR. Amended 2026-12-12 (see Amendment, ADR 0050 and ADR 0052 accepted): ADR 0050 and ADR 0052 accepted (PRD PD-93), keeping their pending conditions; accepted with them: the amendment of 2026-12-11 "passkey signing and the courier". Amended 2026-12-13 (see Amendment, scope of the rejection; Proposed with ADR 0057 and accepted only with it): a proposed scope reading, not a clerical one; the rejection of `aws-lc-rs` and `ring` applies to the core, the helper and the CLI, as the Decision says; the courier's TLS cryptography is admitted by ADR 0057; this set is unchanged.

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
