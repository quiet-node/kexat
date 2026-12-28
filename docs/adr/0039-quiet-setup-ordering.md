# ADR 0039: Quiet setup: secret-bearing hand steps first, with known agent programs quit

## Status

Accepted 2026-12-07 (design review SEC-03, T-090). The change to PD-14's order and steps: accepted 2026-12-07 (PD-32). Amended 2026-12-07 (PD-32, see Amendment). Amended 2026-12-08 (PD-45, see Amendment). Amended 2026-12-09 (PD-48, PD-49, see Amendment). Amended 2026-12-11 (see Amendment; its content is Proposed): quiet phase for every flow that shows or takes the recovery key. Amended 2026-12-11 (see Amendment, the extension-install hand step): with ADR 0052 owners who use website login load the extension unpacked by hand. Amended 2026-12-12 (see Amendment, ADR 0052 accepted): ADR 0052 accepted (PRD PD-93), keeping its pending conditions; accepted with it: the amendment of 2026-12-11 "the extension-install hand step"; the amendment "quiet phase for every recovery-key flow" stays Proposed, pending PRD OQ-52. Amended 2026-12-21 (see Amendment, agent-first 0.1 scope; accepted with ADR 0059 on 2026-12-21): in 0.1 the five hand steps of PD-14 become four: install, write down and type back the recovery key, pick the backup folder, and run the import. Amended 2026-12-22 (see Amendment, the quiet phase in the 0.1 terminal; Proposed, pending PRD OQ-150): in 0.1 `kexat` makes the check, and the macOS Terminal app that runs the flow is exempt. Amended 2026-12-23 (see Amendment, "quiet phase for every recovery-key flow" accepted): the amendment of 2026-12-11 "quiet phase for every recovery-key flow" is accepted (PRD PD-124, answering OQ-52); where an earlier entry calls its content Proposed, read: accepted (PRD PD-124). Amended 2026-12-27 (see Amendment, the quiet phase of a new recovery key in 0.1; PRD PD-162): the quiet phase covers the new root step of 0.1.

## Date

2026-12-07

## Context and problem

Setup is agent-assisted (D-16), so agent programs are usually running during the hand steps that show or take secrets: the recovery key, the device code and the Bitwarden export passphrase. An agent with Screen Recording reads the passphrase from the Kexat window; one with Input Monitoring captures it as typed, together with the Bitwarden master password if Bitwarden's export dialog asks for it (UNVERIFIED for the current release). Any owner process can copy the export file. The result is every secret in plain text before Kexat protects anything (SEC-03, impact Critical).

## Requirements and constraints

- PD-14, PD-16, PD-20, D-16, PD-01, AC-27; SEC-03 (high); TM T-061, T-067, T-090.

## Options considered

1. **Run the secret-bearing hand steps first, before the agent's part, after asking the owner to quit known agent programs; override possible and logged (chosen).**
2. **Keep the current order with a warning:** leaves the capture window open during the riskiest moment of the product's life.
3. **Refuse setup while any agent program runs, with no override:** detection is best effort, so a hard block would fail open in practice and annoy honest owners.

## Trade-off analysis

Moving the secret-bearing steps before the agent takes part costs nothing in security and little in convenience, since the agent's setup work comes after anyway. Asking the owner to quit agent programs shrinks the capture window; the logged override keeps the owner in control without making the check a silent formality. Detection by process list is best effort and is said so.

## Security and operational implications

- Before the recovery key, the device code or the export passphrase is shown, the app lists running processes that match known agent hosts and terminal or automation apps and asks the owner to quit them. It refuses to show these secrets until they are gone or the owner explicitly overrides; the override is logged.
- Hand steps that show or take the recovery key, the device code and the Bitwarden passphrase finish before the step that hands control to the agent. The owner is told to finish the import before granting any agent program Screen Recording, Accessibility or Input Monitoring.
- After a successful import the app moves the export file to the Trash itself and reminds the owner to empty it, and shows the imported item count next to Bitwarden's count so a swapped file stands out.
- Setup also checks for Touch ID for `sudo`, automatic login and broad privacy grants (Accessibility, Screen Recording, Input Monitoring, Full Disk Access) to agent programs, and warns without blocking (T-090). Automatic login on is a conditional hand step (SA 6.2), because Touch ID is unavailable after a restart until a password login.
- Guided sorting of secrets into Free, Ask and Never is offered as the first step after setup (T-021).

