# ADR 0042: Zero-budget verification and review: one Mac, free CI, no paid external review in the first release

## Status

Accepted 2026-12-08 (PRD PD-46). Amended 2026-12-09 (PD-50, PD-51, PD-54, see Amendment): Rust tiers and tests. Amended 2026-12-11 (see Amendment; its content is Proposed): blocking finding defined, reviewer independence, composition specs with a second implementation. Amended 2026-12-13 (PD-96, ADR 0047, see Amendment; accepted with ADR 0047): commands set at M1; repository public before M1. Amended 2026-12-13 (PD-98, PD-99, see Amendment, spikes with no backup): for spikes only, no backup first; rows that need root or system-wide state run only in a disposable local macOS guest; the test account is a Standard account; spikes use the spike identity. Amended 2026-12-22 (PD-112, see Amendment, sign-off of the recorded result): the CTO session signs off a cryptography review record that lists no open blocking finding. Amended 2026-12-22 (PD-113, see Amendment, sign-off of cryptography the CTO session wrote): the maintainers also sign off the recorded result when the CTO session wrote any part of the change. Amended 2026-12-23 (see Amendment, "rules for the internal cryptography review" accepted): the amendment of 2026-12-11 is accepted (PRD PD-124); where the earlier entry calls its content Proposed, read: accepted (PRD PD-124). Amended 2026-12-24 (PD-129, see Amendment, sign-off of a change that carries rulings of the CTO session): the CTO session also signs off a record that lists no open blocking finding when the change carries its rulings but no text that it wrote or committed. Amended 2026-12-24 (PD-130, PD-133 and PD-134, see Amendment, one Mac: untested hardware, test programs and guest timing): a 0.1 candidate may ship with a published list of hardware checks that could not be done; test programs are removed from the owner's Mac after each spike; a guest value never meets a timing criterion. Amended 2026-12-24 (PD-140, see Amendment, one trial on GitHub-hosted macOS runners): for one trial only, a GitHub-hosted runner of a public repository counts as a disposable machine, and the ban on `sudo` for agents covers the owner's Mac and not that hosted machine; nothing else about where spikes run changes. Amended 2026-12-24 (PD-141, see Amendment, sign-off recorded in plain words): the maintainers' own sign-off of a cryptography record is recorded on the pull request in plain words by the CTO session or a maintainer and never with the chat text itself; what it must name stays as it was. Amended 2026-12-25 (PD-152, see Amendment, tests of spike code): tests of the scripts and crates under `experiments/` may run on standard GitHub-hosted runners and on the project's Linux development server when every condition of that amendment holds, and never count as a spike result. Supersedes the external review gate of ADR 0033 (the no-custom-cryptography rule of ADR 0033 stands). Amends PD-42 and PD-43.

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

## Amendment (2026-12-13, PD-96, ADR 0047; accepted with ADR 0047)

- **When commands are set.** "Exact commands are set at milestone M0" in the amendment of 2026-12-09 reads as set at milestone M1, which builds the Cargo workspace and production CI; M0 holds the Phase 0 spikes, ADR 0047 and the project harness (ADR 0047 item 10).
- **Repository public before M1 (PD-96).** The repository, and with it the design, is public from M0, so the "while the repository is private" period for T2 ends before M1. Inviting public review of the design stays a roadmap item after the first release works, as above. The review rules of this ADR and its amendments are unchanged, and the project still states that it is not independently audited.

## Amendment (2026-12-13, PD-98, PD-99): spikes with no backup

This amendment records the maintainers' rulings PD-98 and PD-99 of 2026-12-13. It applies to the Phase 0 spikes only. T1, T2 and T3 are unchanged, and so are the T3 lines above, the backup before T3 included; whether that backup can be taken, with no backup drive, is open as PRD OQ-108.

