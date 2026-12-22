# ADR 0043: No paid Apple Developer account in the first release: unnotarized distribution and free-signing gate spikes

## Status

Accepted 2026-12-08 (PRD PD-47). Pending spikes F1/SP-14 and F1/SP-16 (F1/SP-15 replaced by F1/SP-16, ADR 0044; see Amendment). Amended 2026-12-09 (PD-50, see Amendment): socket peer admission. Amended 2026-12-11 (see Amendment): F1/SP-14 cases. Amended 2026-12-11 (see Amendment): integrity at use, ADR 0049 proposed. Amends PD-24 and every design text that assumes a Developer ID certificate, notarization or a Team ID. Amended 2026-12-11 (see Amendment, the courier and the browser bridge without a Team ID): the courier and the native messaging host are ad hoc signed; the Chrome extension needs no Apple account. Amended 2026-12-12 (see Amendment, ADR 0050 and ADR 0052 accepted): ADR 0050 and ADR 0052 accepted (PRD PD-93), keeping their pending conditions; accepted with them: the amendment of 2026-12-11 "the courier and the browser bridge without a Team ID"; ADR 0049, named in the amendment "integrity at use, not only the first launch", stays Proposed. Amended 2026-12-21 (see Amendment, agent-first 0.1 scope; accepted with ADR 0059 on 2026-12-21): spikes F1/SP-14 and F1/SP-16 gate 0.2 only, with no pass criterion changed, and 0.1 has no Secure Enclave key.

## Date

2026-12-08

## Context and problem

