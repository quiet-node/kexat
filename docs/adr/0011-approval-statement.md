# ADR 0011: Signed approval statement: canonical CBOR, core-minted, single use, popup text rules

## Status

Accepted (F1 6.4, F1 RT-7, RT-11). Pending internal cryptography review (ADR 0042) and spikes F1/SP-7, F1/SP-12. Amended 2026-12-07 (T-020, see Amendment). Amended 2026-12-08 (PD-45, see Amendment). Amended 2026-12-08 (PD-46, see Amendment): external review gate superseded by ADR 0042.

## Date

2026-12-07

## Context and problem

PD-23 says an approval is a signature, not a flag: a signature from a fingerprint-only Secure Enclave key over the vault's own description of the request, checked by the core. The design must stop the owner signing a statement that differs from what the popup shows, stop replay, and survive agent-written text in the popup.

## Requirements and constraints

- PD-23, PD-06, PD-07, PD-08, FR-10 to FR-15, FR-43, AC-04 to AC-09, AC-45; F1 RT-7 and RT-11.
- Constraint: ECDSA signatures are malleable (R2 8.2 C5); WebAuthn challenges at least 16 bytes (W3C section 13.5.3).

## Options considered

1. **Core-minted canonical statement, signed by the Secure Enclave approval key, consumed by `request_id` (chosen).**
2. **A yes/no flag from the app:** forbidden by PD-23.
3. **App-built statement:** the app could be tricked or compromised into describing something else than the core will act on.
4. **Consume by signature hash:** broken by ECDSA malleability.
5. **Separate "Approve" button plus Touch ID:** an Accessibility agent can click the button (F1 RT-11); the Touch ID sheet alone is the yes.

## Trade-off analysis

Having the core mint and store the bytes means the signature is verified against the exact bytes the core remembers, so the app cannot sign a different description than the one the core will act on. Deterministic CBOR (RFC 8949 section 4.2.1) gives one byte string per statement. The core only encodes statements and never decodes them, which removes a parser from the approval path. Removing the extra click costs nothing in security (a synthetic click adds nothing) and the 4-character code in the popup and the Touch ID reason lets an owner confirm they are signing the popup in front of them.

## Security and operational implications

- Format 1: fixed 17-position CBOR array with domain prefix `VAULT-APPROVAL\x00`; unknown prefix, format or kind is rejected. Statement kinds include use, handover, `agent_typed_change`, owner actions such as `reissue_recovery_key` and `reissue_device_code`, and `rotate_device_keys`.
- Signature: ECDSA P-256 with SHA-256 (DER), produced by the Secure Enclave key, verified by the core with CryptoKit against the pinned key; nonce never reaches agents or logs; consumed once by `request_id`.
- `operation_digest` for agent-typed values is HMAC-SHA256(K_opd, value), so statements and logs cannot be used to guess the value.
- Popup rules: render only from decoded bytes with a fixed template per format and kind; trusted fields first; agent-written text (reason, agent-created names, reported requester, reported passkey origin) in a separate "written by the agent" area; control and bidi characters removed or escaped; one line per field with length caps; hosts in ASCII or punycode with any IDN form beside them marked; the 4-character Crockford code of SHA-256(statement).
- A compromised or screen-controlled app can still obtain approvals one touch at a time (PD-23 caveat; nothing is claimed against screen control until the real-Mac test).

## Evidence

- [F1 6.4, 10 RT-7, RT-11](../architecture/decisions/F1-key-custody-unlock-approval.md); [R2 4.5, 8.2 C4, C5](../research/tech/R2-secure-enclave-approvals-keys.md); [SECURITY_ARCHITECTURE 5.1, 5.4](../security/SECURITY_ARCHITECTURE.md); [SYSTEM_ARCHITECTURE 6.5, 7.2](../architecture/SYSTEM_ARCHITECTURE.md)
- Deterministic CBOR: https://www.rfc-editor.org/rfc/rfc8949.html section 4.2.1 .
- WebAuthn challenge length: https://w3c.github.io/webauthn/ section 13.5.3 .
- XPC per-message requirement (see ADR 0006).

## Decision

The core mints the canonical CBOR statement at display time, stores it under `request_id`, pushes it only to the app, and verifies the returned signature against its stored bytes and the pinned approval key, then consumes the request. The app renders only from decoded statement bytes under the popup rules above, and the Touch ID sheet is the only yes.

## Consequences and accepted compromises

- Popup tests need a hostile-string corpus (F1/SP-12).
- A signature authorises exactly one statement; reuse of the same `request_id` via re-calls joins the open popup instead (ADR 0019).
- Statement format needs a principal field for multi-user (new `format`).

## Revisit conditions

- Multi-user or team features: add `principal` in a new statement format.
- F1/SP-7 fails: forgeable approvals; reopen the app process design.
- Cryptography review finds a blocking issue in the statement composition (ADR 0033): change format before build.

## Amendment (2026-12-07)

CTO ruling on design review, T-020. A newly shown popup has a short non-activation delay before its approve control or the Touch ID request accepts input, so a click or key press aimed at something else cannot land on it. The popup shows how many requests are queued behind it. The delay value is set in the architecture and tested in spike F1/SP-12.

## Amendment (2026-12-08, PD-45 cut list)

PRD PD-45 (2026-12-08): passkeys are out of the first release (ADR 0023 amendment). The "reported passkey origin" field in the popup rules is not used in the first release. The popup rules and the approval statement are otherwise unchanged.

## Amendment (2026-12-08, PD-46 zero budget)

PRD PD-46 and ADR 0042 replace the external cryptography review gate of ADR 0033 with test vectors checked against independent implementations plus an internal adversarial review recorded in the CTO worklog before build. A blocking internal finding blocks build and release. The revisit condition on a cryptography review finding now refers to the internal review: a blocking finding in the statement composition changes the format before build. The statement form is unchanged. The no-custom-cryptography rule stands, and no guard changes.
