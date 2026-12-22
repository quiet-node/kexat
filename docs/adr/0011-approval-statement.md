# ADR 0011: Signed approval statement: canonical CBOR, core-minted, single use, popup text rules

## Status

Accepted 2026-12-07 (decision panel F1, findings RT-7, RT-11). Pending internal cryptography review (ADR 0042) and spikes F1/SP-7, F1/SP-12. Amended 2026-12-07 (T-020, see Amendment). Amended 2026-12-08 (PD-45, see Amendment). Amended 2026-12-08 (PD-46, see Amendment): external review gate superseded by ADR 0042. Amended 2026-12-09 (PD-48, PD-50, PD-51, see Amendment): Rust core mints and verifies; channel is the owner socket. Amended 2026-12-11 (see Amendment): the field table of statement format 1 restored from decision panel F1; its open gap (readable new place or header) is PRD OQ-64. Amended 2026-12-11 (see Amendment, website names and passkeys in the popup): passkey popups return with ADR 0052; the claimed website name joins the fixed template; the Ask popup names the session and everything it starts. Amended 2026-12-12 (see Amendment, ADR 0052 accepted): ADR 0052 accepted (PRD PD-93), keeping its pending conditions; accepted with it: the amendment of 2026-12-11 "website names and passkeys in the popup"; an Ask passkey needs Touch ID for every signature (PRD PD-91), and the Touch ID at an agent's passkey creation applies only with the starting-level setting off (PRD PD-89). Amended 2026-12-13 (see Amendment, CBOR encoding): how the deterministic CBOR encoding is produced is answered by ADR 0056 (PRD PD-101): a hand-written encoder in the core, no CBOR library. Amended 2026-12-21 (see Amendment, agent-first 0.1 scope; accepted with ADR 0059 on 2026-12-21): every record in 0.1 is Free, so 0.1 has no approval popup, no signed approval statement and no statement encoder.

## Date

2026-12-07

## Context and problem

PD-23 says an approval is a signature, not a flag: a signature from a fingerprint-only Secure Enclave key over Kexat's own description of the request, checked by the core. The design must stop the owner signing a statement that differs from what the popup shows, stop replay, and survive agent-written text in the popup.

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

- Decision panel F1 (findings RT-7, RT-11), as summarised in this ADR; [R2 4.5, 8.2 C4, C5](../research/tech/R2-secure-enclave-approvals-keys.md); [SECURITY_ARCHITECTURE 5.1, 5.4](../security/SECURITY_ARCHITECTURE.md); [SYSTEM_ARCHITECTURE 6.5, 7.2](../architecture/SYSTEM_ARCHITECTURE.md)
- Deterministic CBOR: https://www.rfc-editor.org/rfc/rfc8949.html section 4.2.1 .
- WebAuthn challenge length: https://w3c.github.io/webauthn/ section 13.5.3 .
- XPC per-message requirement (see ADR 0006, superseded by ADR 0044).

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

Threat-model change T-020. A newly shown popup has a short non-activation delay before its approve control or the Touch ID request accepts input, so a click or key press aimed at something else cannot land on it. The popup shows how many requests are queued behind it. The delay value is set in the architecture and tested in spike F1/SP-12.

## Amendment (2026-12-08, PD-45 cut list)

PRD PD-45 (2026-12-08): passkeys are out of the first release (ADR 0023 amendment). The "reported passkey origin" field in the popup rules is not used in the first release. The popup rules and the approval statement are otherwise unchanged.

## Amendment (2026-12-08, PD-46 zero budget)

PRD PD-46 and ADR 0042 replace the external cryptography review gate of ADR 0033 with test vectors checked against independent implementations plus an internal adversarial review recorded before build (ADR 0042). A blocking internal finding blocks build and release. The revisit condition on a cryptography review finding now refers to the internal review: a blocking finding in the statement composition changes the format before build. The statement form is unchanged. The no-custom-cryptography rule stands, and no guard changes.

## Amendment (2026-12-09, PD-48, PD-50, PD-51)

Read with ADR 0044 and ADR 0045. The statement format, the popup rules and single use by `request_id` are unchanged.

