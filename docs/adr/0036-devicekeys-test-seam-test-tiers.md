# ADR 0036: DeviceKeys test seam, separate test identity and three test tiers

## Status

Accepted 2026-12-07 (design review OPE-04). Amended 2026-12-08 (PD-46, see Amendment): tier hosts changed by ADR 0042. Amended 2026-12-08 (PD-47, see Amendment): no Team ID in the first release. Amended 2026-12-09 (PD-50, PD-54, see Amendment): Rust core tests, tier hosts, coverage and test gates. Amended 2026-12-11 (see Amendment, courier and browser in the test tiers): the courier and the browser bridge join the test identity and the tiers after their spikes. Amended 2026-12-13 (PD-96, ADR 0047, see Amendment; accepted with ADR 0047): commands set at M1. Amended 2026-12-13 (PD-99, see Amendment, spike identity): spikes use a spike identity separate from the product and test identities.

## Date

2026-12-07

## Context and problem

Most security gates need real hardware, a human fingerprint, a second Mac, sleep, logout or a reboot. Hosted macOS runners are virtual machines and should be assumed to have no Secure Enclave or Touch ID (UNVERIFIED). Without a stated seam, a team either adds a "test mode" flag to the production core that accepts software keys, which is the downgrade the core is built to refuse, or leaves key acceptance criteria manual-only. The design also pins a Team ID, role account names, Mach service names and an install path, so a development build cannot run next to a real vault, and F1 RT-5 forbids development-signed builds on a Mac that holds a production vault.

## Requirements and constraints

- PD-23 (approval is a signature from the genuine app), INV-03, F1 RT-5, ADR 0009, ADR 0033; OPE-04 (high); PRD OQ-36 (forks without a paid team).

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

- Design review concern OPE-04 and F1 red-team finding RT-5 (plain ids; open concerns in [RISK_REGISTER](../architecture/RISK_REGISTER.md)); [SYSTEM_ARCHITECTURE SA-D17](../architecture/SYSTEM_ARCHITECTURE.md); [TESTING_STRATEGY](../architecture/TESTING_STRATEGY.md).
- GitHub-hosted runner reference: https://docs.github.com/en/actions/reference/runners/github-hosted-runners (cited by OPE-04; nested virtualization unsupported).

## Decision

Put key operations behind a `DeviceKeys` protocol in the app, keep the software implementation only in a separately named test bundle under a separate test identity, keep the core identical in test and production, and test in three tiers (T1 portable, T2 CI virtual machine, T3 physical Mac with a person).

## Consequences and accepted compromises

- About a quarter of the acceptance criteria need T3 hardware and a human and cannot be proven by CI.
- The project maintains a second signing identity and its install layout.
- Contributors without a paid Apple team can run T1 fully and T2 with ad hoc signing, but not the production keychain path (OQ-36).

## Revisit conditions

- Hosted runners gain Secure Enclave access.
- A release artefact is ever found to contain the software implementation.

## Amendment (2026-12-08, PD-46 zero budget)

ADR 0042 changes where the tiers run, not what they are. T1 runs in free CI on Linux and macOS. T2 runs in a local macOS virtual machine while the repository is private, then on free GitHub-hosted macOS runners once it is public. T3 and the Phase 0 spikes that need Touch ID or the Secure Enclave run on the owner's own Mac (the project's one Mac, PD-46), in a separate macOS user account used only for testing, with the test identity and ad hoc signing, after a full Time Machine backup; there are no dedicated T3 Macs. Touch ID inside a virtual machine is UNVERIFIED and not relied on. Once a real vault exists on that Mac, T3 runs only in the separate test account, and F1 RT-5 stands (no Apple Development signing on that Mac). Cases that need a second Mac or a second macOS version on hardware (Migration Assistant, second-Mac restore) are deferred to the roadmap or a later tester. The seam, the separate identity and the no-test-mode rule are unchanged.

## Amendment (2026-12-08, PD-47 no paid Apple account)

Read with ADR 0043. The test identity rules stand: separate identifier prefix, role accounts, install root, plists and Mach services, ad hoc signing. The mention that the design pins a Team ID is void for the first release. A contributor without a paid Apple team is now in the same position as the project itself: ad hoc signing throughout, with key confinement and peer admission judged by spikes F1/SP-14 and F1/SP-15 (F1/SP-15 replaced by F1/SP-16, see the 2026-12-09 amendment).

## Amendment (2026-12-09, PD-50, PD-54)

