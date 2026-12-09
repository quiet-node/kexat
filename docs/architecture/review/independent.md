# Independent Technical Review of the Integrated Design

**Status:** design phase review, 2026-12-07. **Reviewer role:** Independent Technical Reviewer. **Scope:** [../SYSTEM_ARCHITECTURE.md](../SYSTEM_ARCHITECTURE.md) (cited `SA`), [../../security/SECURITY_ARCHITECTURE.md](../../security/SECURITY_ARCHITECTURE.md) (`SEC`), [../../security/THREAT_MODEL.md](../../security/THREAT_MODEL.md) version 2 (`TM`), [../../adr/](../../adr/) 0001 to 0033, checked against [../../product/PRD.md](../../product/PRD.md) and [../../CTO_WORKLOG.md](../../CTO_WORKLOG.md). Decision panels F1 to F5 were read only where a finding depends on them.

**Method.** All four documents were read together. Each PRD requirement family (FR, NFR, AG, HA, SEC, DEP, INT, EC, FS, AC) was checked against SA section 13 traceability and then against the flow it names. Each claim in SEC 11 was checked against TM v2. Each founder decision (PD-01 to PD-28) was checked for silent narrowing. CTO rulings on F1 to F5 are treated as final and are not reopened; where a finding touches a ruling, it asks the CTO for a clarification, not a reversal.