- **Core side.** The Rust core mints the canonical statement, computes SHA-256 with `sha2` and `operation_digest` with HMAC-SHA256 (`hmac`, pending confirmation in ADR 0045), and verifies the returned ECDSA P-256 signature with `p256` (verify only) against the pinned approval key, in place of CryptoKit. How the deterministic CBOR encoding is produced (a small encoder in the core or a CBOR library) is decided at M0 with its own ADR (ADR 0044); the core still only encodes statements and never decodes them.
- **Channel.** The core pushes statements to the app, and the app returns signatures, over the owner socket only (ADR 0044). The XPC per-message requirement cited above is replaced by socket peer admission, pending spike F1/SP-16. The app is still the only peer whose connection can submit a signature (INV-03).
- **App side.** The Swift app decodes the statement bytes it renders and signs with the Secure Enclave key, as before.
- **Scope.** Passkeys are out of the first release (PD-48, ADR 0046), so the WebAuthn challenge-length constraint above does not apply to it.

## Amendment (2026-12-11): field table of statement format 1

This amendment makes no new decision. The field table below was accepted with decision panel F1 (section 6.4) on 2026-12-07, and its only text was in the panel file removed from the tree on 2026-12-09 (commit 928a9b3), while this ADR, SA, SEC 5.4, TM T-017 and TESTING_STRATEGY AS-04 kept citing "17 positions". It is restored here in meaning, read with the amendments above; where a later decision changed a field, the table says so.

**Encoding.** The signed bytes are the ASCII domain prefix `VAULT-APPROVAL\x00` followed by one CBOR array in core deterministic encoding (RFC 8949 section 4.2.1: shortest forms, definite lengths). Fixed positions, fixed types, no maps, no optional reordering. Absent values are CBOR `null`.

| Pos | Field | Type | Content and reason |
|---|---|---|---|
| 0 | `format` | uint | 1. Any change to fields, kinds or popup templates raises it. |
| 1 | `vault_id` | bstr 16 | Random per vault. A statement from another vault fails. |
| 2 | `key_id` | bstr 32 | SHA-256 of the approval public key (X9.63 encoding). Binds the statement to the key; a new approval key (a restore, which is how keys are replaced in the first release, PD-45, or a device-key rotation) changes it. |
| 3 | `request_id` | bstr 16 | Core CSPRNG. The handle for this one approval. May appear in logs and in the agent's reply. |
| 4 | `nonce` | bstr 32 | Core CSPRNG. Sent only to the app inside the statement; never to agents, never logged. An agent therefore cannot reconstruct the statement bytes for another signer. |
| 5 | `kind` | uint | Closed enum: use (blind), hand-over, agent-typed value change, and each owner action kind of SEC 4.4 (PD-06). Stops an approval of one kind being used as another (PD-06, PD-11). The panel's passkey sign-in kind is not in the first release (PD-48, ADR 0046), and the device-code re-issue kind is unused while there is no device code (PD-45). |
| 6 | `secret_id` | bstr 16 or null | Which secret. Null for vault-wide owner actions. |
| 7 | `secret_version` | uint or null | Which version of that secret's record. |
| 8 | `place_of_use` | tstr or null | Canonical place from the vault's own record (C-4: one exact host), never the agent's claim. |
| 9 | `operation_digest` | bstr 32 or null | SHA-256 of the canonical operation (for a blind API use: method, host, header name; for an owner action: the new value of the changed setting). For an agent-typed value or an owner value change: HMAC-SHA256 under K_opd over the new value, so statements and logs cannot be used to guess it. |
| 10 | `session_id` | bstr 16 or null | The core's id for the agent session (PD-03, ADR 0029). A label, not a boundary. |
| 11 | `requester` | tstr | Agent program and start time as gathered by Kexat, shown as "reported", never as verified. |
| 12 | `secret_name` | tstr | As stored. Marked in the popup as agent-written if an agent created the secret (FR-12). |
| 13 | `agent_reason` | tstr | Untrusted, length-capped, shown as untrusted. |
| 14 | `shown_at` | uint | Core wall clock, Unix seconds, at the moment the popup is shown. Display and log only. |
| 15 | `expires_at` | uint | `shown_at + 300` (PD-07). Enforced on the continuous clock (`mach_continuous_time`), not on the wall clock. |
| 16 | `grant_seconds` | uint or null | 3600 for use grants (PD-02); null for one-shot kinds. A duration, not a time: the core starts the grant when it verifies the signature and measures it on the continuous clock, and ends it earlier as the grant lifecycle says (SA 7.2). |

