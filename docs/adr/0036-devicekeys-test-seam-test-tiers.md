# ADR 0036: DeviceKeys test seam, separate test identity and three test tiers

## Status

Accepted (CTO ruling on design review, 2026-12-07; OPE-04). Amended 2026-12-08 (PD-46, see Amendment): tier hosts changed by ADR 0042. Amended 2026-12-08 (PD-47, see Amendment): no Team ID in the first release.

## Date

2026-12-07

## Context and problem

Most security gates need real hardware, a human fingerprint, a second Mac, sleep, logout or a reboot. Hosted macOS runners are virtual machines and should be assumed to have no Secure Enclave or Touch ID (UNVERIFIED). Without a stated seam, a team either adds a "test mode" flag to the production core that accepts software keys, which is the downgrade the core is built to refuse, or leaves key acceptance criteria manual-only. The design also pins a Team ID, role account names, Mach service names and an install path, so a development build cannot run next to a real vault, and F1 RT-5 forbids development-signed builds on a Mac that holds a production vault.

## Requirements and constraints

- PD-23 (approval is a signature from the genuine app), INV-03, F1 RT-5, ADR 0009, ADR 0033; OPE-04 (high); E-6 (forks without a paid team).

## Options considered

1. **A `DeviceKeys` protocol in the app with a software implementation only in a separate test bundle under a separate test identity; the core binary is identical in test and production (chosen).**
2. **A test-mode flag in the core:** a compiled-in path to trust software keys; rejected outright.
3. **Manual-only testing of every key path:** too slow and leaves regressions undetected between releases.

## Trade-off analysis

The core only verifies P-256 signatures against pinned public keys and an unlock layer sealed to a public key. It never needs to know whether the private key lives in a Secure Enclave, so the seam belongs in the app, not the core. A separate identity (different identifier, role accounts, install root, plists and signing) lets a test install sit beside a production install without sharing a Mach service, and the production peer requirement cannot match it.

## Security and operational implications

- All Secure Enclave and LocalAuthentication calls in the app go through one small `DeviceKeys` protocol: create keys, return public keys, decrypt the outer slot layer, sign statement bytes, report biometry state and the domain-state hash, delete keys.
- The release app links only the Secure Enclave implementation. The software implementation exists only in a separately named test bundle, signed under the test identity, and is never compiled into a release target. Release-pipeline check: no release artefact contains the software implementation.
- The core binary is byte-identical in test and production; only the enrolled public keys differ. There is no "trust anything" path.
- **Tier T1:** pure Swift modules (policy, check order, statement encoding, key hierarchy, backup format, log chain, helper protocol, parsers) under `swift test` on any Mac and on Linux; fuzzing and the zero-crash gate run here. The core clock is injectable for time-based rules.
- **Tier T2:** macOS CI virtual machine with the test identity: installer, accounts, launchd, XPC admission, sockets, ssh-agent against a local `sshd`, `http_request` against a local TLS server, backup courier, update, uninstall (ADR 0034) and version skew.
- **Tier T3:** dedicated physical Macs with Touch ID and a person: Secure Enclave, `biometryCurrentSet`, sleep, logout, Migration Assistant, second-Mac restore, browser matrix. Run per release candidate with a checklist.
- Each spike that passes becomes a permanent T2 or T3 regression case with an owner.

## Evidence

- [Operability review OPE-04](../architecture/review/operability.md); [SYSTEM_ARCHITECTURE SA-D17](../architecture/SYSTEM_ARCHITECTURE.md); [F1 RT-5](../architecture/decisions/F1-key-custody-unlock-approval.md); [CTO_WORKLOG, rulings on design review](../CTO_WORKLOG.md).
- GitHub-hosted runner reference: https://docs.github.com/en/actions/reference/runners/github-hosted-runners (cited by OPE-04; nested virtualization unsupported).

## Decision

Put key operations behind a `DeviceKeys` protocol in the app, keep the software implementation only in a separately named test bundle under a separate test identity, keep the core identical in test and production, and test in three tiers (T1 portable, T2 CI virtual machine, T3 physical Mac with a person).

## Consequences and accepted compromises

- About a quarter of the acceptance criteria need T3 hardware and a human and cannot be proven by CI.
- The project maintains a second signing identity and its install layout.
- Contributors without a paid Apple team can run T1 fully and T2 with ad hoc signing, but not the production keychain path (E-6, OQ-36).

## Revisit conditions

- Hosted runners gain Secure Enclave access.
- A release artefact is ever found to contain the software implementation.

## Amendment (2026-12-08, PD-46 zero budget)

ADR 0042 changes where the tiers run, not what they are. T1 runs in free CI on Linux and macOS. T2 runs in a local macOS virtual machine while the repository is private, then on free GitHub-hosted macOS runners once it is public. T3 and the Phase 0 spikes that need Touch ID or the Secure Enclave run on the founder's own Mac, in a separate macOS user account used only for testing, with the test identity and ad hoc signing, after a full Time Machine backup; there are no dedicated T3 Macs. Touch ID inside a virtual machine is UNVERIFIED and not relied on. Once a real vault exists on that Mac, T3 runs only in the separate test account, and F1 RT-5 stands (no Apple Development signing on that Mac). Cases that need a second Mac or a second macOS version on hardware (Migration Assistant, second-Mac restore) are deferred to the roadmap or a later tester. The seam, the separate identity and the no-test-mode rule are unchanged.

## Amendment (2026-12-08, PD-47 no paid Apple account)

Read with ADR 0043. The test identity rules stand: separate identifier prefix, role accounts, install root, plists and Mach services, ad hoc signing. The mention that the design pins a Team ID is void for the first release. A contributor without a paid Apple team is now in the same position as the project itself: ad hoc signing throughout, with key confinement and peer admission judged by spikes F1/SP-14 and F1/SP-15.
