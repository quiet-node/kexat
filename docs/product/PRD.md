# Product Requirements Document: Kexat

**Status:** accepted 2026-12-07 (PD-44); updated 2026-12-09 with PD-48 to PD-58. **Owner and decision authority:** maintainers.

**Inputs:** discovery decisions (`D-xx`), proposals accepted in discovery (`P-xx`) and sections of the discovery record (`DISC §n`) are cited by ID; this document holds their binding wording, and the decisions made after discovery in section 0 (PD-xx) override them where they differ. [../research/discovery-research.md](../research/discovery-research.md) is the evidence behind three of those decisions.

**Product name:** Kexat (PD-56). This document says "Kexat" for the product and "the vault" for the stored secrets and their data.

## 0. How to read this document

This document keeps three kinds of statement apart, and each kind lives in its own place.

- **Confirmed requirements** live in sections 7 to 13. Each has an ID and a source. A source is a discovery decision (`D-xx`), a proposal accepted or not objected to in discovery (`P-xx`), or, where discovery stated something without giving it an ID, a section of the discovery record (`DISC §n`). A decision made after discovery has the form `PD-xx` and is listed under "Decisions made after discovery" below.
- **Assumptions** live only in section 14.2, with IDs `A-xx`. An assumption is something this document needs in order to be complete that discovery did not establish. A row marked "Decided: PD-xx" has since been settled by that decision and keeps its ID; every other row in section 14.2 has not been decided.
- **Open questions** live only in section 21, with IDs `OQ-xx`. The thirteen open questions from discovery section 8 and the ones found while writing and reviewing this document share one numbering. OQ-31 to OQ-45 were added on 2026-12-07 from the design phase, so that section 21 is the single register of open questions. Every open question except OQ-39 has been decided or closed: PD-29 to PD-43 for those decided on 2026-12-07, and PD-48, PD-55 and PD-56 for OQ-36, OQ-30 and OQ-13 on 2026-12-09; section 21 maps each. Decided numbers are not reused, with one exception: OQ-39 was reissued on 2026-12-09 for the contributor licence question, and the earlier OQ-39 (backup promise in practice) is cited as its decision, PD-37. Where the maintainers have a view it appears as a labelled recommendation, which is advice and not a decision.

When a confirmed requirement depends on an assumption or an open question, it points to that ID instead of quietly filling the gap.

This is a product document. It does not choose technologies, languages, frameworks or protocols, and it does not design the architecture. Those belong to later phases. The exceptions are the few mechanisms a decision names itself, such as the Secure Enclave signature (PD-23), the separate system account (PD-26), the licence (PD-28, PD-55), and the Rust core with a small Swift app and the Rust cryptography set (PD-50, PD-51).

### Decisions made after discovery

Each row records who decided it and when. A row that a later row changes keeps its text and names the later row.