There is no separate display digest. The app renders the popup only from the decoded statement, with a fixed template per `format` and `kind`, so the signed bytes are the displayed content. The app rejects any statement whose prefix, format or kind it does not know, and signs only bytes that arrived from the core on its admitted owner-socket connection (ADR 0044). The core procedure (mint at display, store under `request_id`, verify against the stored bytes and the pinned key, consume once by `request_id`, signatures accepted on the owner socket only) is SA 6.5 and 7.2 and the Decision above.

**Open gap.** SA 6.20 and SEC 4.4 say that the `set_place` and `set_injection` statements carry the old and new place or header as trusted fields, but in this table the new setting appears only as the digest at position 9, so the popup cannot show it. Which position carries it in readable form, and whether that raises `format`, is open as PRD OQ-64; the statement encoder is not built until it is answered.

## Amendment (2026-12-11): website names and passkeys in the popup

- **Passkeys return (ADR 0052, proposed 2026-12-11).** The amendments of 2026-12-08 and 2026-12-09 that set aside the "reported passkey origin" field, the WebAuthn challenge-length constraint and the panel's passkey sign-in kind are read through ADR 0052: Ask passkey signatures are approved through this statement again, and the WebAuthn constraint applies again. The one Touch ID at an agent's passkey creation (PRD PD-74) is approved through this statement too; its kind and fields are set with the passkey work under the review gate of ADR 0042.
- **Claimed website name.** For website logins and passkeys the website name is a required field of the fixed template, shown in the agent-written area with a fixed label meaning "claimed, not verified" (PD-65 (c)); its exact wording is set with the template, never as free text.
- **Ask popup wording.** The popup names the session and everything it starts, because a grant covers the whole process tree (T-016) (technical lead's ruling adopting the recommendation of PRD OQ-48, recorded as PRD PD-84, which maintainers may revisit).
- **First use of a record an agent created.** At Ask, that approval also confirms the record's place (ADR 0051 rule 3), so the statement carries the place as an agent-written field, as the `confirm_place` statement does (SEC 4.8).
- No new cryptography; the signing and verification of the statement are unchanged.

## Amendment (2026-12-12): ADR 0052 accepted

- On 2026-12-12 the maintainers accepted ADR 0052 (PRD PD-93), keeping its pending conditions (its spikes, or design-only status, or open questions). Accepted with it, as tied to it: the amendment of 2026-12-11 "website names and passkeys in the popup" above; nothing in it that depends on a spike is claimed until it passes. Every other amendment above keeps its own status.
- **Passkey statements (PRD PD-89, PD-91).** Every Ask passkey signature is approved through this statement, one Touch ID each; a grant never serves a passkey signature. The one Touch ID at an agent's passkey creation named in the amendment of 2026-12-11 applies only while the owner's starting-level setting is off; with it on, creation needs no Touch ID and no statement, and the passkey starts at Free (ADR 0052 amendment of 2026-12-12). No new cryptography; the statement encoding is unchanged.

## Amendment (2026-12-13): CBOR encoding

- The question left by the amendment of 2026-12-09, how the deterministic CBOR encoding is produced (a small encoder in the core or a CBOR library), is answered by ADR 0056, accepted on 2026-12-13 (PRD PD-101): a hand-written encoder in the core and no CBOR library. The core still only encodes statements and never decodes them; the statement format and its encoding are unchanged, and the encoder waits for PRD OQ-64 as this ADR says, at both the statement level and the item level (ADR 0056 amendment of 2026-12-13).

## Amendment (2026-12-21): agent-first 0.1 scope (ADR 0059, Proposed)

ADR 0059 item 3 (PRD OQ-117) proposes that Ask and Never move to 0.2 and that every record in 0.1 is Free, so 0.1 has no approval popup, no signed approval statement and no statement encoder. The statement format, its encoding and the popup text rules stay designed for 0.2. The original decision stays in force for 0.2, and for 0.1 too until ADR 0059 is accepted and OQ-117 is ruled.
