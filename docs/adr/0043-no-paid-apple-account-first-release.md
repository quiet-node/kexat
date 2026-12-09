# ADR 0043: No paid Apple Developer account in the first release: unnotarized distribution and free-signing gate spikes

## Status

Accepted 2026-12-08 (founder decision, PRD PD-47; CTO recommendation). Pending spikes F1/SP-14 and F1/SP-15. Amends PD-24 and every design text that assumes a Developer ID certificate, notarization or a Team ID.

## Date

2026-12-08

## Context and problem

The design assumed the paid Apple Developer Program (99 USD per membership year, VERIFIED 2026-12-08 at https://developer.apple.com/support/compare-memberships) for three things: Developer ID signing and notarization of the app and installer (PD-24, ADR 0027), Secure Enclave and data protection keychain keys confined to the genuine app through a Team ID access group (PD-23, ADR 0009, spike F1/SP-1), and peer admission by code-signing requirement naming the Team ID (ADR 0006, ADR 0007). On 2026-12-08 the founder decided not to pay for the first release (zero budget, PD-46).

## Requirements and constraints

- AGENTS.md section 3 rule 3: never weaken a guard. PD-23: an approval key usable only by the genuine vault app. PD-26: the core runs under its own system account.
- SEC 11 is the only claims list.
- Zero cost.

## Options considered

1. **No paid account; ship unnotarized; prove with free spikes whether the guards hold without a Team ID; stop and ask the founder if they do not (chosen).**
2. **Pay 99 USD per year now:** rejected by the founder for the first release.
3. **Ship without a Team ID and accept weaker key confinement without testing:** weakens PD-23 silently; rejected.

## Trade-off analysis

Notarization only changes the first launch: an unnotarized app is blocked once and the owner opens it through System Settings, Privacy and Security, Open Anyway (macOS 15 removed the Control-click override; VERIFIED 2026-12-08 at https://support.apple.com/ta-in/guide/mac-help/open-a-mac-app-from-an-unknown-developer-mh40616/15.0/mac/15.0). Many open-source Mac apps ship this way. The cost is that owners are taught to override a macOS check, offset by published checksums and building from source. Key confinement and peer admission are different: they are guards, and whether they hold without a Team ID is UNVERIFIED (no primary source found on 2026-12-08). Two free spikes settle it before any work that depends on them.

## Security and operational implications

- **Distribution:** the app and installer are ad hoc signed with the hardened runtime and not notarized. The release publishes SHA-256 checksums with the reproducible-build attestations (ADR 0027) and build-from-source steps. The install steps tell the owner to use Open Anyway once, and never to turn Gatekeeper off globally.
- **Spike F1/SP-14 (key confinement without a Team ID):** with ad hoc signing, create the approval and unlock keys as the vault app would (Secure Enclave, Touch ID bound), then from a second ad hoc app, an unsigned binary and the vault CLI, all as the owner, try to find, load, sign with and decrypt with them, including from copied key blobs and under `DYLD_INSERT_LIBRARIES`. Pass: 0 uses in 20 attempts each, the genuine app succeeds, and the keys survive an app update.
- **Spike F1/SP-15 (peer admission and hardened runtime without a Team ID):** the core admits only the genuine app and helper through code-signing requirements pinned without a Team ID (for example the code directory hash recorded at install from the single package, ADR 0002); a re-signed or modified copy is refused; library injection into the app is refused. Pass: 0 admissions of a non-genuine peer in 20 attempts each; the genuine peers are admitted after an update.
- **If either spike fails:** stop the dependent work packages and bring the founder a plain choice: pay for the account, or ship with the named guard weaker and state it in SEC 11.2. No silent fallback.
- F1/SP-1 keeps its attacks; its "Developer ID app with profile succeeds" criterion is replaced by F1/SP-14 until a paid account exists.
- Test identity rules (ADR 0036) stand: the test identity keeps its separate prefix, accounts and Mach services.

## Evidence

- Apple membership price: https://developer.apple.com/support/compare-memberships (checked 2026-12-08).
- Open Anyway on macOS 15: Apple Mac User Guide link above; MacRumors 2024-08-06 https://www.macrumors.com/2024/08/06/macos-sequoia-gatekeeper-security-change/ (checked 2026-12-08).
- Secure Enclave keys without a Team ID entitlement: no primary source found; Apple Developer Forums https://developer.apple.com/forums/thread/786223 and https://developer.apple.com/forums/thread/708749 show keys created by Team ID-signed processes only. UNVERIFIED.

## Decision

The first release uses no paid Apple Developer account. It ships ad hoc signed, hardened runtime, not notarized, with checksums and build-from-source steps. Spikes F1/SP-14 and F1/SP-15 decide whether key confinement and peer admission hold without a Team ID; if either fails, the founder chooses between paying and a stated, weaker guard.

## Consequences and accepted compromises

- Every owner sees a macOS block on first launch and uses Open Anyway once.
- No claim of Apple notarization anywhere.
- Two new Wave 1 spikes on the critical path.

## Revisit conditions

- Either spike fails: founder decision (pay or stated weaker guard), recorded as a new PD and ADR.
- Budget or a sponsor appears: join the paid program, restore Developer ID and notarization (new ADR).
- Apple changes Open Anyway or ad hoc signing behaviour.

## Amendment (2026-12-08, CTO reading)

A `.pkg` installer has no true ad hoc signature (UNVERIFIED). The app and helper are ad hoc signed with the hardened runtime; the installer package is unsigned. Spike F3/S1 confirms that an unsigned `.pkg` installs on macOS 15 after Open Anyway; if it does not, stop and escalate.