## Evidence

- Design review concern SEC-03 (plain id; open concerns in [RISK_REGISTER](../architecture/RISK_REGISTER.md)); [THREAT_MODEL T-061, T-067, T-090](../security/THREAT_MODEL.md); [SYSTEM_ARCHITECTURE 6.2](../architecture/SYSTEM_ARCHITECTURE.md); [PRD PD-14, PD-32](../product/PRD.md).

## Decision

Make the secret-bearing hand steps a quiet setup phase that runs first, before the agent's part, after asking the owner to quit known agent programs, with a logged override. Warn at setup about risky system settings and grants.

## Consequences and accepted compromises

- The hand-step order differs from PD-14 as written (OQ-33, decided by PD-32).
- Process detection is best effort; a renamed or unknown agent is not detected.
- An owner who overrides accepts the capture risk, and the log says so.

## Revisit conditions

- PD-32 (c) is reversed.
- macOS offers a supported way to block screen capture of a window: add it and relax the quit request.

## Amendment (2026-12-07, PD-32)

On 2026-12-07 PRD OQ-33 was decided as PRD PD-32, which amends PD-14 and PD-26. Item (c) is this ADR: the hand steps that show or take the recovery key, the device code and the Bitwarden export passphrase run first, before the agent's part of setup, and the app asks the owner to quit known agent programs first, with a logged override. Setup also warns, without blocking, about Touch ID for sudo and broad privacy grants to agent programs. Item (d) adds an extension-install hand step for owners who use browser fill only if spike F4/S5 shows an agent cannot install the extension without a person. The consequence on OQ-33 now reads as decided by PD-32, and the revisit condition on reversing PD-32 (c) applies only if that decision changes.

## Amendment (2026-12-08, PD-45 cut list)

PRD PD-45 (2026-12-08) removes the device code from the first release (ADR 0010 amendment). The secret-bearing hand steps are now the recovery key and the Bitwarden export passphrase; every mention of the device code in the context, the decision and the amendment above reads as removed. The ordering, the quit-agent-programs check and the logged override are unchanged.

## Amendment (2026-12-09, PD-48, PD-49)

- **No extension-install step (PD-48).** There is no browser extension in the first release (ADR 0046), so the conditional extension-install hand step of PD-32 (d) does not exist in it, and spike F4/S5 no longer gates setup.
- **Import stays (PD-49).** Kexat is the agent vault only and the owner keeps their existing password manager for daily use, but import from Bitwarden stays. The Bitwarden export passphrase therefore stays a secret-bearing hand step, and the ordering, the quit-agent-programs check, the logged override, moving the export file to the Trash and the item-count comparison are unchanged.

## Amendment (2026-12-11): quiet phase for every recovery-key flow

The content of this amendment is **Proposed** (2026-12-11) and waits for maintainers to accept it; the Decision above and the earlier amendments stand until then. It adds a guard and removes none. It extends PD-32 (c), which names setup only, so the PRD wording is raised as PRD OQ-52.