**Facts checked for this review.** RFC 9987 is "Secure Shell (SSH) Agent Protocol", May 2026 (fetched https://www.rfc-editor.org/rfc/rfc9987.html on 2026-12-07), so the SA 3.8 citation is correct. Everything else marked UNVERIFIED below was not confirmed.

**Severity scale.** Critical: the design cannot meet a founder decision or a core security promise as written. High: a requirement has no design, a published claim is false, or a founder decision is changed without escalation. Medium: an inconsistency or gap that will cause rework or a weaker product if left. Low: editorial or local.

**Overall result.** No Critical findings. Four High findings, all fixable by document edits plus founder escalation. No structural rework is needed.

---

## 1. Findings

### IND-01 (High): Claim corrections from TM v2 were never applied to the documents that carry the claims

**Evidence.**

- TM section 15 corrects three claims and adds two "must not make" claims. None of the corrections reached the claim sources.
- SEC 11.1, row "A copy of the vault's files is useless without this Mac's Secure Enclave and an enrolled finger." This is false as written. Slot L opens with the device code alone (SA 5.2, SA 6.16 step 3; TM T-098). The stated limit in that row does not mention the device code.
- SEC 11.1, row "After any restart, logout, crash or update, the vault key does not exist on the Mac until you touch Touch ID." Break-glass with the device code puts the VMK in core memory with no touch (SA 6.16 step 3). The stated limit mentions break-glass but the claim itself is still false.
- SA 6.11 step 5: "The value never reaches the agent's own stdout or the model context." The agent chooses the command after `--`, so `vault run --env K=<ref> -- printenv K` returns the value to the agent (TM T-102). ADR 0024 repeats the same framing in its trade-off analysis ("Child injection keeps the value out of the agent's own context").
- SEC 11.2 lacks the two claims TM 15 adds: "Handed-over values never reach the agent" and "The extension is part of the signed release" (T-103).

**Why it matters.** NFR-08 says the product, its screens and its documentation never state a protection stronger than PRD section 11. SEC 11 is the claims list the documentation will be written from. TM v2 was written after SA and SEC and nobody folded its corrections back.

**Fix.**

1. Copy the TM 15 wording into SEC 11.1 (both device-code rows), SA 6.11 step 5 and ADR 0024 trade-off analysis and consequences.
2. Add the two TM 15 "must not" claims to SEC 11.2.
3. Add a rule to the blueprint: SEC 11 is the only claims list, and every TM revision ends with a diff against it.

### IND-02 (High): Owner add, edit, delete and restore of secrets have no flow, no owner-action kind and no interface

**Evidence.**

- Requirements that need these operations: FR-30 ("the owner can restore it"), HA-05, AC-24 ("the owner can see the previous version and restore it, and the log shows both the change and the restore"), AC-25 (log entry for "a restore of an earlier version"), J-11 step 3, EC-12 ("The agent cannot remove them. The owner can."), EC-05 (owner updates the place of use), AC-01 ("A secret added by the owner"), FR-02 and D-10 (the vault replaces the owner's password manager, so he must be able to add and edit logins by hand), and assumptions A-02 and A-03.
- FR-49 says the label "clears only when the vault replaces the value with one no agent received". No owner flow generates a fresh value that no agent received, so the label can never clear for most secrets.
- SEC 4.4 lists every owner-action kind. It has no `add_item`, `edit_item`, `delete_item`, `restore_version` or owner `generate_value`. SA 4.2 has only a generic `owner_action_begin{kind, params}`.
- SA 13 traces FR-30 and HA-05 to "5.1" (the entity table) and "6.6" (the agent-typed change flow), and EC-12 to "5.1 agent write counters". None of these is a restore or delete flow. The traceability table claims coverage that does not exist.
- Searches of SA, SEC, TM, all ADRs and F1, F3, F4 and F5 for owner add, edit, delete and version restore found nothing.

**Why it matters.** This is basic password-manager behaviour, and PD-06 bears on it directly. Deleting a secret removes undo, so it needs a fresh Touch ID. Restoring an earlier version may restore a value an agent has seen, so that version's agent-exposed flag must carry over, or the label (FR-49, PD-09) becomes wrong. Owner deletion also interacts with PD-21 (versions kept until the owner clears them), the log, backups and the "cleared, never erased" wording (F5 RT-16).

**Fix.**

1. Add owner-action kinds to SEC 4.4:
   - `add_item`: no Touch ID; nothing is widened, because new items start at Ask.
   - `edit_item`: non-value fields; Touch ID only where PD-06 applies.
   - `set_value_owner`: typed or vault-generated. A generated value no agent received clears the label (FR-49).
   - `restore_version`: carries over the restored version's agent-exposed flag.
   - `delete_item`: Touch ID under PD-06. Leaves a tombstone like `clear_versions`, keeps log references and is never "erased".
2. Add one flow to SA section 6.
3. Correct SA 13 rows FR-30, HA-05, EC-05, EC-12, AC-01 and AC-24.
4. Ask the founder to confirm A-02 and A-03. They are still "not decided" in PRD 14.2, and the CTO recommendation should be to confirm both.

### IND-03 (High): Founder decisions are changed in several places, there is no single register, and the worklog rule on open questions is broken

**Evidence.**

- CTO_WORKLOG "Rules for this lifecycle": "Open questions live only in PRD section 21." PRD 21 holds only OQ-29, OQ-13 and OQ-30. Founder items now live in four different, overlapping, diverging lists:
  - the worklog E-1 to E-8;
  - SEC 13.2 (16 items);
  - TM 17 (13 items);
  - inline "pending founder" notes in SA and the ADRs.
- Changes to founder decisions that appear in none of the E-1 to E-8 escalations:
  - **PD-14, FR-32, AC-27 ("exactly five things by hand, in this order").** SA 6.2 adds a conditional hand step: turn off automatic login. It comes from F1 7.3 item 7 and is required by Apple's rule that Touch ID needs a password after a restart with automatic login. It is missing from the worklog and from SEC 13.2. It also places hand step 2 at the Installer, which SEC 13.2 item 3 does list.
  - **PD-12, FR-45, AC-49.** "Bitwarden SSH-key items are imported as agent-usable SSH keys at Ask." The F2 ruling makes RSA keys owner-only. F2 RT-6 says this becomes founder-level only if its options 1 to 3 fail. The ruling skipped to option 4. SEC 13.2 item 5 lists it; the worklog does not.
  - **PD-21 ("Growth from agent writes gets one vault-wide limit, set by the threat model").** SEC 4.6 and ADR 0028 set three limits: L-1 per value, L-2 per 24 hours (a rate limit, not a growth limit) and L-3 retained. L-2 refuses honest work by count, which PD-21 did not authorise. ADR 0028 is "Proposed" with no named decider.
  - **PD-18 ("Rewritten after every change").** SA 5.4 coalesces changes for 60 seconds, slows to one snapshot per 10 minutes after the third agent change in an hour, and sends log-only entries at most hourly. SEC 13.2 item 11 lists it; the worklog does not.
  - **FR-31 (aggregation), FR-12 and AG-07 ("verified by the vault" becomes "reported by macOS"), PD-26 ("one administrator approval" becomes one per update as well), PD-05 (popup then refuse, or refuse at once).** Each sits in SEC 13.2 or TM 17 only.
- OQ-29 is marked in PRD 21 as needed "before the architecture is final". SA and TM WA-11 model the CTO recommendation without saying the architecture cannot be final until it is answered.
- CON-07: nothing is built until the founder approves the foundational design. Without one register the founder cannot approve a complete list.

**Fix.**

1. Make PRD section 21 the single register, as the worklog requires. Add every open founder item as a numbered OQ (from OQ-31 onward) with the CTO recommendation. Replace the lists in SEC 13.2 and TM 17 with links to it.
2. Add the un-escalated changes above to the worklog as E-9 onward:
   - auto-login hand step;
   - RSA owner-only;
   - three agent write limits;
   - backup coalescing;
   - log aggregation;
   - "reported by macOS";
   - admin prompt per update.
3. Once the founder confirms, issue one PRD change set covering PD-04, PD-12, PD-14, PD-18, PD-20, PD-21, PD-26, FR-12, FR-31, AG-07 and AC-27, so the PRD and the design agree again.

### IND-04 (High): The device code reopens the theft path that `biometryCurrentSet` was chosen to close, and no document owns the fix

**Evidence.**

- The F1 ruling chose `biometryCurrentSet` because "theft with a known Mac password defeats biometryAny".
- TM T-099 (Open, impact Critical) shows the device code restores that path. A thief with the Mac and the login password adds a finger, which invalidates the keys. He then types the device code if it was stored with the Mac ("device-local" invites this), re-enrols his own finger (SA 6.16 re-enrolment steps 2 and 3) and holds every owner power: view and copy every secret, lower levels, re-issue the recovery key.
- TM 12.2 confirms: "Password known and the device code found: Everything."
- TM proposes guidance and a re-enrolment delay. SA 6.16, SEC 4.4, SEC 13.1 and ADR 0010 adopt neither. ADR 0010 "Consequences" does not mention the case.

**Why it matters.** The same three-way coincidence (Mac, password, code) is plausible for the stated owner persona, who is not a security specialist. The outcome is total loss with no detection. The fix is small.

**Fix.**

1. In SA 6.16, re-enrolment after "fingerprints changed" (not after "keys missing" alone) starts a fixed waiting period before the new keys are enrolled. The period is 24 hours as the starting value, with a persistent vault-window banner and a log entry. During the wait the vault stays in its current state (Free only if break-glass was used). This gives the owner time to erase the Mac with Find My.
2. Setup copy (SA 6.2 step 6) and the stated limit in ADR 0010 say: "Never keep the device code with the Mac. With the Mac and your login password it gives full control."
3. Record the delay as a founder item, because it slows a legitimate owner who changes fingers (part of IND-03's register).
4. Add a T-099 case to F1/SP-13.

### IND-05 (Medium): Open threats with High and Critical residuals from TM v2 have no owner in the architecture

**Evidence.**

- TM 14.1 ranks T-090 (9, Open) and T-021 (9, Open) first and second. T-020 (6, Open) is ninth. T-069 (6, Open) sits just outside the ten.
- None has a control or an owner in SA or SEC:
  - **T-021, habituation after import.** There are no daily approval and denial counts per reported program. TM 10.2 and SA 10 status page list none.
  - **T-020, pre-emption.** There is no delay between a popup appearing and the Touch ID prompt starting, and no queue count in the popup.
  - **T-069 and TM 12.3 item 4, the SEC-19 answer.** There is no setup summary of every program that connected during setup, with its signing identity and path.
  - **T-090.** There is no check for Touch ID for sudo.
- SEC 12 is "the" verification plan, but proposed spikes SP-26 to SP-29 are not in it.

**Fix.** Adopt the cheap controls into SA and SEC, or record them as accepted with a named owner:

1. Status-page counts per reported program per day.
2. A short delay (about 1.5 s) before the app starts the Touch ID evaluation for a newly shown popup, and "N more waiting" in the popup.
3. A setup summary built from core admission records (SA 4.1 already logs identity and audit session).
4. A setup check that reads `/etc/pam.d/sudo_local` for `pam_tid.so` and warns. That file is world-readable on stock macOS; this is UNVERIFIED and needs a SP-25 case.
5. Add SP-26 to SP-29 to SEC 12 with gate status.

### IND-06 (Medium): The rule for where agent bytes are parsed is stated one way and applied another

**Evidence.**

- SA 4.3 heads the re-check column "by byte comparison, never a second parser". In the same table, the `fields` row says the core "rebuilds the URL from parts and reads the host back with the same Foundation API URLSession uses". That is a second parser in the core over agent-supplied path and query bytes.
- On the primary egress path (SA 4.9.2), URLSession inside the core parses the full URL (agent path and query) and every upstream response, including HTTP/2 framing.
- The fallback engine (SA 4.9.3, SA-D3) sends upstream HTTP/1.1 framing to a helper because "an echo endpoint makes upstream bytes agent-shaped". The same reasoning applies to the primary path, where those bytes are parsed in the core.

**What the design actually does.** The effective rule is "Apple framework parsers may run in the core; parsers we write that read agent-shaped bytes run in the helper". That is a defensible rule, but it is not the one written.

**Why it matters for complexity.** The per-session `fields` helper job is a process per agent session (with the 8-per-session and 32 vault-wide caps, a first-call spawn of about 20 ms, and T-110 capacity exhaustion). It splits a URL string that the core then parses again with Foundation anyway.

**Fix.** Ask the CTO to clarify the scope of the F2 ruling. This is not a reversal: as written, the design does not meet "every agent-reachable byte stream" either way.

- **Preferred.** State the effective rule in SA 3.2, SEC 7 and ADR 0004. Drop the `fields` job. Validate request fields in the core with Foundation `URLComponents` plus the existing strict byte grammar and the non-trapping reader.
- **Alternatively.** Keep the job and correct the SA 4.3 wording and SEC 7 "Parses agent bytes" row to admit the Foundation read-back and URLSession.

Either way, the ssh, nm, webauthn, import, names and http_resp jobs stay in the helper.

### IND-07 (Medium): Owner actions wait behind agent popups, and the owner's way out counts toward the cut-off

**Evidence.**

- SA 7.3: owner actions use the single popup slot and "a popup on screen is never pre-empted".
- An owner who opens the vault window to view or copy his own password (PD-13), or to raise a level, waits up to 5 minutes, or closes the agent popup.
- Closing counts toward the cut-off (SA 6.12 step 1, 7.2 counting).
- Result: the owner's normal use of his own vault trips the cut-off and trains him to dismiss popups without reading. That feeds T-021 and T-079. PD-07 requires one popup on screen at a time; it does not require the owner to wait.

**Fix.** When the owner starts an owner action in the vault window while an agent popup is showing:

1. Withdraw the agent popup back to the head of its session's queue without counting it.
2. Show the owner action.
3. Re-show the agent request afterwards with a fresh 5-minute clock (consistent with C-2: the clock starts at display).

Record this in SA 7.2, SA 7.3 and ADR 0019.

### IND-08 (Medium): A simpler update notice meets the same requirements than stripped Sparkle

**Evidence.**

- SA-D8 keeps Sparkle in the owner app only to announce updates. Its installer components are stripped, which F3/S6 must prove. The app ignores every feed URL and opens a compiled-in page.
- What remains of Sparkle is a feed fetcher and XML parser running inside the process that can use the Secure Enclave keys (TM T-112, Medium). Whether it verifies the signature before parsing is UNVERIFIED.
- The pre-decided fallback (a small Ed25519-signed manifest verified with CryptoKit) does everything the notice needs. It removes one third-party code base from the allowlist (SEC 8), removes gate F3/S6 and T-112, and removes T-074's dependence on a spike.
- G6 ("two vendored C code bases plus one pinned Go tool") already omits Sparkle, so the design's own simplicity goal reads as if Sparkle were gone.
- The F3 ruling limits what Sparkle may do ("Sparkle only announces updates"); it does not require Sparkle.

**Fix.**

1. Ask the CTO to make the SA-D8 manifest the primary design.
2. Have the app (not the core) fetch and verify it, so the core keeps no outbound path except upstream egress.
3. Update ADR 0025, SEC 8 and SEC 9, and TM T-074 and T-112.

If Sparkle stays, add it to G6 and give a written reason it is worth a third-party dependency.

### IND-09 (Medium): The agent's part of setup assumes an agent can install a browser extension unattended

**Evidence.**

- SA 6.2 step 10 has the agent install the extension in the agent's browser profile. The extension comes from the Chrome Web Store (E-8, ADR 0026).
- Installing from the store requires the person to confirm in a browser-owned dialog. A page-level or CDP-driven agent is not known to be able to click it, and sideloading through external-extension preference files also needs a user enable step. Both are UNVERIFIED for Chrome, Brave, Edge and Ego Lite.
- If either needs a person, PD-14's five hand steps become six for anyone using browser fill.
- NFR-01 and AC-28 measure the agent's part until "the vault's own window shows setup finished". SA 6.2 shows "finished" at step 8, before the agent's step 10. The agent's work is therefore neither timed nor verified in the window, which is the T-069 gap.

**Fix.**

1. Add a case to F4/S5 and TM SP-10: can an agent complete extension install in each supported browser with no person?
2. If not, add the step to the founder register (IND-03) as a PD-14 change.
3. Move "setup finished" in the vault window after the agent's connection test, and show which clients connected (IND-05 item 3).

### IND-10 (Medium): ADR 0009 status and citation contradict the CTO ruling

**Evidence.**

- ADR 0009 status: "Pending founder (TM 17 item 3, biometry flag)". Its consequences say "Founder must confirm the biometry flag choice (TM 17 item 3)".
- The CTO ruling on F1 is final and fixed `biometryCurrentSet`.
- TM v2 section 17 lists the `biometryCurrentSet` choice as closed by the ruling. TM 17 item 3 is now "Theft with a known login password", a different question.
- SEC 13.2 item 2 also lists `biometryCurrentSet` as a founder item.

**Fix.** Set ADR 0009 to Accepted (F1 ruling), with the consequence (every finger change needs re-enrolment) recorded as information for the founder, not a pending decision. Fix the citation. Remove or reword SEC 13.2 item 2.

### IND-11 (Low): SA contradicts itself on alerts

**Evidence.** In SA 8, the "Disk full" row says "slot rotation failure keeps old slot and alerts". SA 6.3 step 6 says "Only the cut-off raises an alert (FR-19, AC-11)", and the "Slot rotation write fails" row says "vault-window notice".

**Fix.** Replace "alerts" with "shows a vault-window notice".

### IND-12 (Low): ADR 0010 says slot L travels in Time Machine; SA says `data/` is excluded

**Evidence.**

- ADR 0010 trade-off analysis: "DC's slot travels in a Time Machine copy of the core account's directory".
- SA 5.3 and TM T-098 say `data/` is excluded from Time Machine, with local APFS snapshots (root-readable, up to 24 hours) as the residual.

**Fix.** Reword ADR 0010 to name local snapshots and root, matching SA 5.3.

### IND-13 (Low): "Every derivation includes the vault id" is not true for derivations from the recovery key

**Evidence.**

- SEC 5.5 and SA 5.1 say the vault id is in every derivation.
- SA 5.2 derives the backup identity seed, K_auth and K_bk with the constant salt `recovery-salt/v1` and no vault id. This is probably deliberate, because a new Mac must derive them from the recovery key alone.

**Fix.** Narrow the rule in SEC 5.5 to "every derivation from MK" and state why the recovery-key derivations omit it. The external cryptography reviewer (ADR 0033) will read both statements.

### IND-14 (Low): The `vault_locked` refusal advertises the break-glass path to agents

**Evidence.**

- SA 4.12 `vault_locked` text: "If Touch ID is broken, only the owner can unlock Free use from the vault window."
- An agent that reads this learns there is a typed-code path. That is the starting point of T-100 (break-glass ceremony abuse) and T-098 (code phishing).
- AG-13 and DEP-05 require the refusal to explain no-Touch-ID limits for Ask. They do not require mentioning a locked-vault bypass.

**Fix.** Drop the sentence from `vault_locked`. Keep the explanation in the vault window, which only the owner sees.

### IND-15 (Low): The Remote Login rule is a half measure with no PRD requirement behind it

**Evidence.** ADR 0030 and SA 4.8.2 turn off Free fill and Free hand-over for non-console audit sessions. Free `http_request` and SSH signing stay on (TM T-111). Someone with the owner's password and Remote Login on is the owner account and can drive everything else. No PRD requirement asks for the rule.

**Fix.** Either drop the rule and state the limit (simpler; consistent with E-5), or apply it to every Free path. Keep the audit-session field in the log either way. This is already a founder item, and the CTO recommendation should name one of the two.

### IND-16 (Low): ADR 0032 and 0033 are missing from SA section 14

**Evidence.** The ADR README "Notes" says so itself.

**Fix.** Add both rows to SA 14.

---

## 2. Areas that hold up

These were checked and found sound. They need no change beyond the findings above.

- **Check order and Never invisibility (SA 4.4, 5.5; SEC 4.3; PD-10).** Steps before visibility do not depend on vault contents. A single "not visible" result is used for every case. Fixed-length refusal entries, padding, and identical `create_secret` and signup replies close the timing and side-effect oracles that version 1 left open.
- **The restart lock is cryptographic (C2, SA 5.2, 6.3; ADR 0008).** The VMK never exists in the owner session. The inner key rotates per unlock. Trust anchors fail closed. PD-04 is met by construction, not by a flag, apart from the break-glass carve-out (E-2).
- **No owner operation exists on any agent-facing face (SEC 4.5, SA 4.1).** Signatures are accepted only on `<id>.owner`, over core-minted, core-stored statement bytes consumed by `request_id`. This meets PD-23, AG-10 and INV-03 as strongly as a same-uid design can.
- **Blind egress built from parts (SA 4.9.1).** The host comes from the owner record, exactly one header is injected, redirects are never followed, and no connection is shared. A narrow, testable implementation of PD-25 and C-4.
- **SSH (SA 4.7, 6.8; ADR 0022).** Bind-required signing, the core verifying the bind itself, userauth-only signing and `known_hosts` never a trust source. This is a stronger reading of PD-25 than stock agents give.
- **Staged multi-step operations (SA 5.3.1).** A crash can never commit a paper secret the owner did not write down. Easy to miss; done correctly.
- **Rollback and backup integrity (SA 5.4, 5.6; ADR 0015 to 0017).** Authenticated names, supersession markers, and the rule that unauthenticated signals never block or prompt for the recovery key are well reasoned. The complexity is earned by real F5 red-team attacks.
- **Refusal vocabulary (SA 4.12).** Covers every refusal AG-13 lists, with exact text and consistent cut-off counting under PD-07, C-1, C-2 and C-3.
- **Logout predicate (SA-D1, ADR 0012).** Correctly identifies that a non-root daemon cannot watch audit sessions. It gates on SA/S-1 and pre-names a fallback instead of assuming.
- **Spike hygiene and evidence labels.** Spike IDs are qualified across documents, UNVERIFIED is used honestly, and SEC 12 names a gate for every control except the four proposed TM spikes (IND-05).
- **Requirement coverage overall.** Apart from IND-02, every FR, AG, SEC, DEP, INT, EC, FS and AC row maps to a real component and flow. No component lacks a requirement except Sparkle (IND-08) and the Remote Login rule (IND-15).

## 3. Verdict

**Sound architecture; ready for the blueprint once IND-01 to IND-04 are closed.**

The design is internally consistent on the things that decide whether the product is safe: custody, approval, invisibility, egress and isolation. Its weaknesses are documentation drift and governance:

- TM v2's corrections did not flow back into the claims (IND-01).
- Ordinary owner secret management was never designed (IND-02).
- Founder decisions were narrowed in four places without one register (IND-03).
- One theft path that a ruling meant to close is open again (IND-04).

All four are fixed by edits and one founder round. None reopens a CTO ruling. IND-06 and IND-08 are the two places where a simpler design meets the same requirements, and both are offered to the CTO as clarifications, not reversals.
