# ADR 0042: Zero-budget verification and review: one Mac, free CI, no paid external review in the first release

## Status

Accepted 2026-12-08 (PRD PD-46). Amended 2026-12-09 (PD-50, PD-51, PD-54, see Amendment): Rust tiers and tests. Amended 2026-12-11 (see Amendment; its content is Proposed): blocking finding defined, reviewer independence, composition specs with a second implementation. Amended 2026-12-13 (PD-96, ADR 0047, see Amendment; its content is Proposed): commands set at M1; repository public before M1. Supersedes the external review gate of ADR 0033 (the no-custom-cryptography rule of ADR 0033 stands). Amends PD-42 and PD-43.

## Date

2026-12-08

## Context and problem

The design assumed dedicated test Macs for spikes (PD-42) and two paid outside reviewers: an independent cryptographer before build (ADR 0033) and a security assessor before release (PD-43). On 2026-12-08 the maintainers stated the project has no budget: no spare Mac (cannot buy or borrow one) and no money for outside reviewers. The project is open source (AGPL-3.0) and self-hosted, and the aim is to have it working first. Without a change, the M1 entry gate and the release gate can never be met.

## Requirements and constraints

- AGENTS.md section 3 rule 1 (no custom cryptography) and rule 3 (never weaken a guard) stand.
- F1 RT-5: never sign a test build with an Apple Development identity on a Mac that holds a production vault.
- ADR 0036: three test tiers (T1 pure logic, T2 installer and system, T3 Touch ID and Secure Enclave with a person present).
- SEC 11 is the only claims list; no claim may rest on a review that does not happen.
- Zero cost.

## Options considered

1. **One Mac plus free CI, no paid review, honest labels (chosen).**
2. **Keep the paid gates:** cannot be met with no budget, so nothing ships.
3. **Paid cloud Macs (for example Instabox paid macOS CI):** costs money, gives only throwaway CI jobs, and has no Touch ID, so it does not cover T3. Checked 2026-12-08 at https://instabox.sh/docs (free tier is Linux only).
4. **Skip T3 and review entirely:** leaves the core approval path untested; rejected.

## Trade-off analysis

Touch ID needs a physical finger on a real sensor, so T3 can only run on the owner's own Mac (the project's one Mac, PD-46). Running it in a separate macOS user account with the test identity and ad hoc signing keeps it away from the owner's own files, and a full backup first limits the damage of a mistake. T1 and T2 need no Touch ID, so free virtual machines and free CI cover them. An internal review is weaker than an independent cryptographer; this is the main accepted compromise. It is bounded by keeping the cryptographic compositions few (PD-45 removed slot L), by checking every composition against published test vectors from independent implementations, and by stating plainly that the project is not independently audited.

## Security and operational implications