- **Where the seam lives (PD-50, ADR 0044).** The core, the parser helper and the CLI are Rust; the Secure Enclave keys and LocalAuthentication stay in the small Swift app. The `DeviceKeys` protocol therefore stays in the Swift app, with the operations listed above, and the software implementation stays only in a separately named test bundle under the test identity. The Rust core has no key seam: as above, it only verifies P-256 signatures against pinned public keys (with the p256 crate, verify only, ADR 0045) and works with an unlock layer sealed to a public key whose private half only the app can use; it stays byte-identical in test and production. Which crate in ADR 0045 the core uses for that seal is not settled by this ADR. Rust tests of the core that need approval signatures or a sealed unlock layer produce them with software keys in test-only Rust code (dev-dependencies or a separate test crate) that no release target links. The release-pipeline check covers both: no release artefact contains the Swift software implementation or the Rust test-only signing code. There is no "trust anything" path and no test-mode flag in any release binary (AGENTS.md section 3 rule 3).
- **Tier T1 (PD-54).** Pure Rust crates (policy, check order, statement encoding, key hierarchy, backup format, log chain, helper protocol, parsers) run their tests in free CI on Linux and macOS; this replaces "pure Swift modules under `swift test`" above. The core clock stays injectable for time-based rules. The Swift app's logic that needs no Secure Enclave runs on macOS in CI. Exact commands are set at milestone M0 (AGENTS.md section 4).
- **Tier T2 (PD-54).** A local macOS virtual machine while the repository is private, then free GitHub-hosted macOS runners once it is public (ADR 0042). The T2 cases above stay, with "XPC admission" read as socket peer admission over the local Unix socket of ADR 0044 (spike F1/SP-16).
- **Tier T3 (PD-54).** The owner's own Mac, in a separate macOS user account used only for testing, with the test identity and ad hoc signing and a person present, per release candidate (ADR 0042). Touch ID inside a virtual machine is UNVERIFIED and not relied on.
- **Coverage (PD-54).** Coverage of at least 95% for decision logic and at least 85% elsewhere. There are no silent exceptions: any excluded line or file is listed with a written reason that reviewers see.
- **Test-first list (PD-54).** Keys and their wraps, approvals and Touch ID binding, every guard of AGENTS.md section 3 rule 3, backup and recovery, parsers of hostile input, cryptography, and install and update code are written test-first. The list has a catch-all: if it is unclear whether a change belongs on it, it does.
- **Other gates (PD-54).** Fuzzing of every parser with cargo-fuzz, with a 24-hour zero-crash gate run overnight (F2/S-1); secret-leak and plaintext-spill scans; known-answer tests for every cryptographic composition against independent implementations (ADR 0033, ADR 0045); a reproducible-build check (TM/SP-23, ADR 0027).
- **Lifecycle (PD-54).** While a change is being developed, the fast build check and targeted tests run; the owner of the change confirms with a smoke test that it works; then the full tests, coverage and gates run before merge. Delicate changes (security-sensitive, data-loss risk, hard to reverse) stay test-first throughout.
- **Stated gaps (PD-54).** There is no real power-cut test and no restore test across different hardware. Crash and restore cases that can run on one Mac are in [TESTING_STRATEGY](../architecture/TESTING_STRATEGY.md). Neither is claimed.
- **Peer admission spike.** F1/SP-15 is replaced by F1/SP-16 (ADR 0044, ADR 0043 amendment); the PD-47 amendment above reads with F1/SP-14 and F1/SP-16. The test identity rules stand, with the identity's own socket paths in place of Mach services.

## Amendment (2026-12-11): courier and browser in the test tiers

- **Courier (ADR 0050).** The `http_request` case against a local TLS server runs through the courier, one fresh process per request; the courier cases that SA/S-10 records become T2 regressions when it passes.
- **Browser (ADR 0052).** T3 gains Chrome with the unpacked extension and the bridge, and the cases that SA/S-11 records, when it passes.
- **Test identity.** The courier and the native messaging host get test-identity counterparts (identifier prefix, role account, socket paths) like the other components. No test mode exists in any release binary (unchanged).

## Amendment (2026-12-13, PD-96, ADR 0047; accepted with ADR 0047)

- **When commands are set.** "Exact commands are set at milestone M0" in the amendment of 2026-12-09 reads as set at milestone M1, which builds the Cargo workspace and production CI; M0 holds the Phase 0 spikes, ADR 0047 and the project harness (ADR 0047 item 10). The tiers, their hosts and the coverage floors are unchanged; T2 moves to free GitHub-hosted macOS runners once the repository is public, which PD-96 brings before M1.

## Amendment (2026-12-13, PD-99): spike identity

This amendment records the maintainers' ruling PD-99 of 2026-12-13. The seam, the test identity, the tiers and the no-test-mode rule are unchanged.

- **A third identity.** Phase 0 spikes run under a spike identity, separate from the product identity and from the test identity above. Spikes never use the test identity, and test installs never use the spike identity. For spikes, "with the test identity" in the amendment of 2026-12-08 reads as the spike identity; for T3 it stands.
- **Values.**

  | Part | Spike value |
  |---|---|
  | Reverse-DNS prefix | `invalid.kexat.spike` |
  | Role accounts | `_kxspike`, `_kxspike-parse`, `_kxspike-courier`, with UIDs in the role-account range 450 to 499 of ADR 0001 and SA 3.1, chosen at install and recorded in the spike report |
  | Install root | `/Library/Application Support/KexatSpike/`, present only in a guest (PD-98, ADR 0042 amendment of 2026-12-13) |
  | Socket paths, keychain identifier, package receipt identifier | Not fixed by this amendment (PRD OQ-103) |

- **Separation.** The spike prefix never equals, and is never a prefix of, the product identity or the test identity. The role-account names do not start with `_kexat`, so no match on a product account name reaches them. Every spike is ad hoc signed under the spike identity (PD-47).
- **Where spikes run.** For spikes, the line of the amendment of 2026-12-08 on T3 and the Phase 0 spikes that need Touch ID or the Secure Enclave reads with the ADR 0042 amendment of 2026-12-13: no backup first, rows that need root or system-wide state only in a disposable guest, the test account a Standard account. T3 is unchanged.
- **Evidence.** Maintainers' ruling PD-99 (2026-12-13). RFC 6761 section 6.4 reserves `.invalid`: such names never resolve and are never registered; checked 2026-12-13 at https://www.rfc-editor.org/rfc/rfc6761.txt (VERIFIED). A bundle identifier may hold only ASCII letters, digits, hyphens and periods; checked 2026-12-13 at https://developer.apple.com/tutorials/data/documentation/bundleresources/information-property-list/cfbundleidentifier.json (VERIFIED). Whether macOS treats any identifier that starts with `invalid.` in a special way is UNVERIFIED; no source found says it does. The longest role-account short name macOS allows is UNVERIFIED; the names above have 16 characters or fewer.
