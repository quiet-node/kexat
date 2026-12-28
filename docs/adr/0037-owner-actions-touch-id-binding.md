# ADR 0037: Owner secret management: owner-action kinds and Touch ID bound to the change digest

## Status

Accepted 2026-12-07 (design review SEC-02, IND-02). Touch ID on the owner's own value replacement (`owner_set_value`): accepted 2026-12-07 (PD-33). Amended 2026-12-07 (PD-33, see Amendment). Pending spike F1/SP-12 (window-driving cases). Amended 2026-12-08 (PD-45, see Amendment). Amended 2026-12-09 (PD-48, PD-49, PD-50, see Amendment). Amended 2026-12-11 (see Amendment, the Seal, the starting-level setting and website places): `seal` and `end_grants_and_sessions` join the owner kinds; turning on the PD-68 setting needs Touch ID; website places return. Amended 2026-12-12 (see Amendment, ADR 0048, ADR 0051 and ADR 0052 accepted): ADR 0048, ADR 0051 and ADR 0052 accepted (PRD PD-93), keeping their pending conditions; accepted with them: the amendment of 2026-12-11 "the Seal, the starting-level setting and website places"; the interim exceptions to the starting-level setting no longer hold (PRD PD-88, PD-89). Amended 2026-12-21 (see Amendment, agent-first 0.1 scope; accepted with ADR 0059 on 2026-12-21): no Touch ID binding in 0.1, where each owner-action kind is an agent command, a root step or absent; the owner actions and their binding return in 0.2. Amended 2026-12-27 (see Amendment, `reissue_recovery_key` in 0.1; PRD PD-162): the kind is a root step in 0.1.

## Date

2026-12-07

## Context and problem

The design had no owner flows for adding, editing, deleting or restoring secrets (IND-02), although D-10 makes the vault the owner's only desktop password manager. Owner edits in the Kexat window were not Touch ID actions (SEC-02), so an agent with Accessibility could drive the genuine window to move a Free key's recorded API host to a host it controls (the next blind request would inject the key there), replace a value without the popup PD-08 requires for agent-typed values, or delete an item and all its versions.

## Requirements and constraints

- PD-06 (anything that gives agents more, removes undo or the log, or changes recovery needs a fresh Touch ID for exactly that change), PD-08, PD-09 and FR-49 (the agent-exposed label), PD-21, PD-23, A-02, A-03; SEC-02 and IND-02 (high); F5 RT-16 ("cleared", never "erased").

## Options considered

1. **Named owner-action kinds, Touch ID where PD-06 applies plus the owner's value replacement, with the statement binding the change itself (chosen).**
2. **Touch ID on every owner edit:** adds prompts for changes that widen nothing, such as renaming or raising a guard level.
3. **No Touch ID on owner edits:** leaves the window-driving attacks in SEC-02 open.

## Trade-off analysis

Binding the change itself (old and new place or header, or a digest of the new value) into the signed statement means an agent that drives the window cannot swap the change between what the owner sees and what the finger approves. Only the owner's own value replacement goes beyond PD-06 as written, because it widens nothing and keeps undo; it is included because it is the exact credential-swap path PD-08 closes for agents.

## Security and operational implications

- `add_item`: no Touch ID; new items start at Ask.
- `edit_item`: non-value fields. Touch ID only where PD-06 applies; raising security (setting Never, switching hand-over off) needs none.
- `set_place` (any change to an owner-set API host, website host list or SSH host) and `set_injection` (injected header name or prefix): Touch ID; the statement carries the old and new values as trusted fields.
- `owner_set_value` (typed or vault-generated): Touch ID; the statement carries `operation_digest` = HMAC(K_opd, value) as for `agent_typed_change`, and the app shows the same digest code it signs. A vault-generated value that no agent received clears the agent-exposed label (FR-49).
- `restore_version`: treated as a value change under the `owner_set_value` rules; the restored version keeps its own agent-exposed flag, so the label stays correct.
- `delete_item`: Touch ID; leaves a tombstone as `clear_versions` does, keeps log references, and the product says "cleared", never "erased".
- Kind names must match SECURITY_ARCHITECTURE 4.4 and the flow in SA 6.20 (SA-D16).
- Revealed values, the recovery key and the device code are shown in views marked not accessible to assistive technology and excluded from window sharing where macOS honours it (UNVERIFIED for ScreenCaptureKit on macOS 15 and later; no claim either way).