- **T1 (pure logic):** `swift test` on Linux and macOS in free CI.
- **T2 (installer, launchd, XPC, update):** a local macOS virtual machine on the owner's own Mac (Apple's Virtualization framework through a free tool) while the repository is private; GitHub-hosted standard macOS runners once the code is public (free and unlimited for public repositories, VERIFIED 2026-12-08 at https://docs.github.com/en/actions/reference/runners/github-hosted-runners).
- **T3 and Phase 0 spikes that need Touch ID or the Secure Enclave:** the owner's own Mac, in a separate macOS user account used only for testing, with the spike or test identity and ad hoc signing, after a full Time Machine backup. Touch ID inside a macOS virtual machine is UNVERIFIED and not relied on.
- **Once a real vault exists on that Mac:** T3 runs only in the separate test account with the ad hoc test identity; F1 RT-5 stands (no Apple Development signing on that Mac).
- **Real data order:** generated throwaway secrets until the tests pass, then a few low-value real secrets, then important ones.
- **Cryptography review:** every composition in SEC 5.7 is documented with test vectors, checked against independent implementations, and given a recorded internal adversarial review before build. A blocking internal finding blocks build and release as before.
- **Release:** no paid security assessment. The README and SEC 11.2 state that the project is not independently audited and comes with no warranty (AGPL-3.0 sections 15 and 16). Claims that were waiting on an external review stay at their broad wording (for example PD-34 (c)).
- **Roadmap, after the first release works:** apply to free audit programs for open-source projects (for example OSTIF, Open Technology Fund Red Team Lab; eligibility UNVERIFIED) and publish the design for public review.

## Evidence

- Maintainers' statement of the budget, 2026-12-08 (PRD PD-46).
- GitHub-hosted runners: https://docs.github.com/en/actions/reference/runners/github-hosted-runners (checked 2026-12-08).
- Instabox: https://instabox.sh/docs and https://instabox.sh/llms-full.txt (checked 2026-12-08).
- Apple Virtualization: https://developer.apple.com/documentation/virtualization/virtualize-macos-on-a-mac (Touch ID in a guest not documented; UNVERIFIED).

## Decision

The first release is verified with one Mac and free tooling, and ships without a paid external review. Spikes and T3 tests run on the owner's own Mac in a separate test account with the test identity, after a full backup, with throwaway secrets first. ADR 0033's no-custom-cryptography rule stands; its external review gate is replaced by test vectors, an internal adversarial review and an honest "not independently audited" statement.

## Consequences and accepted compromises

- No independent cryptographer checks the compositions before build or release.
- The owner's daily Mac carries spike risk; the separate account and the backup limit it.
- T2 coverage on a private repository depends on a local virtual machine the owner runs.
- Users are told plainly that the project is unaudited and carries no warranty.

## Revisit conditions

- Budget, a sponsor or a free audit program becomes available: restore an external review (new ADR).
- A spike damages the owner's account or data: stop spikes on that Mac and escalate.
- The project gains users who hold high-value secrets in it: raise an external review to a release gate again.

## Amendment (2026-12-09, PD-50, PD-51, PD-54)

- **T1 in Rust (PD-50).** The core, the parser helper and the CLI are Rust (ADR 0044), so T1 is the Rust crates' tests on Linux and macOS in free CI, in place of `swift test`; the Swift app's logic that needs no Secure Enclave is tested on macOS. Exact commands are set at milestone M0.
- **T2 (PD-50).** "XPC" in the T2 line reads as the local Unix socket and its peer admission (ADR 0044, spike F1/SP-16). The hosts are unchanged.
- **Cryptography review (PD-51).** The compositions are now built on the Rust set of ADR 0045. Their test vectors are checked against independent implementations with that set, and the internal adversarial review covers the library choice as well as the compositions. A blocking internal finding still blocks build and release, and the project still states that it is not independently audited.
- **Tiers, coverage and gates (PD-54).** Coverage targets, the test-first list, fuzzing with cargo-fuzz, secret-leak scans, known-answer tests, reproducible builds, the smoke-confirm-then-harden lifecycle and the stated gaps (no real power-cut test, no restore test across different hardware) are set out in the ADR 0036 amendment.

## Amendment (2026-12-11): rules for the internal cryptography review

The content of this amendment is **Proposed** (2026-12-11) and waits for maintainers to accept it; the Decision above and the earlier amendment stand until then. It adds rules to the review gate and removes none. The accepted compromise is unchanged: no independent cryptographer reviews the compositions before build or release (RISK_REGISTER R-53 stays Accepted).

- **The gap.** The text above says each composition is checked against independent implementations. Independent oracles exist only for primitives and published formats: HKDF, age, Crockford base32 and deterministic CBOR (TESTING_STRATEGY DF-03 to DF-07), and the published known-answer vectors of the other primitives (TESTING_STRATEGY 6.10, UNVERIFIED until fetched and pinned at M0). Kexat's own compositions have none, so their vectors, produced and re-run by Kexat's own code, prove stability, not correctness: a wrong label, a missing AAD field or an ambiguous MAC input would pass every listed check. The gate also did not say what a blocking finding is or who may review.
- **Blocking finding.** At least the following are blocking, and the reviewer may mark any other finding blocking: a finding that shows, or plausibly could lead to, recovery of a key or of plaintext; a forgery (of an approval, a MAC, a tag, a marker or a wrapped value); a bypass of any guard (AGENTS.md section 3 rule 3); or reuse of a nonce or a key where the construction forbids it. A blocking finding closes only by a design change or a test that shows it cannot happen, each recorded in the cryptography review record, never by a note from the author.
- **Reviewer independence.** The reviewer is not the author of the text or code under review. For work written by an AI agent, the review is done in a different model session that shares no context with the authoring session, and a maintainer signs off the recorded result.
- **Composition specs and a second implementation.** Each of Kexat's own compositions has a written specification of its exact byte layout (inputs, order, lengths, labels, AAD, nonce rule): the slot D wrap with its epoch rotation, the K_val wrap, the anchor MAC input, the value record AAD and the approval statement, and also the manifest MAC, the name tags and the supersession markers. For each, test vectors are produced by a second implementation written only from that specification, independently of the product code, kept in the repository and used only in tests (no new runtime dependency; it uses the primitives of ADR 0045 or the published reference implementations already used in tests). The product code must match those vectors byte for byte (TESTING_STRATEGY DF-08). Until a composition has its second implementation, its vectors are described as self-consistency checks only.
- **Wording.** "Checked against independent implementations" in this ADR, SEC 5.7, TESTING_STRATEGY RG-07 and RISK_REGISTER R-53 means the primitive and format vectors for primitives and formats, and the second implementation for Kexat's own compositions; no text may say more.

## Amendment (2026-12-13, PD-96, ADR 0047; Proposed with ADR 0047)

- **When commands are set.** "Exact commands are set at milestone M0" in the amendment of 2026-12-09 reads as set at milestone M1, which builds the Cargo workspace and production CI; M0 holds the Phase 0 spikes, ADR 0047 and the project harness (ADR 0047 item 10).
- **Repository public before M1 (PD-96).** The repository, and with it the design, is public from M0, so the "while the repository is private" period for T2 ends before M1. Inviting public review of the design stays a roadmap item after the first release works, as above. The review rules of this ADR and its amendments are unchanged, and the project still states that it is not independently audited.