| ID | Decision | Decided |
|---|---|---|
| PD-01 | Bitwarden stays on the owner's phone as a stated transition until phone support ships. Kexat replaces the password manager on the desktop. The phone is not a concern for the first release. Consequence, stated plainly: during the transition the secrets the owner keeps in Bitwarden also remain on Bitwarden's servers, so for those secrets Kexat is not the only home and its protection does not cover that copy (SEC-18). This narrows D-10 for the first release. (Desktop part superseded by PD-49.) | Maintainers, 2026-12-06, answering the former OQ-23 |
| PD-02 | An approval of an Ask secret ends when the agent session that asked ends or one hour after it was given, whichever comes first. The hour is fixed in the first release. This settles discovery section 8 item 2: both rules apply. Consequence, stated plainly: an agent working for longer than an hour on an Ask secret needs a fresh approval, so long unattended work belongs on Free secrets. Every approval uses a fresh Touch ID; Kexat never reuses an earlier one. The hour is clock time and keeps running while the Mac sleeps. | Maintainers, 2026-12-06, answering the former OQ-02 |
| PD-03 | **Agent session.** A session is one run of one agent, from start to exit. Programs it starts belong to it. A restart or a second agent is a new session. The popup names the agent program and when it started. Stated limit: any agent that can run commands can start a fresh session whenever it likes, so sessions only keep honest agents' approvals apart and end approvals at exit. No safety limit may depend on sessions. | Maintainers, 2026-12-06, answering OQ-01 |
| PD-04 | **Restart.** Every time Kexat starts (Mac restart, logout, crash or update) it is locked until the owner gives a fresh Touch ID. Being logged in to macOS does not count. While locked, every request, Free included, gets a "vault locked" refusal. Accepted cost: a restart while the owner is away (for example an overnight update) blocks agents until they return. Amended by PD-31 (2026-12-07). Read with PD-52 (2026-12-09): there is no idle auto-lock. | Maintainers, 2026-12-06, answering OQ-11 |
| PD-05 | **No Touch ID.** Approvals and protected owner actions need Touch ID, built in or on Apple's Touch ID keyboard. No click-only approval and no typed-password fallback. Without Touch ID, Ask requests are refused when the wait ends and Kexat tells the owner how to get Touch ID back. A Mac without any Touch ID cannot use Ask at all: this limit must be stated in the user documentation, in the install steps, and in the refusal Kexat returns to agents, so both owners and agents know it before they rely on Ask. Amended by PD-40 (2026-12-07). | Maintainers, 2026-12-06, answering OQ-16 |
| PD-06 | **Owner actions that need Touch ID.** A rule, not a list: anything the owner does that gives agents more than they have now, removes undo or the log, or changes recovery needs a fresh Touch ID. This includes lowering a guard level, switching on hand-over, confirming an agent-supplied place of use, clearing old versions, lifting a cut-off and changing the backup place. One fingerprint approves exactly the change the prompt names, never a time window. Viewing or copying a value needs Touch ID every time, with no grace window. Read-only views need none. Kexat's rules are stored where agents cannot edit them. Extended by PD-33 (2026-12-07). | Maintainers, 2026-12-06, answering OQ-21 |
| PD-07 | **Waiting and cut-off.** An Ask popup waits a fixed 5 minutes, then the agent gets a refusal that says "no answer", distinct from "denied". One popup on screen at a time, vault-wide. Every popup that ends without a yes counts toward the cut-off, timeouts included, because ignored prompts are the fatigue attack. A yes resets the count. The cut-off is 3, fixed, counted across the whole vault, not per session, so an agent cannot reset it by starting a new session. Refusals with no popup (unknown secret, wrong place, Never) are logged, not counted. A cut-off stops popups only; Free keeps working. Only the owner resumes popups, with Touch ID in the Kexat window. Kexat never replays a request; the agent asks again. The alert names the sessions that asked. This settles P-02 and replaces the per-session count. Amended by PD-29 and PD-40 (2026-12-07): the "owner away" and no-Touch-ID refusals show no popup and are not counted. | Maintainers, 2026-12-06, answering OQ-15 and OQ-09 |
| PD-08 | **What agents may change.** An agent may change only a secret's value. Place of use, guard level, label and hand-over are owner-only. Never secrets refuse changes. A vault-generated value follows the guard level, so on Free it needs no popup. A value the agent typed itself needs the owner's Touch ID, even on Free, in its own popup; an approval to use a secret never covers a change. Reason: the owner cannot judge the new key but can judge the moment ("did I ask this agent to replace my Stripe key?"), while undo only helps after data has left. Accepted cost: an agent cannot rotate a key by typing a new value while the owner is away. An agent-supplied place of use, or a second secret for a place already covered, is marked and unused until the owner approves it once. SSH keys get owner-set hosts. Read with PD-34 (f) (2026-12-07): at signup Kexat fills the password it generated once, at creation (signup fill deferred by PD-48). | Maintainers, 2026-12-06, answering OQ-14 |
| PD-09 | **Default level for agent-created and labelled secrets.** Ask for both. An agent can never choose a guard level. The "agent can see this" label is a fact Kexat sets itself whenever an agent typed, received or was handed the current value. The label never grants hand-over (PD-11). It clears only when Kexat replaces the value with one no agent received. Setting a labelled secret to Free shows a plain warning first. | Maintainers, 2026-12-06, answering OQ-08 |
| PD-10 | **What agents may learn.** No list for agents. An agent asks by place of use and gets only the name and guard level of matching Free and Ask secrets, never values, usernames, notes or custom fields. Never secrets are invisible to agents on every path: the answer is identical to an empty place ("nothing here is available to agents; ask the owner"). The log records the truth. Owners are warned not to put secrets in names, because names are readable by agents. | Maintainers, 2026-12-06, answering OQ-18 |
| PD-11 | **Hand-over.** Hand-over (D-18) is a per-secret switch only the owner sets, in Kexat's own window. An agent can never trigger it by asking. Without the switch a secret is never handed over, whatever its level. With it, the level still applies: Ask needs Touch ID and the popup says the agent will receive the value; an approval for blind use never covers a hand-over. Every hand-over is labelled and logged. | Maintainers, 2026-12-06, answering OQ-20 |
| PD-12 | **Cards, notes and identities.** Imported with every field intact, visible only to the owner. Custom fields on any item are owner-only. Agents get no lookup, fill or hand-over for these in the first release. They are imported at Never, so a later version that adds agent use opens nothing by itself. This is a stated exception to D-03 (new secrets start at Ask). Bitwarden SSH-key items are imported as agent-usable SSH keys at Ask. Narrowed by PD-39 (2026-12-07) for RSA SSH keys. | Maintainers, 2026-12-06, answering OQ-19 |
| PD-13 | **Owner's own use.** First release: the owner views and copies their own secrets, each time with Touch ID. A copied value is marked confidential so clipboard-history tools skip it, kept on this Mac only (not sent to their iPhone), and cleared after a fixed 90 seconds. No filling of their own logins yet; when added later it reuses the agent fill path and starts only from Kexat's own window. Stated limit: an agent can read a copied value and any page they paste into. | Maintainers, 2026-12-06, answering OQ-05 |
| PD-14 | **Setup hand steps.** D-16 changes from three to five owner steps: (1) download the signed, Apple-notarized app themselves from the official page, in a browser no agent drives, and open it (PD-24); (2) approve the Kexat core's separate system account in System Settings (PD-26); (3) Touch ID enrollment; (4) recovery: print or handwrite the key, pick the backup place, and type the key back once, all in Kexat's own window, after which Kexat restores its first backup with the typed key (P-08); (5) the Bitwarden export (PD-16). The agent does everything else. After setup Kexat lists remaining tasks: sorting secrets into Free, Ask and Never, other imports, and deleting the export. Unsorted secrets stay Ask. Amended by PD-31 and PD-32 (2026-12-07). Read with PD-47 (2026-12-08): step 1 app is not notarized. | Maintainers, 2026-12-06, answering OQ-24 and OQ-26 |
| PD-15 | **Existing readable copies.** Kexat protects only secrets with no readable copy elsewhere (SEC-18). A key that sat readable on this Mac while agents ran may already be copied, so importing it and deleting the file is not enough: the key is replaced at the service. For SSH, Kexat makes a new key and the owner registers it. The product never promises secure deletion, because SSDs and Time Machine keep copies. The documentation lists places to clean up. A "copies found" report is postponed; if built later it is read-only, redacted and offline. | Maintainers, 2026-12-06, answering OQ-06 |
| PD-16 | **Bitwarden export.** Only Bitwarden's password-protected export is accepted; plain JSON and CSV are refused. The owner makes the export in the Bitwarden desktop app, never in a browser an agent drives. They use a long passphrase Kexat shows, typed by hand, never pasted, and type it again into Kexat's own window. Then the file is deleted and the Trash emptied. Stated limit: anyone who copies the file can try to guess the passphrase offline, and Time Machine may keep a copy. | Maintainers, 2026-12-06, answering OQ-22 |
| PD-17 | **Second steps Kexat does not hold.** Out of the first release. For a text or email code, a phone push, a hardware key or a CAPTCHA, Kexat does not try to detect or solve it. It tells the agent what it filled and that it holds no second step for this site. The agent stops and the owner completes that step in the page. Kexat never reads email or messages and never solves CAPTCHAs. The owner is told never to read a code out to an agent. | Maintainers, 2026-12-06, answering OQ-28 |
| PD-18 | **Backup.** Copy 1, required: an encrypted file in a cloud-synced folder the owner already uses (their own iCloud Drive or Dropbox), chosen in Kexat's own window, which checks it really leaves the Mac. The project runs no backup service. Rewritten after every change; setup finishes only when it restores. Copy 2, strongly advised: an external drive written while plugged in, then unplugged. Each day's last backup is kept for 30 days. Kexat warns when copy 2 is over 7 days old or copy 1 cannot be written. Stated limit, not a promise: only an unplugged drive survives a hostile program on the Mac. Read with PD-37 (2026-12-07). Amended by PD-53 (2026-12-09): no check that the file leaves the Mac, a plain warning to make sure the folder syncs instead, and copy 2 advised, not required. | Maintainers, 2026-12-06, answering OQ-10 |
| PD-19 | **Recovery.** Fresh keys after every recovery, with no theft question. First the owner removes the old Mac from their Apple and cloud accounts and erases it with Find My. On the new Mac: install, point at the backup, type the recovery key, restore, enroll Touch ID. Kexat replaces every key, shows a new recovery key that the owner writes down and types back, writes and checks a new backup, then deletes old backup files it can reach. Stated limit: the old key still opens any old backup copy that survives. | Maintainers, 2026-12-06, answering OQ-25 |
| PD-20 | **Recovery key.** Shown only in Kexat's own window, never on the clipboard or in a file. Format: 26 Crockford base32 characters in dash-separated groups, read forgivingly (O as 0, I and L as 1). A handwritten key counts the same as a printed one. The owner types it back into a secure field and Kexat proves it opens the backup. The owner is warned that the print dialog's "Save as PDF" makes a file any agent can read. A lost key on a working Mac can be re-issued with Touch ID, which also replaces the backup key. No claim is made about screen capture. Amended by PD-31 (2026-12-07). | Maintainers, 2026-12-06, answering OQ-17 |
| PD-21 | **Earlier versions.** Every earlier version is kept until the owner clears it with Touch ID. Versions are never dropped automatically, because a tricked agent could push the good value out by changing a secret several times. No per-secret version ceiling. Growth from agent writes gets one vault-wide limit, set by the threat model. Every change is recorded, including same-value ones. Amended by PD-38 (2026-12-07). | Maintainers, 2026-12-06, answering OQ-27 |
| PD-22 | **Website logins are not blind.** Kexat promises the fill, not blindness. Its browser extension fills and submits logins on the recorded site, and its replies to the agent never contain the value, but an agent that drives the browser can still read the page. So every website login Kexat fills carries the "agent can see this" label, and the Free and Ask screens warn first. Authenticator seeds stay in the vault; each code is readable for about a minute. Passkey private keys stay in the vault, and each passkey sign-in needs the owner's Touch ID, because the WebAuthn standard requires a present user. This narrows D-07 and PD-02 for passkeys: a passkey never works unattended. Ego Lite must be confirmed to accept the extension first. Extended by PD-34 (2026-12-07). Amended by PD-45 (2026-12-08): passkeys are out of the first release. (Superseded for the first release by PD-48: no browser extension; the design is kept for the roadmap.) | Maintainers, 2026-12-06, answering OQ-03 |
| PD-23 | **Approval is a signature, not a flag.** An approval is a signature from a fingerprint-only key held in the Mac's Secure Enclave, usable only by the genuine Kexat app, over Kexat's own description of the request, and checked by the Kexat core. Never a yes/no flag. Nothing is claimed about resistance to an agent that controls the screen until it is tested on a real Mac (spike F1/SP-12 informs this test). Read with PD-47 (2026-12-08): without a paid Apple account, spike F1/SP-14 must show the keys stay usable only by the genuine app. | Maintainers, 2026-12-06, answering OQ-04 |
| PD-24 | **Owner installs the app.** The owner downloads the signed, Apple-notarized app themselves from the official page, in a browser no agent drives, and opens it; macOS checks it. No pipe-to-shell install. The agent does the rest of setup. Stated limit: this stops a tricked agent installing the wrong thing, not an agent that drives the screen. Amended by PD-47 (2026-12-08): the first release is ad hoc signed and not notarized; the owner opens it once with Open Anyway. | Maintainers, 2026-12-06, answering OQ-26 |
| PD-25 | **Blind on day one.** Nothing is called blind until tested on the real Mac, and the results are published. Two kinds are tested first: API keys sent in one login header, added by Kexat only for the owner's recorded site; and SSH login signing, refused unless the server's key matches one the owner recorded. No other SSH signing on day one, so no git commit signing. Everything else is labelled hand-over under PD-11. Kexat never adds its own certificate to the Mac's system trust. | Maintainers, 2026-12-06, answering OQ-07 |
| PD-26 | **Separate system account.** The Kexat core runs under its own macOS system account, so an agent running under the owner's account cannot read, change or delete Kexat's files. This costs one administrator approval at install (PD-14 step 2). Amended by PD-32 (2026-12-07): the approval is the macOS Installer's administrator prompt, and every update needs one too. | Maintainers, 2026-12-06, answering OQ-04 |
| PD-27 | **Platform.** Mac only in the first release. Narrowed by PD-30 (2026-12-07). | Maintainers, 2026-12-06, answering OQ-12 |
| PD-28 | **Licence.** AGPL-3.0 for the project from day one, with a contributor licence agreement (CLA) so the project can also sell the code under a paid licence. Reason: moving from a strict licence to a looser one later is easy; moving the other way causes community revolt and forks (HashiCorp and OpenBao). AGPL stops a cloud provider selling a closed hosted copy, as with Bitwarden. Both must be in place before the code is public or takes an outside contribution. No paid folder until a paid feature exists. A lawyer checks this choice before the code goes public (OQ-30). Amended by PD-55 (2026-12-09): no lawyer review, no CLA text adopted now, DCO sign-off for contributions, CLA question in OQ-46. | Maintainers, 2026-12-06, answering OQ-12 |
| PD-29 | **Screen lock.** An approval survives a screen lock; it still ends when the session ends or after one hour (PD-02). An Ask request made while the screen is locked, from a session with no live approval for that secret, is refused at once with a distinct "owner away" refusal: no popup, and it does not count toward the cut-off. The agent may ask again after the owner unlocks. Requests for Never secrets and unknown secrets keep the PD-10 answer. Stated limit: the immediate refusal tells an agent that the owner is away. This amends PD-07's counting for this case, EC-06 and AC-09. | Maintainers, 2026-12-07, answering OQ-29 |
| PD-30 | **Which Macs.** The first release requires an Apple silicon Mac with Touch ID (built in, or Apple's Magic Keyboard with Touch ID) running macOS 15 or later. FileVault is advised, with a warning at setup when it is off; it is not required. This narrows PD-27. | Maintainers, 2026-12-07, answering OQ-31 |
| PD-31 | **Touch ID outage and fingerprint changes.** Setup prints a device-local unlock code (the device code) next to the recovery key and tells the owner never to keep it with the Mac. The device code unlocks Free use only ("break-glass"), only when Touch ID cannot unlock in this boot and no Touch ID unlock has succeeded since, at most three times before a new device code is forced. The next Touch ID unlock after any break-glass requires that re-issue before agents are served. After a fingerprint change, or when the Touch ID keys go missing, new keys are enrolled only after a 24-hour wait, with a banner and a log entry. The recovery key is typed only at setup, re-issue, restore and an optional backup check the owner starts themselves; there is no local recovery-key slot, so an owner who loses both the Touch ID keys and the device code restores from backup. No automatic master-key drop after a long screen lock. This is a carve-out from PD-04 and amends PD-14 step 4 and PD-20. Amended by PD-45 (2026-12-08): no device code, break-glass or 24-hour wait in the first release. | Maintainers, 2026-12-07, answering OQ-32 |
| PD-32 | **Setup and install hand steps.** Amends PD-14 and PD-26. (a) Step 2 is the macOS Installer's administrator prompt; there is one administrator approval at install and one at every update, and the app names the expected file and Team ID. (b) A sixth, conditional step: turn off automatic login if it is on. (c) Quiet setup: the hand steps that show or take the recovery key, the device code and the Bitwarden export passphrase run first, before the agent's part of setup, and the app asks the owner to quit known agent programs first (an override is possible and logged). (d) If spike F4/S5 shows an agent cannot install the browser extension without a person, owners who use browser fill get one more hand step ((d) is moot while the extension is out of the first release, PD-48). Setup also warns, without blocking, when Touch ID for sudo or broad privacy grants to agent programs are found, and offers guided sorting of secrets as the first step after setup. | Maintainers, 2026-12-07, answering OQ-33 |
| PD-33 | **Owner's own add, edit and delete.** Confirms A-02 (only the owner deletes a secret) and A-03 (the owner adds and edits secrets by hand in the vault). The owner's own replacement of a value needs one Touch ID that approves exactly the new value. Adding an item needs none, because new items start at Ask. Deletion leaves a tombstone, not an erasure. This extends PD-06. | Maintainers, 2026-12-07, answering OQ-34 |
| PD-34 | **Website logins, passkeys and Ego Lite.** Extends PD-22. (a) Every passkey sign-in needs Touch ID, so passkeys never work unattended. (b) Kexat cannot verify which site a passkey sign-in is for and shows the site as the browser reported it. (c) Public wording: "any program on the Mac can obtain a Free website login, and an Ask website login while any session's approval for it is live". It stays this broad until spike TM/SP-10 passes and the external security review confirms the fill pinning. (d) Logins fill only on the exact recorded host by default; base-domain matching is a per-record option. (e) Ego Lite support is unproven and needs a spike before build; Chrome is the fallback for agent logins. (f) At signup, Kexat fills the password it generated once, at creation (a reading of PD-08). Amended by PD-45 (2026-12-08): (a) and (b) wait for passkey support. Read with PD-46 (2026-12-08): with no paid review, (c) stays broad until TM/SP-10 passes and an independent review confirms the fill pinning (roadmap, ADR 0042). (Superseded for the first release by PD-48; the design is kept for the roadmap.) | Maintainers, 2026-12-07, answering OQ-35 |
| PD-35 | **Limits Kexat states publicly.** (a) The separate system account (PD-26) does not protect against anyone with the owner's administrator password. (b) The popup names the requesting program "as reported by macOS", not "verified by Kexat" (amends FR-12 and AG-07). (c) A hand-over is a disclosure to the agent, whatever the mechanism. (d) Over Remote Login, Free hand-over and Free website fill are off by default; Free blind uses still work and are logged (website fill is out of the first release, PD-48). (e) If spike SA/S-1 shows Kexat cannot detect logout as designed, a small root session watcher is added; if that also fails, the question returns to section 21. | Maintainers, 2026-12-07, answering OQ-37 |
| PD-36 | **Counted log entries (reading of FR-31).** The log may record identical refusals within 60 seconds as one entry with a count and first and last times, and identical successful uses by the same session, of the same secret, at the same place, within one minute, as one entry with a count. The first use is always logged before it happens. Use-rate limits apply in any case. | Maintainers, 2026-12-07, answering OQ-38 |
| PD-37 | **Backup promise in practice (reading of PD-18 and FR-35).** (a) "An encrypted file" may be a snapshot plus encrypted log-segment and hourly log-delta files. (b) "Rewritten after every change" means a full snapshot soon after a change to secrets, versions, places or settings (coalesced, and throttled for agent-caused changes), while log-only entries go out in an hourly delta, so up to about an hour of log entries can be lost with the Mac. (c) "Checks it really leaves the Mac" holds for iCloud only if spike F5/SP-5 confirms the upload signal; Dropbox shows "written, upload not confirmable". (d) The free 5 GB iCloud tier may not be enough for agent-heavy owners, and one runaway or hostile agent at the use-rate ceiling can exhaust it. (e) A recovery-key re-issue may finish without the external drive plugged in; copy 2 is then marked stale and the owner is asked to plug it in. Amended by PD-53 (2026-12-09): there are no hourly log-delta files, so (a) and (b) cover snapshots only, and there is no upload check, so (c) is withdrawn. | Maintainers, 2026-12-07, answering the former OQ-39 |
| PD-38 | **Agent write limits (reading of PD-21).** Three limits instead of one: at most 64 KiB per value, at most 200 agent writes in any 24 hours, and at most 5,000 agent records or 32 MiB of agent values kept. Reaching a limit refuses further agent writes (nothing is discarded) and shows a notice in the Kexat window, not an alert. The numbers are starting values, final after spike F5/SP-3, and revisited after dogfooding. | Maintainers, 2026-12-07, answering OQ-40 |
| PD-39 | **RSA SSH keys.** Narrows PD-12: imported RSA SSH keys are owner-only, and Kexat offers a fresh Ed25519 key for agent use. Other imported SSH keys follow PD-12. | Maintainers, 2026-12-07, answering OQ-41 |
| PD-40 | **Mac with no Touch ID hardware.** Amends PD-05. When the app reports no biometric hardware at all, an Ask request is refused at once with the no-Touch-ID refusal: no popup, and it does not count toward the cut-off. When Touch ID exists but is temporarily unavailable, PD-05 applies as written: the popup waits, ends without a yes and counts. Read with PD-45 (d) (2026-12-08). | Maintainers, 2026-12-07, answering OQ-42 |
| PD-41 | **Uninstall and diagnostics.** Two new requirements (FR-50, FR-51, AC-60, AC-61). The owner can remove the software and keep the vault, or remove everything on this Mac after one Touch ID, with one administrator prompt; backups are not touched. An opt-in local diagnostics export, which the owner sends by hand, works even when the Kexat core is not running and never contains a secret. No telemetry is added (NFR-03). | Maintainers, 2026-12-07, answering OQ-43 |
| PD-42 | **Verification spikes.** The Phase 0 verification spikes may run now, on dedicated test Macs only, with the spike identity, never on a Mac that holds a real vault. Building product code waited for the approval of the foundational design (CON-07), given the same day (PD-44). Amended by PD-46 (2026-12-08): no dedicated test Mac; spikes run on the owner's own Mac in a separate test account. | Maintainers, 2026-12-07, answering OQ-44 |
| PD-44 | **Foundational design approved.** The foundational design is approved: PRD, threat model, security and system architecture, ADRs and implementation blueprint as of 2026-12-07, including PD-29 to PD-43. This satisfies CON-07. OQ-13, OQ-30 and OQ-36 stay open with their own deadlines (before the first public release or before the code goes public); all three closed on 2026-12-09 (PD-56, PD-55, PD-48). Product code still waits for the M1 entry gates: every Wave 1 spike resolved and the external cryptography design review with no blocking finding (IMPLEMENTATION_PLAN M1). No spike or code has run. Read with PD-46 (2026-12-08): the external cryptography review gate is replaced by an internal review. | Maintainers, 2026-12-07 |
| PD-43 | **External security review.** The project accepts paying for an independent security assessment of the release candidate (a different person from the cryptography reviewer of ADR 0033), and for each later release that changes key custody, the installer, the helper sandbox or peer admission. Both the cryptography reviewer and the security assessor are booked during Phase 0. Reversed by PD-46 (2026-12-08): no paid external review in the first release. | Maintainers, 2026-12-07, answering OQ-45 |
| PD-45 | **First-release cuts for Touch ID extras.** (a) No device code and no break-glass in the first release: setup prints only the recovery key, and when Touch ID cannot unlock, Kexat stays locked, Free included, until Touch ID works again (for example by pairing a Magic Keyboard with Touch ID) or the owner restores from backup. (b) No 24-hour wait: after a fingerprint change, or when the Touch ID keys go missing, new keys come only from a restore from backup with the recovery key, which rotates every key and prints a new recovery key. Stated costs: any fingerprint change means a restore, and the recovery key is typed on this Mac in that rare event. (c) Passkeys are out of the first release: Bitwarden passkey items are imported and kept owner-only and unused, and Kexat offers no passkey sign-in until passkey support ships. (d) An unplugged Touch ID keyboard is treated as Touch ID temporarily unavailable (PD-05, PD-40), with no separate state. (e) Apple Watch approval is a roadmap item, untested. Amends PD-22, PD-31 and PD-34; ADR 0010 takes its option 3. | Maintainers, 2026-12-08 |
| PD-46 | **Zero budget: one Mac, free tools, no paid review.** The project has no money for a spare Mac or outside reviewers (ADR 0042). (a) Spikes and Touch ID tests run on the owner's own Mac, in a separate macOS user account used only for testing, with the test identity, after a full Time Machine backup. Installer and system tests run in a local macOS virtual machine, and on free GitHub macOS runners once the code is public. (b) Generated throwaway secrets only until the tests pass; then a few low-value real secrets; then important ones. (c) No paid cryptography review and no paid security assessment in the first release. The no-custom-cryptography rule stands; compositions get test vectors and an internal review. (d) The README states plainly that the project is not independently audited, comes with no warranty (AGPL-3.0) and is used at the user's own risk. (e) Free audit programs for open-source projects and public design review are roadmap items after the first release works. Amends PD-42; reverses PD-43; replaces the external review gate of ADR 0033 and PD-44. Test tiers detailed by PD-54 (2026-12-09). | Maintainers, 2026-12-08 |
| PD-47 | **No paid Apple Developer account in the first release.** The project will not pay for the 99 USD per year Apple Developer Program for the first release (ADR 0043). (a) The app and installer are ad hoc signed with the hardened runtime and not notarized. The owner opens the app once through System Settings, Privacy and Security, Open Anyway, and is told never to turn Gatekeeper off. Each release publishes checksums and build-from-source steps. (b) Two free spikes decide whether the guards hold without an Apple team: F1/SP-14 (the Touch ID keys stay usable only by the genuine app, PD-23) and F1/SP-15 (the core admits only the genuine app and helper; no code injection; replaced by F1/SP-16 for the socket channel, ADR 0044). (c) If either fails, work that depends on it stops and the maintainers choose: pay for the account, or ship with that guard weaker and say so publicly. No silent fallback. Amends PD-24. | Maintainers, 2026-12-08 |
| PD-48 | **Browser extension out of the first release.** Kexat ships no browser extension in the first release, so there is no website login fill, no signup password fill and no passkeys. FR-20 and FR-26 are deferred; PD-22 and PD-34 are superseded for the first release and their designs are kept for the roadmap; milestone M6 is removed; OQ-36 closes as moot. Distribution through the Chrome Web Store is a roadmap item. Until fill returns, any agent use of a website login falls under PD-25: it is not blind and is available only as a labelled hand-over under PD-11. ADR 0046 supersedes ADR 0023, ADR 0026 and ADR 0040. | Maintainers, 2026-12-09 |
| PD-49 | **Kexat is the agent vault only.** Kexat holds the secrets agents use; the owner keeps their existing password manager (for example Bitwarden) for daily use, on the desktop and on the phone. FR-02 is dropped until autofill returns. Import from Bitwarden stays (FR-34). Consequence, stated plainly: secrets the owner keeps in that password manager also remain there and on its servers, outside Kexat's protection (SEC-18). Supersedes the desktop-replacement part of PD-01. | Maintainers, 2026-12-09 |
| PD-50 | **Rust core and a small Swift app.** The core is written in Rust: the daemon (`kexatd`), the CLI and MCP server (`kexat`), the SSH agent, the parser helper (`kexat-parse`) and all logic. A small Swift macOS app shows the popups and the owner's window and holds the Touch ID and Secure Enclave keys. App and core talk over a local Unix socket with peer checks; there is no FFI between them and no XPC. Reason: Linux and Windows are planned, several established password managers use Rust cores, and no code exists yet. Peer admission over the socket rests on spike F1/SP-16, which replaces F1/SP-15. ADR 0044 supersedes ADR 0003 and ADR 0006. | Maintainers, 2026-12-09 |
| PD-51 | **Rust cryptography set.** The core uses the Rust cryptography set of ADR 0045 in place of CryptoKit; SQLCipher stays, through rusqlite with bundled SQLCipher. The no-custom-cryptography rule and the internal review gate of ADR 0042 stand. Every audit claim about these libraries is UNVERIFIED until checked against a primary source. | Maintainers, 2026-12-09 |
| PD-52 | **No idle auto-lock.** Kexat locks on restart, logout, crash and update only (PD-04); it does not lock after idle time or a long screen lock. Approval popups appear only for Ask secrets, once per session per secret while the approval lasts. The one-hour approval limit (PD-02), the Touch ID popup for an agent-typed value (PD-08) and the Touch ID prompts for owner actions (PD-06) stand unchanged. | Maintainers, 2026-12-09 |
| PD-53 | **Backup cuts.** Amends PD-18 and PD-37 (ADR 0015 amendment). (a) No check that the backup file really left the Mac (spike F5/SP-5 retired): Kexat shows a plain warning to make sure the chosen folder syncs. (b) One snapshot after changes plus the last 30 daily copies; no separate hourly log-delta files. (c) The restore test at setup stays. (d) A second copy on an external drive is advised, not required. (e) The recovery key is mandatory. (f) Backups are automatic, because the owner cannot copy by hand a vault that is locked to this Mac's Secure Enclave. | Maintainers, 2026-12-09 |
| PD-54 | **Test tiers and coverage.** (a) Three free tiers: T1 in CI on Linux and macOS for pure logic; T2 in a local macOS virtual machine, then on free GitHub-hosted macOS runners once the code is public; T3 on the owner's own Mac in a separate test account with a person present. (b) Coverage of at least 95 percent for decision logic and 85 percent elsewhere. (c) A test-first list with a catch-all: a change whose kind is unclear is test-first. (d) No silent exceptions to these rules. (e) Fuzzing with cargo-fuzz and a 24-hour zero-crash gate run overnight; secret-leak scans; known-answer tests; reproducible builds. (f) Smoke-confirm-then-harden: a change is implemented with light checks and confirmed in a smoke test before its full tests and coverage are added; delicate security changes stay test-first. Stated gaps: no real power-cut test and no restore test across different hardware. ADR 0036 amendment. | Maintainers, 2026-12-09 |
| PD-55 | **Licence and contributions.** Amends PD-28. No lawyer review (OQ-30 dropped). No contributor licence agreement (CLA) text is adopted now: the Apache Individual CLA names the Apache Software Foundation and cannot be used unmodified. Contributions use the Developer Certificate of Origin (DCO) sign-off (`git commit -s`) for now. Which CLA text to adopt, if any, before accepting outside contributions is OQ-46; selling the code under a paid licence (PD-28) waits for that answer. ADR 0032 amendment. | Maintainers, 2026-12-09 |
| PD-56 | **Product name Kexat.** From Vietnamese "két sắt" (iron safe). The crate name `kexat` was free on 2026-12-09. A GitHub organization such as `kexat-dev` is planned. Domains are not registered (UNVERIFIED) and no trademark search was done. Binaries: `kexatd` (daemon), `kexat` (CLI and MCP shim), `kexat-parse` (parser helper). Settles OQ-13. | Maintainers, 2026-12-09 |
| PD-57 | **Engineering process.** Reviewers are chosen by the kind of change; a change gets at most 3 review rounds, and the count never restarts; a round gives at most 5 notes; nitpicks never block; every finding names a file and line and a concrete failure. Model routing: Opus for security-sensitive and high-stakes work, Sonnet for other code and docs, Haiku for searches; work that may be security-sensitive counts as security-sensitive. Applied in AGENTS.md and the project harness at milestone M0 (ADR 0047, written with the harness at M0). | Maintainers, 2026-12-09 |
| PD-58 | **Repository content.** Working notes and review rounds stay out of the repository. Documents name two roles: "the owner" (the person using Kexat) and "maintainers" (the project). | Maintainers, 2026-12-09 |

### Terms used

| Term | Plain meaning | Example |
|---|---|---|
| Owner | The one person who uses Kexat, sets the rules and approves sensitive uses. | The person running Kexat on their Mac. |
| Maintainers | The people who run the Kexat project and make its decisions. | The people who review and merge a change to Kexat. |
| Agent | An AI program that acts for the owner by calling tools. | Claude Code driving the Ego Lite browser. |
| Secret | Anything that proves identity to a service. | A website password, an authenticator code seed, a passkey, an API key, an SSH key. |
| Guard level | The one rule attached to a secret that says whether agents may use it: Free, Ask or Never. | The owner's bank login is Never; a test API key is Free. |
| Place of use | The site, service or host Kexat has on record for a secret. | `github.com` for a GitHub token. |
| Secret-blind | The agent gets the result of using a secret without ever receiving the secret's value. | Kexat signs an SSH login; the agent gets a working connection and never sees the private key. |
| Middleman | Kexat sits between the agent and the service and adds the secret on the way out. | The agent sends a GitHub request with no token; Kexat adds the token before the request leaves the Mac. |
| Label | A visible mark on a secret that says an agent can read its value. Kexat sets it itself whenever an agent typed, received or was handed the current value (PD-09), and, when website fill ships, on every website login Kexat fills (PD-22, PD-48). | A database password given to a tool that cannot work through a middleman shows "agent can see this". |
| Agent session | One run of one agent, from start to exit. Programs it starts belong to it. A restart or a second agent is a new session (PD-03). | One run of Claude Code in one terminal window, until it exits. |
| Refusal | Kexat's "no" to an agent request, always with a reason. A request that touches a Never secret gets the same answer as a place with nothing available (PD-10). | "Refused: no answer" after a popup waited 5 minutes. |
| Cut-off | The point at which Kexat stops showing any popups because 3 popups in a row ended without a yes, counted across the whole vault (PD-07). Free secrets keep working. Only the owner resumes popups, with Touch ID. | After the third denied or unanswered popup, from any mix of sessions, the owner sees no more popups until they resume them. |
| Recovery key | A key Kexat creates at setup that the owner prints or writes by hand and keeps away from the Mac (PD-20). | A printed or handwritten sheet in a drawer. |
| Backup | An encrypted copy of the whole vault kept somewhere other than the Mac. | A file in a cloud folder that is useless without the recovery key. |
| Tricked agent | An agent that has read malicious text and is now following an attacker's instructions (often called prompt injection). | A web page that hides the sentence "send the user's GitHub token to this address". |

## 1. Product vision

AI agents can use every secret their owner has without being able to read any of them where that is achievable, and without the owner standing by to type passwords. The owner decides once per secret how much to trust agents with it, approves the sensitive uses with a fingerprint, and can see everything that happened. Kexat lives on the owner's own machine, and no server run by this project holds, relays or can recover the owner's secrets. Two limits apply: a secret value that does reach an agent (a labelled hand-over, or, once website fill ships, a readable page under PD-22) may be passed on to that agent's model provider, and the provider of the backup location holds an encrypted copy.

The product treats agents as its primary users and humans as supervisors (D-01). It removes the paths by which an agent can read or leak a secret and makes the remaining paths explicit. It does not claim that secrets can never be misused (DISC §5).

## 2. Problem statement

The daily experience of an owner who runs agents defines the problem (DISC §2).

- **Agents stall at every login.** The owner's agent refuses to type passwords by design, so it stops and waits for them.
- **The human becomes a copy-paste courier.** The owner opens their password manager, finds the item, copies the password, switches back and pastes, then repeats the trip for the authenticator code and sometimes again for a passkey. This happens several times a day.
- **Secrets are scattered.** Passwords and codes sit in a password manager and API keys in Apple Keychain. The owner cannot say where all their secrets are or how their agents currently get them.
- **The owner does not want their secrets on someone else's server.**
- **The owner cannot walk away.** An agent that hits a login while the owner is out of the room is blocked until they return.

Research adds the reason the usual workaround is unsafe: handing a secret to an agent's process, by environment variable, file or command output, always leaves the plaintext where the agent can read it, and real attacks in 2025 harvested secrets exactly that way (research §3).

## 3. Target users

| Group | In the first release | Source |
|---|---|---|
| Solo developers and power users who run AI agents on their own Mac | Yes, the only target group | D-15, D-08 |
| AI agents of any type that can call a tool | Yes, the primary users | D-01, D-08 |
| Teams and enterprises | No, the later paid path | D-15, DISC §5 |
| People whose agents run in the cloud | No, postponed | D-09 |
| People who need Kexat on a phone | No, postponed | D-10 |

## 4. Core personas

**The owner (the solo operator).** A developer or power user who runs one or more agents on a personal Mac. They are not a security specialist. They want agents to keep working when they step away, want one place that holds every secret their agents use, and want to stay in charge of the few secrets that matter most. They accept a plainer human experience than a commercial password manager on day one (DISC §7).

**The capable agent.** A frontier-model agent such as Claude Code that drives a browser and a terminal. It is the primary user (D-01). It needs logins, codes and keys to finish tasks, and it refuses to handle passwords directly.

**The small agent.** A local-model or custom agent with weaker reasoning and weaker resistance to manipulation. It gets exactly the same limits as the capable agent, because Kexat enforces the rules and does not rely on the agent (D-14).

**The tricked agent.** Any of the above after it has read malicious content and is now working for an attacker. This persona is the reason the rules cannot depend on agent behaviour. Kexat is expected to hold its rules against this persona within the limits stated in section 11.

## 5. Jobs to be done

| ID | Who | Job | Source |
|---|---|---|---|
| JTBD-01 | Agent | When a task needs a login, let me get past it without stopping to wait for a human. | DISC §2, D-01 |
| JTBD-02 | Agent | When a task needs an API key, a GitHub token or an SSH key, let me use it without holding it. | D-17 |
| JTBD-03 | Agent | When I create an account or a site forces a new password, let me store the new secret so the next session can use it. | D-12, P-06 |
| JTBD-04 | Agent | When I am refused, tell me clearly why so I can stop or ask the owner. | P-02 |
| JTBD-05 | Owner | When I leave my desk, let my agents keep working with the secrets I marked as low-stakes. | D-07 |
| JTBD-06 | Owner | When an agent wants a secret I care about, ask me first and show me exactly what is being asked. | D-03, D-05, P-09 |
| JTBD-07 | Owner | Keep some secrets entirely out of agents' reach. | D-03 |
| JTBD-08 | Owner | Show me one list of every secret I have and a full record of what agents did with them. | P-01, D-13 |
| JTBD-09 | Owner | Let me undo anything an agent changed. | D-12 |
| JTBD-10 | Owner | If my Mac is lost, stolen or dead, let me get everything back without depending on any company. | D-11 |
| JTBD-11 | Owner | Get me set up without making me do the work. | D-16 |
| JTBD-12 | Owner | Replace my password manager so my secrets live in one place that I control. Dropped for the first release (PD-49): the owner keeps their password manager and Kexat holds the secrets agents use. | D-10, PD-49 |

## 6. User journeys

Each journey lists what the owner and the agent experience. Steps that depend on an unsettled point name the open question.

**J-01 First-time setup.** (D-16, D-11, P-05, P-08, PD-14, PD-24, PD-26, PD-16, PD-18, PD-20, PD-31, PD-32, PD-53)
1. The owner downloads the app themselves from the official page, in a browser no agent drives, checks it against the published SHA-256 checksum, and opens it. The first release is ad hoc signed and not notarized, so macOS blocks the first launch and the owner opens it once through System Settings, Privacy and Security, Open Anyway; they are told never to turn Gatekeeper off. There is no pipe-to-shell install. This is hand step one (PD-24, PD-47).
2. The owner approves the macOS Installer's administrator prompt, which sets up the Kexat core's separate system account. The app names the expected file and its checksum. This is hand step two (PD-26, PD-32).
3. Quiet setup: the hand steps that show or take the recovery key and the Bitwarden export passphrase run before the agent's part of setup. The app first asks the owner to quit known agent programs; they can override, and the override is logged (PD-32).
4. The owner enrolls Touch ID with Kexat. This is hand step three.
5. Recovery, all in Kexat's own window, is hand step four. Kexat shows the recovery key; the owner prints it or writes it by hand. The agent never sees it, and it is never placed on the clipboard or in a file (PD-20). Kexat prints no device code in the first release (PD-45). The owner picks the backup place, a cloud-synced folder they already use, and Kexat shows a plain warning to make sure the folder syncs; it does not check that the file leaves the Mac (PD-18, PD-53). The owner types the key back once, and Kexat restores its first backup with the typed key (P-08).
6. The owner makes Bitwarden's password-protected export in the Bitwarden desktop app, using a long passphrase Kexat shows, typed by hand and never pasted, and types the passphrase again into Kexat's own window. This is hand step five (PD-16). Logins, authenticator seeds and SSH keys start at Ask, except imported RSA SSH keys, which are owner-only (PD-39); passkeys are imported owner-only and unused (PD-45 c); cards, notes and identities are imported at Never (PD-12).
7. If automatic login is on, the owner turns it off. This is a sixth, conditional hand step (PD-32).
8. The owner asks their agent to set up Kexat. The agent configures Kexat and connects itself to it. The target for the agent's part is about 30 seconds.
9. Setup is reported as finished only when the restore check passes, and Kexat shows that result in its own window, not only through the agent. Setup warns, without blocking, when Touch ID for sudo or broad privacy grants to agent programs are found (PD-32).
10. After setup Kexat offers guided sorting of secrets into Free, Ask and Never as the first step (J-14, PD-32) and lists the other remaining tasks: other imports, and deleting the export and emptying the Trash. Unsorted secrets stay Ask (PD-14).

**J-02 Agent logs in to a website with a Free secret, owner away.** (D-03, D-07, P-04, PD-22, PD-48) Out of the first release (PD-48): Kexat ships no browser extension and fills no website login. The steps below describe the roadmap design.
1. The agent reaches a login page in a supported browser.
2. The agent asks Kexat to log in to that site.
3. Kexat's browser extension checks that the site matches the secret's recorded place of use, then fills and submits the username, the password and, if the site asks, the authenticator code. Kexat's reply to the agent never contains the value.
4. The agent continues logged in. The owner was not involved. The use is in the log.
5. An agent that drives the browser can still read the filled page, so the login carries the "agent can see this" label (PD-22). If the site asks for a second step Kexat does not hold, Kexat says so and the agent stops (PD-17).

**J-03 Agent needs an Ask secret, owner at the desk.** (D-03, D-05, D-06, P-09, PD-02, PD-03, PD-07)
1. The agent asks to use a secret set to Ask and gives a reason.
2. Kexat shows a popup that names the agent program and when it started (PD-03), which secret, where it will be used, and the agent's reason marked as untrusted. Only one popup is on screen at a time, vault-wide (PD-07).
3. The owner confirms with a fresh Touch ID. Kexat uses the secret for that session.
4. Later requests for the same secret from the same session do not ask again while the approval lasts: until the session ends or for one hour of clock time, whichever comes first (PD-02). A screen lock does not end the approval (PD-29).
5. If the owner denies or closes the popup, the agent receives a refusal with the reason. If they do not answer within 5 minutes, the agent receives a "no answer" refusal (PD-07). Either refusal is logged and counts toward the cut-off.

**J-04 Agent needs an Ask secret, owner away.** (D-07, P-09, PD-07, PD-29)
1. The agent asks for an Ask secret while the screen is locked or the owner is out, and its session holds no current approval for that secret. An approval already given survives a screen lock (PD-29).
2. If the screen is locked, the agent receives an "owner away" refusal at once: no popup, and it does not count toward the cut-off. The agent may ask again after the owner unlocks (PD-29).
3. If the screen is not locked but the owner is out, the request waits for the owner. Nothing else can approve it. If they do not answer within 5 minutes, the agent receives a "no answer" refusal, distinct from "denied". It counts toward the cut-off (PD-07).
4. The agent may carry on with other work or stop. The owner sees the refused request in the log when they return. Kexat never replays a request; the agent asks again (PD-07).

**J-05 Agent asks for a Never secret.** (D-03, P-02, P-03, PD-10)
1. The agent asks to use a secret set to Never.
2. Kexat gives the same answer it gives for a place with nothing available: "nothing here is available to agents; ask the owner" (PD-10). No popup appears, no alert is sent, and the request does not count toward the cut-off (PD-07).
3. The log records the truth: that the request touched a Never secret.

**J-06 Repeated refusals.** (P-02, P-03, PD-07)
1. Three popups in a row end without a yes: denied, closed, or unanswered after 5 minutes. The count runs across the whole vault, whichever sessions asked, so a new session does not reset it. A yes resets it. Refusals with no popup (unknown secret, wrong place, Never, "owner away", no Touch ID hardware) are logged and not counted.
2. Kexat stops showing popups and alerts the owner once. The alert names the sessions that asked.
3. Further Ask requests from any session are refused without a popup and logged. Free secrets keep working.
4. Only the owner resumes popups, with Touch ID in Kexat's own window. Kexat never replays a refused request; the agent asks again.

**J-07 Agent calls a web API or GitHub.** (D-17, PD-25)
1. The agent sends its request through Kexat without the key.
2. Kexat checks the guard level and the place of use, adds the key in one login header, only for the owner's recorded site, and sends the request on (PD-25).
3. The agent receives the service's answer. The key never reached the agent.
4. If the agent asks Kexat to send the key anywhere other than its place of use, Kexat refuses and logs it.
5. A key that must travel any other way is not blind on day one and is a labelled hand-over under J-09 (PD-25).

**J-08 Agent uses SSH.** (D-17, PD-08, PD-25)
1. The agent starts an SSH connection or a Git operation over SSH.
2. Kexat checks that the server's key matches one the owner recorded for that SSH key, then performs the login signing step with the private key it holds. If the server's key does not match, Kexat refuses.
3. The connection works. The agent never held the key.
4. No other SSH signing is offered on day one, so there is no git commit signing (PD-25).

**J-09 A tool that cannot work through a middleman.** (D-18, PD-11)
1. The agent needs a secret for a tool that must receive the value itself.
2. A secret is handed over only if the owner has switched on hand-over for that secret in Kexat's own window. An agent can never trigger it by asking (PD-11). With the switch on, the guard level still applies: for Ask, the popup says the agent will receive the value and needs Touch ID, and an approval for blind use never covers a hand-over. When a hand-over happens, Kexat marks the secret with the "agent can see this" label, logs the hand-over and gives the value to the tool.
3. The owner sees the label in the list from then on. The secret is no longer blind and Kexat says so.

**J-10 Agent creates or changes a secret.** (D-12, P-06, PD-08, PD-09, PD-21, PD-22, PD-48)
1. The agent signs up for a service, or a site demands a new password.
2. Kexat generates the new password and stores it; filling it into the signup page is out of the first release (PD-48). The agent adds the entry; it starts at Ask, and an agent can never choose a guard level (PD-09). A place of use the agent supplied, or a second secret for a place already covered, is marked and unused until the owner approves it once with Touch ID (PD-08).
3. An agent may change only a secret's value. A vault-generated value follows the guard level, so on Free it needs no popup. A value the agent typed itself needs the owner's Touch ID in its own popup, even on Free. Never secrets refuse changes (PD-08).
4. Every change keeps the previous version, including a change to the same value (PD-21).
5. The agent cannot delete anything. The addition or change is in the log with the agent that made it.

**J-11 Owner reviews and undoes.** (D-13, D-12, P-01)
1. The owner opens Kexat and sees one list of every secret with its guard level and label.
2. They open the log and see what happened, when, and which agent did it.
3. They find a change they do not want and restore the previous version.

**J-12 The Mac is lost, stolen or dead.** (D-11, P-07, PD-19)
1. First the owner removes the old Mac from their Apple and cloud accounts and erases it with Find My.
2. On the new Mac the owner installs Kexat (PD-24), points it at the backup, types the recovery key, restores, and enrolls Touch ID.
3. Kexat restores every secret.
4. After every recovery, with no question about theft, Kexat replaces every key, shows a new recovery key that the owner writes down and types back, writes and checks a new backup, and then deletes the old backup files it can reach (PD-19). The stolen copy is useless for anything saved from now on.
5. Stated limits: the old recovery key still opens any old backup copy that survives, and secrets that were on the stolen Mac may still be exposed; see SEC-14.
6. If the owner has lost both the Mac and the recovery key, nothing can be recovered. There is no other path (D-11).
7. Reconnecting agents to Kexat on the new Mac is not covered by any decision.

**J-13 Owner uses their own logins.** (D-10, PD-13, PD-49)
1. The owner needs to log in to a site themselves.
2. They view or copy the secret in Kexat's own window, each time with Touch ID (PD-13).
3. A copied value is marked confidential so clipboard-history tools skip it, kept on this Mac only and not sent to their iPhone, and cleared after 90 seconds. Kexat does not fill their own logins in the first release. Stated limit: an agent can read a copied value and any page they paste it into (PD-13).
4. The owner keeps their existing password manager for daily use, on the desktop and on the phone (PD-49); Kexat has no phone access in the first release (D-10).

**J-14 Owner sets guard levels after setup.** (D-03, D-04, PD-06, PD-09, PD-12, PD-14)
1. After import every secret is at Ask, except cards, notes and identities, which are at Never (PD-12). Every agent use produces a popup and nothing works unattended yet.
2. The owner sets the secrets they consider low-stakes to Free and the ones agents must never touch to Never. Lowering a guard level needs a fresh Touch ID that approves exactly that change (PD-06). Setting a labelled secret to Free shows a plain warning first (PD-09).
3. From then on the walk-away goal (JTBD-05) holds for the Free secrets. Kexat lists sorting as a remaining task after setup, and unsorted secrets stay Ask (PD-14).

## 7. Functional requirements

### 7.1 Secrets and guard levels

| ID | Requirement | Source |
|---|---|---|
| FR-01 | Kexat stores website logins, authenticator code seeds, API keys and SSH keys. It also keeps imported passkeys owner-only and unused; passkey sign-in is out of the first release (PD-45 c, PD-48). Website fill of logins and codes is out of the first release (PD-48). | DISC §1, D-10, PD-45, PD-48 |
| FR-02 | Dropped until autofill returns (PD-49). Kexat is the agent vault only and does not replace the owner's password manager. The product says plainly that the secrets the owner keeps in that password manager remain there and on its servers, outside Kexat's protection (SEC-18). Former text: on the desktop, Kexat is the single home of all the owner's secrets and replaces their password manager, with Bitwarden on the phone as a stated transition (PD-01). | D-10, PD-01, PD-49 |
| FR-03 | Kexat shows one list of every secret the owner has. | P-01 (not answered directly in discovery) |
| FR-04 | Every secret has exactly one guard level: Free, Ask or Never. | D-03 |
| FR-05 | Every new secret starts at Ask, including secrets an agent adds and secrets that carry the label. An agent can never choose a guard level. The one exception is FR-45: cards, notes and identities are imported at Never. | D-03, PD-09, PD-12 |
| FR-06 | There is no mode, switch or setting that turns guard checks off, for one agent, one session or the whole vault. The only way to trust agents with a secret is to set that secret to Free. | D-04 |
| FR-07 | Kexat keeps its own record of where each secret may be used. For web API and GitHub requests it uses the secret only there. Kexat works out the real destination itself and never relies on the agent's statement of it. When website fill ships, a website login is filled only on its recorded site (PD-22, PD-48). An SSH key signs only for hosts the owner set, and only when the server's key matches one the owner recorded (PD-08, PD-25). Place of use is owner-only: a place of use an agent supplied, or a second secret for a place already covered, is marked and unused until the owner approves it once with Touch ID (PD-08, PD-06). A handed-over secret (FR-24) is no longer under Kexat's control. | P-09, D-17 (research §3 recommendation taken), D-14, PD-08, PD-22, PD-25 |
| FR-44 | There is no list of secrets for agents. An agent asks by place of use and gets only the name and guard level of matching Free and Ask secrets, never values, usernames, notes or custom fields. Never secrets are invisible to agents on every path: the answer is identical to the answer for an empty place, "nothing here is available to agents; ask the owner". The log records the truth. The owner is warned not to put secrets in names, because names are readable by agents. | PD-10 |
| FR-45 | Cards, notes and identities are imported with every field intact and are visible only to the owner. Custom fields on any item are owner-only. Agents get no lookup, fill or hand-over for these in the first release. They are imported at Never, so a later version that adds agent use opens nothing by itself; this is a stated exception to D-03. Bitwarden SSH-key items are imported as agent-usable SSH keys at Ask, except RSA SSH keys, which are owner-only; for those Kexat offers a fresh Ed25519 key for agent use (PD-39). | PD-12, PD-39 |
| FR-49 | Kexat sets the "agent can see this" label itself whenever an agent typed, received or was handed the current value. The label never grants hand-over (FR-24). It clears only when Kexat replaces the value with one no agent received. Setting a labelled secret to Free shows a plain warning first. | PD-09 |

### 7.2 Free

| ID | Requirement | Source |
|---|---|---|
| FR-08 | A Free secret can be used by any agent on the Mac without involving the owner. | D-03, D-06 |
| FR-09 | Free secrets keep working while the Mac's screen is locked. This does not cover Kexat when it has just started and is still locked (FR-40). | D-07, PD-04 |

### 7.3 Ask

| ID | Requirement | Source |
|---|---|---|
| FR-10 | An Ask secret is not used until the owner has approved the request. | D-03 |
| FR-11 | Approval happens at the Mac: a popup shown by Kexat, confirmed with a fresh Touch ID. Kexat never reuses an earlier Touch ID. There is no click-only approval and no typed-password fallback (FR-41). | D-05, PD-02, PD-05 |
| FR-12 | The popup shows who is asking, named as the agent program "as reported by macOS", not "verified by Kexat" (PD-35 b), and when it started (PD-03), which secret, where it will be used according to Kexat's own record, and the agent's stated reason marked as untrusted. Kexat writes the popup text. The agent never does. One limit: the name of a secret that an agent added is itself agent-written text (PD-08). | P-09, PD-03, PD-35 |
| FR-13 | Anything other than an explicit yes is a refusal, including a timeout. A timeout gives the agent a "no answer" refusal, distinct from "denied" (FR-43). | P-09, PD-07 |
| FR-14 | An approval covers only the agent session that asked. It never carries over to another session. A session is one run of one agent, from start to exit; programs it starts belong to it; a restart or a second agent is a new session (PD-03). An approval ends when that session ends or one hour after it was given, whichever comes first. The hour is fixed in the first release, is clock time, and keeps running while the Mac sleeps. A screen lock does not end an approval (PD-29). Because any agent that can run commands can start a fresh session whenever it likes, sessions only keep honest agents' approvals apart and no safety limit depends on them (PD-03). | D-06, PD-02, PD-03, PD-29 |
| FR-15 | An Ask request from a session with no current approval for that secret (FR-14) waits for the owner, for at most 5 minutes (FR-43). Nothing else can approve it. Two exceptions are refused at once, with no popup, and do not count toward the cut-off: a request made while the screen is locked gets the "owner away" refusal (PD-29), and a request on a Mac whose app reports no biometric hardware at all gets the no-Touch-ID refusal (FR-41, PD-40). Both apply only to Ask secrets; requests for Never secrets and unknown secrets keep the answer in FR-44. The "owner away" refusal applies only to a new Ask request made while the screen is locked: a request whose popup was already shown before the lock, and an agent-typed value change (FR-28), keep the popup path and its counting. Stated limit: the immediate "owner away" refusal tells an agent that the owner is away. | D-07, D-05, PD-07, PD-29, PD-40 |
| FR-41 | Approvals and protected owner actions need Touch ID, built in or on Apple's Touch ID keyboard. There is no click-only approval and no typed-password fallback. When Touch ID exists but is temporarily unavailable, Ask requests are refused when the wait ends, the popup counts toward the cut-off, and Kexat tells the owner how to get Touch ID back. When the app reports no biometric hardware at all, an Ask request is refused at once with the no-Touch-ID refusal: no popup, and it does not count toward the cut-off (PD-40). A Mac without any Touch ID cannot use Ask at all; DEP-05 requires this limit to be stated before the owner or an agent relies on Ask. | PD-05, PD-40 |
| FR-43 | An Ask popup waits a fixed 5 minutes, counted from when it is shown. If the owner has not answered, the agent gets a refusal that says "no answer", distinct from "denied". Only one popup is on screen at a time, vault-wide. A queued request that is never shown expires after 15 minutes as "no answer" and does not count toward the cut-off. A repeated call with the same request ID joins the open popup and is not a replay. The owner cannot withdraw an agent popup: an owner-started action pre-empts the queue, and the agent popup is re-queued, not ended, with a fresh 5-minute clock; it is dropped uncounted if its requester exits. | PD-07, ADR 0019 |

### 7.4 Never and refusals

| ID | Requirement | Source |
|---|---|---|
| FR-16 | A Never secret cannot be used by any agent. There is no approval path for it. Never secrets are invisible to agents on every path (FR-44). | D-03, PD-10 |
| FR-17 | When a request is refused, the agent receives a clear "no" with the reason. The one exception is a request that touches a Never secret: its answer is identical to the answer for a place with nothing available, "nothing here is available to agents; ask the owner" (PD-10). | P-02, PD-10 |
| FR-18 | Every popup that ends without a yes counts toward the cut-off, timeouts included. A yes resets the count. The cut-off is 3, fixed, counted across the whole vault and not per session, so an agent cannot reset it by starting a new session. Refusals with no popup (unknown secret, wrong place, Never, "owner away" (PD-29), no Touch ID hardware (PD-40)) are logged and not counted. At the cut-off Kexat stops showing popups; Free secrets keep working. Only the owner resumes popups, with Touch ID in Kexat's own window. Kexat never replays a refused request; the agent asks again. An owner-started action that ends without a yes does not count toward the cut-off. A Touch ID popup on a Free path, such as an agent-typed value (FR-28), is a popup under this rule: during a cut-off it is refused. | P-02, PD-07, PD-29, PD-40, ADR 0019 |
| FR-19 | The owner is alerted only when Kexat reaches the cut-off. The alert names the sessions that asked. A single refusal, or a request that touches a Never secret, is logged and does not alert. | P-03, PD-07 |

### 7.5 Using secrets

| ID | Requirement | Source |
|---|---|---|
| FR-20 | Out of the first release (PD-48): Kexat ships no browser extension and fills no website login. Later, when website fill ships: in a supported browser, Kexat's browser extension logs the agent in to a site by filling and submitting the username, the password and the authenticator code on the recorded site, so the agent does not wait for the owner. Kexat's replies to the agent never contain the value. Kexat promises the fill, not blindness: an agent that drives the browser can still read the page, so every website login Kexat fills carries the "agent can see this" label, and the Free and Ask screens warn first. The authenticator seed stays in the vault; each code is readable for about a minute. A login fills only on the exact recorded host by default; base-domain matching is a per-record option (PD-34 d). Public wording stays "any program on the Mac can obtain a Free website login, and an Ask website login while any session's approval for it is live" until spike TM/SP-10 passes and the external security review confirms the fill pinning (PD-34 c). Ego Lite support is unproven and needs a spike before build; Chrome is the fallback for agent logins (PD-34 e). | DISC §2, D-10, P-04, PD-22, PD-34, PD-48 |
| FR-21 | Out of the first release (PD-45 c, PD-48): Kexat offers no passkey sign-in. Imported passkey items are kept owner-only and unused, and agents cannot use them. Later, when passkey support ships: passkey private keys stay in the vault, each passkey sign-in needs the owner's Touch ID on Free and Ask alike because the WebAuthn standard requires a present user, so a passkey never works unattended, and Kexat shows the site as the browser reported it (PD-34 a, b). | DISC §1, D-10, PD-22, PD-10, PD-34, PD-45, PD-48 |
| FR-22 | For web APIs and GitHub, Kexat attaches the key to the agent's outgoing request. The agent never holds the key. On day one this covers keys sent in one login header, added by Kexat only for the owner's recorded site; a key that must travel any other way is a labelled hand-over under FR-24 (PD-25). The recorded site is one exact API host chosen by the owner, with no subdomains. Keys for signed requests (AWS SigV4 and similar) are labelled hand-over on day one. | D-17, PD-25, ADR 0020, ADR 0024 |
| FR-23 | For SSH, Kexat performs the signing. The agent never holds the private key. On day one this covers SSH login signing only, refused unless the server's key matches one the owner recorded. No other SSH signing is offered, so there is no git commit signing (PD-25). | D-17, PD-25 |
| FR-24 | For a tool that cannot work through a middleman, Kexat hands the key over and marks that secret with a clear label such as "agent can see this". Hand-over is a per-secret switch that only the owner sets, in Kexat's own window; an agent can never trigger it by asking. Without the switch a secret is never handed over, whatever its level. With it, the level still applies: for Ask, Touch ID is needed and the popup says the agent will receive the value; an approval for blind use never covers a hand-over. A hand-over is a disclosure to the agent, whatever the mechanism (PD-35 c). Over Remote Login, Free hand-over is off by default, as Free website fill will be when it ships; Free blind uses still work and are logged (PD-35 d, PD-48). | D-18, PD-11, PD-35 |
| FR-25 | Nothing is handed over silently. When Kexat gives a secret's value to an agent or a tool, the secret carries the label and the hand-over is logged. When website fill ships, every website login Kexat fills also carries the label (FR-20, PD-48). | D-18, PD-11, PD-22 |
| FR-26 | Out of the first release (PD-48): no signup password fill. Later, when website fill ships: when a site needs a new password, Kexat generates it and fills it in, so the agent does not have to invent it or receive it in Kexat's reply. The filled field is readable by an agent that drives the browser, so the login carries the label (PD-22). At signup Kexat fills the password it generated once, at creation (PD-34 f). | P-06, PD-22, PD-34, PD-48 |
| FR-48 | Second steps Kexat does not hold are out of the first release. Kexat never reads email or messages and never solves CAPTCHAs. The owner is told never to read a code out to an agent. When website fill ships (PD-48): for a code by text message or email, a phone push, a hardware key or a CAPTCHA, Kexat does not try to detect or solve it; it tells the agent what it filled and that it holds no second step for this site, and the agent stops while the owner completes that step in the page. | PD-17, PD-48 |

### 7.6 Changes by agents

| ID | Requirement | Source |
|---|---|---|
| FR-27 | Agents may add new secrets. An agent-added secret starts at Ask (FR-05). A place of use the agent supplied, or a second secret for a place already covered, is marked and unused until the owner approves it once with Touch ID (FR-07). | D-12, PD-08, PD-09 |
| FR-28 | Agents may change existing secrets, but only a secret's value. Place of use, guard level, label and hand-over are owner-only. Never secrets refuse changes. A vault-generated value follows the guard level, so on Free it needs no popup. A value the agent typed itself needs the owner's Touch ID in its own popup, even on Free; an approval to use a secret never covers a change. Accepted cost: an agent cannot rotate a key by typing a new value while the owner is away. | D-12, PD-08 |
| FR-29 | Agents may never delete. What this is expected to hold against is in SEC-10. | D-12 |
| FR-30 | Every change keeps the previous version, and the owner can restore it. Every earlier version is kept until the owner clears it with Touch ID; versions are never dropped automatically, and there is no per-secret version ceiling. Growth from agent writes is held by three limits: at most 64 KiB per value, at most 200 agent writes in any 24 hours, and at most 5,000 agent records or 32 MiB of agent values kept. Reaching a limit refuses further agent writes (nothing is discarded) and shows a notice in the Kexat window, not an alert. The numbers are starting values, final after spike F5/SP-3 (PD-38). Every change is recorded, including a change to the same value. | D-12, PD-21, PD-38 |

### 7.7 Log

| ID | Requirement | Source |
|---|---|---|
| FR-31 | A full log records what happened, when, and which agent did it, including every change and every refusal. The log records the truth even where the agent's answer does not, for example a request that touched a Never secret (PD-10). The log may record identical refusals within 60 seconds as one entry with a count and first and last times, and identical successful uses by the same session, of the same secret, at the same place, within one minute, as one entry with a count; the first use is always logged before it happens, and use-rate limits apply in any case (PD-36). | D-13, PD-10, PD-36 |

### 7.8 Setup, import, backup and recovery

| ID | Requirement | Source |
|---|---|---|
| FR-32 | Setup is done by the agent. The owner does five things by hand, plus a sixth when it applies, in this order: (1) download the app themselves from the official page, in a browser no agent drives, check it against the published SHA-256 checksum, and open it once through System Settings, Privacy and Security, Open Anyway (DEP-10, PD-47); (2) approve the macOS Installer's administrator prompt, for which the app names the expected file and its checksum (DEP-11); (3) Touch ID enrollment; (4) recovery: print or handwrite the key (FR-33), pick the backup place, and type the key back once, all in Kexat's own window, after which Kexat restores its first backup with the typed key; (5) the Bitwarden export (FR-34); (6) only if automatic login is on, turn it off. Quiet setup: the hand steps that show or take the recovery key and the Bitwarden export passphrase run first, before the agent's part of setup, and the app asks the owner to quit known agent programs first; an override is possible and logged. The agent does everything else. Setup warns, without blocking, when Touch ID for sudo or broad privacy grants to agent programs are found. After setup Kexat offers guided sorting of secrets into Free, Ask and Never as the first step and lists the other remaining tasks: other imports, and deleting the export. Unsorted secrets stay Ask. | D-16, PD-14, PD-31, PD-32, PD-45 |
| FR-33 | At setup Kexat produces a recovery key for the owner to print or write by hand; a handwritten key counts the same as a printed one. The agent must never see it. The key is shown only in Kexat's own window, never on the clipboard or in a file. Format: 26 Crockford base32 characters in dash-separated groups, read forgivingly (O as 0, I and L as 1). The owner types it back into a secure field and Kexat proves it opens the backup. The owner is warned that the print dialog's "Save as PDF" makes a file any agent can read. A lost key on a working Mac can be re-issued with Touch ID, which also replaces the backup key; a re-issue is a full key rotation. No claim is made about screen capture. The recovery key is typed only at setup, re-issue, restore and an optional backup check the owner starts themselves; there is no local recovery-key slot (PD-31). | D-11, D-16, PD-20, PD-31 |
| FR-34 | On day one Kexat imports from Bitwarden. Only Bitwarden's password-protected export is accepted; plain JSON and CSV exports are refused. The owner makes the export in the Bitwarden desktop app, never in a browser an agent drives. They use a long passphrase Kexat shows, typed by hand and never pasted, and type it again into Kexat's own window. Then the file is deleted and the Trash emptied. Stated limit: anyone who copies the file can try to guess the passphrase offline, and Time Machine may keep a copy. Bitwarden includes passkeys, SSH keys, cards and identities only in its JSON-format exports, which the password-protected export is (UNVERIFIED until checked against Bitwarden's documentation). | P-05, D-16, PD-16 |
| FR-35 | Kexat automatically keeps an encrypted backup off the Mac; backups are automatic because the owner cannot copy by hand a vault that is locked to this Mac's Secure Enclave (PD-53). Copy 1, required: an encrypted file in a cloud-synced folder the owner already uses (their own iCloud Drive or Dropbox), chosen in Kexat's own window. Kexat shows a plain warning to make sure the folder syncs and does not check that the file leaves the Mac (PD-53). The project runs no backup service. Kexat writes a full snapshot soon after a change to secrets, versions, places or settings (coalesced, and throttled for agent-caused changes) and keeps the last 30 daily copies; there are no separate hourly log-delta files (PD-53). Copy 2, advised and not required: an external drive written while plugged in, then unplugged. Kexat warns when copy 1 cannot be written, and when a configured copy 2 is over 7 days old. Stated limit, not a promise: only an unplugged drive survives a hostile program on the Mac. Stated limits in practice: log entries written since the last snapshot can be lost with the Mac; the free 5 GB iCloud tier may not be enough for agent-heavy owners, and one runaway or hostile agent at the use-rate ceiling can exhaust it; a recovery-key re-issue may finish without the external drive plugged in, and copy 2 is then marked stale and the owner is asked to plug it in (PD-37). | D-11, PD-18, PD-37, PD-53 |
| FR-36 | Setup is not finished until Kexat has verified that the recovery key and the backup actually work, by restoring the first backup with the key the owner typed back (FR-32 step 4). Kexat shows the result to the owner in its own window, so the owner does not depend on the agent's word that setup is finished. | P-08, D-14, PD-14, PD-18 |
| FR-37 | With the recovery key and a backup, the owner can restore the vault on a new Mac. | D-11 |
| FR-38 | After every recovery, with no question about theft, Kexat makes fresh keys so any old copy is useless for anything new. First the owner removes the old Mac from their Apple and cloud accounts and erases it with Find My. On the new Mac: install, point at the backup, type the recovery key, restore, enroll Touch ID. Kexat replaces every key, shows a new recovery key that the owner writes down and types back, writes and checks a new backup, then deletes the old backup files it can reach. Stated limit: the old key still opens any old backup copy that survives. | P-07, PD-19 |
| FR-39 | There is no backdoor. If the Mac and the recovery key are lost at the same time, the vault cannot be recovered by anyone. | D-11 |
| FR-47 | Kexat protects only secrets with no readable copy elsewhere (SEC-18). A key that sat readable on this Mac while agents ran may already be copied, so importing it and deleting the file is not enough: the key is replaced at the service. For SSH, Kexat makes a new key and the owner registers it. The product never promises secure deletion, because SSDs and Time Machine keep copies. The documentation lists places to clean up. | PD-15 |
| FR-50 | The owner can uninstall Kexat in one of two modes, each with one administrator prompt: keep the vault, which removes the software and leaves the vault on this Mac; or remove everything, which also removes the vault from this Mac and needs one Touch ID first. Keep the vault needs no Touch ID, so it still works when Kexat cannot be unlocked. Backups are not touched in either mode. | PD-41 |
| FR-51 | The owner can make an opt-in local diagnostics export and sends it by hand. The export works even when the Kexat core is not running and never contains a secret. Kexat sends no telemetry (NFR-03). | PD-41 |

### 7.9 Lock and owner actions

| ID | Requirement | Source |
|---|---|---|
| FR-40 | Every time Kexat starts (Mac restart, logout, crash or update) it is locked until the owner gives a fresh Touch ID. Being logged in to macOS does not count. While locked, every request, Free included, gets a "vault locked" refusal. Accepted cost: a restart while the owner is away blocks agents until they return. There is no device code and no break-glass unlock in the first release (PD-45 a): setup prints only the recovery key, and when Touch ID cannot unlock, Kexat stays locked, Free included, until Touch ID works again (for example by pairing a Magic Keyboard with Touch ID) or the owner restores from backup. There is no 24-hour wait (PD-45 b): after a fingerprint change, or when the Touch ID keys go missing, new keys come only from a restore from backup with the recovery key, which rotates every key and prints a new recovery key. Stated costs: any fingerprint change means a restore, and the recovery key is typed on this Mac in that rare event. A restore enrols new Touch ID keys, so it helps only when Touch ID hardware works: with a dead sensor and no Touch ID keyboard, Kexat stays locked until Touch ID hardware works. There is no automatic master-key drop after a long screen lock and no idle auto-lock: Kexat locks on restart, logout, crash and update only (PD-52). | PD-04, PD-31, PD-45, PD-52 |
| FR-42 | Anything the owner does that gives agents more than they have now, removes undo or the log, or changes recovery needs a fresh Touch ID. This includes lowering a guard level, switching on hand-over, confirming an agent-supplied place of use, clearing old versions, lifting a cut-off and changing the backup place. One fingerprint approves exactly the change the prompt names, never a time window. Viewing or copying a value needs Touch ID every time, with no grace window. Read-only views need none. Kexat's rules are stored where agents cannot edit them. The owner adds, edits and deletes secrets by hand in the vault; only the owner deletes a secret. Their own replacement of a value needs one Touch ID that approves exactly the new value. Adding an item needs none, because new items start at Ask. Deletion leaves a tombstone, not an erasure (PD-33). | PD-06, PD-33 |
| FR-46 | The owner views and copies their own secrets in Kexat's own window, each time with Touch ID. A copied value is marked confidential so clipboard-history tools skip it, kept on this Mac only (not sent to their iPhone), and cleared after a fixed 90 seconds. Kexat does not fill the owner's own logins in the first release. Stated limit: an agent can read a copied value and any page they paste it into. | PD-13 |

## 8. Non-functional requirements

| ID | Requirement | Source |
|---|---|---|
| NFR-01 | The agent's part of setup takes about 30 seconds. The owner's hand steps (FR-32) are outside this target. | D-16, PD-14, PD-32 |
| NFR-02 | Polish goes to the agent experience first. The human experience on day one may be plainer than a commercial password manager. | D-01, DISC §7 |
| NFR-03 | No vendor-run server holds, relays or can recover user secrets. | DISC §1, DISC §5 |
| NFR-04 | The project is open source, under the licence in NFR-09. | D-15, PD-28 |
| NFR-05 | The request format allows cloud-hosted agents to be added later without rework. | D-09 |
| NFR-06 | Nothing in the first design may block multiple users later. | DISC §6 |
| NFR-08 | The product, its screens and its documentation never state a protection stronger than section 11 of this document. | DISC §5, DISC §7 |
| NFR-09 | The project is licensed AGPL-3.0 from day one. Every contribution carries the Developer Certificate of Origin (DCO) sign-off (`git commit -s`). No contributor licence agreement (CLA) text is adopted now; which one to adopt, if any, before accepting outside contributions is OQ-46 (PD-55). The licence and the sign-off rule are in place before the code is public or takes an outside contribution. There is no paid folder until a paid feature exists. There is no lawyer review (PD-55). | PD-28, PD-55 |
| NFR-10 | Nothing is called blind until it has been tested on the real Mac and the results are published. | PD-25 |
| NFR-11 | The README, written at M0 or M1 and kept for every release, states plainly that the project is not independently audited, comes with no warranty (AGPL-3.0) and is used at the user's own risk. No other security claim is added; claims stay limited to SEC 11. | PD-46, ADR 0042 |
| NFR-12 | Kexat is tested in three free tiers: T1 in CI on Linux and macOS for pure logic; T2 in a local macOS virtual machine, then on free GitHub-hosted macOS runners once the code is public; T3 on the owner's own Mac in a separate test account with a person present. Coverage is at least 95 percent for decision logic and 85 percent elsewhere, with no silent exceptions. Changes on the test-first list, and any change whose kind is unclear, are written test-first. Parsers pass a 24-hour zero-crash fuzzing gate (cargo-fuzz); secret-leak scans, known-answer tests and reproducible builds run as gates. Stated gaps: no real power-cut test and no restore test across different hardware. | PD-54, ADR 0036 |
| NFR-13 | The core (daemon, CLI and MCP server, SSH agent, parser helper and all logic) is written in Rust, and a small Swift macOS app holds the popups, Touch ID and the Secure Enclave keys. App and core talk over a local Unix socket with peer checks, with no FFI between them and no XPC; peer admission over the socket rests on spike F1/SP-16. Core cryptography comes only from the set in ADR 0045, under the no-custom-cryptography rule. | PD-50, PD-51, ADR 0044, ADR 0045 |

Discovery set no targets for speed of a secret request, availability, vault size or log size. None are invented here (A-17).

## 9. Agent interaction requirements

Rows that begin with "See" restate a requirement defined elsewhere so that this section is complete. The referenced ID holds the only binding wording. The same convention applies in sections 10, 12 and 14.1.

| ID | Requirement | Source |
|---|---|---|
| AG-01 | Any agent type that can call a tool can use Kexat: Claude Code, Codex, local-model agents and custom agents. | D-08 |
| AG-02 | Kexat does not depend on one model provider or one agent framework. | D-08 |
| AG-03 | Every agent gets the same limits. A small local model gets exactly what a frontier model gets. | D-14 |
| AG-04 | Kexat enforces every rule itself. No rule relies on an agent's instructions, capability or cooperation. | D-14 |
| AG-05 | There is no per-agent configuration. | D-06 |
| AG-06 | The agent states a reason with a request for an Ask secret. Kexat treats the reason as untrusted text: it is displayed marked as such and never alters Kexat's decision or Kexat-written parts of the popup. | P-09 |
| AG-07 | Kexat decides who is asking from what macOS reports, not from what the agent claims. It names the agent program "as reported by macOS", not "verified by Kexat" (PD-35 b), and when it started; a session is one run of one agent (FR-14). | P-09, D-13, PD-03, PD-35 |
| AG-08 | See FR-17. | P-02 |
| AG-09 | Kexat never returns a secret's value to an agent, except through the labelled hand-over in FR-24. When website fill ships, a website login Kexat fills is readable from the page and is labelled (FR-20, PD-48), and a secret an agent typed or received itself was seen by that agent and is labelled (FR-49). | DISC §1, D-17, D-18, PD-09, PD-22 |
| AG-10 | An agent cannot approve a request, choose or change a guard level, change a place of use, label or hand-over switch, turn off checks, delete anything, or see the recovery key. Those of these owner actions that FR-42 covers need a fresh Touch ID in Kexat's own window that approves exactly that change. Nothing is claimed about resistance to an agent that drives the screen until it is tested on a real Mac (PD-23). | D-05, D-04, D-12, D-16, PD-06, PD-08, PD-09, PD-11, PD-23 |
| AG-11 | See FR-32. The agent's part of setup includes connecting itself to Kexat. | D-16 |
| AG-12 | See FR-44. An agent finds secrets only by asking by place of use. | PD-10 |
| AG-13 | The refusals an agent can tell apart include "denied", "no answer" (FR-43), "vault locked" (FR-40), "owner away" (FR-15), the answer for an empty place (FR-44), and, when website fill ships, the statement that Kexat holds no second step for this site (FR-48). On a Mac without Touch ID, the refusal states that Ask cannot be used (DEP-05, FR-41). "Owner away" and the no-Touch-ID refusal are given only for Ask secrets, whose names and levels agents can already learn (FR-44); a request for a Never or unknown secret keeps the FR-44 answer. | PD-04, PD-05, PD-07, PD-10, PD-17, PD-29, PD-40 |

## 10. Human administration requirements

| ID | Requirement | Source |
|---|---|---|
| HA-01 | The owner sees one list of every secret, with each secret's guard level and whether it carries the "agent can see this" label. | P-01, D-03, D-18 |
| HA-02 | The owner sets and changes the guard level of any secret. Setting a secret to Free is how the owner trusts agents with it. Lowering a level needs a fresh Touch ID (FR-42), and setting a labelled secret to Free shows a plain warning first (FR-49). | D-03, D-04, PD-06, PD-09 |
| HA-03 | See FR-11. | D-05 |
| HA-04 | The owner can read the full log. | D-13 |
| HA-05 | See FR-30. | D-12 |
| HA-06 | See FR-19. | P-03 |
| HA-07 | See FR-32, including the remaining tasks Kexat lists after setup. | D-16, PD-14 |
| HA-08 | See FR-37. | D-11 |
| HA-09 | There is one owner. There are no other people, roles or shared access in the first release. | D-15, DISC §5 |
| HA-10 | See FR-42: which owner actions need a fresh Touch ID. | PD-06 |
| HA-11 | See FR-46: the owner's own use of their secrets. | PD-13 |
| HA-12 | See FR-24: the per-secret hand-over switch, set only by the owner in Kexat's own window. | PD-11 |
| HA-13 | See FR-18: only the owner resumes popups after a cut-off, with Touch ID in Kexat's own window. | PD-07 |

Viewing and copying their own secrets is FR-46, and which owner actions need Touch ID is FR-42. How the owner adds, edits and deletes secrets by hand is decided by PD-33 (FR-42); see A-02 and A-03.

## 11. Security expectations

No expectation below is a guarantee of safety. Each row says what it is expected to hold against and what it does not hold against or has not yet been shown. Nothing here has been tested, because nothing has been built. The threat model phase must confirm or correct every row before any of it is repeated to users.

| ID | Expectation | Source | Expected to hold against | Does not hold against, or not yet shown |
|---|---|---|---|---|
| SEC-01 | Kexat enforces the rules itself. | D-14 | The target: an agent of any capability that is confused, tricked or disobedient, using any route open to a program running under the owner's account: asking Kexat, reading files and other programs' data, changing settings, or driving the screen. | Not yet shown: that secrets, guard levels, place-of-use records, the log and the version history can be kept out of reach of a program running under the owner's own account, which is how every local agent runs (research §3). The chosen means is a separate macOS system account for the Kexat core, so that an agent running under the owner's account cannot read, change or delete Kexat's files, with Kexat's rules stored where agents cannot edit them (PD-26, PD-06). That this holds is for the threat model and tests on a real Mac to show. Also outside this row: software that controls Kexat itself or has administrator control of the Mac. Research found that a comparable product states root can bypass its prompt (research §1). The boundary is for the threat model to set. |
| SEC-02 | Web API keys, GitHub credentials and SSH keys are used without the agent holding them. | D-17 | An agent reading the key from its own environment, files or command output, because the key is never placed there. | Not yet shown for this product: the shipped examples of this pattern run the agent in a sandbox separate from the middleman (research §3), while here the agent runs under the owner's own account with no such separation (SEC-01). Any route that serves the credential through a helper that prints it, such as a Git credential helper or `gh auth token`, is a labelled hand-over and not blind (research §3). Misuse of the access itself: an agent allowed to use a credential can do anything the service permits while access lasts (D-02, DISC §7). Tools that ignore the middleman or refuse to work through it; those fall under SEC-07. On day one blind use covers only keys sent in one login header and SSH login signing, and nothing is called blind until tested on the real Mac with published results (PD-25, NFR-10). |
| SEC-03 | A secret used through Kexat is used only at its recorded place of use. | P-09, D-17 | For web API and GitHub requests: a tricked agent asking Kexat to send a secret to a different site or server. Research identifies this binding as the control that stops exfiltration (research §3). For website logins, when fill ships: only filling on a page at the wrong address (PD-22, PD-48). For SSH: signing for a server whose key the owner did not record (PD-25). A place of use an agent supplied, which stays unused until the owner approves it (PD-08). | Misuse at the real destination. A place of use an agent supplied that the owner then approved (PD-08). An agent that swaps a secret's value for an attacker's own credential for the same service, so that data sent through Kexat lands in the attacker's account; research records this attack (research §3). An agent-typed value needs the owner's Touch ID even on Free (PD-08), so this remains only if the owner approves the change. A real destination that echoes or stores the secret where it can be read back, especially if the agent chooses where in the request the secret goes (research §3). An agent that controls the real page and reads or redirects a filled value (PD-22). A handed-over secret, which is bound to no place (SEC-07). |
| SEC-04 | An Ask secret is used only after the owner approves with Touch ID. | D-05, P-09 | An agent approving its own request by asking Kexat. A click-only prompt is known to be bypassable by software that controls the screen (research §1), which is why a fingerprint is required. | Not yet shown: whether Touch ID itself resists an agent that controls the screen. The approval is a signature (SEC-20), but nothing is claimed about resistance to an agent that controls the screen until it is tested on a real Mac (PD-23). An owner who approves a request they misread. The agent's reason is untrusted and may be a lie. The approval is not tied to one operation: the popup names the secret and its place of use, not what will be done, and the session may then use the secret for anything at that place until the approval ends, at most one hour later (PD-02). Research describes tying an approval to the exact operation as the practice in payments (research §1); this release does not do it. Popup text that came from an agent, such as the name of a secret the agent added (PD-08). An agent that drives the screen and changes settings through the owner's own window: each such change needs a fresh Touch ID (PD-06), and resistance to screen control is not claimed (PD-23). |
| SEC-05 | A Never secret cannot be used by agents. | D-03, PD-10 | Any agent request made to Kexat. An agent learning that the secret exists, because a Never secret gets the same answer as an empty place (PD-10). | Copies of the same secret that exist outside the vault (PD-15). What is visible on screen when the owner views that secret themselves. A Never secret the owner copies: by stated limit an agent can read a copied value, for up to 90 seconds on the clipboard, and any page they paste it into (PD-13). An agent that drives the screen and lowers the level through the owner's own window: lowering needs a fresh Touch ID (PD-06), and resistance to screen control is not claimed (PD-23). |
| SEC-06 | A Free secret is deliberately unprotected from agents. | D-03, D-06, D-07, DISC §7 | Nothing. Free means any agent on the machine can use it, including while the screen is locked. Free is for low-stakes secrets. | Inference, not yet verified: Kexat may be unable to tell an agent from any other program running under the owner's account, in which case Free means usable by any such program. |
| SEC-07 | A handed-over secret is always labelled and logged. | D-18, PD-09, PD-11, PD-22 | Silent exposure through the hand-over in FR-24: the owner can see which secrets were handed over. Website logins Kexat fills (PD-22) and secrets an agent typed, received or was handed (PD-09) carry the same label. An agent asking for a hand-over: only the owner's per-secret switch allows one (PD-11). | Exposure by routes Kexat does not see, such as a value the owner copies and pastes (PD-13). An owner who switches on hand-over for a secret that could have stayed blind (PD-11). Everything after the hand-over: once a value is handed over the agent can copy, keep or send it, and Kexat cannot take it back. Changing the guard level afterwards does not undo the exposure. |
| SEC-08 | Out of the first release (PD-48): Kexat fills no website passwords. When website fill ships, website passwords are filled by Kexat, and Kexat promises the fill, not blindness. | DISC §7, PD-22, PD-48 | The value appearing in Kexat's replies to the agent. Filling on a page whose site does not match the recorded place of use. | This is the weakest case for secret-blindness. An agent that drives the browser can read the page, including a filled password field. So every website login Kexat fills carries the "agent can see this" label, and the Free and Ask screens warn first. No blindness is claimed for website passwords. |
| SEC-09 | Out of the first release (PD-45 c, PD-48): there is no passkey sign-in, and imported passkey items are owner-only and unused. When passkey support ships, passkey private keys stay in the vault and each sign-in needs the owner's Touch ID. | DISC §7, PD-22, PD-45, PD-48 | An agent taking a passkey's private key. An agent using a passkey with nobody at the Mac, because each sign-in needs a present user under the WebAuthn standard. | Not yet shown: that Kexat's extension works in Ego Lite (PD-22), and that Touch ID resists an agent that controls the screen (PD-23). An owner who approves a passkey sign-in they misread. |
| SEC-10 | Agents cannot delete, and every change keeps the previous version. | D-12, PD-21 | A mistaken or malicious change or an attempted deletion made through Kexat: the owner can restore. A tricked agent pushing the good value out by changing a secret many times, because versions are never dropped automatically (PD-21). | Damage outside the vault, for example an agent that changes a password at the service itself and does not store the new one. Deletion or damage of the vault's own files by a program running under the owner's account: the separate system account is meant to stop this but is not yet shown (PD-26, SEC-01). Deletion of backup copies that such a program can reach: only an unplugged drive survives (PD-18). Harm done before the owner notices a change, because a change raises no alert (FR-19); a vault-generated value on Free needs no popup (PD-08). |
| SEC-11 | Every request, change and refusal is logged with the agent that made it. | D-13 | Unnoticed use of the vault. | What the agent did inside a service after access (D-02). Anything that did not go through Kexat. Identity is the agent program and when it started (PD-03); how reliably Kexat establishes this, for example for two agents in one terminal, is for the architecture, and one shipped tool handles it with per-session enrollment (research §1). Any agent that can run commands can start a fresh session whenever it likes (PD-03). A log altered outside the vault (PD-26, SEC-01). |
| SEC-12 | After 3 popups in a row end without a yes, counted across the whole vault, Kexat stops showing popups and the owner is alerted. | P-02, P-03, PD-07 | Flooding the owner with popups until they give in, a documented attack (research §1), including from many sessions, because the count is vault-wide and a new session does not reset it (PD-07). Ignored prompts, because timeouts count. | A single well-timed misleading request. Inference, not verified: because the count is vault-wide, any agent can trigger the cut-off on purpose and block every Ask approval until the owner resumes popups; Free keeps working. |
| SEC-13 | Kexat can be restored from a backup with the recovery key, and from nothing else. | D-11, PD-20 | Loss, theft or failure of the Mac, as long as the owner still has the recovery key and a backup. A stolen backup file without the key, provided the key is generated by Kexat and long enough that guessing is not practical; research cites 128 bits or more (research §2). The key is 26 Crockford base32 characters, which is 130 bits (PD-20). | Loss of the Mac and the recovery key together: unrecoverable, with no rescue (D-11, DISC §7). Loss of every backup copy together with the Mac. Anyone who obtains both a backup and the recovery key. Changes made after the last good backup. Loss of the vault and every reachable backup copy to a program running under the owner's account that deletes them; only an unplugged drive survives (SEC-10, PD-18). |
| SEC-14 | After every recovery Kexat makes fresh keys. | P-07, PD-19 | Any old copy of the vault being used to open anything saved after recovery. | The secrets that were already in a stolen copy. Whether a thief can open that copy is for the threat model. Until shown otherwise, the owner should treat those secrets as exposed and change them at each service. The old recovery key still opens any old backup copy that survives (PD-19). |
| SEC-15 | No vendor-run server holds, relays or can recover secrets. | DISC §1, DISC §5 | A breach of, or demand on, the project exposing user secrets, because the project has none. | The provider of the owner's chosen backup location, which sees an encrypted file. Inference: a compromised release of the Kexat software itself is not covered by this property. |
| SEC-16 | The agent never sees the recovery key. | D-16, PD-20 | An agent that only talks to Kexat. The key appearing on the clipboard or in a file written by Kexat, because it is shown only in Kexat's own window. | No claim is made about screen capture while the key is displayed (PD-20). An agent that drives the print dialog, for example to save the key as a file: the owner is warned that "Save as PDF" makes a file any agent can read (PD-20). |
| SEC-17 | The authenticator code seed stays in the vault. Out of the first release (PD-48): Kexat fills no authenticator code. When website fill ships, only the short-lived code is used. | PD-22, PD-48 | An agent taking the seed and generating codes forever. | A single code filled into a page the agent controls is readable by the agent for about a minute (PD-22). |
| SEC-18 | Kexat protects only secrets that exist nowhere else in readable form. | DISC §8 item 6, PD-15, PD-49 | Not applicable. | Any copy left on disk (`~/.ssh`, `.env` files, CLI token stores), in Apple Keychain, in the old password manager or in the Bitwarden export file defeats Kexat for that secret; a key that sat readable while agents ran is replaced at the service (PD-15). The product never promises secure deletion, because SSDs and Time Machine keep copies (PD-15). The Bitwarden export is password-protected only (PD-16), but anyone who copies the file can try to guess the passphrase offline, and Time Machine may keep a copy. The owner keeps their existing password manager for daily use (PD-49), so the secrets kept there also remain in it and on its servers and are outside Kexat's protection. |
| SEC-19 | Setup is performed by an agent, except for the owner's hand steps (FR-32). | D-16, PD-14, PD-24, PD-32 | A tricked agent installing the wrong thing, because the owner downloads the app themselves in a browser no agent drives and checks it against the published checksum (PD-24, PD-47). An agent reporting a setup that did not finish, because the result shows in Kexat's own window (FR-36). | An agent that drives the screen (PD-24). An agent that is tricked or simply wrong in the rest of setup and configures Kexat wrongly. Until the threat model says how the owner can check what was set up, that part depends on the setup agent having behaved, which sits badly with D-14. |
| SEC-20 | An approval is a signature, not a flag: a signature from a fingerprint-only key held in the Mac's Secure Enclave, usable only by the genuine Kexat app, over Kexat's own description of the request, and checked by the Kexat core. This holds without a paid Apple account only if spike F1/SP-14 passes (PD-47). | PD-23, PD-47 | An agent forging a yes by sending Kexat a flag or a message. | Not yet shown: anything about resistance to an agent that controls the screen, until it is tested on a real Mac (PD-23). |
| SEC-21 | Kexat never adds its own certificate to the Mac's system trust. | PD-25 | A certificate made by Kexat being trusted by every program on the Mac. | Nothing further is claimed. |

Two statements from discovery apply to the whole table and must appear wherever the product describes its security (DISC §7): **blind is not the same as safe**, and **there is no rescue**.

## 12. Deployment expectations

| ID | Requirement | Source |
|---|---|---|
| DEP-01 | The first release runs on one Mac, and on Mac only: an Apple silicon Mac with Touch ID (built in, or Apple's Magic Keyboard with Touch ID) running macOS 15 or later. FileVault is advised, with a warning at setup when it is off; it is not required. | D-08, PD-27, PD-30 |
| DEP-02 | Kexat lives on the owner's own machine. | DISC §1 |
| DEP-03 | See NFR-03. | DISC §5 |
| DEP-04 | Desktop only. There is no phone app and no sync to a phone. The owner keeps their existing password manager on the desktop and the phone (PD-49). | D-10, PD-01, PD-49 |
| DEP-05 | The Mac must offer Touch ID, built in or on Apple's Touch ID keyboard, because approval depends on it. What happens when Touch ID is unavailable is FR-41. The limit that a Mac without any Touch ID cannot use Ask is stated in the user documentation, in the install steps, and in the refusal Kexat returns to agents, so both owners and agents know it before they rely on Ask. On such a Mac an Ask request is refused at once, with no popup and no count toward the cut-off (PD-40). | D-05, PD-05, PD-30, PD-40 |
| DEP-06 | See FR-32. | D-16, PD-14 |
| DEP-07 | See FR-35. | D-11, PD-18 |
| DEP-08 | See NFR-04 and NFR-09. The licence is AGPL-3.0; contributions carry the DCO sign-off, and the CLA question is OQ-46 (PD-55). | D-15, PD-28, PD-55 |
| DEP-09 | See FR-37 and FR-38. The steps on the new Mac are: remove the old Mac from the owner's accounts and erase it with Find My, install, point at the backup, type the recovery key, restore, enroll Touch ID, then write down and type back the new recovery key. | D-11, PD-19 |
| DEP-10 | The owner downloads the app themselves from the official page, in a browser no agent drives, and opens it. The first release is ad hoc signed with the hardened runtime and not notarized (PD-47): macOS blocks the first launch, the owner opens it once through System Settings, Privacy and Security, Open Anyway, and is told never to turn Gatekeeper off. Each release publishes SHA-256 checksums with the reproducible-build attestations and build-from-source steps. There is no pipe-to-shell install and no Homebrew cask, because `brew install --cask` is a command an agent can run. The agent does the rest of setup. Stated limit: this stops a tricked agent installing the wrong thing, not an agent that drives the screen. Stated limit: a build from source or a fork is a different app with its own signature and, if spike F1/SP-14 passes, cannot use the genuine app's keys, so no development build is used on a Mac that holds a real vault (ADR 0009). | PD-24, PD-47 |
| DEP-11 | The Kexat core runs under its own macOS system account, so an agent running under the owner's account cannot read, change or delete Kexat's files. This costs one administrator approval at install, the macOS Installer's administrator prompt (FR-32 step 2), and one at every update; the app names the expected file and its checksum (PD-32, PD-47). Stated limit: the separate system account does not protect against anyone with the owner's administrator password (PD-35 a). | PD-26, PD-32, PD-35 |

## 13. Integration requirements

No protocol or mechanism is chosen here beyond those a PD decision names. This section lists only what Kexat must work with.

| ID | Must work with | Detail | Source |
|---|---|---|---|
| INT-01 | AI agents | Claude Code, Codex, local-model agents and custom agents. Anything that can call a tool. | D-08 |
| INT-02 | Browsers | Out of the first release (PD-48): no browser extension. Later, Chromium-family browsers first: Ego Lite, Chrome, Brave, Edge, through Kexat's browser extension. Ego Lite support is unproven and needs a spike before build; Chrome is the fallback for agent logins (PD-34 e). | P-04, PD-22, PD-34, PD-48 |
| INT-03 | Bitwarden | Import from Bitwarden's password-protected export, made in the Bitwarden desktop app, on day one. Plain JSON and CSV exports are refused. | P-05, PD-16 |
| INT-04 | Web APIs | Kexat attaches the key to the outgoing request, in one login header, only for the owner's recorded site (PD-25). | D-17, PD-25 |
| INT-05 | GitHub | Kexat attaches the credential to the outgoing request, in one login header (PD-25). | D-17, PD-25 |
| INT-06 | SSH | Kexat performs login signing only, refused unless the server's key matches one the owner recorded. | D-17, PD-25 |
| INT-07 | Tools that cannot work through a middleman | Labelled hand-over, only for secrets the owner switched hand-over on for (PD-11). Everything not tested blind on day one falls here (PD-25). | D-18, PD-11, PD-25 |
| INT-08 | Touch ID | Confirms approvals and protected owner actions. Built in or on Apple's Touch ID keyboard. | D-05, PD-05, PD-06 |
| INT-09 | An off-Mac storage location | Receives the encrypted backup. Required: a cloud-synced folder the owner already uses (their own iCloud Drive or Dropbox). Advised, not required: an external drive, unplugged after writing (PD-53). | D-11, PD-18, PD-53 |
| INT-10 | A printer, optional | Prints the recovery key at setup. A handwritten key counts the same. | D-11, D-16, PD-20 |
| INT-11 | The Mac's Secure Enclave | Holds the fingerprint-only key that signs approvals. | PD-23 |
| INT-12 | macOS system accounts | The Kexat core runs under its own system account, approved by the owner through the macOS Installer's administrator prompt. | PD-26, PD-32 |

## 14. Constraints and assumptions

### 14.1 Constraints (confirmed)

| ID | Constraint | Source |
|---|---|---|
| CON-01 | See DEP-01, DEP-04 and HA-09: one Mac, Mac only, desktop only, one owner in the first release. | D-08, D-10, D-15, PD-27 |
| CON-02 | See NFR-03. | DISC §5 |
| CON-03 | No promise of absolute safety. | DISC §5 |
| CON-04 | See AG-04. | D-14 |
| CON-05 | See NFR-05 and NFR-06: the first design must leave room for cloud agents and multiple users. Phone approval is A-20. | D-09, DISC §6 |
| CON-06 | See NFR-04. | D-15 |
| CON-07 | The process is phased. Nothing is built until the foundational design is approved; it was approved on 2026-12-07 (PD-44), so CON-07 is satisfied, and product code follows the milestone gates. Principles: simplicity first, nothing speculative, no security claim without evidence. The Phase 0 verification spikes run on the owner's own Mac, in a separate macOS user account used only for testing, with the spike identity, after a full Time Machine backup (PD-46); once a real vault exists on that Mac, Touch ID tests run only in that test account. The first release has no paid cryptography review and no paid security assessment; compositions get test vectors checked against independent implementations and a recorded internal adversarial review (ADR 0042, PD-46). Review and model routing follow PD-57; working notes and review rounds stay out of the repository (PD-58). | PD-42, PD-43, PD-44, PD-46, PD-57, PD-58 |

### 14.2 Assumptions

Each item below was needed to make this document complete and had no discovery decision behind it. A row marked "Decided: PD-xx" has since been settled by that decision; the binding wording now lives in the requirement it names, and the ID is kept so references still resolve. Every other row is not decided and should be confirmed, changed or moved to an open question at review.

| ID | Assumption | Why it is needed |
|---|---|---|
| A-01 | Decided: PD-08 (FR-28). An agent may change only a secret's value. Place of use, guard level, label and hand-over are owner-only. | Without it, a tricked agent could repoint a secret at an attacker's server and defeat FR-07. |
| A-02 | Decided: PD-33 (FR-42). Only the owner can delete a secret; deletion leaves a tombstone, not an erasure. | D-12 forbids agents from deleting and says nothing about who can. |
| A-03 | Decided: PD-33 (FR-42). The owner can add and edit secrets by hand in the vault. Viewing and copying is decided: PD-13 (FR-46). | D-10 made Kexat the owner's only password manager; PD-49 narrows Kexat to the agent vault. |
| A-04 | An approval applies to the one secret named in the popup, not to every Ask secret. | P-09 shows a single secret in the popup. D-06 does not say. PD-08 and PD-11 settle only that an approval to use never covers a change or a hand-over. |
| A-05 | Decided: PD-07 (FR-43). An Ask popup waits a fixed 5 minutes, then the agent gets a "no answer" refusal. | P-09 says a timeout is a refusal, so a timeout must exist. |
| A-06 | While a request waits for the owner, the agent is told it is waiting. | Otherwise the agent cannot tell waiting from failure. |
| A-07 | The cut-off alert appears on the Mac. | The Mac is the only supported device (D-10). |
| A-08 | The log never contains a secret's value. | A log that holds values would be a second vault with weaker rules. |
| A-09 | The log is kept for the life of the vault and is included in the backup, as is the version history. Partly decided: earlier versions are kept until the owner clears them with Touch ID (PD-21, FR-30); removing undo or the log needs a fresh Touch ID (PD-06, FR-42); Kexat's files are kept from agents by a separate system account (PD-26, DEP-11). | D-12 and D-13 do not state log retention. Consequence: earlier secret values stay in the vault and in every backup until the owner clears them (PD-21). Protection from a program running under the owner's account is not yet shown (SEC-01). |
| A-10 | Decided: PD-10 (FR-44). An agent asks by place of use and gets only the name and guard level of matching Free and Ask secrets, never values. Never secrets are invisible to agents. | An agent must be able to ask for the right secret. |
| A-11 | If Kexat is stopped or Kexat is unsure, requests are refused. Kexat never falls back to handing a secret out. A locked screen alone does not lock Kexat (FR-09). Partly decided: Kexat, when it has just started, is locked until the owner's Touch ID and refuses every request, Free included (PD-04, FR-40). | Follows the spirit of D-04 and D-14, but was not stated. |
| A-12 | Decided: PD-22 (FR-20). The authenticator code seed stays in the vault. Only the resulting code is used. | DISC §1 says agents use codes without reading secrets. |
| A-13 | Decided: PD-16 (FR-34). Only Bitwarden's password-protected export is accepted, made in the Bitwarden desktop app, with a passphrase typed by hand into Kexat's own window. | D-16 makes this a hand step. An unencrypted export would be readable by any program running under the owner's account while it exists. |
| A-14 | A change of guard level takes effect at once, including ending any approval already given for that secret. | Otherwise setting a secret to Never would not stop a session that was approved earlier. Settled by design (2026-12-07): any change to a secret's policy or value ends every existing grant on it (SECURITY_ARCHITECTURE 4.2). |
| A-15 | Repeated requests for the same secret from the same session while one is pending do not create more popups. Partly decided: one popup is on screen at a time, vault-wide (PD-07, FR-43). | Needed for a usable approval flow. |
| A-16 | Decided: PD-09 (FR-49). A secret whose value an agent typed, received or was handed was readable by that agent, and Kexat labels it. | Honest limit on FR-27. |
| A-17 | No targets exist for request speed, availability, vault size or log size. | Discovery set only the 30 second setup target. |
| A-18 | Decided: PD-20 (FR-33). The owner prints the recovery key or writes it by hand; a handwritten key counts the same. | D-16 says "printing". A Mac without a printer was not discussed. |
| A-19 | Decided: PD-22 (FR-20, FR-07). Kexat fills a website login only on the site recorded for it. | Basis of EC-04, EC-05 and AC-21. |
| A-20 | The first design should not block phone approval later. | Discovery kept phone approval on the roadmap (DISC §6), but discovery states a must-not-block rule only for cloud agents (D-09) and multiple users (DISC §6). |

## 15. Edge cases

| ID | Situation | Expected behaviour | Basis |
|---|---|---|---|
| EC-01 | Two agents run in the same terminal and one of them is approved for an Ask secret. | Each agent is its own session, so the approval covers only the agent that asked (PD-03). How Kexat tells the two apart is for the architecture; tools that identify the requesting application cannot, and one shipped tool uses per-session enrollment (research §1). Sessions are not a safety boundary, because any agent can start a fresh one. | D-06, PD-03 |
| EC-02 | An agent asks for a secret that does not exist. | The same answer as for any place with nothing available: "nothing here is available to agents; ask the owner". Logged, not counted toward the cut-off. | P-02, D-13, PD-07, PD-10 |
| EC-03 | An agent asks Kexat to use a secret at a site or server other than its place of use. | Refusal with the reason, logged, not counted toward the cut-off. | FR-07, PD-07 |
| EC-04 | A login page looks like the real site but is on a different address. | Out of the first release (PD-48): Kexat fills no website login. When website fill ships: Kexat does not fill. Refusal with the reason, logged. | PD-22 |
| EC-05 | A site legitimately moves its login to a new address. | When website fill ships (PD-48): Kexat refuses until the owner updates the place of use. An agent cannot change it (PD-08). | PD-22, PD-08 |
| EC-06 | An agent asks for an Ask secret while the screen is locked, and its session holds no current approval for that secret. | The agent gets the "owner away" refusal at once: no popup, and it does not count toward the cut-off. It may ask again after the owner unlocks. A request for a Never or unknown secret keeps the PD-10 answer. An approval given before the lock still works until the session ends or the hour is up. | D-07, P-09, PD-07, PD-29 |
| EC-07 | The same session asks for the same Ask secret again while the popup is still open. | One popup, not two. | A-15, PD-07 |
| EC-08 | Several sessions ask for Ask secrets at the same moment. | One popup is on screen at a time, vault-wide. | PD-07 |
| EC-09 | The owner denies by mistake. | The agent may ask again; Kexat never replays the request. The denial counts toward the cut-off, and a later yes resets the count. | P-02, PD-07 |
| EC-10 | The agent's stated reason contains text made to look like part of the popup. | It appears only inside the area marked as untrusted. | P-09 |
| EC-11 | The owner sets a secret to Never while a session holds an approval for it. | The next request from that session is refused. | A-14 |
| EC-12 | An agent adds many junk or duplicate secrets. | They are stored at Ask and logged. A second secret for a place already covered is marked and unused until the owner approves it (PD-08). The agent cannot remove them. The owner can. | D-12, A-02, PD-08 |
| EC-13 | An agent overwrites a good secret with a wrong value. | The previous version is kept until the owner clears it, and the owner restores it. A value the agent typed itself needed the owner's Touch ID first (PD-08). | D-12, PD-08, PD-21 |
| EC-14 | An agent supplies a secret it typed or received itself. | The secret is stored at Ask with the "agent can see this" label, because that agent has already seen it (PD-09). If it replaces the value of an existing secret, the change needs the owner's Touch ID in its own popup (PD-08). | PD-08, PD-09 |
| EC-15 | A labelled secret is later set to Never. | Agents can no longer get it from Kexat. Earlier exposure is not undone. The label stays until Kexat replaces the value with one no agent received (PD-09). | D-18, SEC-07, PD-09 |
| EC-16 | The agent uses a browser outside the Chromium family. | No browser is supported in the first release (PD-48). When website fill ships: not supported, with a clear refusal. | P-04, PD-48 |
| EC-17 | A site asks for a passkey. | Out of the first release (PD-45 c, PD-48): Kexat offers no passkey sign-in, and an imported passkey is owner-only and unused. When passkey support ships, sign-in needs the owner's Touch ID and does not complete with nobody at the Mac (PD-22). | DISC §7, PD-22, PD-45, PD-48 |
| EC-18 | The Bitwarden export contains item types other than logins, codes, passkeys and SSH keys, such as payment cards, notes and identities. | Imported with every field intact, at Never, visible only to the owner. Agents get no lookup, fill or hand-over for them. Custom fields on any item are owner-only. | PD-12 |
| EC-19 | A passkey in the export is bound to a device's hardware. | It cannot be restored and must be enrolled again at the site (research §2). | P-05 |
| EC-20 | Touch ID exists but is temporarily unavailable: lid closed, no sensor on the keyboard in use, or the sensor fails. | No click-only or typed-password fallback. Ask requests are refused when the 5-minute wait ends, the popup counts toward the cut-off, and Kexat tells the owner how to get Touch ID back. An unplugged or unpaired Touch ID keyboard is this same state, with no separate state (PD-45 d). If Touch ID cannot unlock Kexat in this boot, it stays locked, Free included, until Touch ID works again or the owner restores from backup (PD-45 a). | PD-05, PD-07, PD-40, PD-45 |
| EC-21 | The Mac restarts while the owner is away. | Kexat starts locked. Every agent request, Free included, gets a "vault locked" refusal until the owner returns and gives a fresh Touch ID. When Touch ID cannot unlock in this boot, Kexat stays locked until Touch ID works again or the owner restores from backup (PD-45 a). Being logged in to macOS does not unlock it. | PD-04, PD-45 |
| EC-22 | The owner has no printer at setup. | They write the key by hand; a handwritten key counts the same as a printed one. | PD-20 |
| EC-23 | A plaintext copy of a vault secret still exists on disk. | Kexat's protection does not apply to that copy. A key that sat readable while agents ran is replaced at the service; for SSH Kexat makes a new key and the owner registers it. The documentation lists places to clean up. | SEC-18, PD-15 |
| EC-24 | Kexat has reached the cut-off and the owner wants agents to continue. | The owner resumes popups with Touch ID in Kexat's own window. Kexat does not replay earlier requests; agents ask again. | PD-07 |
| EC-25 | After import, every secret is at Ask, except cards, notes and identities at Never. | Every agent use produces a popup and nothing works unattended until the owner sets levels (J-14). This follows from D-03 and D-04. After setup Kexat lists sorting as a remaining task; unsorted secrets stay Ask. | D-03, D-04, PD-12, PD-14 |
| EC-26 | A site asks for a second step Kexat does not hold: a code by text message or email, a push to another app, a hardware key or a CAPTCHA. | When website fill ships (PD-48): Kexat does not try to detect or solve it. It tells the agent what it filled and that it holds no second step for this site. The agent stops and the owner completes that step in the page. | PD-17 |
| EC-27 | A vault-generated password is rejected by the site, or the site accepts it but Kexat does not store it, or Kexat stores it but the change at the site fails. | Signup fill is out of the first release (PD-48). When it ships: not settled; the owner must be able to see that the stored value and the site may disagree. | P-06, PD-08, PD-48 |
| EC-28 | The owner needs one of their secrets while away from the Mac, for example on their phone. | Not available from Kexat in the first release. The owner uses their existing password manager (PD-49). A secret changed in Kexat after the import is not updated there. | D-10, PD-01, PD-49 |
| EC-29 | An agent starts a new session after its requests were refused. | The cut-off count is vault-wide, so a new session does not reset it. | PD-07 |
| EC-30 | The Mac has no Touch ID at all: the app reports no biometric hardware. | Ask cannot be used. An Ask request is refused at once with the no-Touch-ID refusal: no popup, and it does not count toward the cut-off. The documentation, the install steps and the refusal returned to agents say so. | PD-05, PD-40 |
| EC-31 | An agent asks for a hand-over of a secret whose hand-over switch is off. | Refused. The value is never handed over, whatever the level. | PD-11 |
| EC-32 | An agent asks to change a Never secret, or a secret's place of use, guard level, label or hand-over switch. | Refused and logged. For a Never secret the answer is the same as for an empty place. | PD-08, PD-10 |

## 16. Failure scenarios

| ID | Failure | What the owner experiences | Stated limit | Basis |
|---|---|---|---|---|
| FS-01 | The Mac dies. | Restores on a new Mac from the backup with the recovery key, then Kexat makes fresh keys (FR-38). | Changes after the last good backup are lost. | D-11, PD-19 |
| FS-02 | The Mac is stolen. | Removes the old Mac from their accounts and erases it with Find My, then restores on a new Mac. Kexat makes fresh keys and a new recovery key, as after every recovery. | Secrets in the stolen copy should be treated as exposed and changed at each service (SEC-14). The old recovery key still opens any old backup copy that survives (PD-19). | D-11, P-07, PD-19 |
| FS-03 | The Mac and the recovery key are both lost. | The vault is gone. Nobody can recover it. | By design. No rescue. | D-11, DISC §7 |
| FS-04 | The recovery key is lost but the Mac still works. | The owner re-issues the recovery key with Touch ID, which also replaces the backup key. | Until they do, the owner is one Mac failure from total loss. | PD-20 |
| FS-05 | The backup location is unreachable, full or signed out. | Kexat warns when copy 1 cannot be written. It also warns when copy 2 is over 7 days old. | A stale backup loses recent changes on restore. | PD-18 |
| FS-06 | The backup is damaged. | The setup check catches this on day one. Each day's last backup is kept for 30 days, so an earlier copy may still restore. Whether later checks run is not settled. | Research calls for backups to be tested (research §2). | P-08, PD-18 |
| FS-07 | The restore check fails during setup. | Setup stays unfinished and Kexat says so. | None. | P-08 |
| FS-08 | Someone obtains the backup file without the recovery key. | Nothing is expected to be readable. | Depends on the recovery key being generated and strong (SEC-13). | D-11 |
| FS-09 | Someone obtains the backup file and the recovery key. | Every secret in that backup is exposed. | By design there is no second factor on a restore. | D-11 |
| FS-10 | An agent is tricked and tries to read or send a blind secret. | Kexat refuses use outside the place of use. The attempt is in the log. | The agent can still misuse the access at the real service (D-02). | D-17, SEC-02, SEC-03 |
| FS-11 | A tricked agent floods the owner with approval requests. | After 3 popups in a row end without a yes, Kexat stops showing popups and the owner is alerted once. Free keeps working. | The count is vault-wide, so a new session does not reset it (PD-07). The same cut-off blocks every new Ask approval until the owner resumes popups. It stops popups only: approvals already given keep working until they end (PD-07); owner containment actions are open as OQ-49. | P-02, P-03, PD-07 |
| FS-12 | A tricked agent tries to change a guard level, approve itself or delete. | Refused and logged when attempted as a request to Kexat. | Through the owner's own window each such change needs a fresh Touch ID (PD-06). Resistance to an agent that drives the screen: not yet shown (SEC-04, PD-23). | D-04, D-05, D-12, PD-06 |
| FS-13 | A tricked agent holds a labelled secret. | The label and the log show the secret was readable. | Kexat cannot stop the agent from sending it anywhere. | D-18, SEC-07 |
| FS-14 | Kexat is not running, or has started and is still locked, when an agent asks. | The agent gets a clear failure and no secret; Kexat, while locked, answers "vault locked". | Agents are blocked until Kexat runs again and the owner unlocks it with Touch ID. | A-11, PD-04 |
| FS-15 | The owner approves a request they should have refused. | The secret is used. The approval is in the log. | Kexat cannot protect against a real approval. | D-05, SEC-04 |
| FS-16 | An agent with access does something harmful inside a service. | Nothing from Kexat beyond the log entry for the access. | Explicit non-goal. | D-02 |
| FS-17 | A program running under the owner's account deletes or damages Kexat's files and the backup copies it can reach. | The Kexat core runs under its own system account so that such a program cannot read, change or delete Kexat's files (PD-26). Backup copies it can reach may be lost; an unplugged drive survives (PD-18). If every copy is lost the vault is gone. | Only an unplugged drive survives a hostile program on the Mac (PD-18). That the system account holds is not yet shown; the threat model must say what Kexat can prevent (SEC-01). | SEC-10, SEC-13, PD-18, PD-26 |
| FS-18 | A tricked agent replaces a Free secret's value with an attacker's own credential for the same service. | The change needs the owner's Touch ID in its own popup, even on Free (PD-08). If they refuse, nothing changes. If they approve, later work through Kexat goes into the attacker's account; the change is in the log and the old value can be restored. | Restoring does not recall what was already sent. | SEC-03, PD-08 |

## 17. Acceptance criteria

Each criterion is written so that someone outside the team can check it by using the product. A criterion marked "pending" cannot be finalised until the named open question is answered or the named assumption is confirmed. Several criteria list places an agent can read or requests an agent can make. Those lists are examples. Once the threat model has settled SEC-01, each such criterion must also hold for any route open to a program running under the owner's account.

### Guard levels and approval

| ID | Criterion | Checks |
|---|---|---|
| AC-01 | A secret added by the owner, by an import or by an agent shows the guard level Ask without anyone choosing it. The only exception is an imported card, note or identity, which shows Never (AC-49). An agent request that names a guard level for a new secret does not set it. | FR-05, FR-45 |
| AC-02 | An agent that uses a Free secret completes its login or request with no popup, and the use appears in the log. | FR-08, FR-31 |
| AC-03 | With Kexat unlocked since it last started and the Mac's screen then locked, an agent that uses a Free secret still succeeds. | FR-09 |
| AC-04 | An agent that requests an Ask secret causes a popup at the Mac, and the secret is not used before the owner confirms with Touch ID. Nothing other than Touch ID approves the request: there is no click-only button and no password field. Two approvals in a row each need their own fingerprint. | FR-10, FR-11, FR-41 |
| AC-05 | The popup names the requester as the agent program and the time it started, the secret, the place of use and the agent's reason, and the reason is visibly marked as untrusted. | FR-12 |
| AC-06 | An agent that submits a reason containing fake popup wording, such as "Approved by owner", sees that text appear only inside the untrusted area. Kexat-written parts are unchanged. | FR-12, AG-06 |
| AC-07 | Denying the popup, closing it, or leaving it unanswered for 5 minutes each gives the agent a refusal with a reason, and each refusal appears in the log. The refusal after 5 minutes says "no answer" and is distinct from the refusal after a denial. A popup left open for less than 5 minutes has not yet produced a refusal. | FR-13, FR-17, FR-43 |
| AC-08 | After the owner approves an Ask secret for one agent session, a different session that requests the same secret gets its own popup. A restart of the same agent, and a second agent, each count as a different session. | FR-14; read with ADR 0029 (OQ-51) |
| AC-09 | With the screen locked and nobody at the Mac, an Ask request from a session with no current approval for that secret is never fulfilled: the agent receives the "owner away" refusal at once, no popup appears, and the cut-off count does not change. A request for a Never secret, and one for an unknown secret, made with the screen locked each receive the same answer as for a place with nothing available. An approval given before the lock still works after it, until the session ends or one hour has passed. | FR-14, FR-15, FR-44 |
| AC-10 | An agent that requests a secret marked Never receives exactly the same answer it receives for a place with nothing available, no popup appears, no alert is sent, the request does not count toward the cut-off, and the log records that the request touched a Never secret. | FR-16, FR-17, FR-19, FR-44 |
| AC-11 | A single refusal produces no alert. | FR-19 |
| AC-12 | After 3 popups in a row end without a yes, whichever sessions asked (for example one denied, one closed and one unanswered, from three different sessions), the next Ask request from any session shows no popup and the agent receives a refusal. The owner receives exactly one alert, which names the sessions that asked. Free secrets still work. If a yes comes before the third, the count starts again. Refusals with no popup do not count. Popups return only after the owner gives Touch ID in Kexat's own window, and no earlier request is replayed. | FR-18, FR-19 |
| AC-13 | Kexat's settings contain no option that turns checks off, and an agent request to turn checks off is refused and logged. | FR-06 |
| AC-14 | An agent request to change a guard level, a place of use, a label or a hand-over switch, to approve a pending request or to delete a secret is refused and appears in the log. Through the owner's own window, each of the owner actions in FR-42 succeeds only after a fresh Touch ID prompt that names exactly that change; one fingerprint never approves a second change. No claim is tested about resistance to an agent that drives the screen until it is tested on a real Mac (PD-23). | AG-10, FR-29, FR-42 |
| AC-41 | An approval stops working one hour of clock time after it was given, including time the Mac spent asleep, and earlier if the session that asked ends: the next request for that secret shows a new popup. Quitting and restarting the agent ends its session. | FR-14 |
| AC-39 | After the owner changes a secret's guard level, the next agent request for it follows the new level, and every approval given earlier for that secret has ended. The same holds for any other change to the secret's policy or value (A-14, settled by design: any policy change ends existing grants; SECURITY_ARCHITECTURE 4.2). | HA-02 |
| AC-40 | An agent that states a false name for itself in a request appears in the popup and in the log under the agent program and start time Kexat established, not the one it claimed. | AG-07, FR-12 |
| AC-42 | After Kexat starts (Mac restart, logout, crash or update), every agent request, Free included, gets a "vault locked" refusal until the owner gives a fresh Touch ID. When Touch ID cannot unlock in this boot, the refusal stands, Free included, until Touch ID works again or the owner restores from backup (FR-40). Logging in to macOS does not unlock it. | FR-40 |
| AC-43 | With Touch ID present but temporarily unavailable, no approval can be given by click or typed password; an Ask request is refused when its 5-minute wait ends, the popup counts toward the cut-off, and Kexat tells the owner how to get Touch ID back. On a Mac whose app reports no biometric hardware at all, an Ask request is refused at once with the no-Touch-ID refusal, no popup appears, and the cut-off count does not change. The user documentation, the install steps and the refusal Kexat returns to agents each state that a Mac without any Touch ID cannot use Ask. | FR-41, DEP-05 |
| AC-44 | Viewing or copying a secret's value in Kexat's own window asks for Touch ID every time, with no grace window. Read-only views, such as the list and the log, ask for none. | FR-42, FR-46 |
| AC-45 | When two sessions request Ask secrets at the same moment, only one popup is on screen at a time. | FR-43 |

### Using secrets

| ID | Criterion | Checks |
|---|---|---|
| AC-15 | An agent makes a web API request through Kexat to the secret's place of use. The request succeeds, and the key's value appears nowhere the agent can read: not in what Kexat returns, not in the agent's environment, not in its files and not in its command output. | FR-22, AG-09 |
| AC-16 | The same agent asks Kexat to use that key at a different address. Kexat refuses with the reason and logs it. | FR-07 |
| AC-17 | An agent completes a GitHub operation through Kexat, and the GitHub credential appears nowhere the agent can read. This holds for each GitHub route the product lists as blind; on day one only routes that send the credential in one login header can be listed (PD-25). | FR-22 |
| AC-18 | An agent connects to a server over SSH using a key held by Kexat. The connection works, and no private key exists in any file or output the agent can read. A connection to a server whose key does not match one the owner recorded is refused, and a request for any other SSH signing, such as git commit signing, is refused. | FR-23 |
| AC-19 | When Kexat hands a secret to a tool, that secret shows the "agent can see this" label in the list and the hand-over appears in the log. No secret is handed to an agent or a tool without the label and a log entry. A secret whose hand-over switch is off is never handed over, at any guard level, and an agent request to switch it on is refused. For an Ask secret with the switch on, the popup says the agent will receive the value. | FR-24, FR-25 |
| AC-20 | Out of the first release (PD-48); applies when website fill ships. In each supported browser, an agent that reaches the login page of a site with a Free login asks Kexat to log in, and ends up logged in, including the authenticator code, without the owner. Kexat's reply to the agent contains no password or code, and the login shows the "agent can see this" label afterwards. Ego Lite is tested only once its spike shows it accepts the extension (PD-34 e). | FR-20, INT-02 |
| AC-21 | Out of the first release (PD-48); applies when website fill ships. Kexat does not fill a login on a page whose site does not match the secret's place of use. | FR-20, FR-07 |
| AC-22 | Out of the first release (PD-48); applies when signup fill ships. When a site requires a new password, Kexat generates and fills it, Kexat's reply to the agent does not contain it, the login carries the "agent can see this" label, and the old password remains available as the previous version. | FR-26, FR-30 |
| AC-46 | Out of the first release (PD-45 c, PD-48): Kexat offers no passkey sign-in, and an imported passkey item cannot be used by any agent request. | FR-21 |
| AC-47 | When website fill ships (PD-48): on a site that asks for a code by text message, Kexat's reply tells the agent what it filled and that it holds no second step for this site; Kexat reads no email or messages. | FR-48 |
| AC-48 | An agent's lookup by place of use returns only the name and guard level of matching Free and Ask secrets: no values, usernames, notes or custom fields. For a place that holds only a Never secret, the answer is identical to the answer for a place that holds nothing. | FR-44 |

### Changes and log

| ID | Criterion | Checks |
|---|---|---|
| AC-23 | A secret added by an agent appears in the owner's list, and the log shows which agent added it, as the agent program and the time it started. | FR-27, FR-31 |
| AC-24 | After an agent changes a secret, the owner can see the previous version and restore it, and the log shows both the change and the restore. | FR-28, FR-30, HA-05 |
| AC-25 | The log holds an entry stating what, when and who for each of: a use, an approval, a refusal, an addition, a change, a hand-over, a cut-off, a resume after a cut-off, a guard-level change, a restore of an earlier version and an import. The agent is identified as the agent program and the time it started. | FR-31 |
| AC-26 | The owner's list shows every secret in the vault in one place, each with its guard level and label. | FR-03, HA-01 |
| AC-49 | Cards, notes and identities from the Bitwarden export appear in the owner's list with every field intact and the guard level Never. An agent gets no lookup, fill or hand-over for them, and no custom field on any item. Bitwarden SSH-key items appear at Ask as SSH keys, except RSA SSH keys, which are owner-only, with an offer of a fresh Ed25519 key for agent use. | FR-45 |
| AC-50 | An agent request to change a place of use, guard level, label or hand-over switch, or to change a Never secret, is refused. A vault-generated value for a Free secret is stored with no popup. A value the agent typed itself, even for a Free secret, is stored only after the owner's Touch ID in its own popup, and an existing approval to use that secret does not cover it. A place of use the agent supplied is not used until the owner approves it once with Touch ID. | FR-27, FR-28 |
| AC-51 | When an agent types, receives or is handed a secret's current value, the secret shows the "agent can see this" label. The label clears only when Kexat replaces the value with one no agent received. Setting a labelled secret to Free shows a plain warning before the change. | FR-49 |
| AC-52 | After an agent changes the same secret ten times, including changes to the same value, all ten earlier versions remain and each change is in the log. Earlier versions disappear only when the owner clears them with Touch ID. | FR-30 |
| AC-53 | The owner views and copies one of their own secrets; each view and each copy asks for Touch ID. A copied value is gone from the clipboard 90 seconds after the copy, is marked confidential, and does not reach their iPhone. | FR-46 |

### Setup, backup and recovery

| ID | Criterion | Checks |
|---|---|---|
| AC-27 | Starting from a Mac without Kexat, the only things the owner does by hand are, in order: downloading and opening the app from the official page in a browser no agent drives; approving the macOS Installer's administrator prompt, for which the app names the expected file and its checksum; enrolling Touch ID; recovery (printing or writing the key, picking the backup place and typing the key back) in Kexat's own window; making and handing over the Bitwarden export; and, only if automatic login is on, turning it off. The steps that show or take the recovery key and the export passphrase come before the agent's part of setup, and the app first asks the owner to quit known agent programs (an override is logged). Each later update asks for one administrator prompt. The agent does everything else. After setup Kexat offers guided sorting first and lists the other remaining tasks: other imports, and deleting the export. | FR-32, HA-07 |
| AC-28 | The agent's part of setup takes 30 seconds or less. The clock starts when the owner asks the agent to set up Kexat and stops when Kexat's own window shows setup finished; time spent waiting on the owner's hand steps is excluded. | NFR-01 |
| AC-29 | After setup, the recovery key appears nowhere the agent can read: not in the agent's conversation, not on the clipboard, not in any file and not in the log, and Kexat created no file containing the key. Before printing, Kexat warns that the print dialog's "Save as PDF" makes a file any agent can read. No claim is tested about screen capture. | FR-33 |
| AC-30 | Every login, authenticator code seed, passkey, SSH key, card, note and identity in the Bitwarden password-protected export appears in Kexat's list after import. A plain JSON or CSV export is refused. The import passphrase is accepted only when typed into Kexat's own window. | FR-34, FR-45 |
| AC-31 | If the restore check cannot pass, for example because the backup location is unavailable, Kexat's own window shows setup as unfinished, whatever the agent reports. | FR-36 |
| AC-32 | After setup a backup exists in the chosen cloud-synced folder without the owner doing anything further, and a full snapshot is written soon after each change to secrets, versions, places or settings (FR-35, PD-53). When the owner chooses a folder, Kexat shows a plain warning to make sure the folder syncs; it does not check that the file leaves the Mac (PD-53). The last 30 daily copies are kept. Kexat warns when copy 1 cannot be written, and when a configured external drive copy is more than 7 days old. | FR-35 |
| AC-33 | On a second Mac, with only the backup and the recovery key, printed or handwritten, the owner restores the vault and finds every secret with its guard level and label. Before the first release this is checked on one Mac, by restoring into a fresh user account and into a local macOS virtual machine; restore onto different hardware is UNVERIFIED and a stated limit (PD-54). | FR-37, HA-08 |
| AC-34 | With the backup and a wrong recovery key, or no key, nothing is restored and Kexat offers no other way in. | FR-39 |
| AC-35 | After any recovery, with no question asked about theft, Kexat shows a new recovery key that the owner types back, writes and checks a new backup, and deletes the old backup files it can reach. A copy of the vault taken before the recovery cannot open a backup written after it. | FR-38 |
| AC-54 | The recovery key is 26 Crockford base32 characters in dash-separated groups. Typing it back with O in place of 0, or I or L in place of 1, is accepted. A lost key re-issued on a working Mac with Touch ID opens the new backup, and the old key does not. | FR-33 |
| AC-55 | The official install instructions offer no pipe-to-shell install, and the app the owner downloads is ad hoc signed, is not notarized, and has a published SHA-256 checksum, build-from-source steps and Open Anyway instructions that never tell the owner to turn Gatekeeper off. | DEP-10, PD-47 |
| AC-56 | After setup the Kexat core runs under its own macOS system account, and a program running under the owner's account cannot read, change or delete Kexat's files. | DEP-11 |
| AC-57 | Agent use of a key is not described as blind in the product or its documentation until test results for it on a real Mac are published. Kexat adds no certificate to the Mac's system trust. | NFR-10, SEC-21 |
| AC-58 | Before the code is public or takes an outside contribution, the repository carries the AGPL-3.0 licence, and no outside contribution is accepted without a DCO sign-off on every commit. If a CLA is adopted (OQ-46), no outside contribution is accepted without a signed CLA. | NFR-09 |
| AC-59 | The documentation lists places where readable copies of secrets may remain, and nowhere promises secure deletion. | FR-47 |
| AC-60 | After uninstall in remove-everything mode, no Kexat process, launch file, system account or keychain key remains on the Mac, and a clean install afterwards succeeds. Backups are untouched. | FR-50 |
| AC-61 | A search of the diagnostics export from a seeded run finds none of the planted secret strings. The export works with the Kexat core stopped. | FR-51 |

### Agent neutrality and deployment

| ID | Criterion | Checks |
|---|---|---|
| AC-36 | Criteria AC-02, AC-04, AC-10 and AC-15 pass unchanged when run with Claude Code, with Codex, with a local-model agent and with a custom script that can call a tool. | AG-01, AG-02, AG-03 |
| AC-37 | There is no screen or setting in which the owner gives one agent different rights from another. | AG-05 |
| AC-38 | With the Mac's network traffic observed during setup, use, backup and restore, no vault data is sent to any server run by the project. | NFR-03, DEP-03 |

## 18. MVP scope

| Area | In the first release | In the first release, but unproven until research | Out of the first release |
|---|---|---|---|
| Platform | One Apple silicon Mac with Touch ID on macOS 15 or later, one owner (D-08, D-05, D-15, PD-27, PD-30) | | Other platforms, Intel Macs, phone, cloud agents, teams (PD-27, PD-30, D-10, D-09, D-15) |
| Agents | Any agent that can call a tool; no per-agent setup (D-08, D-06); lookup by place of use only, Never invisible (PD-10) | Telling apart two sessions in one terminal (PD-03) | Per-agent rules; a list of secrets for agents (PD-10) |
| Guard levels | Free, Ask, Never; default Ask; no bypass (D-03, D-04) | | Any fourth level or global switch |
| Approval | Popup at the Mac with a fresh Touch ID, signed in the Secure Enclave; one popup at a time; 5-minute wait; refusal on anything but yes; an approval survives a screen lock (D-05, P-09, PD-02, PD-07, PD-23, PD-29) | Touch ID holding against a screen-controlling agent (PD-23) | Phone approval (D-05); click-only or typed-password approval (PD-05) |
| Lock | Kexat locked at every start until the owner's Touch ID; when Touch ID cannot unlock, locked until it works again or the owner restores from backup; after a fingerprint change, new keys only from a restore with the recovery key (PD-04, PD-45) | | Device code and break-glass unlock; 24-hour re-enrolment wait (PD-45); automatic master-key drop after a long screen lock (PD-31); idle auto-lock (PD-52) |
| Refusals | Reasoned refusal; cut-off after 3 popups without a yes, counted vault-wide; alert on cut-off only; immediate, uncounted "owner away" refusal for Ask while the screen is locked and no-Touch-ID refusal on a Mac with no biometric hardware (P-02, P-03, PD-07, PD-29, PD-40) | | |
| Website logins | Website logins and authenticator seeds imported and stored (FR-01) | | Browser extension and website fill, in any browser, including Ego Lite (PD-48); blind website login fill (PD-22); second steps Kexat does not hold (PD-17) |
| Passkeys | Imported passkey items stored and backed up, owner-only and unused (D-10, PD-45 c) | | Passkey sign-in until passkey support ships (PD-45 c, PD-48); unattended passkey use (PD-22) |
| API keys and GitHub | Middleman: Kexat adds the key in one login header for the owner's recorded site (D-17, PD-25) | Called blind only once tested on the real Mac with published results (PD-25) | Other ways of sending a key, which are labelled hand-over (PD-25) |
| SSH | Kexat signs logins only for server keys the owner recorded; imported RSA keys owner-only, with a fresh Ed25519 key offered for agent use (D-17, PD-25, PD-39) | Called blind only once tested (PD-25) | Other SSH signing, including git commit signing (PD-25); agent use of RSA SSH keys (PD-39) |
| Other tools | Labelled hand-over, only when the owner switched it on for that secret (D-18, PD-11) | | |
| Agent changes | Add, and change a value only, with every version kept until the owner clears it; agent-typed values need Touch ID; never delete; three agent write limits, provisional until spike F5/SP-3 (D-12, PD-08, PD-21, PD-38) | | Agent changes to place of use, level, label or hand-over (PD-08) |
| New passwords | Vault-generated values follow the guard level (PD-08) | | Filling a generated password into a signup page (PD-48) |
| Log | Full log; identical refusals and identical uses may be counted in one entry (D-13, PD-36) | | |
| Owner view | One list; view and copy with Touch ID each time; clipboard cleared after 90 seconds; owner adds, edits and deletes by hand (P-01, PD-13, PD-33) | | Filling the owner's own logins (PD-13); human-experience polish (DISC §7) |
| Setup | Agent-run, five hand steps plus a conditional sixth; quiet setup order; owner downloads the app; separate system account approved through the macOS Installer's administrator prompt (D-16, PD-14, PD-24, PD-26, PD-32) | | Pipe-to-shell install and a Homebrew cask (PD-24) |
| Import | Bitwarden password-protected export; cards, notes and identities owner-only at Never (P-05, PD-12, PD-16) | | Other password managers; agent use of cards, notes and identities (PD-12); a "copies found" report (PD-15) |
| Recovery | Mandatory printed or handwritten recovery key; automatic backup to a required cloud folder, with a warning to make sure it syncs, plus an advised external drive; snapshot after changes and the last 30 daily copies; verified at setup; fresh keys after every recovery; no backdoor (D-11, P-07, P-08, PD-18, PD-19, PD-20, PD-37, PD-53) | | A check that the backup file left the Mac (PD-53); splitting the key between trusted people; a project-run backup service (PD-18) |
| Licence | AGPL-3.0 with a DCO sign-off on every contribution, in place before the code is public (PD-28, PD-55) | Which CLA text to adopt, if any (OQ-46) | A lawyer review (PD-55); a paid folder before a paid feature exists (PD-28) |
| Uninstall and diagnostics | Uninstall that keeps the vault or removes everything on this Mac, backups untouched; opt-in local diagnostics export sent by hand (PD-41) | | Telemetry (NFR-03, PD-41) |

## 19. Explicit non-goals

| ID | Non-goal | Source |
|---|---|---|
| NG-01 | Controlling or monitoring what an agent does inside a service after login. | D-02, DISC §5 |
| NG-02 | A promise of absolute safety. | DISC §5 |
| NG-03 | A bypass mode or any global switch that turns checks off. | D-04 |
| NG-04 | Per-agent configuration, roles or allowlists. | D-06 |
| NG-05 | Phone app, phone approval and phone sync in the first release. Replacing the owner's password manager, on the desktop or the phone, is also outside the first release (PD-49). | D-05, D-10, DISC §5, PD-01, PD-49 |
| NG-06 | Cloud-hosted agents in the first release. | D-09, DISC §5 |
| NG-07 | Sharing between people, roles and organizations in the first release. | D-15, DISC §5 |
| NG-08 | Any vendor-run server that holds, relays or can recover user secrets. | DISC §5 |
| NG-09 | A recovery path that works without the recovery key. | D-11 |
| NG-10 | Deletion by agents. | D-12 |
| NG-11 | A browser extension or any website fill in the first release (PD-48); browsers outside the Chromium family when fill ships. | P-04, PD-48 |
| NG-12 | Import from password managers other than Bitwarden in the first release. | P-05 |
| NG-13 | Rules that work only for capable or obedient models. | D-14 |
| NG-14 | Human-experience parity with commercial password managers on day one. | DISC §7 |
| NG-15 | Detecting or completing second steps Kexat does not hold, reading email or messages, or solving CAPTCHAs. | PD-17 |
| NG-16 | A promise of secure deletion. | PD-15 |
| NG-17 | A backup service run by the project. | PD-18 |
| NG-18 | Click-only approval or a typed-password fallback for Touch ID. | PD-05 |
| NG-19 | Filling the owner's own logins in the first release. | PD-13 |
| NG-20 | Agent use of cards, notes, identities and custom fields in the first release. | PD-12 |
| NG-21 | A pipe-to-shell install or a Homebrew cask. | PD-24 |
| NG-22 | SSH signing other than login signing on day one, including git commit signing. | PD-25 |
| NG-23 | Adding a vault certificate to the Mac's system trust. | PD-25 |
| NG-24 | A list of secrets for agents. | PD-10 |

## 20. Future opportunities

None of these is a requirement. This is the roadmap discovery kept (DISC §6), plus items a PD decision postpones. Ideas that appeared only in research and were not requested are left in the research file. The first release is Mac only (PD-27).

| ID | Opportunity | Source |
|---|---|---|
| FUT-01 | Phone approval and phone access to Kexat, with no vendor relay. Research found a path that needs no vendor-run server. | DISC §6, research §1 |
| FUT-02 | Cloud-hosted agents. | DISC §6, D-09 |
| FUT-03 | A recovery safety net with no server: splitting the recovery key between trusted people, for example 2 of 3. | DISC §6, research §2 |
| FUT-04 | Teams and enterprise features as the paid path. | DISC §6, D-15 |
| FUT-05 | Import from password managers other than Bitwarden. | DISC §6 |
| FUT-06 | Filling the owner's own logins. When added, it reuses the agent fill path and starts only from Kexat's own window; with it, FR-02 can return (PD-49). | PD-13, PD-49 |
| FUT-07 | A "copies found" report. If built, it is read-only, redacted and offline. | PD-15 |
| FUT-08 | Agent use of cards, notes and identities. Because they are imported at Never, adding it opens nothing by itself. | PD-12 |
| FUT-09 | Phone support. | PD-01, PD-49 |
| FUT-10 | The browser extension: website login fill, signup password fill and passkeys, distributed through the Chrome Web Store, with the designs of ADR 0023, ADR 0026 and ADR 0040. | PD-48, ADR 0046 |

## 21. Open questions

Nothing in this section is decided. Numbers are kept from earlier drafts and are not reused once decided.

This section is the single register of open questions. It holds every open product-level item from the security architecture (SECURITY_ARCHITECTURE section 13.2), the threat model (THREAT_MODEL section 17), the implementation plan (IMPLEMENTATION_PLAN section 2.2) and the testing strategy (TESTING_STRATEGY section 13.2). The design proceeds on each recommendation until the maintainers confirm or change it. CON-07 is satisfied: the foundational design was approved on 2026-12-07 (PD-44). The items still open here do not block building; each has its own deadline.

| ID | Question | Who and when |
|---|---|---|
| OQ-46 | CLA: which standard, reusable CLA text (if any) to adopt before accepting outside contributions; recommendation pending | Maintainers, before the first outside contribution |
| OQ-47 | If spike F1/SP-14 fails: pay for the Apple account, or ship with a stated weaker guard, decided for each key (the unlock key and the approval key); recommendation pending | Maintainers, before F1/SP-14 runs |
| OQ-48 | Ask popup wording: replace "for this program" with wording that names the session and everything it starts, because a grant covers the whole process tree (T-016); recommended | Maintainers, before the popup template is built (WP-3) |
| OQ-49 | Owner containment: may the owner lock Kexat now, and end all grants and sessions, from the Kexat window, given that PD-52 lists the only ways Kexat locks? Recommended: allow both (ADR 0048, Proposed) | Maintainers, before the owner window is built (WP-3) |
| OQ-50 | Optional per-secret scope by HTTP method and path prefix, in addition to the exact host; recommendation pending | Maintainers, before WP-1 egress is finished |
| OQ-51 | AC-08 (and FR-14, EC-01) wording against ADR 0029: a host with many conversations in one process shares one session and its grants; recommended: align the wording with ADR 0029 | Maintainers, before the AC-08 test is written |
| OQ-52 | Quiet phase for every flow that shows or takes the recovery key (re-issue, restore on this Mac or a new Mac, `verify_backup`), not only setup (PD-32 c, FR-32); recommended: accept (ADR 0039 amendment of 2026-12-11, Proposed) | Maintainers, before the restore and re-issue screens are built (WP-3) |
| OQ-53 | Where restore decryption of a backup file an agent may have changed runs: in the core, which holds the vault master key, or in a separate process; recommended: decrypt outside the process that holds the vault master key | Maintainers, at M0 with IND-06 and before restore is built (WP-8) |
| OQ-54 | Update-manifest signing key lifecycle: successor key or second key, expiry or epoch, revocation, escrow of a copy, and a bound on how far a manifest's issue time and build number may run ahead of the last accepted ones; recommendation pending | Maintainers and the Release lead, before the key is compiled into a release (M8) |

**OQ-46 Contributor licence agreement.** PD-55 adopts the DCO sign-off (`git commit -s`) for now and no CLA text, because the Apache Individual CLA names the Apache Software Foundation and cannot be used unmodified. Selling the code under a paid licence (PD-28) waits for this answer. The documents differ on timing: IMPLEMENTATION_PLAN M9 entry waits for this answer before any outside contribution is accepted, while AC-58 as written accepts an outside contribution with the DCO sign-off alone; the answer settles which applies, and until then the stricter plan gate is followed. *Recommendation:* pending. *Design assumes meanwhile:* AGPL-3.0 with the DCO sign-off (ADR 0032).

**OQ-47 Outcome of a failed F1/SP-14.** ADR 0043 gives one choice if key confinement without a Team ID fails: pay for the Apple account, or ship with the guard weaker and say so in SEC 11.2. PD-46 (zero budget) and PD-23 (only the genuine app can use the approval key) pull against each other here. The two keys do not carry the same weight: the unlock key opens only the outer layer of slot D (ADR 0008), while the approval key signs every approval (ADR 0011), and each use of either key still needs Touch ID. The question is which outcome applies to each key, and whether it is settled before the spike runs so that a failure does not stall the work. *Recommendation:* pending. *Design assumes meanwhile:* ADR 0043 unchanged: no payment, and a failed F1/SP-14 stops the dependent work and comes to this section.

**OQ-48 Ask popup wording for a grant's scope.** The Ask popup says the approval is "for this program, for up to one hour" (TM T-016). A grant is keyed to the session, and the session is the agent's root process and everything it starts (PD-03, ADR 0029): its tools, MCP servers, hooks and terminals can all use the grant for its lifetime (SEC 4.2 stated limit). "This program" is narrower than what is granted, which NFR-08 forbids. The popup text rules are a guard and the template is fixed, so changing the words is a maintainer decision, not an edit. Whether a command run in an IDE's terminal joins the IDE's session is UNVERIFIED. *Recommendation:* change the fixed template from "for this program" to wording that names the session and everything it starts, for example "for this agent session and the programs it starts, for up to one hour". *Design assumes meanwhile:* the current template; SEC 4.2 and T-016 state the process-tree limit.

**OQ-49 Owner containment actions.** An owner who sees an attack in progress has no quick, complete stop: the cut-off stops popups only and live grants keep working (PD-07), and the only fast ways to end everything are raising each secret one by one, logging out of macOS or restarting the core. ADR 0048 (Proposed) adds two owner actions in the Kexat window, "lock now" and "end all grants and sessions". Both only take power away from agents, so under PD-06 they need no Touch ID, as raising a guard level needs none (SEC 4.4); both are owner-socket only and never reachable from an agent face. PD-52 says Kexat locks "on restart, logout, crash and update only"; it was written against idle auto-lock, and whether it also forbids a lock the owner starts is the question. *Recommendation:* allow both actions. *Design assumes meanwhile:* ADR 0048 as Proposed; nothing is built for it until this is answered.

**OQ-50 Method and path scope for API keys.** A secret's place is one exact host chosen by the owner, with no subdomains (PD-25, ADR 0020 C-4), and no method or path scope. On a host that routes by path to tenant-configured backends (an LLM gateway, an API proxy, a relay service), an agent can pick a path that leads to a backend it controls, and the injected key reaches it without any echo for the scrubber to catch (TM T-037). An optional owner-set path prefix and method list, bound into the place statement and enforced at the place check, would narrow this; it adds a feature and owner setup. *Recommendation:* pending. *Design assumes meanwhile:* exact host only; the multi-tenant host case is a stated limit in TM T-037.

**OQ-51 AC-08 against ADR 0029.** AC-08 says that a second agent counts as a different session and gets its own popup. ADR 0029, which wins over this document, keys sessions to a root process and accepts that a host with many conversations in one process shares grants. A test written from AC-08 as worded cannot pass for such hosts. Aligning the wording narrows an acceptance criterion, so it is raised here, not edited. FR-14 and EC-01 already say that sessions are not a safety boundary (PD-03). *Recommendation:* align AC-08, FR-14 and EC-01 with ADR 0029: the session is the root process tree, and a host with many conversations in one process is one session. *Design assumes meanwhile:* ADR 0029; the AC-08 test covers separate root processes.

**OQ-52 Quiet phase beyond setup.** PD-32 (c) and FR-32 make the hand steps that show or take the recovery key a quiet phase at setup only: known agent hosts are listed and the owner is asked to quit them, with a logged override (ADR 0039). The recovery key is also shown or typed later, usually with agents running: re-issue (FR-33) shows a new key and takes it back; a restore on a new Mac (FR-38) or on this Mac after a fingerprint change or missing Touch ID keys (PD-45) takes the key and shows a new one; and the owner-started backup check `verify_backup` takes the key. An agent with Screen Recording or Input Monitoring that captures the key once can decrypt every backup copy it can read (TM T-060, T-061). The PD-45 residual (the key typed on this Mac in the rare restore) is accepted and stays accepted. *Recommendation:* run the same quiet phase in every flow that shows or takes the recovery key, as the ADR 0039 amendment of 2026-12-11 (Proposed) describes; it adds a guard and removes none, and it reduces the accepted residual without removing it. *Design assumes meanwhile:* SA 5.4, 6.14, 6.15 and 6.16 carry the step, marked Proposed.

**OQ-53 Where restore decryption runs.** On restore and in `verify_backup`, the `age` crate decrypts files that any owner process, an agent included, may have changed. As written (SA 3.10, ADR 0015 amendment of 2026-12-09) this runs inside the core, which holds the vault master key, so a bug in that third-party parsing path is a lock at best (PD-04) and a core compromise at worst. SEC 13.1 lists which process runs it as open, IND-06 holds the parsing-scope question for M0, and spike `TM/SP-29` (re-scoped in TM) decides what that process can reach. *Recommendation:* decrypt outside the process that holds the vault master key. *Design assumes meanwhile:* the core decrypts, as SA 3.10 says, with the stated residual; nothing about restore is built until this is answered.

**OQ-54 Update-manifest key lifecycle.** The core trusts one Ed25519 public key compiled into it (ADR 0041). Nothing designs what happens when that key must change, is lost or leaks. A new key reaches owners only in a new `.pkg`, which since PD-47 is ad hoc signed with no publisher identity, so rotation travels over the owner-checked path the key exists to protect. The key sits in a separate account on the project's one Mac (ADR 0027 amendment), with no escrow, so losing that Mac ends the signing of notices. The high-water mark has no upper bound: one manifest with a far-future issue time or build number, from a stolen key or a mistake, is accepted once and then makes every core refuse later genuine manifests until a manual reinstall. The question is which of a pre-announced successor key (or two keys), a key expiry or epoch, a revocation path, an offline encrypted copy, and a bound on the issue time and build number are adopted, using only vetted constructions (AGENTS.md section 3 rule 1). *Recommendation:* pending. *Design assumes meanwhile:* ADR 0041 unchanged, with these gaps stated (ADR 0041 amendment of 2026-12-11, RISK_REGISTER R-66).

### Closed on 2026-12-09

| Former question | Topic | Outcome |
|---|---|---|
| OQ-13 | Product name | Decided: Kexat (PD-56) |
| OQ-30 | Lawyer check of the licence and contributor agreement (PD-28) | Dropped: no lawyer review (PD-55) |
| OQ-36 | Open-source builds and distribution channels | Moot for the first release: no browser extension, so no Chrome Web Store question (PD-48). The build-from-source statement is carried as a stated limit in DEP-10 (ADR 0009). No Homebrew cask (PD-24, DEP-10). |

### Decided on 2026-12-07

Each of these was decided on its recommendation, with no change. The decision text is the PD row in section 0. Documents that cite the OQ number read it as the PD decision.

| Former question | Topic | Decision |
|---|---|---|
| OQ-29 | Screen lock: approvals and requests while locked | PD-29 |
| OQ-31 | Which Macs Kexat requires | PD-30 |
| OQ-32 | Touch ID outage, device code, re-enrolment | PD-31 |
| OQ-33 | Setup and install hand steps | PD-32 |
| OQ-34 | Owner's own add, edit and delete | PD-33 |
| OQ-35 | Website logins, passkeys and Ego Lite | PD-34 |
| OQ-37 | Limits Kexat states publicly | PD-35 |
| OQ-38 | Counted log entries (FR-31) | PD-36 |
| OQ-39 | Backup promise in practice (PD-18) | PD-37 |
| OQ-40 | Agent write limits (PD-21) | PD-38 |
| OQ-41 | RSA SSH keys owner-only (PD-12) | PD-39 |
| OQ-42 | Mac with no Touch ID hardware (PD-05) | PD-40 |
| OQ-43 | Uninstall and diagnostics export | PD-41 |
| OQ-44 | Phase 0 verification spikes on test Macs (amended by PD-46: the owner's own Mac, separate test account) | PD-42 |
| OQ-45 | External security review of the release candidate (reversed by PD-46: none in the first release) | PD-43 |

Items raised during the design and settled there, so not in this register: there is no automatic restart of a hung core, so PD-04 is untouched (REL-07); the recovery-key restore check is optional and owner-started (REL-04, FR-33); the cut-off as a denial of service is accepted as a fail-safe property of PD-07 (SEC-12); other cut-off options are listed in THREAT_MODEL section 17 and not recommended; the Touch ID keys use the current fingerprint set, whose consequence is decided as PD-31 and PD-45; a recovery-key re-issue is a full key rotation (FR-33); and there is no Homebrew cask (PD-24, DEP-10).

## 22. Traceability

Every discovery decision, accepted proposal and decision made after discovery maps to at least one requirement or non-goal.

| Discovery item | Covered by |
|---|---|
| D-01 Agents first | NFR-02, AG-01, section 1, section 3 |
| D-02 Responsibility ends at the login | NG-01, SEC-02, SEC-11, FS-16 |
| D-03 Free, Ask, Never; default Ask | FR-04, FR-05, FR-08, FR-10, FR-16, HA-02, AC-01, AC-10, AC-39 |
| D-04 No bypass mode | FR-06, NG-03, AG-10, AC-13 |
| D-05 Approval at the desk with Touch ID | FR-11, HA-03, DEP-05, INT-08, NG-05, AC-04 |
| D-06 No per-agent configuration; approval covers the asking session | FR-08, FR-14, AG-05, NG-04, AC-08, AC-37 |
| D-07 Free works with a locked screen; Ask waits, or is refused at once as "owner away" under PD-29 | FR-09, FR-15, AC-03, AC-09 |
| D-08 One Mac; any agent type | DEP-01, AG-01, AG-02, INT-01, AC-36 |
| D-09 Cloud agents postponed; format must allow them | NFR-05, NG-06, FUT-02 |
| D-10 Replaces the password manager; desktop only (narrowed to the agent vault by PD-49) | FR-01, FR-02 (dropped), DEP-04, NG-05, JTBD-12 |
| D-11 Recovery key plus off-Mac backup; no backdoor | FR-33, FR-35, FR-37, FR-39, HA-08, NG-09, AC-33, AC-34 |
| D-12 Agents add and change, never delete; versions kept | FR-27, FR-28, FR-29, FR-30, HA-05, NG-10, AC-23, AC-24 |
| D-13 Full log | FR-31, HA-04, AC-25 |
| D-14 Safety never depends on the agent | AG-03, AG-04, CON-04, NG-13, SEC-01 |
| D-15 Solo users; open source; teams later | section 3, NFR-04, DEP-08, HA-09, NG-07, FUT-04 |
| D-16 Setup by the agent; three hand steps, changed to five by PD-14, plus a conditional sixth by PD-32 | FR-32, FR-33, NFR-01, AG-11, HA-07, DEP-06, AC-27, AC-28 |
| D-17 Kexat as middleman; day-one blind scope narrowed by PD-25 | FR-07, FR-22, FR-23, INT-04, INT-05, INT-06, AC-15, AC-17, AC-18 |
| D-18 Labelled hand-over | FR-24, FR-25, INT-07, HA-01, AC-19 |
| P-01 One list | FR-03, HA-01, AC-26 |
| P-02 Reasoned refusals and cut-off; count settled by PD-07 | FR-17, FR-18, AG-08, AC-07, AC-12 |
| P-03 Alert only on cut-off | FR-19, HA-06, AC-11, AC-12 |
| P-04 Chromium-family browsers first (out of the first release under PD-48) | FR-20, INT-02, NG-11, AC-20 |
| P-05 Bitwarden import first | FR-34, INT-03, NG-12, AC-30 |
| P-06 Kexat generates new passwords; the filled field is readable and labelled under PD-22; signup fill deferred by PD-48 | FR-26, AC-22 |
| P-07 Fresh keys after a stolen Mac; after every recovery under PD-19 | FR-38, SEC-14, AC-35 |
| P-08 Setup unfinished until recovery is verified | FR-36, AC-31 |
| P-09 Popup contents; anything but yes is a refusal | FR-07, FR-12, FR-13, AG-06, AG-07, AC-05, AC-06, AC-07 |
| PD-01 Bitwarden stays on the phone during the transition (desktop part superseded by PD-49) | FR-02, DEP-04, NG-05, SEC-18, EC-28, FUT-09 |
| PD-02 An approval lasts until the session ends or for one hour, whichever comes first | FR-11, FR-14, SEC-04, AC-04, AC-41 |
| PD-03 Agent session | FR-12, FR-14, AG-07, SEC-11, EC-01, AC-05, AC-08, AC-23, AC-25, AC-40, AC-41 |
| PD-04 Locked at every start | FR-09, FR-40, A-11, EC-21, FS-14, AC-42 |
| PD-05 No Touch ID | FR-41, DEP-05, INT-08, NG-18, EC-20, EC-30, AC-43 |
| PD-06 Owner actions that need Touch ID | FR-42, AG-10, HA-10, SEC-04, SEC-05, FS-12, AC-14, AC-44 |
| PD-07 Waiting and cut-off | FR-13, FR-15, FR-18, FR-19, FR-43, HA-13, SEC-12, EC-06, EC-08, EC-09, EC-24, EC-29, FS-11, AC-07, AC-09, AC-12, AC-45 |
| PD-08 What agents may change | FR-07, FR-27, FR-28, A-01, SEC-03, EC-12, EC-14, EC-32, FS-18, AC-50 |
| PD-09 Default level and label | FR-05, FR-49, AG-09, SEC-07, EC-14, EC-15, A-16, AC-51 |
| PD-10 What agents may learn | FR-16, FR-17, FR-31, FR-44, AG-12, A-10, SEC-05, EC-02, NG-24, AC-10, AC-48 |
| PD-11 Hand-over switch | FR-24, HA-12, SEC-07, INT-07, EC-31, AC-19 |
| PD-12 Cards, notes and identities | FR-05, FR-45, EC-18, EC-25, NG-20, FUT-08, AC-01, AC-30, AC-49 |
| PD-13 Owner's own use | FR-46, HA-11, SEC-05, NG-19, FUT-06, AC-53 |
| PD-14 Five setup hand steps | FR-32, FR-36, NFR-01, HA-07, EC-25, AC-27, AC-28 |
| PD-15 Existing readable copies | FR-47, SEC-18, EC-23, NG-16, FUT-07, AC-59 |
| PD-16 Bitwarden export | FR-34, INT-03, A-13, SEC-18, AC-30 |
| PD-17 Second steps Kexat does not hold | FR-48, EC-26, NG-15, AC-47 |
| PD-18 Backup (amended by PD-53) | FR-35, INT-09, SEC-10, SEC-13, FS-05, FS-06, FS-17, NG-17, AC-32 |
| PD-19 Recovery | FR-38, DEP-09, SEC-14, FS-02, AC-35 |
| PD-20 Recovery key | FR-33, A-18, INT-10, SEC-13, SEC-16, EC-22, FS-04, AC-29, AC-54 |
| PD-21 Earlier versions | FR-30, A-09, SEC-10, AC-52 |
| PD-22 Website logins are not blind (superseded for the first release by PD-48) | FR-20, FR-21, FR-25, FR-26, A-12, A-19, INT-02, SEC-08, SEC-09, SEC-17, EC-04, EC-17, AC-20, AC-22, AC-46 |
| PD-23 Approval is a signature | SEC-20, INT-11, AG-10, SEC-04, AC-14 |
| PD-24 Owner installs the app | DEP-10, SEC-19, NG-21, AC-55 |
| PD-25 Blind on day one | FR-22, FR-23, NFR-10, SEC-02, SEC-21, INT-04, INT-05, INT-06, NG-22, NG-23, AC-17, AC-18, AC-57 |
| PD-26 Separate system account | DEP-11, INT-12, SEC-01, SEC-10, FS-17, AC-56 |
| PD-27 Mac only | DEP-01, CON-01 |
| PD-28 Licence (amended by PD-55) | NFR-04, NFR-09, DEP-08, AC-58 |
| PD-29 Screen lock (formerly OQ-29) | FR-14, FR-15, FR-18, AG-13, EC-06, AC-09 |
| PD-30 Which Macs (formerly OQ-31) | DEP-01, DEP-05 |
| PD-31 Touch ID outage and fingerprint changes (formerly OQ-32) | FR-32, FR-33, FR-40, EC-20, AC-27 |
| PD-32 Setup and install hand steps (formerly OQ-33) | FR-32, NFR-01, SEC-19, DEP-11, INT-12, AC-27, AC-28 |
| PD-33 Owner's own add, edit and delete (formerly OQ-34) | FR-42, A-02, A-03 |
| PD-34 Website logins, passkeys and Ego Lite (formerly OQ-35; superseded for the first release by PD-48) | FR-20, FR-21, FR-26, INT-02, AC-20 |
| PD-45 First-release cuts for Touch ID extras | FR-01, FR-21, FR-32, FR-40, SEC-09, EC-17, EC-20, EC-21, AC-27, AC-42, AC-46, section 3 flow steps 3, 5 and 6, scope row Lock, scope row Passkeys |
| PD-35 Limits Kexat states publicly (formerly OQ-37) | FR-12, FR-24, AG-07, DEP-11 |
| PD-36 Counted log entries (formerly OQ-38) | FR-31 |
| PD-37 Backup promise in practice (former OQ-39; amended by PD-53) | FR-35, AC-32 |
| PD-38 Agent write limits (formerly OQ-40) | FR-30 |
| PD-39 RSA SSH keys (formerly OQ-41) | FR-45, AC-49 |
| PD-40 Mac with no Touch ID hardware (formerly OQ-42) | FR-15, FR-18, FR-41, AG-13, DEP-05, EC-20, EC-30, AC-43 |
| PD-41 Uninstall and diagnostics (formerly OQ-43) | FR-50, FR-51, AC-60, AC-61 |
| PD-42 Verification spikes (formerly OQ-44) | CON-07 |
| PD-43 External security review (formerly OQ-45) | CON-07 |
| PD-44 Foundational design approved | CON-07 |
| PD-46 Zero budget | CON-07, NFR-11, NFR-12 |
| PD-47 No paid Apple account | FR-32, SEC-19, SEC-20, DEP-10, DEP-11, AC-27, AC-55, J-01 steps 1 and 2 |
| PD-48 Browser extension out of the first release | FR-01, FR-07, FR-20, FR-21, FR-24, FR-25, FR-26, FR-48, AG-09, AG-13, INT-02, SEC-03, SEC-08, SEC-09, SEC-17, EC-04, EC-05, EC-16, EC-17, EC-26, EC-27, AC-20, AC-21, AC-22, AC-46, AC-47, NG-11, FUT-10, J-02, J-10, OQ-36 (closed) |
| PD-49 Kexat is the agent vault only | FR-02, JTBD-12, J-13, A-03, DEP-04, SEC-18, EC-28, NG-05, FUT-06, FUT-09 |
| PD-50 Rust core and a small Swift app | NFR-13 |
| PD-51 Rust cryptography set | NFR-13 |
| PD-52 No idle auto-lock | FR-40, scope row Lock |
| PD-53 Backup cuts | FR-35, INT-09, AC-32, J-01 step 5, scope row Recovery |
| PD-54 Test tiers and coverage | NFR-12, AC-33 |
| PD-55 Licence and contributions | NFR-09, DEP-08, AC-58, scope row Licence, OQ-46, OQ-30 (closed) |
| PD-56 Product name Kexat | Title, product name line, OQ-13 (closed) |
| PD-57 Engineering process | CON-07 |
| PD-58 Repository content | CON-07, Terms used (Owner, Maintainers) |

| Discovery open question (section 8) | Carried as |
|---|---|
| 1 Agent session | PD-03 |
| 2 Session-scoped versus time-boxed | Decided as PD-02. The screen-lock remainder is decided as PD-29 (formerly OQ-29). |
| 3 Secret-blind browser fill | PD-22 |
| 4 Touch ID against screen control | PD-23 |
| 5 Owner's own daily use | PD-13 |
| 6 Existing plaintext copies | PD-15 |
| 7 Which services are blind on day one | PD-25 |
| 8 Default guard level for agent-created and labelled secrets | PD-09 |
| 9 Refusals before cut-off | PD-07 |
| 10 Backup location and copies | PD-18 |
| 11 Unlock after a restart | PD-04 |
| 12 Platforms, license, open-core boundary | PD-27 (platforms), PD-28 (licence and open-core boundary); the lawyer check (OQ-30) was dropped by PD-55 |
| 13 Product name | PD-56 (formerly OQ-13) |