- **The gap.** The quiet phase above covers setup only. The recovery key is also shown or typed in four other flows, each normally run with agent programs going: re-issue shows a new key and takes it back (SA 6.15); restore on a new Mac takes the key and then shows and takes back a new one (SA 6.14 steps 4 and 5); restore on this Mac after a fingerprint change or missing Touch ID keys does the same (SA 6.16); and the owner restore drill `verify_backup` takes the key (SA 5.4). An agent with Screen Recording or Input Monitoring that captures the key once can decrypt every backup copy it can read, permanently (TM T-060, T-061, SW-4).
- **Rule.** Every flow that displays a new recovery key or takes the recovery key runs the same quiet phase as setup: setup (unchanged), re-issue, restore on this Mac, restore on a new Mac, and `verify_backup`. Before the key is shown or its entry field accepts input, the app lists running processes that match the compiled-in list of known agent hosts, terminals and automation apps and asks the owner to quit them; it does not show or accept the key until the list is empty or the owner chooses "continue anyway". The quiet phase lasts until the last step of the flow that shows or takes the key has finished, and in every such flow, setup included, the app keeps scanning for the whole phase: a new match (for example an agent host that a launchd job starts again) hides the key, clears the entry field and waits until the program is quit or the owner gives a fresh "continue anyway", which is logged as the first one is.
- **Where the override is logged.** Re-issue and `verify_backup` run on an unlocked vault, so the override is logged at once with the names of the processes still running. A restore has no usable log until it commits, so, as at setup, the core holds the override in memory with the staged generation and writes it among the first log entries when the restore commits (SA 5.3.1); a restore that never commits leaves no entry, as a setup that never commits leaves none.
- **Unchanged.** Detection is best effort and the screen says so; a renamed or unknown program is not found; an owner who overrides accepts the capture risk and the log says so. Kexat still never asks for the recovery key on its own (ADR 0010, ADR 0017).
- **Residual.** The PD-45 accepted residual, the recovery key typed on this Mac in the rare restore after a fingerprint change or missing keys (F1 RT-3), stays recorded and accepted; the quiet phase reduces it and does not remove it. No claim changes: SEC 11.2 keeps the claim that setup is protected from screen-recording or keylogging agents as one we must not make, and it extends to these flows.

## Amendment (2026-12-11): the extension-install hand step

- With ADR 0052 (proposed 2026-12-11, built last) the extension returns for Chrome, loaded unpacked by the owner from the source tree with Developer mode on (PD-65 (b)). The conditional extension-install hand step of PD-32 (d) is read through this: it is a setup step for owners who use website login (recommended: placed after the secret-bearing hand steps). Whether an agent can load an unpacked extension without a person is UNVERIFIED and is recorded by the re-scoped F4/S5 and SA/S-11.
- This pointer changes nothing else; the content of the amendment of 2026-12-11 on the quiet phase stays Proposed.

## Amendment (2026-12-12): ADR 0052 accepted

- On 2026-12-12 the maintainers accepted ADR 0052 (PRD PD-93), keeping its pending conditions (its spikes, or design-only status, or open questions). Accepted with it, as tied to it: the amendment of 2026-12-11 "the extension-install hand step" above; nothing in it that depends on a spike is claimed until it passes. Every other amendment above keeps its own status; the amendment "quiet phase for every recovery-key flow" stays Proposed, pending PRD OQ-52.

## Amendment (2026-12-21): agent-first 0.1 scope (ADR 0059, Proposed)

ADR 0059 items 12 and 16 (PRD OQ-124, OQ-128) propose that in 0.1 the install runs once in the owner's terminal, with the administrator password typed by the owner in person. The recovery key is shown once there, the owner writes it down and types it back, then picks the backup folder and runs the import. The five hand steps of PD-14 become these four. The original decision stays in force for 0.2 and later, and for 0.1 too until ADR 0059 is accepted and OQ-124 and OQ-128 are ruled.

## Amendment (2026-12-22): the quiet phase in the 0.1 terminal (Proposed)

Proposed, pending PRD OQ-150; it takes effect only when maintainers accept it. It applies to 0.1 (ADR 0059) only; the check stays as written above for 0.2 and later.