## Evidence

- Design review concerns SEC-02 and IND-02 (plain ids; open concerns in [RISK_REGISTER](../architecture/RISK_REGISTER.md)); [SECURITY_ARCHITECTURE 4.4](../security/SECURITY_ARCHITECTURE.md); [SYSTEM_ARCHITECTURE SA-D16](../architecture/SYSTEM_ARCHITECTURE.md); [PRD PD-06, PD-08, A-02, A-03, OQ-34](../product/PRD.md).

## Decision

Add owner-action kinds for add, edit, place change, injection change, owner value change, version restore and delete. Every kind that widens agent power, removes undo or replaces a value needs one Touch ID over a statement that binds the exact change. Proceed with Touch ID on `owner_set_value` pending confirmation (OQ-34).

## Consequences and accepted compromises

- The owner touches the sensor for every value replacement, including their own routine edits.
- A window-driving agent can still stage an action; it cannot complete one without the owner's finger on the exact change (T-011 remains).

## Revisit conditions

- PD-33 is reversed on Touch ID for owner value replacement: drop it for `owner_set_value` and `restore_version` and record the credential-swap residual.
- F1/SP-12 shows the digest code can be swapped between display and touch.

## Amendment (2026-12-07, PD-33)

On 2026-12-07 PRD OQ-34 was decided as PRD PD-33. It confirms A-02 (only the owner deletes a secret) and A-03 (the owner adds and edits secrets by hand in the vault): the owner's own replacement of a value needs one Touch ID that approves exactly the new value; adding an item needs none, because new items start at Ask; deletion leaves a tombstone, not an erasure. This extends PD-06. "Pending confirmation (OQ-34)" in the Decision now reads as decided by PD-33, and the revisit condition on reversing PD-33 applies only if that decision changes. Spike F1/SP-12 is still pending.

## Amendment (2026-12-08, PD-45 cut list)

PRD PD-45 (2026-12-08) removes the device code from the first release (ADR 0010 amendment). The sentence about showing "the recovery key and the device code" now covers the recovery key only, in views marked not accessible to assistive technology and excluded from window sharing where macOS honours it. Nothing else in this ADR changes.

## Amendment (2026-12-09, PD-48, PD-49, PD-50)

- **Agent vault only (PD-49).** Kexat is the agent vault only; the owner keeps their existing password manager for daily use, and FR-02 (replacing the password manager on the desktop) is dropped until autofill returns. The context sentence that D-10 makes the vault the owner's only desktop password manager no longer holds. The owner flows above are still needed, because A-02 and A-03 make the owner the only one who adds, edits and deletes secrets, and every owner-action kind and its Touch ID rule is unchanged.
- **No website hosts (PD-48).** There is no website fill in the first release (ADR 0046), so `set_place` covers owner-set API hosts and SSH hosts; the website host list returns with browser fill.
- **Transport (PD-50).** The owner actions reach the Rust core over the owner socket of ADR 0044, which alone accepts approval signatures and owner actions (INV-03). The statement binding, the digest code and the kind names are unchanged.

## Amendment (2026-12-11): the Seal, the starting-level setting and website places