- **No backup before a spike.** The project has no backup drive and no budget for one (PD-46). For spikes, "after a full Time Machine backup" in the line on T3 and spikes above and "after a full backup" in the Decision no longer apply.
- **Where a spike runs.** A spike row that needs root, an installer, a role account, a LaunchDaemon, a system-wide file, a packet-filter change or any other state outside the test account's home runs only inside a disposable local macOS guest, and never on the host. Only rows that need Touch ID or the Secure Enclave and need no root run on the host, in the separate test account. A row that needs both runs only after maintainers rule on that row through PRD section 21 (PRD OQ-106).
- **The guest.** UTM (free, open source) with Apple's Virtualization framework; guest images created fresh and deleted after use; at most two guest installations at any time. Touch ID and the Secure Enclave in a guest, the SIP state of a guest, the validity of a timing measured in a guest (PRD OQ-107), how the macOS licence counts instances, and UTM's use of the Virtualization framework stay UNVERIFIED, each with what resolves it as PD-98 (b) lists it.
- **The test account.** A Standard account, not an administrator. No spike uses `sudo` on the host. The guest tool is installed for, and guests are created, run and deleted only from, the host's separate test account; nothing of a spike runs in the owner's daily account. Any administrator step is performed by the owner in person; no agent uses `sudo` or enters an administrator password.
- **Identity.** Spikes use the spike identity of PD-99 (ADR 0036 amendment of 2026-12-13). For spikes, "the spike or test identity" and "with the test identity" above read as the spike identity.
- **Consequences.** For spikes, "the separate account and the backup limit it" reads: with no backup, a defect in a host spike can harm the test account's data and, in the worst case, the host; the Standard account, no root on the host, generated throwaway secrets and the cleanup procedure in `spikes/CLEANUP.md` limit it, and system-wide changes stay inside a guest (RISK_REGISTER R-54). A result obtained in a guest may not hold on the host where one of the UNVERIFIED facts above matters (RISK_REGISTER R-97).
- **Revisit.** Unchanged: if a spike damages the owner's account or data, spikes on that Mac stop and the matter is escalated.
- **Evidence.** Maintainers' rulings PD-98 and PD-99 (2026-12-13). The macOS 27 licence, section 2B(iii), allows up to two additional copies or instances of macOS in virtual machines on each Mac that already runs it, for development and testing; checked 2026-12-13 at https://www.apple.com/legal/sla/docs/macOS27.pdf (VERIFIED for that wording; whether it counts installed or running guests is UNVERIFIED). UTM is licensed Apache-2.0; checked 2026-12-13 at https://raw.githubusercontent.com/utmapp/UTM/main/LICENSE (VERIFIED).

## Amendment (2026-12-22, PD-112): sign-off of the recorded result

Accepted 2026-12-22 by the maintainers with the ADR 0047 amendment "engineering records approved by the CTO session"; it takes effect with that amendment. Everything above stays as written and is read with this amendment.

- **Reviewer independence (amendment of 2026-12-11).** "A maintainer signs off the recorded result" reads: the CTO session signs off a record that lists no open blocking finding, and the maintainers sign off a record that lists one. Every other text that names maintainer sign-off of a cryptography review, TESTING_STRATEGY RG-07 included, is read the same way.
- **Unchanged.** The rest of the amendment of 2026-12-11 stays Proposed. The reviewer is still not the author, a session that wrote any part of a change never writes or posts its cryptography decision, and a blocking finding still blocks build and release.
- **Consequence.** The CTO session is an agent session, so its sign-off is not a human review, and the project is not independently audited (SEC 11.2).
- **Evidence.** The owner's decision in chat on 2026-12-22 (PRD PD-112). UNVERIFIED in the repository, since the chat is not in it; the maintainers' approval of the pull request that adds this amendment confirms it.

## Amendment (2026-12-22): sign-off of cryptography the CTO session wrote

Accepted by the maintainers with the ADR 0047 amendment "sign-off of cryptography the CTO session wrote"; it takes effect with that amendment. Everything above stays as written and is read with this amendment.

- **Who signs off.** The CTO session signs off a record that lists no open blocking finding on a change of which it wrote no part. The maintainers sign off a record that lists an open blocking finding, and every record on a change of which the CTO session wrote any part. Every other text that names the sign-off of a cryptography review, TESTING_STRATEGY RG-07 included, is read the same way.
- **Unchanged.** A session that wrote any part of a change never writes or posts its cryptography decision, and a blocking finding still blocks build and release.
- **Evidence.** The cryptography review record on pull request #137, non-blocking finding 1.

## Amendment (2026-12-23): "rules for the internal cryptography review" accepted

- The maintainers accept the amendment of 2026-12-11 "rules for the internal cryptography review" above (PRD PD-124, answering PRD OQ-52). The acceptance takes effect with the maintainers' approval of the pull request that adds this section. Where that amendment, or a later amendment of this ADR (such as the amendment of 2026-12-22 on the sign-off of the recorded result), calls its content Proposed, read: accepted on the date of that approval. Its text is unchanged.
- The acceptance adds rules to the review gate and removes none. The accepted compromise is unchanged: no independent cryptographer reviews the compositions before build or release (RISK_REGISTER R-53 stays Accepted), and no text may say more than the "Wording" item of that amendment allows.
- Who starts the review session, who posts its record, who signs off the recorded result and when a pull request merges stay as `AGENTS.md` sections 8 and 10 and the amendments of 2026-12-22 above set them (ADR 0047 as amended, PRD PD-104, PD-106, PD-112, PD-113); this acceptance changes none of that.

