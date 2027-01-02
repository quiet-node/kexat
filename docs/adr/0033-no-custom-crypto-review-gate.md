# ADR 0033: No custom cryptography and external cryptography review as a release gate

## Status

Accepted 2026-12-07 (project rule, F1 RT-8, F5 decision panel, F1 decision panel: external cryptography review is a release gate). Review itself pending (F5/SP-11). Amended 2026-12-08 (PD-45, see Amendment). External review gate superseded by ADR 0042 (2026-12-08, PD-46); the no-custom-cryptography rule stands. Amended 2026-12-09 (PD-50, PD-51, see Amendment): primitives come from the Rust set of ADR 0045 in the core. Amended 2027-01-01 (see Amendment; Proposed until the CTO session's approval comment, PRD PD-112): Argon2id also for the key file of 0.0.x.

## Date

2026-12-07

## Context and problem

Kexat's value is its key custody. No primitive is invented here, but the compositions are protocol design built from standard primitives: the nested slot D wrap with epoch rotation, slot L (device-code HPKE), the approval statement and its consumption rules, the key hierarchy and label registry, the value record format, the manifest, name tags and supersession markers, the K_val wrap, and the age usage (SEC 5.7). F1 RT-8 found that the external cryptography review recommended by R2 had been dropped from F1.

## Requirements and constraints

- Project rule: no custom cryptography. NFR-08, NFR-10, SEC-13; F1 RT-8; F5/SP-11; R2 8.2 C1; R6 R-3; F1 decision panel.

## Options considered

1. **Standard primitives from Apple frameworks, SQLCipher, the Argon2 reference and the reference age binary; an independent cryptographer reviews the compositions before build; release blocked while a blocking finding is open (chosen).**
2. **Own primitives or an own envelope:** rejected by the rule (also B-4 in ADR 0015).
3. **Review after release or only by the team:** the composition risk is exactly what an independent reviewer catches.
4. **No review:** violates the F1 panel decision.

## Trade-off analysis

The review costs money and calendar time before build, and it can force design changes (for example the slot L alternative in ADR 0010). It is the only mitigation available for compositions that no standard library validates for us. "Standard primitive" is not a claim of safe composition.

## Security and operational implications

- Scope of review (SEC 5.7): nested slot D wrap and epoch rotation; slot L (device-code HPKE); the approval statement and consumption rules; key hierarchy and label registry; value record format; manifest, name tags and supersession markers; the K_val wrap; age usage.
- Published label registry and test vectors for independent implementations; vectors checked against independent RFC 9180 and age implementations (spikes SA/S-4, F5/SP-6, F5/SP-10).
- Randomness: system CSPRNG only. Constant-time comparison for MACs, tags and tokens. No password-based KDF for the database (raw key), no compression before encryption, no system-trust CA.
- Argon2id and PBKDF2 appear only to read Bitwarden exports, in the helper.
- The reviewer is independent of the team; a blocking finding blocks release. Reviewer selection and scope contract are blueprint items.

## Evidence

- [SECURITY_ARCHITECTURE 5.1 to 5.7, 11](../security/SECURITY_ARCHITECTURE.md); F1 red-team finding RT-8 and spike F5/SP-11 (plain ids; spike criteria in [IMPLEMENTATION_PLAN section 2](../architecture/IMPLEMENTATION_PLAN.md)); [R2 8.2 C1](../research/tech/R2-secure-enclave-approvals-keys.md); [R6 R-3](../research/tech/R6-stack-supplychain-priorart.md); [SYSTEM_ARCHITECTURE 5.2, Appendix C (SA/S-4)](../architecture/SYSTEM_ARCHITECTURE.md)
- HPKE RFC 9180: https://www.rfc-editor.org/rfc/rfc9180 ; age: https://c2sp.org/age ; deterministic CBOR: https://www.rfc-editor.org/rfc/rfc8949.html

## Decision

No custom cryptographic primitives, constructions or file formats will be implemented. Every new composition is documented with test vectors and is reviewed by an independent cryptographer before build. The release is blocked while a blocking finding is open.

## Consequences and accepted compromises

- Review lead time and cost sit on the critical path.
- A review can change slot, statement or manifest formats late.
- Review covers the design, not the implementation; code review and fuzzing remain separate gates.

## Revisit conditions

- The review rejects the slot L composition: issue a new device code with every master-key rotation (ADR 0010 alternative).
- A new composition is added (new statement format, new slot): extend the review scope.
- Teams or multi-user features change the key hierarchy.

## Amendment (2026-12-08, PD-45 cut list)

PRD PD-45 (2026-12-08) removes slot L (device-code HPKE) from the first release (ADR 0010 amendment). Slot L leaves the review scope, spike SA/S-4 is removed from the vector checks, and the revisit condition about rejecting the slot L composition no longer applies. The rest of the scope is unchanged. If a later release reintroduces slot L, the scope is extended then.

## Amendment (2026-12-08, PD-46 zero budget)

The project has no budget for outside reviewers (PRD PD-46). ADR 0042 supersedes the external review gate in this ADR's Decision: compositions are documented with test vectors, checked against independent implementations, and given a recorded internal adversarial review before build; a blocking internal finding blocks build and release. The project states that it is not independently audited. The no-custom-cryptography rule in this ADR's Decision is unchanged.

## Amendment (2026-12-09, PD-50, PD-51)

- **Where the primitives come from (PD-51, ADR 0045).** The core is Rust (ADR 0044). Its standard primitives come from the Rust cryptography set of ADR 0045 (chacha20poly1305, hkdf with sha2 and hmac, hpke with default features off, x25519-dalek, ed25519-dalek with `verify_strict`, p256 for verification only, subtle for constant-time comparison, zeroize, getrandom, the `age` crate) and from SQLCipher through rusqlite with bundled-sqlcipher, in place of CryptoKit and "Apple frameworks" in option 1. The Swift app keeps using Apple's Secure Enclave and LocalAuthentication for the approval and unlock keys (ADR 0009); the core verifies the app's P-256 signatures with the p256 crate. The pinned Go age reference binary is a cross-check in tests, not the runtime (ADR 0045).
- **The rule is unchanged.** No custom cryptographic primitives, constructions or file formats; every composition in SEC 5.7 keeps its documented test vectors, checked against independent implementations (RFC 9180 HPKE and age among them), and the internal adversarial review of ADR 0042. A blocking internal finding blocks build and release. Swapping the library under a composition does not change the composition, but the vectors are re-run against the new library before build.
- **Randomness and comparison.** "System CSPRNG only" is met through getrandom; constant-time comparison of MACs, tags and tokens is met through subtle. The Argon2id and PBKDF2 use for reading Bitwarden exports stays in the parser helper.
- **Audit status.** Every audit claim about a crate in the set is UNVERIFIED unless ADR 0045 cites a fetched primary source. No claim that a crate is audited enters SEC 11 on the strength of this ADR.

## Amendment (2027-01-01): Argon2id for the key file of 0.0.x

**Status of this amendment.** An engineering matter, **Proposed** until the CTO session accepts it under PRD PD-112, with an approval comment that names the head commit of the pull request that adds this section; accepted with that comment.

Two places of this ADR keep Argon2id to the reading of Bitwarden exports in the helper: the list under Security and operational implications, and the amendment of 2026-12-09. In 0.0.x `kexatd` also runs it, for the key file under the master password and for nothing else (ADR 0045, amendment "Argon2id for the master password"; ADR 0008, amendment "the key file under a master password"). PBKDF2 stays with the import. The rule against custom cryptography is unchanged, and so is the database, which still takes a raw key.