- **Tightening kinds (ADR 0048, proposed 2026-12-11).** `seal` (PD-64) is an owner action kind that needs no Touch ID because it only tightens, on the owner socket only; unsealing is the Touch ID unlock. `end_grants_and_sessions` would be one too, but it stays proposed: PD-64 does not name it (ADR 0048).
- **Starting-level setting (ADR 0051, PD-68).** Turning on "accounts created by agents start as Free", which covers everything an agent creates (interim exceptions while PRD OQ-91 and OQ-93 are open: an API key's agent-proposed host is used only after the owner approves it, and a passkey created through the bridge starts at Ask), gives agents more, so it is an owner action with Touch ID bound to the change digest (kind `set_agent_start_level`, a recommended name; SEC 4.4); turning it off needs none.
- **Website places return (ADR 0052).** `set_place` and the fill host actions cover website hosts and passkey relying parties again; confirming the site of an imported passkey is an owner action with Touch ID (PRD PD-79).

## Amendment (2026-12-12): ADR 0048, ADR 0051 and ADR 0052 accepted

- On 2026-12-12 the maintainers accepted ADR 0048, ADR 0051 and ADR 0052 (PRD PD-93), each keeping its pending conditions (its spikes, or design-only status, or open questions). Accepted with them, as tied to them: the amendment of 2026-12-11 "the Seal, the starting-level setting and website places" above; nothing in it that depends on a spike is claimed until it passes. Every other amendment above keeps its own status.
- **Starting-level setting (PRD PD-87 to PD-89).** The interim exceptions named in the amendment of 2026-12-11 above no longer hold: with the setting on, an API key an agent created is used at once at the host the agent recorded, frozen at creation, and a passkey an agent creates needs no Touch ID and starts at Free. Turning the setting on stays an owner action with Touch ID bound to the change digest; turning it off needs none; an agent can never turn it on, since the change is accepted on the owner socket only (a window-driving agent can stage it for the owner's touch, THREAT_MODEL T-011). A later change of the frozen host is an owner action (`set_place`).
- `end_grants_and_sessions` stays as proposed in ADR 0048 (PRD PD-64).

## Amendment (2026-12-21): agent-first 0.1 scope (ADR 0059, Proposed)

ADR 0059 items 4, 5, 9 and 17 (PRD OQ-118, OQ-119, OQ-121, OQ-115) propose that 0.1 has no owner-only power and no Touch ID: agents create, change and delete records at once, no command clears history, and a record's host is fixed at save with no change command. The owner actions of this ADR and their Touch ID binding return in 0.2. The original decision stays in force for 0.2, and for 0.1 too until ADR 0059 is accepted and OQ-115, OQ-118, OQ-119 and OQ-121 are ruled.

ADR 0059 item 19 (PRD OQ-118, OQ-125) proposes the 0.1 outcome of every owner-action kind of this ADR, in a table in ADR 0059. Absent from the 0.1 binary: `clear_versions`, `clear_log_archive`, `reissue_recovery_key`, `rotate_device_keys`, `accept_older_vault`, `view_value`, `copy_value`, `raise_write_limit`, `set_injection` and `set_place`. The backup place and the write-limit values are set only by the root install step and stored root-owned. `restore_backup` and remove-everything run only from the root install or uninstall tool, with the administrator password typed by the owner. Every other kind has its 0.1 outcome in that table: an agent command under the Free level, a root step, or absent. There is no recovery key re-issue in 0.1; losing the paper recovery key makes the backups unopenable. The Touch ID binding of this ADR is unchanged for 0.2. The original decision stays in force for 0.2, and for 0.1 too until ADR 0059 is accepted and OQ-118 and OQ-125 are ruled.

## Amendment (2026-12-27): `reissue_recovery_key` in 0.1

PRD PD-162 (the owner's decision in chat on 2026-12-27) gives 0.1 a root step with which the owner makes a new recovery key while the Mac still works. The amendment above lists `reissue_recovery_key` among the kinds that are absent from the 0.1 binary and says that 0.1 has no re-issue; both no longer hold. In 0.1 the kind is a root step, with the administrator password typed by the owner, as `restore_backup` is. Its form is in the ADR 0059 amendment of the same date (Proposed, pending PRD OQ-195). The Touch ID binding of this ADR is unchanged for 0.2.