## Amendment (2026-12-24, PD-129): sign-off of a change that carries rulings of the CTO session

Accepted by the maintainers (PRD PD-129) with the ADR 0047 amendment "approval of a decision, not of a commit"; it takes effect with that amendment. Everything above stays as written and is read with this amendment.

- **Who signs off.** The CTO session signs off a record that lists no open blocking finding also when the change carries rulings that the CTO session gave. It does not sign off a change whose text it wrote or committed itself, in whole or in part: that stays with the maintainers. In the amendment "sign-off of cryptography the CTO session wrote", "wrote any part" is read that way.
- **Unchanged.** The maintainers' own sign-off of a cryptography record stays as it was: they give it on that record, after it exists and for the head commit that merges, and it is quoted on the pull request before the merge with that head commit and the record it covers. A decision given earlier on the substance does not stand in for it, and a new record needs a new sign-off. The maintainers sign off a record that lists an open blocking finding, a session that wrote any part of a change never writes or posts its cryptography decision, and a blocking finding still blocks build and release.
- **Evidence.** The owner's decision in chat on 2026-12-24 (PRD PD-129). UNVERIFIED in the repository, since the chat is not in it.

## Amendment (2026-12-24, PD-130, PD-133 and PD-134): one Mac: untested hardware, test programs and guest timing

Accepted by the maintainers (PRD PD-130, PD-133 and PD-134); it takes effect with the merge of the pull request that adds it. Everything above stays as written and is read with this amendment. The rows hold the full wording.

- **Hardware checks that one Mac cannot do.** A 0.1 release candidate may ship with a cell of the closed list of PRD PD-130 (b) unmet, under the conditions of PD-130 (a): the cell is recorded "not met: hardware", never as passed or waived, and the release notes name it. No gate becomes waivable.
- **Test programs.** Test software installed on the owner's Mac for a spike is removed, together with its data, when the result of that spike is recorded (PRD PD-133). Memory dumps that a spike makes stay inside the disposable guest and are deleted with it, as PRD PD-133 sets out. The rest of PRD OQ-105 stays open.
- **Timing measured in a guest.** Where the amendment on spikes with no backup calls the validity of a timing measured in a guest unverified, read with PRD PD-134: a guest value is recorded for trend only and never meets a timing criterion, and the timing part of a row waits for the owner's Mac. PRD OQ-107 stays open for the rows and bounds that PRD PD-134 (f) names.
- **Unchanged.** Zero budget, one Mac, where spikes run (PRD PD-98), and the internal cryptography review.

**Evidence.** The owner's decision in chat on 2026-12-24 (PRD PD-130, PD-133 and PD-134). UNVERIFIED in the repository, since the chat is not in it.

## Amendment (2026-12-24, PD-140): one trial on GitHub-hosted macOS runners

Accepted by the maintainers (PRD PD-140); it takes effect when the pull request that adds it merges. It records the owner's decision in chat on 2026-12-24. Everything above stays as written and is read with this amendment.

