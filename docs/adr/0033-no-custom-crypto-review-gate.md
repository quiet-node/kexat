# ADR 0033: No custom cryptography and external cryptography review as a release gate

## Status

Accepted (project rule, F1 RT-8, F5 ruling, CTO ruling on F1: external cryptography review is a release gate). Review itself pending (F5/SP-11). Amended 2026-12-08 (PD-45, see Amendment). External review gate superseded by ADR 0042 (2026-12-08, PD-46); the no-custom-cryptography rule stands.

## Date

2026-12-07

## Context and problem

The vault's value is its key custody. No primitive is invented here, but the compositions are protocol design built from standard primitives: the nested slot D wrap with epoch rotation, slot L (device-code HPKE), the approval statement and its consumption rules, the key hierarchy and label registry, the value record format, the manifest, name tags and supersession markers, the K_val wrap, and the age usage (SEC 5.7). F1 RT-8 found that the external cryptography review recommended by R2 had been dropped from F1.

## Requirements and constraints

- Project rule: no custom cryptography. NFR-08, NFR-10, SEC-13; F1 RT-8; F5/SP-11; R2 8.2 C1; R6 R-3; CTO ruling on F1.

## Options considered

1. **Standard primitives from Apple frameworks, SQLCipher, the Argon2 reference and the reference age binary; an independent cryptographer reviews the compositions before build; release blocked while a blocking finding is open (chosen).**
2. **Own primitives or an own envelope:** rejected by the rule (also B-4 in ADR 0015).
3. **Review after release or only by the team:** the composition risk is exactly what an independent reviewer catches.
4. **No review:** violates the F1 ruling.

## Trade-off analysis

The review costs money and calendar time before build, and it can force design changes (for example the slot L alternative in ADR 0010). It is the only mitigation available for compositions that no standard library validates for us. "Standard primitive" is not a claim of safe composition.

## Security and operational implications

- Scope of review (SEC 5.7): nested slot D wrap and epoch rotation; slot L (device-code HPKE); the approval statement and consumption rules; key hierarchy and label registry; value record format; manifest, name tags and supersession markers; the K_val wrap; age usage.
- Published label registry and test vectors for independent implementations; vectors checked against independent RFC 9180 and age implementations (spikes SA/S-4, F5/SP-6, F5/SP-10).
- Randomness: system CSPRNG only. Constant-time comparison for MACs, tags and tokens. No password-based KDF for the database (raw key), no compression before encryption, no system-trust CA.
- Argon2id and PBKDF2 appear only to read Bitwarden exports, in the helper.
- The reviewer is independent of the team; a blocking finding blocks release. Reviewer selection and scope contract are blueprint items.

## Evidence

- [SECURITY_ARCHITECTURE 5.1 to 5.7, 11](../security/SECURITY_ARCHITECTURE.md); [F1 10 RT-8](../architecture/decisions/F1-key-custody-unlock-approval.md); [F5 8 SP-11](../architecture/decisions/F5-storage-log-backup.md); [R2 8.2 C1](../research/tech/R2-secure-enclave-approvals-keys.md); [R6 R-3](../research/tech/R6-stack-supplychain-priorart.md); [SYSTEM_ARCHITECTURE 5.2, Appendix C (SA/S-4)](../architecture/SYSTEM_ARCHITECTURE.md)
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

The founder has no budget for outside reviewers (PRD PD-46). ADR 0042 supersedes the external review gate in this ADR's Decision: compositions are documented with test vectors, checked against independent implementations, and given an internal adversarial review recorded in the CTO worklog before build; a blocking internal finding blocks build and release. The project states that it is not independently audited. The no-custom-cryptography rule in this ADR's Decision is unchanged.