The design assumed the paid Apple Developer Program (99 USD per membership year, VERIFIED 2026-12-08 at https://developer.apple.com/support/compare-memberships) for three things: Developer ID signing and notarization of the app and installer (PD-24, ADR 0027), Secure Enclave and data protection keychain keys confined to the genuine app through a Team ID access group (PD-23, ADR 0009, spike F1/SP-1), and peer admission by code-signing requirement naming the Team ID (ADR 0006, ADR 0007). On 2026-12-08 the maintainers decided not to pay for the first release (zero budget, PD-46).

## Requirements and constraints

- AGENTS.md section 3 rule 3: never weaken a guard. PD-23: an approval key usable only by the genuine Kexat app. PD-26: the core runs under its own system account.
- SEC 11 is the only claims list.
- Zero cost.

## Options considered

1. **No paid account; ship unnotarized; prove with free spikes whether the guards hold without a Team ID; stop and decide again if they do not (chosen).**
2. **Pay 99 USD per year now:** rejected for the first release (PD-47).
3. **Ship without a Team ID and accept weaker key confinement without testing:** weakens PD-23 silently; rejected.

## Trade-off analysis

Notarization only changes the first launch: an unnotarized app is blocked once and the owner opens it through System Settings, Privacy and Security, Open Anyway (macOS 15 removed the Control-click override; VERIFIED 2026-12-08 at https://support.apple.com/ta-in/guide/mac-help/open-a-mac-app-from-an-unknown-developer-mh40616/15.0/mac/15.0). Many open-source Mac apps ship this way. The cost is that owners are taught to override a macOS check, offset by published checksums and building from source. Key confinement and peer admission are different: they are guards, and whether they hold without a Team ID is UNVERIFIED (no primary source found on 2026-12-08). Two free spikes settle it before any work that depends on them.

## Security and operational implications

- **Distribution:** the app and installer are ad hoc signed with the hardened runtime and not notarized. The release publishes SHA-256 checksums with the reproducible-build attestations (ADR 0027) and build-from-source steps. The install steps tell the owner to use Open Anyway once, and never to turn Gatekeeper off globally.
- **Spike F1/SP-14 (key confinement without a Team ID):** with ad hoc signing, create the approval and unlock keys as the Kexat app would (Secure Enclave, Touch ID bound), then from a second ad hoc app, an unsigned binary and the Kexat CLI, all as the owner, try to find, load, sign with and decrypt with them, including from copied key blobs and under `DYLD_INSERT_LIBRARIES`. Pass: 0 uses in 20 attempts each, the genuine app succeeds, and the keys survive an app update.
- **Spike F1/SP-15 (peer admission and hardened runtime without a Team ID; Replaced by F1/SP-16 (ADR 0044), see Amendment):** the core admits only the genuine app and helper through code-signing requirements pinned without a Team ID (for example the code directory hash recorded at install from the single package, ADR 0002); a re-signed or modified copy is refused; library injection into the app is refused. Pass: 0 admissions of a non-genuine peer in 20 attempts each; the genuine peers are admitted after an update.
- **If either spike fails:** stop the dependent work packages and put a plain choice to the maintainers: pay for the account, or ship with the named guard weaker and state it in SEC 11.2. No silent fallback.
- F1/SP-1 keeps its attacks; its "Developer ID app with profile succeeds" criterion is replaced by F1/SP-14 until a paid account exists.
- Test identity rules (ADR 0036) stand: the test identity keeps its separate prefix, accounts and Mach services.

## Evidence

- Apple membership price: https://developer.apple.com/support/compare-memberships (checked 2026-12-08).
- Open Anyway on macOS 15: Apple Mac User Guide link above; MacRumors 2024-08-06 https://www.macrumors.com/2024/08/06/macos-sequoia-gatekeeper-security-change/ (checked 2026-12-08).
- Secure Enclave keys without a Team ID entitlement: no primary source found; Apple Developer Forums https://developer.apple.com/forums/thread/786223 and https://developer.apple.com/forums/thread/708749 show keys created by Team ID-signed processes only. UNVERIFIED.

## Decision

The first release uses no paid Apple Developer account. It ships ad hoc signed, hardened runtime, not notarized, with checksums and build-from-source steps. Spikes F1/SP-14 and F1/SP-15 decide whether key confinement and peer admission hold without a Team ID; if either fails, the maintainers choose between paying and a stated, weaker guard.

## Consequences and accepted compromises

- Every owner sees a macOS block on first launch and uses Open Anyway once.
- No claim of Apple notarization anywhere.
- Two new Wave 1 spikes on the critical path.

## Revisit conditions

- Either spike fails: maintainers' decision (pay or stated weaker guard), recorded as a new PD and ADR.
- Budget or a sponsor appears: join the paid program, restore Developer ID and notarization (new ADR).
- Apple changes Open Anyway or ad hoc signing behaviour.

## Amendment (2026-12-08, reading of PD-47)

A `.pkg` installer has no true ad hoc signature (UNVERIFIED). The app and helper are ad hoc signed with the hardened runtime; the installer package is unsigned. Spike F3/S1 confirms that an unsigned `.pkg` installs on macOS 15 after Open Anyway; if it does not, stop and decide again through a new ADR.

## Amendment (2026-12-09, PD-50): F1/SP-15 replaced by F1/SP-16

- **Why.** The app and the core no longer talk over XPC: ADR 0044 (PD-50) puts the core in Rust and connects the Swift app and the core over a local Unix socket with peer checks. Spike F1/SP-15, written for XPC code-signing requirements, is marked "Replaced by F1/SP-16 (ADR 0044)". Its id is not reused.
- **F1/SP-16 (socket peer admission, audit token).** The core admits only the genuine Kexat app, and the helper where it connects, over the local Unix socket by reading the peer audit token (for example `LOCAL_PEERTOKEN`) and checking the peer's code signature against the pinned code identity without a Team ID. Another process of the same user, a re-signed or modified copy, and PID reuse are refused (ADR 0044 also names descriptor passing or inheritance from a genuine peer). The exact pass criteria are in the spike list, [IMPLEMENTATION_PLAN section 2](../architecture/IMPLEMENTATION_PLAN.md), which keeps the threshold of F1/SP-15 (0 admissions of a non-genuine peer in 20 attempts each; genuine peers admitted after an update). F1/SP-16 gates the app-core channel.
- **Library injection.** F1/SP-15 also required that library injection into the app is refused. That criterion stands; the F1/SP-16 entry in the spike list tests a copy with `DYLD_INSERT_LIBRARIES` and requires that library injection is refused.
- **Failure.** If F1/SP-14 or F1/SP-16 fails, the rule above applies unchanged: stop the dependent work and decide between paying for the account and a stated, weaker guard (new PD and ADR); ADR 0044 adds that a failed F1/SP-16 needs a new ADR for the app-core channel. No silent fallback.
- **Test identity.** The test identity keeps its separate prefix, accounts and install root, with its own socket paths in place of Mach services (ADR 0036).
- **Claims.** No admission claim is made until F1/SP-16 passes (SEC 11).

## Amendment (2026-12-11): F1/SP-14 cases

This amendment changes no decision and removes no criterion. It adds one case and one recorded fact to F1/SP-14.

- **Why.** The pass criteria ask that a second ad hoc app gets 0 uses of the keys and that the keys survive an app update. An ad hoc signed build has no Team ID, and its code directory hash changes whenever the signed code changes, so an updated genuine app has a different hash. The criteria did not say what tells an updated genuine build from a second ad hoc app. What macOS uses to decide that is UNVERIFIED.
- **Added case.** A second ad hoc app that reuses the genuine app's bundle identifier joins the programs that must get 0 uses.
- **Added record.** The spike result names what lets the updated genuine build keep the keys while every other program gets 0 uses. The ADR 0009 amendment already asks for the confinement mechanism to be recorded when F1/SP-14 passes; the spike entry now carries it. Where the ADR 0009 amendment of 2026-12-08 restates the F1/SP-14 cases, the row in IMPLEMENTATION_PLAN section 2 and this amendment govern.
- **Failure.** Unchanged: stop the dependent work and put the choice to maintainers through PRD section 21. OQ-47 holds the open question of how that choice is made for each key.

## Amendment (2026-12-11): integrity at use, not only the first launch

This amendment changes no decision. It narrows how the trade-off analysis reads.

- "Notarization only changes the first launch" understates the loss. A Developer ID signature on the `.pkg` would be checked by the Installer when it opens the file, binding the publisher at the time of use (recalled Apple behaviour, UNVERIFIED in this ADR). The unsigned `.pkg` (its binaries are ad hoc signed) has no such binding: between the owner's hand check of the SHA-256 checksum and the Installer's open, a same-user process can swap the file in the owner's download folder, and the postinstall runs as root (TM T-107).
- For updates, ADR 0049 (Proposed, pending spike F3/S15) proposes that the installed core verify its own copy of the package against the signed manifest before the Installer opens it. For the first install there is no installed core: the check stays manual and the swap window is a stated limit in SEC 11.2.
- The decision and its revisit condition (a paid account restores a Developer ID signature and notarization) are unchanged.

## Amendment (2026-12-11): the courier and the browser bridge without a Team ID

- The courier (ADR 0050) and the native messaging host (ADR 0052) are ad hoc signed like every Kexat binary. The courier is checked by uid on its job channel (`getpeereid` on both sides, ADR 0050); the host is admitted as the other peers are, with its code identity pinned without a Team ID, pending F1/SP-16 (ADR 0044 amendment of 2026-12-11).
- The Chrome extension needs no Apple account and is loaded unpacked (PD-65 (b)). How Chrome derives the id of an unpacked extension, and whether another extension can claim it, is UNVERIFIED until SA/S-11 (ADR 0052 (i)).
- Passkeys go through the extension because the Apple credential provider route is UNVERIFIED without the paid programme (ADR 0052 option 6; PD-66, PD-47).

## Amendment (2026-12-12): ADR 0050 and ADR 0052 accepted

- On 2026-12-12 the maintainers accepted ADR 0050 and ADR 0052 (PRD PD-93), each keeping its pending conditions (its spikes, or design-only status, or open questions). Accepted with them, as tied to them: the amendment of 2026-12-11 "the courier and the browser bridge without a Team ID" above; nothing in it that depends on a spike is claimed until it passes. Every other amendment above keeps its own status; ADR 0049, named in the amendment "integrity at use, not only the first launch", stays Proposed.

## Amendment (2026-12-21): agent-first 0.1 scope (ADR 0059, Proposed)

ADR 0059 item 18 (PRD OQ-129) proposes that spikes F1/SP-14 and F1/SP-16 gate 0.2 only and are dropped from the M1 entry criteria for 0.1, and that no pass criterion changes. Item 2 (OQ-116) proposes that 0.1 has no Secure Enclave key, so the key confinement question of F1/SP-14 does not arise in 0.1. Whether the vault key file is out of reach of owner-account programs is decided by TM/SP-01. The original decision stays in force for 0.2, and for 0.1 too until ADR 0059 is accepted and OQ-116 and OQ-129 are ruled.