- **The trial.** One trial runs on macOS machines that GitHub hosts, to show which parts of the product can be tested there, so that tests depend less on the owner's Mac: the role account, the daemon, the launch constraint and the restart. It does not test the installed product: the install refuses while FileVault is off (ADR 0059 item 2), a hosted machine starts with FileVault off, and the trial does not turn it on, because the known way uses the stored password of the runner account, which no step may use (sources in Evidence below). It is started once, in a separate public scratch repository that links to Kexat, with no Kexat code and no secrets. Only a label whose job never got a machine may be started again, under the same conditions and at most twice; a job that started and failed is not repeated, and its result counts.
- **Disposable machine.** For this one trial only, a GitHub-hosted runner of a public repository counts as a disposable machine. In "Where a spike runs" of the amendment of 2026-12-13, "only inside a disposable local macOS guest" is read with this exception.
- **`sudo`.** For this one trial only, the ban on `sudo` for agents covers the owner's Mac and not that hosted machine. In "The test account" of the same amendment, the last sentence is read with this exception.
- **Cost condition.** The trial causes no unexpected cost of any kind: standard runner labels only, public repository only, no larger runner, no artifact, no cache, and a time limit on every job.
- **Unchanged.** Nothing else about where spikes run changes, for any spike row. The trial passes no spike row and changes no pass criterion. Moving tests to GitHub for good is a later decision that waits for the result of the trial.
- **Consequences.** Anyone who is logged in to GitHub can read the run log of a public repository (VERIFIED 2026-12-24, https://docs.github.com/en/actions/how-tos/monitor-workflows/use-workflow-run-logs), so nothing secret may be printed. The hosted machine is run by GitHub and is not under the project's control; since no Kexat code and no secret of the project is on it, the trial exposes neither. The machine holds credentials of its own, none of them the project's or the owner's. Those known are the token that GitHub gives every job for the scratch repository, to which the workflow gives no permission (VERIFIED 2026-12-24 that every job gets one, https://docs.github.com/en/actions/concepts/security/github_token); the runner's own runtime token, which it hands to JavaScript actions for services such as the cache (VERIFIED 2026-12-24, https://github.com/actions/runner, `src/Runner.Worker/Handlers/NodeScriptActionHandler.cs`); and the password of the runner account, which the machine image stores for the automatic login (VERIFIED 2026-12-24, https://github.com/actions/runner-images, `images/macos/scripts/build/configure-autologin.sh`). That steps with `sudo` could reach each of them is assumed (UNVERIFIED), so no step of the trial reads, uses, prints or passes on any credential of the machine or the runner, a credential not named here included. GitHub's terms tie the use of a hosted machine to the software project of the repository that runs the job, here a separate one, and allow GitHub to suspend an account for use outside them (VERIFIED 2026-12-24, https://docs.github.com/en/site-policy/github-terms/github-terms-for-additional-products-and-features, section "Actions"). By the owner's decision of 2026-12-24 this small risk is accepted.
- **Evidence.** The owner's decision in chat on 2026-12-24 (PRD PD-140). UNVERIFIED in the repository, since the chat is not in it. Hosted machines with macOS 15, 26 and 27 reported FileVault off early in a job (VERIFIED 2026-12-24 in the public job logs of 2026-12-21 and 2026-12-24, https://github.com/joshua-d-miller/macOSLAPS/actions/runs/50852364613 and https://github.com/joshua-d-miller/macOSLAPS/actions/runs/51416455289). The known way to turn it on there reads the stored password of the runner account (VERIFIED 2026-12-24, the script `.github/scripts/securetoken-test.sh` of the same project at commit 89c71b0f9a); whether another way exists is UNVERIFIED. Standard GitHub-hosted runners are free and unlimited in public repositories, and the standard macOS labels include `macos-15`, `macos-26` and `xcode-27` (VERIFIED 2026-12-24, https://docs.github.com/en/actions/reference/runners/github-hosted-runners). Larger runners are billed in public repositories too (VERIFIED 2026-12-24, https://docs.github.com/en/billing/concepts/product-billing/github-actions), and their macOS labels carry the suffix `-large` or `-xlarge` (VERIFIED 2026-12-24, https://docs.github.com/en/actions/reference/runners/larger-runners).
- **Revisit.** The result of the trial is known, or a cost of any kind appears.

## Amendment (2026-12-24, PD-141): sign-off recorded in plain words

Accepted by the maintainers with the ADR 0047 amendment "rulings recorded in plain words" (PRD PD-141); it takes effect with that amendment. Everything above stays as written and is read with this amendment.

- **The maintainers' own sign-off.** In the amendment of 2026-12-24 on PD-129, "it is quoted on the pull request before the merge" reads: it is recorded on the pull request before the merge in plain words, with its date, that head commit and the record it covers, and never with the chat text itself. Only the CTO session or a maintainer writes it there (ADR 0047, amendment "rulings recorded in plain words").
- **Unchanged.** When the sign-off is given, by whom, for which head commit and which record, and that a new record needs a new sign-off.
- **Evidence.** The owner's decision in chat on 2026-12-24 (PRD PD-141). UNVERIFIED in the repository, since the chat is not in it.

## Amendment (2026-12-25, PD-152): tests of spike code

Accepted by the maintainers (PRD PD-152); it takes effect when the pull request that adds it merges, and nothing runs under it before that. It records the owner's decision in chat on 2026-12-25. Everything above stays as written and is read with this amendment.

Spike code runs only where its spike runs ("Where a spike runs" in the amendment of 2026-12-13; AGENTS.md section 6, "Isolate"). Read strictly, that also bans the tests of that code everywhere else, so a fault in a script would first show in the guest, where a run costs a person's time.

- **What is allowed.** A test of a script or a crate under `experiments/` may run in two more places: on a standard GitHub-hosted runner, Linux or macOS, started by a workflow of this public repository, and on the project's Linux development server.
- **Conditions.** All of them hold for each test. A test that cannot meet one does not run under this amendment.
  1. **Stand-ins.** Every program that would change the machine outside the temporary folder of the test is replaced by a stand-in before a script, or a part of one, that calls it starts. When a stand-in is missing, the test stops with a failure and never falls back to the real program. The test does not start the macOS feature, service or device that the spike is about. Programs that only read or compute may run for real; in a CI job ADR 0054 must admit them.
  2. **No root.** The test runs as an ordinary user. Neither the test nor anything it starts calls `sudo` or gets root rights in another way.
  3. **No install.** The test installs nothing on the machine: no package, account, background service or system file. In a hosted job, the pinned toolchain of ADR 0054 item 2 is the one exception.
  4. **No secret.** Every value is generated for the test or is a published test value. The test is given no secret of the owner or of the project, and it reads no login, key or other credential of the account that runs it. On the development server the credentials of that account stay within reach of every program that it starts. This condition does not change that, so condition 6 limits whose code runs there.
  5. **Hosted job.** The job uses a standard runner label and never a larger runner. It has a time limit, a token that can at most read the repository, no secret, no artifact and no cache. It uses only the programs and actions that ADR 0054 admits.
  6. **Development server.** The test changes nothing outside one temporary folder; build output goes there too. All code that runs there has the rights of the server's account and could read the credentials that this account holds. So two limits apply.
     - **Whose spike code.** A script or a crate is run, compiled or linted there only in a version that is on `main` or that a maintainer or an agent session of the maintainers wrote. Any other version, one from a pull request of somebody else included, is tested only in a hosted job that meets condition 5.
     - **Outside packages.** No program that contains code of a package from outside this repository is started there, so the tests of a Cargo workspace whose lock file names such a package run only in a hosted job. Such a workspace is compiled or linted there only when three things hold. First, every outside package that its lock file names is on the allowlist of ADR 0044 or is a dependency of a package that is. Second, the lock file pins the version and the checksum of each. Third, two sessions have each read every build script and proc macro among these packages at the pinned versions, with the code of other packages that these call, and the spike's folder records both readings; a changed version or checksum needs new ones. Any other workspace, and any whose case is in doubt, is fetched for a build, compiled and linted only in a hosted job that meets condition 5. A stricter rule that another record sets for a package stays.
- **Never a spike result.** Such a test is not a run of the spike. No pass criterion is judged on it, and nothing it shows, a time included, is recorded or cited as a result of a spike row. A green test is also no checked test vector and no evidence for the cryptography gate of this ADR, even when it compares its results with committed vectors. The CI test of the `F5/SP-6` vectors that PRD PD-138 (d) describes is a separate test in `.github/scripts/`: it runs no spike code and does not stand under this amendment.
- **Unchanged.** A spike itself runs only where PRD PD-98 says. A test that needs the real macOS feature, a role account, an installer, Touch ID or the Secure Enclave is a spike run. Nothing runs on the owner's Mac under this amendment. The trial of PRD PD-140 stays separate, and no code from `experiments/` runs on the machines of that trial. The amendment admits no dependency, program or action; AGENTS.md section 3 rule 5 and ADR 0054 still decide that.
- **Already in CI.** The harness workflow has run `experiments/test-verify-clean.sh` on `ubuntu-24.04` since before this amendment. From now on that step stands under it.
- **Consequences.** A fault in a script or a crate shows before the spike runs. A test with stand-ins cannot show how macOS behaves, so a green test says nothing about the spike. Anyone who is logged in to GitHub can read the log of a hosted run (evidence in the amendment on PRD PD-140), so conditions 4 and 5 also keep the log free of secrets. The hosted runner gives every job `sudo` without a password (ADR 0054, amendment of 2026-12-24), so condition 2 is a rule for the test and is checked in review; the machine does not enforce it.
- **Evidence.** The owner's decision in chat on 2026-12-25 (PRD PD-152): UNVERIFIED in the repository, since the chat is not in it. The step in the harness workflow: VERIFIED 2026-12-25 (`.github/workflows/harness.yml`, job `script-tests`, 15 minutes). Free use of standard runners in public repositories: VERIFIED 2026-12-24 (ADR 0054, amendment of 2026-12-24).
- **Revisit.** When a test needs a real system-changing program, or when GitHub changes the price of standard runners for public repositories.