- **The gap.** The quiet phase asks the owner to quit known agent hosts, terminals and automation apps. In 0.1 there is no app and setup runs in the owner's terminal (ADR 0059 items 13, 16 and 20), so the terminal entry can never be met. Every owner would have to override, and an override given every time records nothing.
- **Who checks.** In 0.1 the `kexat` program makes the check in place of the app: in `kexat setup` before the recovery key is shown, and in `kexat import` before the export file is read. It shows and logs the names from its compiled-in list, never text taken from a running process.
- **One exemption.** The macOS Terminal app at `/System/Applications/Utilities/Terminal.app` is exempt when it is an ancestor, by parent process, of the running `kexat` process. Every other terminal, every automation app and every known agent host stays on the list, including an agent host that runs inside a Terminal window or that started `kexat`. If the parent chain cannot be read or does not reach that app, nothing is exempt.
- **Unchanged.** `kexat` does not go on until the list is empty or the owner chooses "continue anyway". The override is logged with the names of the programs still running: at setup it is held with the staged generation and written among the first log entries when setup commits; at import it is logged at once. The order of the steps does not change.
- **Other recovery-key flows.** The amendment of 2026-12-11 "quiet phase for every recovery-key flow" keeps its own status (PRD OQ-52). Where it is in force, restore and `verify_backup` in 0.1, and its repeated scan in every flow, use the form of this amendment.
- **Option not taken.** Keeping the terminal entry as it is: every setup would then need the override, and the warning would lose its meaning.
- **Stated limits.**
  - The Terminal app that runs the flow stays open. A program that can read or control its window (Screen Recording, Accessibility or Automation access), or a shell altered before setup (ADR 0059 item 20), can still capture the recovery key.
  - An unknown or renamed program is not found.
  - An export file that another program read before `kexat import` started is not covered.
  - At import `kexat` runs under the owner's user, so another program of that user can imitate it, and the log entry about an override at import can be missing or false.
  - No claim changes: SEC 11.2 and SEC 11.3.2 keep the claims that setup is safe from agents among those that must not be made.
- **Evidence.** VERIFIED on macOS 27.0.1, 2026-12-22: the Terminal app is owned by root and protected by System Integrity Protection, and a process without privileges can read the path and the parent of its own and of root-owned processes with `proc_pidpath` and `proc_pidinfo` (`PROC_PIDT_SHORTBSDINFO`). UNVERIFIED: the full parent chain from `kexat` through `sudo` and the shell to the Terminal app; it is recorded in a guest before code relies on it.

## Amendment (2026-12-23): "quiet phase for every recovery-key flow" accepted

- The maintainers accept the amendment of 2026-12-11 "quiet phase for every recovery-key flow" above (PRD PD-124, answering PRD OQ-52). The acceptance takes effect with the maintainers' approval of the pull request that adds this section. Where that amendment calls its content Proposed, and where the amendments of 2026-12-12 and 2026-12-22 above say it stays Proposed or keeps its own status, read: accepted (PRD PD-124). Its text is unchanged.
- PD-32 (c) and FR-32, which name setup only, are read with PRD PD-124: the quiet phase covers every flow that shows or takes the recovery key.
- The acceptance adds a guard and removes none. The PD-45 residual stays recorded and accepted, and no claim changes: SEC 11.2 keeps "setup is protected from screen-recording or keylogging agents" as a claim that must not be made, for these flows too.
- Release 0.1 (ADR 0059) has no Mac app and no re-issue. Which of these flows exist in 0.1, and how their hand steps run there, is as ADR 0059 and the amendments of 2026-12-21 and 2026-12-22 above state; this acceptance adds nothing to the 0.1 scope and removes nothing from it.

## Amendment (2026-12-27): the quiet phase of a new recovery key in 0.1

PRD PD-162 gives 0.1 a root step that shows a new recovery key and takes it back (ADR 0059, amendment of the same date; its form is Proposed, pending PRD OQ-195). The statement above that 0.1 has no re-issue no longer holds. The rule of the amendment of 2026-12-11, accepted by PRD PD-124, covers the step: re-issue is one of the flows it names. In 0.1 the `kexat` program makes the check before the key is shown and keeps scanning until the key has been typed back, in the form of the amendment of 2026-12-22 on the 0.1 terminal (Proposed, pending PRD OQ-150). An override is logged at once, because the vault is open. No guard is loosened and no claim changes.
