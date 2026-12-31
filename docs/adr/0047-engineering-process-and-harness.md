# ADR 0047: Engineering process and project harness: review panel, merge gates and harness paths

## Status

Accepted 2026-12-13 by the maintainers. Records PRD PD-57 (maintainers, 2026-12-09), PD-96 and PD-97 (maintainers, 2026-12-13); PD-58 applies throughout. Where this ADR goes past the wording of those rows, that part is a decision of this ADR itself, accepted with it; the Decision section lists them. Those that touch PD-97 (b) only widen maintainer approval. The number was reserved for this subject on 2026-12-09. Carries dated amendments of 2026-12-13 to ADR 0036 and ADR 0042 (commands set at M1; repository public before M1). Amended 2026-12-13 (see Amendment, CI tool set; proposed with ADR 0054 and accepted with it on 2026-12-13): item 9 points to ADR 0054. Amended 2026-12-13 (see Amendment, state after the harness landed; changes no decision): what is live, what GitHub enforces and what process enforces, and what remains owed. Amended 2026-12-13 (see Amendment, ADR 0054 accepted): ADR 0054 accepted (PRD PD-101), keeping its pending conditions; accepted with it: the amendment of 2026-12-13 "CI tool set". Amended 2026-12-20 (see Amendment, Keel review rounds; accepted with ADR 0058 on 2026-12-20, PRD PD-102): Keel's `/keel:review` replaces the round procedure, the panel by class, the skeptic and the round-record format of items 3 to 5, and, of item 2, the panel's re-derivation of the class and the always-on gate-weakening lens for code that carries a guard; Keel's branch, title and ticket rules replace the branch rule of item 8; once `/keel:setup` has run, Keel's check `pr-check / check` is required beside the aggregator check of item 1; the class stated in the description, its derivation from the paths and the mismatch blocker, maintainer approval, the one-concern rule, the aggregator check, commit signing and the merge rule stay as written. Amended 2026-12-14 (see Amendment, experiments folder; accepted 2026-12-20 by the maintainer, PRD PD-103): spike code and spike reports live together under `experiments/`, which the approval list of item 6 covers in full; `spikes/` and `docs/spikes/` in earlier records now mean `experiments/`. Amended 2026-12-20 (see Amendment, merges by the CTO session; accepted by the maintainers, PRD PD-104): the CTO session merges a pull request when its head commit meets the bar of that amendment and starts the `/keel:review` and `crypto-review` sessions; maintainer approval is needed only for the cases that amendment lists; the merge path is on before the review-record check is built. Amended 2026-12-21 (see Amendment, Keel round rules; accepted by the maintainers, PRD PD-105): review rounds follow Keel's own round rules, with no limit of this repository's own, and the ruling to merge follows a round that Keel ends `stopped`. Amended 2026-12-22 (see Amendment, engineering records approved by the CTO session; accepted by the maintainers, PRD PD-112): the CTO session decides an ADR, a PD row or a PRD section 21 ruling that is an engineering matter, and signs off a cryptography review record that lists no open blocking finding; maintainer approval stays for the cases that amendment lists. Amended 2026-12-22 (see Amendment, Keel review rules; accepted by the maintainers, PRD PD-114): which seats a round runs, what counts as a finding, what blocks, what needs a fix or a test and what is posted follow Keel's own review rules at the pinned commit, with no rule of this repository's own. Amended 2026-12-22 (see Amendment, sign-off of cryptography the CTO session wrote; accepted by the maintainers with the pull request that adds it, PRD PD-113): the maintainers also sign off the recorded result of a cryptography review when the CTO session wrote any part of the change. Amended 2026-12-22 (see Amendment, procedural rulings by the CTO session; accepted by the maintainers with the pull request that adds it, PRD PD-113): the CTO session rules on splitting an ADR pull request over Keel's diff limit and gives the word for a further Keel round; the ruling to merge after a round that Keel ends `stopped` stays with the maintainers. Amended 2026-12-24 (see Amendment, approval of a decision, not of a commit; accepted by the maintainers, PRD PD-129): for the cases that need maintainer approval, the maintainers decide the substance once and the CTO session merges the text that carries exactly that decision, with no approval of the exact head commit, except the maintainers' own sign-off of a cryptography record, which still counts only for the head commit it names; the CTO session also signs off a cryptography review record that lists no open blocking finding when the change carries its rulings but no text that it wrote or committed. Amended 2026-12-24 (see Amendment, the ruling of 2026-12-20 in plain words; accepted by the maintainers on 2026-12-24): the quotation in the amendment "merges by the CTO session" is replaced by the wording of PRD PD-104; changes no decision. Amended 2026-12-24 (see Amendment, the round count question is closed; records PRD PD-105 (b), the maintainers' decision of 2026-12-21, and decides nothing new): PRD OQ-114, which the amendment "merges by the CTO session" calls open, is closed. Amended 2026-12-24 (PD-141, see Amendment, rulings recorded in plain words): a maintainer ruling, word, approval or sign-off is recorded on the pull request in plain words by the CTO session or a maintainer, with its date, the head commit and what it covers, and never with the chat text itself; who approves what stays as it was. Amended 2026-12-24 (see Amendment, who decides a technical question; accepted by the maintainers, PRD PD-144): the CTO session decides a purely technical question even where a record names the maintainers as its decider, and records each such decision in one plain comment or PD row; a ruling that may touch cryptography lands by a pull request with a cryptography decision instead, and PRD OQ-109 and a failure of `F1/SP-14` or `F1/SP-16` stay with the maintainers; every case that stays with the maintainers is unchanged, except that a purely technical disagreement between documents and a purely technical spike result that contradicts the design go to the CTO session. Amended 2026-12-25 (see Amendment, kept stop-and-ask cases and doubts about cryptography; accepted by the CTO session): one reading in the amendment "who decides a technical question" also names the stop-and-ask cases of AGENTS.md section 9 that stay with the maintainers, which changes no decision; and a doubt that any session, reviewer or maintainer states in a plain comment on the ticket or pull request whether a question touches cryptography counts as touching it, which only tightens. Amended 2026-12-25 (see Amendment, M1 entry without the review-record check; accepted by the maintainers): a live review-record check is no longer a condition for the start of M1; the check is still not built and is not cancelled; reviews stay required, and until the check exists the CTO session confirms before each merge that a clean round is recorded or, after a round that Keel ends `stopped`, a maintainer ruling to merge. Amended 2026-12-30 (see Amendment, no macOS leg for a change of documents alone; accepted by the maintainers): for a pull request that changes only documents, by a closed list that fails closed, the `rust` job runs on Linux only; `main` is always tested on macOS. Amended 2026-12-30 (see Amendment, the review-record check; the rule on the login of a reviewer accepted by the maintainers on 2026-12-30, the rest Proposed until the CTO session accepts it with an approval comment): once its job is on `main`, the check keeps a pull request red while its head commit lacks a clean round or a needed cryptography decision; the confirmation before each merge stays. Amended 2026-12-30 (PD-183, see Amendment, at most six review rounds; accepted by the maintainers): how rounds are counted, and who decides after the sixth. Amended 2026-12-31 (see Amendment, one check keeps the rules paths apart; accepted by the maintainers): the script that checked the one-concern rule of item 7 is removed, Keel's required "Rules paths alone" check is the only one, and a test pins the lint levels and the build profiles of the root `Cargo.toml`.

## Date

2026-12-13

## Context and problem

PD-57 set the review process (reviewers by kind of change, at most 3 rounds, at most 5 notes a round, nitpicks never block, every finding with a file, a line and a concrete failure) and the model routing, and left both to be written down with the project harness. PD-58 keeps working notes and review rounds out of the repository. Neither is yet a rule an agent or a merge gate can follow.

Most code in this project will be written by AI coding agents (RISK_REGISTER R-47). AGENTS.md section 8 asks for a "security lead review", a "second reviewer" and a "maintainer sign-off", but the project has one maintainer and no paid reviewer (PD-46, ADR 0042), so these roles have no defined holder. Section 8 also said "branch protection requires signed commits and passing gates", which did not say whether "signed" means the DCO `Signed-off-by` trailer (PD-55) or a cryptographic signature, nor which gates. Written guidance alone does not hold an agent: a model can misread or skip it. And an agent that can edit the check, the hook or the rule that judges its own change can weaken the gate it is judged by.

On GitHub's Free plan, rulesets (the server-side merge rules) are available for public repositories, and a private repository needs a paid plan for them; standard hosted runners are free for public repositories, while a private repository draws on a small included allowance in which macOS minutes cost about ten times Linux minutes (Evidence). The plan kept the repository private until release (IMPLEMENTATION_PLAN M9) and placed LICENSE, the DCO sign-off check and CI in M1. With zero budget (PD-46) the maintainers ruled that the repository goes public before M1 (PD-96) and set the merge authority and commit signing rules (PD-97).

## Requirements and constraints

- AGENTS.md section 3: rule 2 (no change to a decision without an ADR), rule 3 (never weaken a guard), rule 5 (no third-party build-time code; new tools are admitted by ADR), rule 6 (sign-off, title-only commits), rule 7 (no em dashes); section 5 (ADR flow); section 8 (classes S0 to S3 and the S2 and S3 checklist).
- PD-46 and ADR 0042: zero cost; no independent human review of the code; SEC 11.2 and the README state that the project is not independently audited. This ADR makes no new claim.
- PD-54: test tiers and coverage floors, unchanged. PD-55: DCO sign-off on every commit. PD-57: review caps and model routing; work that may be security-sensitive counts as security-sensitive. PD-58: no working notes, review rounds or personal names in the repository.
- ADR 0027: third-party actions pinned by commit SHA, releases built from a git tag, protected release environments. ADR 0044: the dependency allowlist, cargo-deny and cargo-vet.
- PRD OQ-46 is open: until it is answered no outside contribution is accepted (the stricter IMPLEMENTATION_PLAN M9 gate).

## Options considered

1. **Three enforcement layers (guidance, local hooks, server-side merge gates), automatic merge of routine changes once the gates are live, and maintainer approval for the rules, records and gates themselves, the dependency allowlist and S3 changes (chosen).**
2. **Guidance only (AGENTS.md and skills):** no setup cost, but nothing stops a model that skips or misreads a rule.
3. **Maintainer review and merge of every pull request:** the strongest human control, but one maintainer becomes the bottleneck on every routine change, and approval at that volume turns into a formality. Kept for the subset where it matters (PD-97 (b)), and for every pull request until the automatic path is switched on.
4. **Keep the repository private until release and run the gates locally:** a private repository on the Free plan gets no rulesets and pays for hosted macOS minutes past a small allowance; a paid plan breaks PD-46.

## Trade-off analysis

Each layer covers a gap in the one before it. Guidance tells an agent what is expected but cannot enforce it. Local hooks run on the author's machine and stop most mistakes before a commit, but anyone who controls that machine can bypass them, so they catch errors, not an adversary. Rulesets on `main` are the only layer that binds a merge, and they hold only against identities that cannot edit or bypass them: an agent running with a maintainer's administrator credentials could edit or bypass a ruleset. Automatic merge on a green required check plus a clean review round keeps the maintainer out of routine changes; maintainer approval is kept for the files that define or evidence a gate (so an agent cannot loosen the rule that judges it), for the dependency allowlist, and for S3 changes. Going public early costs some exposure of design and spike work before code exists; the project is open source (AGPL-3.0), the documents hold no secret (AGENTS.md section 3 rule 4), and a history scan runs before the flip.

## Security and operational implications

### 1. Three enforcement layers

- **Layer 1, guidance:** AGENTS.md and the project skills (a pull request review skill follows in a later change). A model can ignore it; layers 2 and 3 exist for that reason.
- **Layer 2, local gates:** local agent hooks under `.claude/`: a commit check that runs before each commit, and a stop check that runs before an agent ends its turn. What each checks is set by the change that adds it. Each hook has tests, and those tests run in CI.
- **Layer 3, merge gates:** one required CI check on `main`, an aggregator job that depends on every other job and fails when any of them fails, is cancelled or is skipped, so a skipped job never reads as a pass; it includes the review-record check of item 5. Repository rulesets on `main` require a pull request, the aggregator check and signed commits, block force pushes and deletion, allow squash merge only, and have an empty bypass list.
- **Stated limit, not a control:** an agent running with a maintainer's administrator credentials could edit or bypass a ruleset. The change that switches the rulesets on gives agents an identity with no administrator or ruleset-edit rights and keeps the bypass list empty. Until then this is a stated limit.

### 2. Classification

- **Derived from paths.** The class of a pull request is derived from its changed paths by a path-to-class table kept beside CODEOWNERS in `.github/` (a harness path), not only from the description. The author still states the class in the description (AGENTS.md section 8).
- **Re-derived by the panel.** The review panel re-derives the class from the diff. When unsure, the higher class applies (PD-57: work that may be security-sensitive counts as security-sensitive). A mismatch between the declared and the derived class is a blocker.
- **Derived S3.** The table derives S3, so maintainer approval applies, for: the S3 examples of AGENTS.md section 8; peer admission code (the socket peer checks and floors); every entitlements file and every code-signing setting in `app/` and `Packaging/`; `Packaging/` as a whole (installer scripts, plists, designated requirements, the native messaging manifest template), which is the install path; and the manifest of the Chrome extension in `extension/`, which sets the extension's permissions and its reach to the bridge (ADR 0052), under the higher-class rule.
- **Derived at least S2.** Other code that carries a guard of AGENTS.md section 3 rule 3 (for example refusal indistinguishability or the popup text rules) derives at least S2 and always gets the gate-weakening lens (Opus) of item 4.
- **Changing the table.** Raising a path's class never needs an ADR; lowering one does.

### 3. Review process (PD-57)

- **Reviewers by kind of change:** the panel in item 4.
- **Rounds:** round 1 reviews the whole change against its base. Each later round reviews the commits added since the head commit of the previous round and re-verifies every surviving finding of every earlier round. A pull request gets at most 3 rounds, and the count never restarts, including after new commits, a rebase or a reopened pull request.
- **Findings:** every finding names a file and a line and a concrete failure: the input, state or sequence that goes wrong and what then happens. A finding without them is not counted.
- **Levels:** **blocker** (a concrete failure of correctness or security, a broken hard rule of AGENTS.md section 3, or a record that becomes false), **should-fix** (a real, bounded failure); each is fixed before merge, or after round 3 ruled on by maintainers, **note** (information; never blocks). Nitpicks (style or wording preference with no failure) are not findings and never block.
- **Cap:** this ADR reads PD-57's "at most 5 notes a round" as a cap on notes only; blockers and should-fix findings are never capped.
- **Skeptic:** an independent Opus agent with fresh context, never one of the reviewers of that round, tries to refute each blocker and should-fix. It may refute a finding only with evidence recorded in the round. The only accepted ground for a downgrade is that the defect predates the change; a downgrade on any other ground leaves the finding at its original level.
- **Clean round:** a round on the head commit that (i) has no surviving blocker and no surviving should-fix, and (ii) verifies that every surviving finding of every earlier round is fixed.
- **After round 3:** every open blocker and every open should-fix, in any class, goes to maintainers. Nothing merges on the automatic path with an open blocker or should-fix; a pull request with a matter before maintainers does not merge until they rule.
- **Commits after a clean round:** a merge of `main` that had no conflict, whose tree equals the result of merging the reviewed head commit with that `main` commit, keeps the clean state. Any other commit needs a new round; if no round is left, the pull request goes to maintainers.
- **Records:** round records live on the pull request, never in the repository (PD-58).

### 4. Review panel by security class

A pull request that meets several classes gets the union of their panels. Every lens on an S2 or S3 change runs on Opus.

| Class | Panel (model) |
|---|---|
| S0 | Records lens (Sonnet): references resolve, the documents agree in the priority order of AGENTS.md section 2, no claim outside SEC 11, PD-58 respected |
| S1 | Correctness lens (Sonnet); tests and simplicity lens (Sonnet) |
| S2 | Correctness lens (Opus); tests and simplicity lens (Opus); security and hostile-input lens (Opus) |
| S3 | The S2 panel plus a cryptography and vectors lens (Opus). A change that touches cryptography also needs the ADR 0042 review record, under the rules of the ADR 0042 amendment of 2026-12-11 (Proposed) |

A pull request that touches a harness path (item 7) always also gets a gate-weakening lens (Opus), which asks whether the change loosens, skips or bypasses any check, hook, rule, ruleset or required approval.

### 5. Roles and the review record

- **Security lead and second reviewer (AGENTS.md section 8, S2 and S3):** filled by the security and hostile-input lens and the correctness lens, each an independent Opus reviewer agent with fresh context that did not author the change and cannot push to its branch.
- **One reviewer (S0, S1):** filled by the panel of item 4.
- **Maintainer sign-off (S3):** the maintainers' approval of PD-97 (b).
- **Review record:** the record of each round, and the statement that a round is clean, is posted on the pull request by the reviewing lead, never by the author of the change. The review-record check, part of the required CI check, accepts a record only if it comes from an identity on the reviewer allowlist, a file on a harness path, and names the full head commit hash and the result "clean". A record from any other account, including any outside GitHub user, counts for nothing. How those identities are set up is settled in the change that switches the rulesets on (UNVERIFIED until then).
- **What this does not give:** no independent human review of the code. The reviewer agents may share blind spots with the agents that wrote the change. This is the position of ADR 0042 and SEC 11.2 (not independently audited), unchanged; no new claim is made.

### 6. Merge rules (PD-97)

- **Automatic path (PD-97 (a)):** a pull request merges without maintainer action when the required aggregator check is green on its head commit and a clean review round is recorded on that same commit. The squash merge is pinned to that head commit, so a commit pushed after the review cannot merge with it.
- **Off until the gates are live (decision of this ADR):** the automatic path is off until the rulesets and the review-record check are switched on. Until then maintainers merge every pull request.
- **Maintainer approval (PD-97 (b)):** required for any harness path, `docs/adr/`, `docs/product/PRD.md`, the dependency allowlist (`deny.toml`, `supply-chain/`, `third_party/ALLOWLIST.md`) and every S3 change. Reason: an agent must not be able to change the gate it is judged by.
- **Wider approval list (decision of this ADR, an addition to PD-97 (b) that only widens approval):** maintainers also approve every pull request that touches a file that defines or evidences a gate: any harness path (item 7), `docs/adr/`, `docs/product/`, `docs/architecture/`, `docs/security/`, `docs/spikes/` (spike results), `Vectors/`, `vendor/`, `third_party/` (the allowlist included) and `Packaging/`; and every S3 change, declared or derived. An approval counts only for the head commit it was given on.
- **Gate evidence (decision of this ADR, an addition to PD-97 (b) that only widens approval):** removing or weakening gate evidence needs maintainer approval: deleting or shrinking a file under `fuzz/` (corpora), `Fixtures/compat/`, `Vectors/` or `tests/`, or disabling or ignoring a test. The harness check detects such deletions and newly ignored tests and fails the pull request unless a maintainer approved it. Adding corpus files, fixtures or tests needs no maintainer approval; any change under `Vectors/`, an added vector included, stays on the wider approval list.
- **CODEOWNERS:** code-owner review is required exactly on the maintainer-approval paths above (PD-97 (b) and the wider list), which include every path the path-to-class table marks S3. S2 paths outside that list are not code-owner gated and may merge on the automatic path once it is on.

### 7. Harness paths and the one-concern rule

- **Harness paths:** `AGENTS.md`, `.claude/`, `.github/` (CODEOWNERS, the path-to-class table, the reviewer allowlist and the workflows included), `.cargo/`, `scripts/`, `deny.toml`, `supply-chain/`, `third_party/ALLOWLIST.md`, `rust-toolchain.toml`, `clippy.toml`, every `[lints]` and `[profile.*]` table in any `Cargo.toml`, and this ADR.
- **One concern:** a pull request that touches a harness path changes nothing else.
- **Allowed co-travel:** (i) an ADR pull request may carry its dependents under AGENTS.md section 5 step 5: the ADR files and `docs/adr/README.md`, AGENTS.md, the PRD, SA, SEC, TM, the risk register and the implementation plan; (ii) a dependency admission may carry `Cargo.toml` and `Cargo.lock` with the allowlist files.
- **Check from the base:** the CI workflow runs the check script as it is in the pull request's base commit, not as the pull request changes it. The workflow file that invokes the script is itself a harness path and needs maintainer approval to change. A change to the list above is itself a harness-path change.

### 8. Commits, branches and pull request descriptions

- **Commits (PD-97 (c), AGENTS.md section 3 rule 6):** every commit carries the DCO `Signed-off-by` trailer (PD-55) and a cryptographic signature; the message is a single title line plus the trailer. `main` requires signed commits. Release tags are signed, and releases are built from a tag only (ADR 0027). GitHub signs the squash commit it creates; whether the squash message carries the DCO trailer is settled in the change that switches the rulesets on.
- **Branches:** named `<type>/<slug>`, for example `docs/adr-0047-engineering-process`.
- **Pull request descriptions:** state the S-class and, for S2 and S3, answer the checklist of AGENTS.md section 8.

### 9. CI tooling owed

The coverage tool, a secret scanner in CI, the toolchain and sanitizers the fuzz runs use, and the installers used by GitHub Actions are named in no record yet. Each is admitted by its own ADR when first needed (AGENTS.md section 3 rule 5). This ADR decides none of them. The history scan of the going-public checklist is a manual pattern scan recorded by the maintainers; it does not admit a scanner tool.

### 10. Milestones and the going-public order (PD-96)

- **M0:** the Phase 0 spikes, plus this ADR and the harness (hooks, skills, a harness-only CI workflow, rulesets) and the going-public checklist.
- **Going-public checklist, in order:** a history scan (item 9); LICENSE, a README with the "not independently audited, no warranty" text (PD-46 (d)), SECURITY.md and CONTRIBUTING.md, each true for a public repository (CONTRIBUTING.md says no outside contribution is accepted until OQ-46 is answered); the visibility flip; then rulesets, secret scanning, push protection and private vulnerability reporting switched on.
- **M1 entry, added by this ADR:** the going-public checklist is done; the rulesets are on with an empty bypass list; the required check and the review-record check are live.
- **M1:** the Cargo workspace and production CI (T1, T2, cargo-deny, cargo-vet and the checks of IMPLEMENTATION_PLAN 3.4). Product code still waits for M1 entry; the spike rules and the PD-54 tiers are unchanged, and T2 moves to hosted macOS runners once the repository is public, as PD-54 already says.

## Evidence

- Maintainers' rulings: PD-57 (2026-12-09), PD-96 and PD-97 (2026-12-13).
- Rulesets on the Free plan: "Rulesets are available in public repositories with GitHub Free and GitHub Free for organizations", GitHub documentation as checked on 2026-12-06 (VERIFIED on that date by the maintainers' check). The about-rulesets page fetched on 2026-12-13 (https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/about-rulesets) describes rulesets for customers on GitHub Team and GitHub Enterprise plans, so a private repository needs a paid plan for them; VERIFIED 2026-12-13 for that wording. That page did not show the Free plan sentence on 2026-12-13; it is re-checked when the rulesets are switched on.
- Hosted runners: "Use of the standard GitHub-hosted runners is free and unlimited on public repositories". VERIFIED 2026-12-13 at https://docs.github.com/en/actions/reference/runners/github-hosted-runners (also cited by ADR 0042). For a private repository, GitHub Free includes 12 USD of compute a month, and a Linux 2-core minute costs 0.006 USD against 0.062 USD for a macOS minute, about ten times. VERIFIED 2026-12-13 at https://docs.github.com/en/billing/concepts/product-billing/github-actions
- Ruleset rules "Require signed commits", "Require status checks to pass before merging" and "Require a pull request before merging" exist, and under "Require signed commits" the page says GitHub would sign the final squash commit. VERIFIED 2026-12-13 at https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/available-rules-for-rulesets. Whether the squash message carries the DCO trailer: UNVERIFIED.
- Private vulnerability reporting is for public repositories. VERIFIED 2026-12-13 at https://docs.github.com/en/code-security/security-advisories/working-with-repository-security-advisories/configuring-private-vulnerability-reporting-for-a-repository
- Protected branches, required reviewers and code owners in private repositories are listed for the paid Pro and Team plans. VERIFIED 2026-12-13 at https://docs.github.com/en/get-started/learning-about-github/githubs-plans
- Secret scanning "runs automatically for free" on public repositories. VERIFIED 2026-12-13 at https://docs.github.com/en/code-security/secret-scanning/introduction/about-secret-scanning. Push protection on a public Free repository: UNVERIFIED (not stated on that page).
- How the reviewing identity and the maintainer approval are set up for agent-authored pull requests: UNVERIFIED until the rulesets change.

## Decision

**Recorded from the PRD rows.** The review process and model routing of PD-57. The merge rules of PD-97: a pull request merges without maintainer action when the single required CI check is green and a clean review round is recorded on its head commit, with the squash merge pinned to that commit; maintainer approval for any harness path, `docs/adr/`, `docs/product/PRD.md`, the dependency allowlist and every S3 change; every commit with the DCO trailer and a cryptographic signature, signed commits on `main`, signed release tags. The going-public order of PD-96: the repository goes public during M0, before M1.

**Decisions of this ADR** (accepted with it; decisions 5, 6 and 7 below are additions to PD-97 (b) that only widen maintainer approval):

1. Three enforcement layers: guidance, local agent hooks with tests in CI, and server-side merge gates (one required aggregator check with the review-record check, and rulesets on `main` with an empty bypass list) (item 1).
2. The class of a pull request is derived from its paths by the path-to-class table and re-derived by the panel; the higher class applies when unsure (item 2).
3. The review rules of item 3: re-verification in later rounds, the cap on notes only, the skeptic's evidence and downgrade rule, the clean-round rule, every open blocker and should-fix after round 3 to maintainers, and commits after a clean round. The panel of item 4.
4. The review record is posted by the reviewing lead and counts only from an allowlisted reviewer identity, naming the full head commit hash and the result "clean" (item 5).
5. The automatic merge path stays off until the rulesets and the review-record check are switched on; until then maintainers merge every pull request (item 6).
6. The wider maintainer-approval list: every file that defines or evidences a gate (item 6).
7. Removing or weakening gate evidence needs maintainer approval (item 6).
8. The harness paths and the one-concern rule, checked by the base commit's script (item 7); the commit, branch and description rules (item 8); the M1 entry items (item 10).

## Consequences and accepted compromises

- No independent human review of the code; the panel is agents (ADR 0042, SEC 11.2 unchanged).
- The one maintainer approves every pull request on the maintainer-approval paths and every S3 change, and merges every pull request until the automatic path is on, which bounds how fast work moves.
- Once the automatic path is on, an S2 change merges on agent review alone. This narrows the earlier AGENTS.md sentence "CODEOWNERS covers S2 and S3 paths": code-owner review now covers only the maintainer-approval paths, which include every path derived S3 (item 2). Raising a path's class never needs an ADR; lowering one does.
- A maintainer's administrator credentials could edit or bypass a ruleset; agents must not run with them (item 1).
- The design documents and spike results are public before any product code exists.
- No outside contribution is accepted until OQ-46 is answered, though the repository is public.
- Each CI tool still needs its own ADR before use (item 9).

## Revisit conditions

- A second maintainer joins: fill the security lead and second reviewer roles with people for S2 and S3.
- Outside contributions open (OQ-46): review the panel, DCO enforcement and CI approval rules for outside authors.
- The project moves to a paid plan: rulesets on a private repository and other approval mechanisms become available.
- A defect merges that a rule of this ADR should have stopped: tighten the rule (never loosen it without a new ADR).

## Amendment (2026-12-13): CI tool set

The content of this amendment is Proposed with ADR 0054 and is accepted only with it. Item 9 stays as written and is read with this amendment.

- **Item 9.** ADR 0054, once accepted, is the admitting ADR for the CI tools it lists, with a CI tool defined there as a program a workflow installs onto a runner beyond what the pinned runner image provides, every GitHub Action, and every third-party crate only the fuzz crate links: the pinned stable toolchain and a separately pinned nightly for branch coverage and fuzzing only, the coverage tool, the fuzzing tool and its bounded build-time exception inside `fuzz/`, `cargo-deny` and `cargo-vet`, the install method for every tool, and the first-party actions it admits. It also records the tools it does not admit, among them a third-party secret scanner. A CI tool outside its table still needs an amendment of ADR 0054 or its own ADR before use. Which sanitizers the fuzz runs use is left to spike QA/S-2. The history scan of the going-public checklist stays a manual pattern scan.

## Amendment (2026-12-13): state after the harness landed

This amendment changes no decision. It records which parts of this ADR are live on 2026-12-13, which are enforced by GitHub and which by process, and which remain owed. Every item above stays as written and is read with this amendment.

### What is live

- **Public repository (item 10, PD-96).** The repository is public.
- **Guidance (item 1, layer 1).** The project skills are in `.claude/skills/`, among them the pull request review skill `pr-review`, which carries the procedure of items 3 to 5.
- **Local gates (item 1, layer 2).** The local agent hooks are in `.claude/hooks/`, with their tests in `.claude/hooks/test-hooks.sh`.
- **Merge gates (item 1, layer 3).** The harness CI workflow `.github/workflows/harness.yml` is on `main`. Its aggregator job `required` depends on every other job of the workflow, and it is a required status check in the ruleset on `main`. That ruleset has an empty bypass list and also blocks deletion and force pushes, requires signed commits and linear history, and requires a pull request with squash as the only merge method. A second ruleset blocks creating, updating and deleting `v*` tags; no release process exists yet.
- **Classification (item 2).** CODEOWNERS and the path-to-class table are in `.github/`; `.github/scripts/check_path_classes.py` checks that the two agree and derives the class of a set of paths.
- **Repository settings (item 10).** Secret scanning, push protection and private vulnerability reporting are enabled. GitHub Actions is limited to GitHub-owned actions, with pinning by full commit SHA required. Workflow runs from every outside contributor need approval. The default workflow token is read-only. Squash merge uses the pull request title with a blank body, and web commit sign-off is required.

### Enforced by GitHub and enforced by process

- **Enforced by GitHub:** that a check named `required` is green, and the rules of the ruleset on `main` listed above; the bypass list is empty, and the stated limit of item 1 still holds.
- **Limit of the required check:** a pull request runs the workflow file as that pull request has it, so GitHub enforces that the `required` check is green, not what the check contains. Until code-owner review is enforced, that control is the maintainers' merge. The header comment of `.github/workflows/harness.yml` still says that `required` becomes a required check only after code-owner review is enforced; it is already a required check. That file is corrected by a separate harness pull request.
- **Not enforced by GitHub:** code-owner review and any approval count. The project works from one maintainer account, and GitHub does not let a pull request's author approve that pull request, so it cannot require that account's approval on its own pull requests. Maintainer approval on the paths of item 6 is therefore a process step: maintainers merge every pull request, and the automatic merge path stays off (item 6, decision 5).
- **DCO trailer on squash commits (item 8):** every squash commit on `main` carries the `Signed-off-by` trailer and a valid signature. The trailer is a process step: the header of `.github/workflows/harness.yml` directs whoever merges to write it in the squash body, and the `commits` job checks it on the push to `main` after the merge. Whether the web commit sign-off setting also adds it to a squash merge is UNVERIFIED. No check enforces it before the merge.

### What remains owed

Each item below stays open under the ADR 0047 item named; this list adds no question and decides none.

- **Review-record check (items 1 and 5).** Not built, so the required check does not yet include it. Maintainers decide.
- **Reviewer identities (item 5).** Item 5 placed their setup in the change that switches the rulesets on; the rulesets are on, and `.github/review-allowlist.txt` lists no identity. Maintainers decide.
- **Agent identity (item 1).** Item 1 says "The change that switches the rulesets on gives agents an identity with no administrator or ruleset-edit rights and keeps the bypass list empty." The rulesets are on and the bypass list is empty; no such identity is recorded, so the stated limit of item 1 stays a stated limit. Maintainers decide.
- **Code-owner review enforcement (item 6).** Item 6 says "code-owner review is required exactly on the maintainer-approval paths above"; GitHub does not enforce it today. Enforcing it is owed. Maintainers decide.
- **Gate-evidence approval mechanism (item 6).** Not built. Until it exists, a pull request that removes or weakens gate evidence fails the gate-evidence job as the workflow stands on `main`. Maintainers decide.
- **Pre-merge enforcement of the DCO trailer on squash commits (item 8).** Item 8 says "whether the squash message carries the DCO trailer is settled in the change that switches the rulesets on"; it is checked only after the merge. Maintainers decide.
- **Enabling the automatic merge path (item 6).** Item 6 says "the automatic path is off until the rulesets and the review-record check are switched on". Maintainers decide when that holds.
- **M1 entry (item 10).** Not met: the review-record check is not live.

### Evidence

- Repository visibility public; secret scanning and push protection enabled; squash merge only, with the pull request title and a blank body; web commit sign-off required. VERIFIED 2026-12-13 from the GitHub REST API (`GET /repos/quiet-node/kexat`). This replaces, for this repository, the UNVERIFIED label on push protection in the Evidence above; it says nothing about GitHub plans in general.
- Ruleset on the default branch: active, empty bypass list, rules for deletion, non-fast-forward, required signatures, required linear history, a pull request with squash as the only allowed method, code-owner review not required, required approving review count 0, and the required status check `required`. Tag ruleset on `refs/tags/v*`: active, empty bypass list, blocks creation, update, deletion and non-fast-forward. VERIFIED 2026-12-13 from the GitHub REST API (`GET /repos/quiet-node/kexat/rulesets` and each ruleset by id).
- Private vulnerability reporting enabled; Actions allowed only for GitHub-owned actions with SHA pinning required; approval required for workflow runs from all outside contributors; default workflow token permission read. VERIFIED 2026-12-13 from the GitHub REST API (`private-vulnerability-reporting`, `actions/permissions`, `actions/permissions/selected-actions`, `actions/permissions/fork-pr-contributor-approval`, `actions/permissions/workflow`).
- The workflow, its `required` job, the gate-evidence job failing on any finding, the skills, the hooks and an empty reviewer allowlist: VERIFIED 2026-12-13 from the files on `main`. The check script tests, the hook tests and the path-to-class check each exit 0 on `main`: VERIFIED 2026-12-13 by running them.
- "Pull request authors cannot approve their own pull requests." VERIFIED 2026-12-13 at https://docs.github.com/en/pull-requests/collaborating-with-pull-requests/reviewing-changes-in-pull-requests/approving-a-pull-request-with-required-reviews
- The 12 squash-merged pull request commits on `main` on 2026-12-13 each carry a `Signed-off-by` trailer and a signature GitHub reports as verified. VERIFIED 2026-12-13 from the commits themselves (`git log` and `GET /repos/quiet-node/kexat/commits/{sha}`). The `commits` job runs on the push to `main`: VERIFIED 2026-12-13 from `.github/workflows/harness.yml`.

## Amendment (2026-12-13): ADR 0054 accepted

- On 2026-12-13 the maintainers accepted ADR 0054 (PRD PD-101), keeping its pending conditions. Accepted with it, as tied to it: the amendment of 2026-12-13 "CI tool set" above, so ADR 0054 is the admitting ADR for the CI tools it lists. Every other item and amendment above keeps its own status.

## Amendment (2026-12-14): experiments folder

Accepted 2026-12-20 by the maintainer (PRD PD-103). Every item and amendment above stays as written and is read with this amendment. It renames a directory and widens approval; it changes no spike, no pass criterion and no spike ID, and the records keep the word spike.

- **One directory for experiment work (maintainer instruction of 2026-12-14).** The code and the report of every Phase 0 spike live together under the top-level directory `experiments/`. Each spike row that runs gets one folder named by its qualified ID with the slash written as a hyphen, for example `experiments/F1-SP-14/`; the folder holds that spike's code and its report as `README.md`. The move of the spike folders into `experiments/` (ticket #51) adds `experiments/README.md`, which explains the directory, and `experiments/TEMPLATE.md`, the report template. IMPLEMENTATION_PLAN section 2 stays the single list of spikes.
- **Path mapping.** Where a record names `spikes/` (the spike code directory) or `docs/spikes/` (the spike reports), it now means `experiments/`; `spikes/CLEANUP.md` and `spikes/verify-clean.sh` now mean `experiments/CLEANUP.md` and `experiments/verify-clean.sh`; and a report at `docs/spikes/<row-id>.md` now means `experiments/<row-id>/README.md`. This covers the records that are not edited in place: item 6 of this ADR (`docs/spikes/`), the amendment of ADR 0042 of 2026-12-13 "spikes with no backup" (`spikes/CLEANUP.md`) and PRD PD-100 (`spikes/`). AGENTS.md, IMPLEMENTATION_PLAN, RISK_REGISTER and the PRD outside its decision rows name the new paths. The path-to-class table, CODEOWNERS and the project skills, the spikes skill among them, are consequences carried by the harness change of ticket #51; until that change classifies `experiments/`, the path derives S3 by the fail-closed default.
- **Approval list (item 6).** The wider approval list covers `experiments/` in full: spike code, spike reports, the cleanup procedure and its script. This takes the place of `docs/spikes/` in that list and adds the spike code, which did not need maintainer approval before; it only widens approval.
- **Class (item 2).** The class set for `experiments/` is S2 with maintainer approval: the class spike code had and the approval spike reports had, so no path moves to a lower class or loses approval. The path-to-class table carries it once the harness change of ticket #51 adds the path. `experiments/` is not listed on `main`, so until then it derives S3 by the fail-closed default; this amendment is the decision that sets its class. Unanchored rules still raise a class inside it: an entitlements file under `experiments/` stays S3.
- **Retention.** Before this amendment, AGENTS.md section 6 and IMPLEMENTATION_PLAN 2.1 "Throwaway code" said that spike code is deleted or archived once its report is written, and no record fixed where the archive is. This amendment chooses the archive and fixes its place: the code stays in its experiment folder beside its report, frozen as the record of what was run, and is not changed after the report is written. It is still never moved into `crates/` or `app/`, and no production crate, module or target may depend on it, build it or import it. This places the archive for spike results and code named in IMPLEMENTATION_PLAN 2.2 item 6.

### Evidence

- The instruction to keep experiment code and its explanation together under `experiments/`: the maintainer, 2026-12-14; accepted by the maintainer on 2026-12-20 and recorded as PRD PD-103.
- No spike has run, so no report and no experiment folder exists to move: VERIFIED 2026-12-14 from the files on `main` (`docs/spikes/` holds only its README and template, `spikes/` only its README, `CLEANUP.md` and `verify-clean.sh`).

## Amendment (2026-12-20): Keel review rounds

Accepted with ADR 0058 on 2026-12-20 (PRD PD-102). ADR 0058 adopts Keel at commit `5d5dde27355c46c27100e84824ca8e6a03a27d4b`. The parts of items 1, 2, 3, 4, 5 and 8 named below are replaced, and so are the parts of decisions 1, 2, 3, 4 and 8 that record them, each read with the replacement of its item; every other item and amendment above stays as written and is read with this amendment.

### Replaced

- **Item 1 and decision 1, one required check.** Once `/keel:setup` has run, its ruleset requires `pr-check / check` beside the aggregator check `required`, so `main` has two required checks (PD-97 as amended by PD-102). Where item 1, decision 1 and the record of PD-97 (a) above say "one required CI check" or "the single required CI check", read both checks. The aggregator job stays as item 1 sets it out.
- **Item 3, review process.** Replaced by Keel's review rules at the pinned commit (Keel README, "Review rules"), run with `/keel:review <n>` from a clean checkout of `main` as a login in `project.owners` of `.claude/keel.toml`. Each round runs three reviewers, correctness, security and tests, plus a rules-weakening reviewer when the pull request changes a path of `paths.rules`. One verifier takes every claim and proves or refutes it; a claim counts only with a command that fails at the head, a quoted `path:line` for a defect in text, or the quoted rule of `CLAUDE.md` or `AGENTS.md` it breaks. Only a proven defect counts, small ones included; opinions never count. At most 4 rounds: rounds 1 and 2 review the whole pull request, rounds 3 and 4 the fixes since the previous round (the whole pull request after a rebase), the loop stops at the first clean round, and after a fourth round that is not clean the owner of the project, here the maintainers, decides. A proven defect gets a failing test before its fix, except a fix to text only. A proven defect whose reproduction also fails on the base, in code the pull request does not touch and does not make newly reachable, is not posted and is printed for the maintainers. A new push after a clean round starts a new series at round 1. This replaces the levels (blocker, should-fix, note), the cap of 5 notes, the skeptic and its downgrade rule, the clean-round definition, the after-round-3 rule and the rule on commits after a clean round.
- **Item 4, panel by security class.** Replaced by Keel's fixed seats, the same for every class, with fixed models: the verifier and the security reviewer on Opus; the correctness, tests and rules-weakening reviewers on Sonnet. The records lens, the cryptography and vectors lens and the gate-weakening lens are not seats of a round. The ADR 0042 review record for cryptography is kept as set out below.
- **Item 2, re-derivation by the panel, and the always-on gate-weakening lens for code that carries a guard.** Keel's reviewers do not re-derive the class. The class is derived from the paths as before, and the pull request description check of `.github/workflows/harness.yml` (`.github/scripts/check_pr_body.py`, run as the base commit has it) fails any mismatch between the declared and the derived class, in either direction. So no seat raises the class above the path table for what a change contains, and no seat is asked on every pull request whether it touches cryptography: a change whose content needs a higher class than its paths derive gets it only through a separate pull request that raises the path's class in `.github/path-classes.txt` (raising never needs an ADR, item 2), which someone must think to open. ADR 0058 records this as an accepted compromise with a revisit condition. Code that carries a guard of AGENTS.md section 3 rule 3 still derives at least S2; it is covered by the security reviewer and by the correctness reviewer, which checks breaks of AGENTS.md rules, section 3 rule 3 included, and no longer by a dedicated lens.
- **Item 5, roles and the review record.** The security lead is Keel's security reviewer (Opus). The second reviewer is Keel's correctness reviewer (Sonnet), whose claims the Opus verifier proves. "One reviewer" for S0 and S1 is the Keel round. Maintainer sign-off is unchanged. The record of a round is Keel's round review: one GitHub pull request review of type "Comment" on the head commit, posted by an owner login, whose first line is the marker `<!-- keel-review round=<n> head=<hash> base=<hash> result=<clean|not_clean|stopped> -->` (Keel README, "The round review"). The session that runs `/keel:review` must not be one that wrote, committed or pushed any part of the change (kept from item 5). Item 5's statement that the reviewer agents cannot push to the branch is replaced by Keel's property that a round never changes the branch (Keel README, "The five commands", `/keel:review`); the round runs under an owner login that can push, so no credential bars a reviewer from pushing. The review-record check, when it is built, accepts only such a review submitted by an identity on `.github/review-allowlist.txt` whose marker names the full head commit and `result=clean`; a review from any other identity counts for nothing. It is still not built. Keel counts and runs rounds only under logins in `project.owners` (Keel README, "Review rules"), so an identity on the reviewer allowlist must also be listed in `project.owners` of `.claude/keel.toml` and must differ from the pull request's author; the change that switches the rulesets on settles that identity.
- **Item 8, branches and descriptions.** Branches are named `<type>/<n>-<slug>`, with `<n>` the ticket number and `<type>` one of `feat`, `fix`, `docs`, `refactor`, `test`, `perf` and `chore`, equal to the ticket's Type; harness changes use `chore`. Commit and pull request titles are Conventional Commits titles whose type equals the branch type, and every pull request description names exactly one ticket of this repository written by an owner, with `Closes #n` or `Part of #n`. The commit rule of item 8 (one title line plus the DCO trailer, a cryptographic signature) and the description rule (the S-class, and for S2 and S3 the checklist of AGENTS.md section 8) stay.

### The ADR 0042 review record

A change that touches cryptography still needs the ADR 0042 review record, under the rules of ADR 0042 and its amendments, unchanged. A Keel round does not produce it, and no seat of a round decides whether a change touches cryptography, so that decision is made outside the round: every pull request whose declared or derived class is S3, and every other pull request that its author, a reviewer or the maintainers think may touch cryptography, gets a cryptography decision recorded on the pull request before it merges, either the record or a statement that the change touches no cryptography with its reason, written as set out below. Any doubt counts as touching cryptography; a change that touches it is S3, and where its paths derive a lower class, the path's class is raised in the path table first (item 2 under "Replaced" above). The decision, record or statement, is written by a fresh agent on Opus with high effort that did not author the change, started by a session that did not author it, from the templates of the repository skill `crypto-review`, and it is posted on the pull request as its own comment (PD-58); it names the commit it covers and follows the same head-commit rule as the record below. A change that touches cryptography is S3, so it also needs maintainer sign-off, and it does not merge without the record. Two rules keep the link to merging that the cryptography and vectors lens of item 4 gave, when its blocking finding blocked a clean round: the record names the commit it reviewed, and the pull request merges only with a record on its head commit, so any later commit needs a new record; and a pull request whose latest record lists an open blocking finding does not merge until a new record shows it closed or the maintainers rule on it on the pull request. The decision is a plain comment under the owner login that agent sessions also use, so no session other than one running the `crypto-review` skill posts a comment headed `## Cryptography review record` or `## Cryptography decision`, and before merging the maintainer confirms that the record or statement on the head commit came from a `crypto-review` session the maintainer started (ADR 0058, Consequences, "One account").

### Unchanged

- The classes S0 to S3, the class stated in the description, its derivation from `.github/path-classes.txt` by `.github/scripts/check_path_classes.py`, the higher class where the table or the check is unsure (the table's rule for paths whose content the plan leaves open, and S3 when the base commit has no classifier), and the mismatch blocker (item 2). The raise of the class by what a change contains is not kept (item 2 under "Replaced" above).
- The maintainer-approval paths of item 6, the wider approval list and the gate-evidence rule; maintainer sign-off on every S3 change.
- The ADR 0042 review record for every change that touches cryptography (above).
- The harness paths and the one-concern rule of item 7, checked by the base commit's script. Keel's "Rules paths alone" check runs beside it, and both apply.
- The required aggregator check `required` of `.github/workflows/harness.yml`, which stays required beside `pr-check / check`.
- Commits with the DCO trailer and a cryptographic signature; signed commits on `main`; signed release tags (item 8, PD-97 (c)).
- The merge rule: while the review-record check is not built, the automatic path stays off and maintainers merge every pull request (item 6, decision 5).
- Round records live on the pull request, never in the repository (PD-58).

### Transition

- Pull requests open at adoption keep their branch names through `branches.grandfathered` in `.claude/keel.toml`, are retitled to Conventional Commits titles, name an owner ticket, and get a Keel round 1 over the whole change; rounds under the earlier procedure do not count toward Keel's round number (Keel README, "Adopting Keel in a project"). Every blocker and should-fix that a round under the earlier procedure left open on such a pull request stays open until a Keel round's verifier marks it fixed or the maintainers rule on it on the pull request; the session that runs `/keel:review` is told each such finding by its id (for pull request 34, S3-1 and R3-TLS-1), and a pull request the earlier procedure sent to be split or redesigned is split or redesigned first (Keel README, "Adopting Keel in a project").
- Keel is adopted in three pull requests, each within the one-concern rule of item 7 and merged in this order: the records pull request (ADR 0058, this amendment, the ADR 0054 amendment and their dependents, `AGENTS.md` among them, an ADR set under item 7 (i)), then the harness pull request (`.claude/` and `.github/` files only, among them the settings pin and `.claude/keel.toml`), then the setup pull request that `/keel:setup` opens. The first two together are Keel's adoption pull request 1, split because item 7 lets only `AGENTS.md` and this ADR of the harness paths travel with an ADR (ADR 0058, Security and operational implications 4). Between the records pull request and the harness pull request, `AGENTS.md` on `main` names the `crypto-review` skill and the Keel commands, which are not yet on `main`, and no longer names the `pr-review` skill, which still is; `/keel:review` cannot run, since the settings pin and `.claude/keel.toml` are not on `main`. In that window this amendment, ADR 0058 and this Transition win (AGENTS.md section 2).
- None of the three is reviewed with `/keel:review`, because it reads `.claude/keel.toml` from `main`, it refuses a pull request that does not name exactly one ticket, and Keel's CI check is not yet live. Keel rounds start once the setup pull request has merged. Until then, no other pull request merges, the pull requests open at adoption included, and items 3 to 5 as written above stay in force for these three pull requests: each is reviewed by the panel of item 4 for its class with every lens on Opus, plus the gate-weakening lens on Opus, since each touches a harness path; under the levels, the skeptic, the clean-round definition and the cap of 3 rounds of item 3; by fresh agents started by a session that did not author it (item 5), briefed from those items by hand once the `pr-review` skill is removed; with each round's record posted on the pull request. Nothing merges with an open blocker or should-fix, and after round 3 every open one goes to the maintainers. Each of class S3 also gets its cryptography decision under "The ADR 0042 review record" above, posted the same way, and the maintainer merges it only after a clean round and that decision are recorded on its head commit (ADR 0058, Security and operational implications 4).
- The maintainer answers no to the merge prompt of `/keel:setup` and squash merges the setup pull request by hand, with an explicit title and a body that holds only the `Signed-off-by` trailer, then runs `/keel:setup` again to create the ruleset, because `/keel:setup` merges with GitHub's default squash message, which in this repository holds no trailer (ADR 0058, Security and operational implications 3).
- The repository skill `pr-review`, which carried items 3 to 5, is removed with the adoption. Its cryptography review record template moves to the repository skill `crypto-review`.

## Amendment (2026-12-20): merges by the CTO session

Accepted 2026-12-20 by the maintainers (PRD PD-104). It records the maintainers' ruling of 2026-12-20 on who merges. The list of changes under "What still needs the maintainers" below was drafted by the technical lead from that ruling and is accepted with this amendment. The parts of items 1, 2, 5, 6 and 7, of the Decision section ("Recorded from the PRD rows" and decisions 5, 6 and 7), of the Consequences, of the amendments "state after the harness landed", "experiments folder" and "Keel review rounds" named under "Replaced" are replaced, and the Context, Options considered and Trade-off analysis are read with it as "Replaced" says; every other item and amendment above stays as written and is read with this amendment. Elsewhere in the records, "the amendment of 2026-12-20" without a title means the amendment "Keel review rounds"; this one is cited by its title.

### The ruling

The project has one maintainer, who works with a team of agent sessions. The CTO session is the agent session that holds the technical lead role: it plans the work, starts the sessions that write, review and check each change, and reports to the maintainers. On 2026-12-20 the maintainers ruled that, with their permission, the CTO session does all the merging by itself when everything is clean: the reviews are clean, the tests pass and CI is green. The rule that a maintainer has to merge goes, and the maintainers are brought in only where they are absolutely needed. The same day they delegated starting review and cryptography sessions to the CTO session.

### The merge path

- **The bar.** The CTO session merges a pull request when all of these hold on its head commit: every required check is green (`required`, and `pr-check / check` once `/keel:setup` has made it required); a clean Keel round is recorded (AGENTS.md section 10), from a `/keel:review` session the CTO session started, or, after a fourth round that is not clean, a maintainer ruling to merge is quoted on the pull request; every review thread is resolved; for a pull request whose declared or derived class is S3, or that may touch cryptography, a cryptography decision is recorded (amendment "Keel review rounds", "The ADR 0042 review record"), from a `crypto-review` session the CTO session started, and the latest record lists no open blocking finding, or a maintainer ruling on that finding is quoted on the pull request; and, for a change under "What still needs the maintainers" below, the maintainers' approval is quoted on the pull request.
- **Head commit only.** A round, a cryptography decision and a maintainer approval count only for the head commit they name. A later commit needs each of them again.
- **The merge.** The squash merge is pinned to that head commit (`gh pr merge --squash --match-head-commit <sha>`), with an explicit title and a body that holds only the `Signed-off-by` trailer, as the header of `.github/workflows/harness.yml` directs.
- **Sessions.** The CTO session starts the `/keel:review` and `crypto-review` sessions without waiting for the maintainers. Independence is kept: a session that wrote, committed or pushed any part of a change never runs a round on it and never writes or posts its cryptography decision (item 5, kept by the amendment "Keel review rounds").
- **Confirmation.** Before merging, the CTO session confirms that the round review on the head commit came from a `/keel:review` session it started, that the cryptography decision on the head commit came from a `crypto-review` session it started, and, for a pull request that changes `.github/workflows/`, that the green `pr-check / check` run on the head came from `.github/workflows/keel-pr-check.yml` (ADR 0058, Security and operational implications 1).

### What still needs the maintainers

These changes merge only after a maintainer approval, given to the CTO session in chat for the head commit and quoted on the pull request by the CTO session before the merge:

1. Accepting, superseding or rejecting an ADR.
2. Adding or changing a PD row, or a ruling in PRD section 21.
3. Moving the Keel pin.
4. Changing the dependency allowlist (`deny.toml`, `supply-chain/`, `third_party/ALLOWLIST.md`).
5. Any change that loosens a gate: one that deletes, disables, skips or weakens a check, a test, a hook, a required status check, a ruleset or a CODEOWNERS entry; shrinks a corpus, a fixture or a vector; or lowers a path class (lowering also needs an ADR, item 2).
6. A change whose cryptography decision is a review record, that is a change that touches cryptography: the maintainers sign off the recorded result, as the record template of the `crypto-review` skill leaves it to them.

Maintainers also keep every ruling the records give them: decisions on product and money, the decision after a fourth round that is not clean, a ruling on an open blocking cryptography finding, and every stop-and-ask case of AGENTS.md section 9. Where a change is unsure to fall under a case above, it counts as falling under it.

### Replaced

- **Item 6, the automatic path and "Off until the gates are live", and decision 5.** The merge path above is the automatic path of PD-97 (a) as PD-104 amends it, and it is on from this amendment, although the review-record check is not built: the CTO session does by process what that check would do. "Until then maintainers merge every pull request" no longer holds.
- **Item 6, maintainer approval, the wider approval list and the gate-evidence rule, and decisions 6 and 7.** The CTO session's merge on the bar replaces the maintainers' approval for every path and change on those lists, except the cases above. Removing or weakening gate evidence is case 5, so it still needs the maintainers, and the gate-evidence job still fails such a pull request until its approval mechanism is built.
- **Item 6, CODEOWNERS, and the approval column of `.github/path-classes.txt`.** Both stay as they are and keep marking the paths that define or evidence a gate. They no longer mean that the maintainers approve every pull request on those paths. Changing them is a harness pull request, and removing an entry or lowering a class is case 5.
- **Item 5, maintainer sign-off (S3).** Maintainer sign-off is the maintainers' approval of the cases above; an S3 change outside them merges on the bar.
- **Item 1, stated limit, and the Consequences bullet "agents must not run with them".** The CTO session merges under the owner login, which holds administrator rights, as agent sessions already push and review under it, so agents do run with those credentials. The bypass lists stay empty, so a merge still passes every ruleset. The CTO session never edits a ruleset or a repository setting. An agent identity with no administrator or ruleset-edit rights stays owed (amendment "state after the harness landed", "Agent identity").
- **Item 2, "Derived S3".** "The table derives S3, so maintainer approval applies" is read as: the table derives S3, so the cryptography decision and the cases above apply.
- **Item 7, "Check from the base".** "The workflow file that invokes the script is itself a harness path and needs maintainer approval to change" is read as: a change to it merges by the merge path above, including the cases under "What still needs the maintainers".
- **Decision section, "Recorded from the PRD rows".** The record of PD-97 is read with PD-104.
- **Consequences, second and third bullets.** The maintainers approve only the cases above and merge nothing by hand. Any change outside those cases, S3 included, merges on agent review alone.
- **Amendment "state after the harness landed".** Where it says that the maintainers' merge is the control on what the required check contains, and that "maintainers merge every pull request, and the automatic merge path stays off (item 6, decision 5)", read the CTO session's merge on the bar. The owed item "Enabling the automatic merge path (item 6)" is closed by this amendment. The owed item "Code-owner review enforcement (item 6)" is read as owed only for the cases above: enforcing code-owner review on every CODEOWNERS path would bring back what this amendment replaces, so it needs a new ruling. Every other owed item stays open.
- **Context, Options considered and Trade-off analysis.** They record the reasoning of 2026-12-13 and stay as written. Where they keep maintainer approval for the files that define or evidence a gate, or name maintainer sign-off, read the cases above.
- **Amendment "experiments folder".** Where it puts `experiments/` on the wider approval list and sets its class to S2 with maintainer approval, read: `experiments/` stays marked in the approval column of the path table, and a change there needs the maintainers only in the cases above.
- **Amendment "Keel review rounds".** In "The ADR 0042 review record", "the maintainer confirms that the record or statement on the head commit came from a `crypto-review` session the maintainer started" is replaced by the confirmation above, and the maintainer sign-off of a change that touches cryptography is case 6. In "Unchanged", the maintainer-approval paths, the wider approval list, maintainer sign-off on every S3 change and "maintainers merge every pull request" are replaced by this amendment; the gate-evidence rule stays as case 5. In item 5 under "Replaced", "Maintainer sign-off is unchanged" is read as maintainer sign-off in the cases above.

### Unchanged

- The classes, their derivation from the paths, the higher class when unsure, and the mismatch blocker (item 2).
- The required checks, the empty bypass lists and the rules of the rulesets on `main` (item 1).
- The harness paths and the one-concern rule, checked by the base commit's script (item 7), and Keel's "Rules paths alone" check.
- Keel's round rules, seats and models, and the ADR 0042 review record (amendment "Keel review rounds").
- Commits with the DCO trailer and a cryptographic signature, signed commits on `main`, signed release tags, and the squash merge pinned to the head commit (items 6 and 8).
- Round records and cryptography decisions live on the pull request, never in the repository (PD-58).

### Trade-off

The reason of PD-97 (b), "an agent must not be able to change the gate it is judged by", is kept in part. CI runs the check scripts as they are in the base commit, not as the pull request changes them, but the workflow file that invokes them is a harness path that changes with the pull request (AGENTS.md section 12), so the base-commit run protects the check scripts, not `.github/workflows/`. Every change that loosens a gate, in a workflow file or anywhere else, still goes to the maintainers (case 5). A change to a workflow file that tightens a gate or leaves it as it is is covered only by Keel's rules-weakening reviewer, which reviews every pull request that changes a rules path (ADR 0058), and by its security reviewer.

### Accepted compromises

- A harness pull request that tightens a gate or leaves it as it is, for example one that adds a check or rewords a rule without loosening it, is agent-reviewed and agent-merged.
- For such a change to `.github/workflows/`, the base-commit run of the check scripts gives no protection, so whether it loosens a gate rests on Keel's rules-weakening and security reviewers and on the CTO session.
- No person confirms that a round review or a cryptography decision came from an independent session. The CTO session is that check, and it posts and merges under the same owner login as the sessions it confirms, so GitHub cannot tell them apart. This adds no claim: there is no independent human review (ADR 0042, SEC 11.2).
- Whether a change loosens a gate is judged by the CTO session and the Keel round. A weakened assertion that keeps the file size is named by no check (ADR 0058, Consequences, "Loosening a ticket names") and can be missed by both.
- A change whose content needs a higher class than its paths derive merges on agent review alone. PD-102 (e) and ADR 0058 asked the maintainers to decide how a class is raised by content before the automatic merge path is switched on; PD-104 moves that deadline to M1 entry, so the path is switched on with the question open as PRD OQ-113, and today's rule holds until it is decided: a higher class only by a separate pull request that raises the path's class in `.github/path-classes.txt` (ADR 0058, Consequences, "No raise of the class by content").
- ADR 0058 asked the maintainers to decide again, before the automatic merge path is switched on, whether a new push after a clean round restarts the round count; PD-104 moves that to M1 entry, so the question is open as PRD OQ-114 and Keel's rule holds until it is decided.

### Evidence

- The maintainers' ruling and delegation, given in chat on 2026-12-20, stated above and recorded in PRD PD-104. UNVERIFIED in the repository, since the chat is not in it; the maintainers' approval of the pull request that adds this amendment confirms them.
- The rulesets: "Keel pull request check" requires `pr-check / check` and resolved review threads; "main" requires `required`, signed commits, linear history and squash only, with code-owner review not required and a required approving review count of 0; every bypass list is empty. VERIFIED 2026-12-20 from the GitHub REST API (`GET /repos/quiet-node/kexat/rulesets` and each ruleset by id). Both branch rulesets also set `require_extra_approval_for_unattributed_changes`; what it does to a merge by the CTO session is UNVERIFIED.
- `gh pr merge` takes `--match-head-commit SHA`, "Commit SHA that the pull request head must match to allow merge". VERIFIED 2026-12-20 from `gh pr merge --help`.

### Revisit conditions

- The review-record check is built, or the reviewer identity of item 5 is settled: the confirmation by the CTO session is decided again.
- A change merges that a maintainer approval would have stopped: add its kind to the cases above (never remove a case without a new ruling).
- A second maintainer joins, or outside contributions open (PRD OQ-46).

## Amendment (2026-12-21): Keel round rules

Accepted 2026-12-21 by the maintainers (PRD PD-105). Everything above stays as written and is read with this amendment, with ADR 0058, amendment "Keel round rules".

- **Amendment "Keel review rounds", item 3.** The sentence from "At most 4 rounds" to "decides" is replaced: rounds follow the Keel README, "Review rules", at the pinned commit, with no limit of this repository's own; the loop stops at the first clean round; where Keel runs a round only on the owner's word, the owner is the maintainers, whose word is given in chat and quoted on the pull request, and the CTO session never gives it.
- **Amendment "merges by the CTO session", "The bar" and the rulings the maintainers keep.** "After a fourth round that is not clean" reads "after a round that Keel ends `stopped`".

### Evidence

- The maintainers' ruling of 2026-12-21, recorded in PRD PD-105. UNVERIFIED in the repository, since the chat is not in it; the maintainers' approval of the pull request that adds this amendment confirms it.

## Amendment (2026-12-22): engineering records approved by the CTO session

Accepted 2026-12-22 by the maintainers (PRD PD-112); it takes effect when the pull request that adds it merges with the maintainers' approval for its head commit. It records the owner's decision in chat on 2026-12-22. Everything above stays as written and is read with this amendment. It replaces cases 1, 2 and 6 of "What still needs the maintainers" in the amendment "merges by the CTO session"; the other cases keep their numbers and their wording.

### What the CTO session decides

On the bar of "The merge path", with every one of its conditions unchanged, the CTO session decides these without a maintainer approval, unless the change falls under a case of the next section:

- Accepting, amending, superseding or rejecting an ADR that is an engineering matter.
- Adding or changing a PD row, or a ruling in PRD section 21, that is an engineering matter and changes no PRD requirement.
- Signing off the recorded result of a cryptography review whose record lists no open blocking finding.

Before the merge the CTO session posts a plain comment on the pull request that names the head commit and what it approves. The approval counts only for that commit. The comment carries none of the headings that AGENTS.md section 10 reserves for the `crypto-review` skill and no text that contains `keel-review`. The record names who decided: an ADR status reads "Accepted <date> by the CTO session", and the last column of a PD row reads "CTO session, <date>".

### What still needs the maintainers

- **Case 1, replaced.** Accepting, amending, superseding or rejecting an ADR that is not an engineering matter, or that changes product scope, what the product does for the owner, a security claim of SEC section 11, money, what the project itself runs, installs or stores on the owner's Mac (spikes, guests, tools and test accounts, for example), or any use of the owner's real data. The design of the product is not in the Mac case by itself, although the product runs on that Mac and stores data there.
- **Case 2, replaced.** Adding or changing a PD row, or a ruling in PRD section 21, that is not an engineering matter, or that changes any item of case 1; changing a PRD requirement (any ID of PRD sections 7 to 13, for example FR, NFR or SEC, and every AC); and deciding an escalation (E-nn).
- **Cases 3, 4 and 5, unchanged.** Moving the Keel pin, changing the dependency allowlist, and any change that loosens a gate.
- **Case 6, replaced.** Signing off the recorded result of a change that touches cryptography when its record lists an open blocking finding. The maintainers' ruling on that finding stays required, as before.
- **Limits of this amendment.** A change that narrows this list, or relaxes a rule of AGENTS.md, a guard of its section 3 rule 3, a limit that any record sets on the CTO session, or a rule of the merge or review process, needs maintainer approval, whichever record states the rule or limit and whichever record carries the change. AGENTS.md section 9 already keeps the rules of that file with the maintainers; the whole limit is stated here so that the CTO session cannot widen its own authority.

The stop-and-ask cases of AGENTS.md section 9 stay with the maintainers, except that a new decision that is an engineering matter and falls under none of the cases above goes to the CTO session. A new dependency, a new process boundary, a new claim, a spike result that contradicts the design, a doubt about whether something is a guard, and a disagreement between documents that the priority order does not settle are still raised to the maintainers. Where a change is unsure to fall under a case, it counts as falling under it. A decision that falls under a case above is never an engineering matter, however technical it is; every record that uses the term with PD-112 is read that way.

### Read with this amendment

- **Text that names the maintainers as the one who decides.** Many records written before this amendment say that maintainers accept, approve, confirm, decide or rule on something: a status or an amendment of an ADR that is still Proposed, a row of PRD section 21, the implementation plan, the testing strategy. Such a decision moves to the CTO session only when it is one of the three kinds under "What the CTO session decides" and falls under none of the cases above; every other one, and every one that is unsure, stays with the maintainers. A row about a guard of AGENTS.md section 3 rule 3 (for example the write limits) therefore stays with the maintainers when its answer would relax that guard. Every other condition of the text, for example a recorded cryptography review with no blocking finding or a deadline, stays as written.
- **The paragraph "Maintainers also keep every ruling the records give them" of the amendment "merges by the CTO session".** The rulings it lists stay with the maintainers: product and money, the decision after a round that Keel ends `stopped`, an open blocking cryptography finding, and the stop-and-ask cases of AGENTS.md section 9 with the one exception above. For any other ruling the records give them, the bullet above applies.
- **Amendment "merges by the CTO session".** Where it, the amendment "Keel review rounds" or ADR 0058 refers to the cases that still need the maintainers, or to maintainer sign-off, read the cases above. Case numbers cited elsewhere (3 for the pin, 5 for a loosened gate) are unchanged.
- **ADR 0042.** Its amendment of 2026-12-22 says who signs off the recorded result of a cryptography review.

### Accepted compromises

- The CTO session can decide a record that it wrote or whose writing it directed. Independence then rests on the fresh reviewers of the Keel round and, where cryptography may be touched, on the fresh agent of the `crypto-review` skill. This adds no claim: there is no independent human review (ADR 0042, SEC 11.2).
- Whether a record is an engineering matter is judged by the CTO session. The rule for unsure changes and the review round limit a wrong judgement; no check enforces it.

### Evidence

- The owner's decision, given in chat on 2026-12-22, recorded in PRD PD-112. UNVERIFIED in the repository, since the chat is not in it; the maintainers' approval of the pull request that adds this amendment confirms it.

### Revisit conditions

- The CTO session decides a record that falls under a case above: the split is decided again.

## Amendment (2026-12-22): Keel review rules

Accepted 2026-12-22 by the maintainers (PRD PD-114); it takes effect when the pull request that adds it merges with the maintainers' approval for its head commit. By the owner's decision in chat on 2026-12-22, Kexat follows Keel's review rules as they are at the pinned commit. Everything above stays as written and is read with this amendment, with ADR 0058, amendment "Keel review rules".

- **Amendment "Keel review rounds", item 3.** Two passages are replaced: from "Each round runs three reviewers" to "opinions never count", and from "A proven defect gets a failing test" to "is printed for the maintainers". In their place, the Keel README, "Review rules", at the pinned commit sets which reviewers and verifier a round runs, what counts as a finding and its proof, which findings block, which need a fix or a test, and which are posted; `/keel:review` at that commit opens and resolves the review threads. This repository adds no rule of its own to these. A defect that Keel does not post because it predates the change is reported to the maintainers.
- **Amendment "Keel review rounds", items 4 and 5.** Keel's seats and models stay the same for every class. The models that item 4 and item 5 name are the ones Keel asks for; the Keel README, "Review rules", at the pinned commit says which they are. Keel's security reviewer stays the security lead and its correctness reviewer the second reviewer. Where Keel runs a round with the verifier alone, over problems still open, those two roles are filled by the earlier rounds of the same series that ran the reviewers. In item 5, the reference to "The five commands" of the Keel README is read as its section `/keel:review`.
- **Test-first list, unchanged.** The replaced sentence about a failing test before a fix restated Keel and covered review findings only. The test-first list of AGENTS.md section 4 (TESTING_STRATEGY section 1) is a separate rule and stays in full: code on that list gets its failing tests, vectors or fuzz harness first, also when the code fixes a review finding.
- **Merge bar.** A clean round is a round that Keel ends clean at the pinned commit, a round with the verifier alone included. The CTO session's confirmation before a merge that the round came from a `/keel:review` run covers every earlier round of the series that the clean round relies on, not only the last one. Every other condition of the merge rule, and every case that needs the maintainers, stays.
- **Pin moves.** When a pin move changes Keel's review rules, the new rules apply here from its merge, with no amendment. Every pin move needs the maintainers' approval (AGENTS.md section 8).

### Accepted compromises

- Keel may rule that a proven defect of a minor kind does not block, so such a defect can merge unfixed. The maintainers accept this with each pin move.
- A session setting can make a seat run on another model than the one Keel asks for (Keel v0.3.0 README, "Review rules", "Models"). No check of this repository enforces the model.

### Evidence

- The owner's decision, given in chat on 2026-12-22, recorded in PRD PD-114. UNVERIFIED in the repository, since the chat is not in it; the maintainers' approval of the pull request that adds this amendment confirms it.
- The Keel README, "Review rules", states what counts, its proof, what is posted and how a defect is fixed, both at v0.2.1 (commit `3b7551ffbc560636d0819ac992d3e286d34b8423`), where every posted defect blocks, and at v0.3.0 (commit `d9d3a1f936a861eb60fb78bb6a3f3771935e8906`), which sorts proven defects into blocking and non-blocking ones and asks no fix for the second kind. VERIFIED 2026-12-22 by reading both.
- At v0.2.1 every round runs the reviewers and the verifier. At v0.3.0 `/keel:review <n> --recheck` runs a round with the verifier alone, over the problems still open, only when the diff of the round's scope is empty, and it counts as a round. Both versions ask for Opus for the verifier and the security reviewer and for Sonnet for the other reviewers. VERIFIED 2026-12-22 by reading both READMEs and `skills/review/review.py` at both commits.

## Amendment (2026-12-22): sign-off of cryptography the CTO session wrote

Accepted by the maintainers through their approval, for its head commit, of the pull request that adds it; it takes effect when that pull request merges. Everything above stays as written and is read with this amendment. It adds one condition to case 6 of the amendment "engineering records approved by the CTO session" and changes no other case, no condition of the merge bar and no other limit on the CTO session.

- **Case 6, extended.** The maintainers sign off the recorded result of a change that touches cryptography when its record lists an open blocking finding, or when the CTO session wrote any part of the change.
- **What the CTO session decides.** Its third item reads: signing off the recorded result of a cryptography review whose record lists no open blocking finding, on a change of which the CTO session wrote no part.
- **Records.** PRD PD-113 (a) records this rule, and the ADR 0042 amendment of the same name says who signs off.
- **Reason.** The bar on a session that wrote any part of a change covers writing and posting its cryptography decision (ADR 0042), not signing off the recorded result. Without this amendment the CTO session could sign off the record of a cryptographic change it wrote itself, and the sign-off would add no independence.
- **Accepted compromise, read with this amendment.** The compromise that the CTO session can decide a record it wrote no longer covers the sign-off of a cryptography record. It still covers an ADR, a PD row or a ruling that is an engineering matter and falls under none of the maintainer-approval cases, and the sign-off of a cryptography record on a change whose writing the CTO session directed but of which it wrote no part. No check enforces the new condition: the CTO session states it, and a change that is unsure to fall under it counts as falling under it.
- **Evidence.** The cryptography review record on pull request #137, non-blocking finding 1, recommends that this case stays with the maintainers.
- **Revisit.** The review-record check or a separate agent identity can tell which session wrote a change: the condition can then be checked.

## Amendment (2026-12-22): procedural rulings by the CTO session

Accepted by the maintainers through their approval, for its head commit, of the pull request that adds it (PRD PD-113); it takes effect when that pull request merges. It records the owner's decision in chat on 2026-12-22 that routine engineering rulings stay with the CTO session. Everything above stays as written and is read with this amendment. It relaxes two limits on the CTO session and no other.

- **Split of an ADR pull request.** When one pull request would exceed the Keel review diff limit (AGENTS.md section 5 step 5), the CTO session rules that the dependents may land in linked pull requests. The ruling is a plain comment on the ticket that names the linked parts. The condition, the order (merged back to back, right after the ADR pull request) and the approvals each pull request needs do not change.
- **Word for a further round.** Where Keel runs a round only on the owner's word, the CTO session gives that word. It is a plain comment on the pull request that names the head commit, and it allows one round. No other session gives it. In the amendment "Keel round rules", the part on item 3 that makes that word the maintainers' and says that the CTO session never gives it no longer applies.
- **What stays with the maintainers.** The ruling to merge after a round that Keel ends `stopped`, and every case and ruling that the amendments "engineering records approved by the CTO session" and "sign-off of cryptography the CTO session wrote" leave with them. Where an earlier amendment says that the decision after such a round stays with the maintainers, read: the ruling to merge. A further round is not a clean round: the merge bar still needs a clean one or that ruling.
- **Form.** Neither comment carries a heading that AGENTS.md section 10 reserves for the `crypto-review` skill or text that contains `keel-review`.
- **Accepted compromise.** A `stopped` round no longer brings in a person before the next round, so a long series can run on the word of an AI session. Every `stopped` round stays posted on the pull request, and no number of rounds merges a change that is not clean. No check enforces who gives either ruling.
- **Evidence.** The owner's decision, given in chat on 2026-12-22, recorded in PRD PD-113. UNVERIFIED in the repository, since the chat is not in it; the maintainers' approval of the pull request that adds this amendment confirms it.
- **Revisit.** The CTO session gives the word for repeated rounds on one pull request without the open findings shrinking, or a split leaves a merged ADR without its dependents.

## Amendment (2026-12-24): approval of a decision, not of a commit

Accepted by the maintainers (PRD PD-129); it takes effect when the pull request that adds it merges, and that pull request itself still merges under the rule as it stood before. It records the owner's decision in chat on 2026-12-24. Everything above stays as written and is read with this amendment. It changes what a maintainer approval is and one point of the sign-off of cryptography. It changes no case that needs the maintainers and no other condition of the merge bar.

### The rule

- **One decision on the substance.** For a change under the cases that need maintainer approval, the maintainers decide the substance once, in chat, in plain words. The CTO session then merges the text that carries exactly that decision. An approval of the exact head commit is no longer needed, except the maintainers' own sign-off of a cryptography record, which still counts only for the head commit it names (see Unchanged).
- **Comment before the merge.** The CTO session posts a plain comment on the pull request that names the head commit, the decision and its date, and states that the text matches the decision and goes no further. A later commit needs a new comment, not a new decision, as long as the text still carries exactly the decision. The comment carries none of the headings that AGENTS.md section 10 reserves for the `crypto-review` skill and no text that contains `keel-review`.
- **Beyond the decision, or in doubt.** If the text goes beyond the decision, or there is doubt whether it matches, the CTO session asks the maintainers before it merges.
- **Sign-off of cryptography.** The CTO session signs off a cryptography record that lists no open blocking finding also when the change carries rulings that the CTO session gave. It does not sign off a change whose text it wrote or committed itself, in whole or in part: that stays with the maintainers. In the amendment "sign-off of cryptography the CTO session wrote", "wrote any part of the change" is read that way.

### Read with this amendment

- **Amendment "merges by the CTO session".** In "Head commit only", the words on a maintainer approval no longer apply, except to the maintainers' own sign-off of a cryptography record; a round and a cryptography decision still count only for the head commit they name. In "The bar", "the maintainers' approval is quoted on the pull request" is read as the comment above, except for that sign-off, and the first sentence of "What still needs the maintainers" is read with the rule above.
- **Every other text on maintainer approval.** Where an item, an amendment or another record says that a maintainer approval is given for a head commit, counts only for it or is quoted on the pull request, read the rule above, except for that sign-off. The texts that say how an earlier amendment or row was accepted are history and stay.

### Unchanged

- The list of cases that need the maintainers, and the rule that a change that is unsure to fall under a case counts as falling under it.
- The green required checks, the clean Keel round and the resolved review threads on the head commit.
- The cryptography decision on the head commit, written by a separate session that wrote no part of the change.
- The maintainers' own sign-off of a cryptography record stays as it was: they give it on that record, after it exists and for the head commit that merges, and it is quoted on the pull request before the merge with that head commit and the record it covers. A decision given earlier on the substance does not stand in for it, and a new record needs a new sign-off.
- An open blocking cryptography finding and a merge after a round that Keel ends `stopped` go to the maintainers, and their ruling is quoted on the pull request as before.
- The CTO session's own approval of an engineering record, which counts only for the head commit it names (amendment "engineering records approved by the CTO session").

### Accepted compromises

- Whether a text carries exactly the decision is judged by the CTO session, so a text that goes further by mistake can merge without the maintainers having seen it. The rule for doubt and the Keel round limit this, and the comment leaves a record to check afterwards; no check enforces it. This adds no claim: there is no independent human review (ADR 0042, SEC 11.2).
- The CTO session can sign off the cryptography record of a change that carries out its own ruling. The record itself comes from a fresh agent, started by a session that wrote no part of the change.

### Evidence

- The owner's decision, given in chat on 2026-12-24, recorded in PRD PD-129. UNVERIFIED in the repository, since the chat is not in it.

### Revisit conditions

- A merged text is found to go beyond the decision that its comment names.

## Amendment (2026-12-24): the ruling of 2026-12-20 in plain words

Accepted 2026-12-24 by the maintainers. It changes the wording of one paragraph and of the reference to it, and no decision.

- **What changes.** In the amendment "merges by the CTO session", section "The ruling", the quotation of the maintainers is replaced in place by the plain wording that PRD PD-104 carries for the same ruling. In the Evidence section of that amendment, the reference to the quotation now says that the ruling is stated above. No other text above changes.
- **Why in place.** AGENTS.md section 5 step 4 keeps the text of an accepted ADR and adds a dated amendment. An amendment alone would leave the quotation in this file, so the maintainers granted a one-time exception to that step for accepted records that quote what they said in chat. In this file it covers these two places only, and it sets no general rule.
- **Meaning.** Who merges, the merge bar and the cases that need the maintainers stay as the amendments above set them.
- **Evidence.** VERIFIED 2026-12-24 (PRD PD-104): the row states the same ruling, with the same date, in the wording used here. The earlier text stays readable in the Git history of this file.

## Amendment (2026-12-24): the round count question is closed

Records a decision that the maintainers already gave, PRD PD-105 (b) of 2026-12-21; it decides nothing new. Everything above stays as written and is read with this amendment.

- **PRD OQ-114.** The amendment "merges by the CTO session" says that the question whether a new push after a clean round restarts the round count is open as PRD OQ-114. That question is closed: PD-105 (b) settles it, and review rounds follow the Keel README, "Review rules", at the pinned commit. ADR 0058, amendment "the round count is settled", holds the detail.
- **Still open.** PRD OQ-113, how a class is raised for what a change contains, stays with the maintainers, with today's rule holding until they decide.

## Amendment (2026-12-24, PD-141): rulings recorded in plain words

Accepted by the maintainers (PRD PD-141); it takes effect when the pull request that adds it merges. It records the owner's decision in chat on 2026-12-24 that the owner's chat messages are never put into the repository or the project. Everything above stays as written and is read with this amendment. It changes the form of a record and who writes it, and no other rule.

- **The rule.** A maintainer ruling, word, approval or sign-off that a rule wants on a pull request is recorded there in plain words, with its date. The record never contains the chat text itself. The next point says what else every record names. Where a rule asks for more, for example the cryptography record that a sign-off covers, the record names that too.
- **Who writes the record.** Only the CTO session or a maintainer writes the record of a maintainer ruling, word, approval or sign-off. A record that anyone else writes does not count: no pull request merges and no review thread is resolved on it. The record names the head commit, the date and what the ruling covers, so that the maintainers can compare it later with what they decided. Naming the head commit does not tie a ruling to that commit where the rules above do not. When the CTO session doubts that its words match the ruling, it asks the maintainers first. This point comes from the CTO session (2026-12-24) and only tightens the owner's decision, since it limits who may write a record and adds to what the record names.
- **How the texts above are read.** Where an amendment above says that a maintainer ruling, word, approval or sign-off "is quoted on the pull request", or is quoted "as before", read: is recorded there by the rule above. This covers "The bar" and "What still needs the maintainers" of the amendment "merges by the CTO session", the amendment "Keel round rules", and "Read with this amendment" and "Unchanged" of the amendment "approval of a decision, not of a commit". Every other record that asks for such a quotation is read the same way.
- **Unchanged.** Who approves what, the cases that need the maintainers, when a ruling is needed, and every other condition of the merge bar. What a rule above wants a ruling to name is still named. A quoted line or rule of a repository file, which Keel's review rules ask for as proof, is not a chat text and stays. The texts that say how an earlier amendment or row was accepted are history and stay.
- **Accepted compromise.** A reader of the pull request sees the substance of a ruling and its date, not its wording, so no third party can compare the record with the original. The CTO session is trusted to state the ruling correctly. That trust already existed for its comment on an approval (amendment "approval of a decision, not of a commit"); this amendment extends it to every recorded ruling, word and sign-off, a ruling to merge without a clean round included. It is the price of not quoting, and it stays. All agent sessions post under the one owner login, so the pull request does not prove who wrote a record, and no check enforces this rule.
- **Evidence.** The owner's decision in chat on 2026-12-24 (PRD PD-141). UNVERIFIED in the repository, since the chat is not in it.
- **Revisit.** A recorded ruling is found to differ from what the maintainers decided, or a record is found that neither the CTO session nor a maintainer wrote.

## Amendment (2026-12-24, PD-144): who decides a technical question

Accepted by the maintainers (PRD PD-144); it takes effect when the pull request that adds it merges. It records the owner's decision in chat on 2026-12-24. Everything above stays as written and is read with this amendment.

### The rule

The CTO session decides a purely technical question even where a record names the maintainers as its decider. This holds for every kind of ruling a record asks for, not only for the three kinds of the amendment "engineering records approved by the CTO session": a note in the implementation plan or a choice that a spike row leaves open, for example.

A question is purely technical when it is an engineering matter and neither the question nor the answer given falls under a case that stays with the maintainers. These always stay with them:

- product scope and what the product does for the owner;
- money;
- a security claim of SEC section 11;
- what runs on or is installed on the owner's Mac, in the sense of case 1 of the amendment named above;
- any use of the owner's real data;
- any change that loosens a safety rule, a guard, a gate or a test. Softening a pass criterion of a spike or a limit of a release gate is such a change;
- every other maintainer-approval case of AGENTS.md section 8.

That a record names the maintainers is not by itself a reason to count a question as unsure. Any other doubt counts as falling under a case, as before.

This is one rule for reading every record. The rows and texts that name the maintainers are not edited one by one.

### How a decision is recorded

The CTO session records each decision it takes under this rule in one plain comment on the ticket or pull request it concerns, or in one PD row, before the change that relies on it merges. The record names:

1. the question, and the record that holds it;
2. the ruling;
3. the reason;
4. why neither the question nor the ruling falls under a case that stays with the maintainers.

A comment carries none of the headings that AGENTS.md section 10 reserves for the `crypto-review` skill and no text that contains `keel-review`. The record does not replace the ADR flow: a change to an ADR, a PD row or a ruling in PRD section 21 still lands by pull request on the bar of the merge rule, with the approval comment that the amendment "engineering records approved by the CTO session" asks for.

### Limits that the CTO session adds

These three points come from the CTO session (2026-12-25), not from the owner's decision. They only tighten that decision, since each narrows what the CTO session may decide or how it may record it.

- **A question that may touch cryptography.** A ruling of the CTO session on such a question, under this rule or as an engineering matter under PRD PD-112, is never given in a plain comment alone. It lands by a pull request that writes it into the record it concerns or into a PD row. That pull request gets a cryptography decision (AGENTS.md section 10) that covers the ruling itself, whatever the class of the pull request, and nothing rests on the ruling before it merges. This also holds for a ruling presented as a reading of the records, for a finding that a spike result does not contradict the design, and for a choice that a spike row leaves open, for example which TLS provider `F2/S-6` tries first. Any doubt counts as touching cryptography.
- **A failure of `F1/SP-14` or `F1/SP-16`.** What follows from it stays with the maintainers (AGENTS.md section 6), whatever mechanism is proposed instead, one that the CTO session judges equally strong included.
- **PRD OQ-109 (the value-seal nonce).** Its row says that no agent decides it. The CTO session is an agent session, so the question stays with the maintainers.

### Three questions decided with it

The owner decided three open questions in the same decision, each as its record recommended: PRD OQ-113 (a class is raised only through the path table; ADR 0058, amendment of 2026-12-24 on that rule), PRD OQ-146 (the 0.1 versions of the spike gates) and part (2) of PRD OQ-107 (a guest result counts for the bounds of `F2/S-6` (55 seconds plus 1 second) and `SA/S-23` (one minute); both in the ADR 0059 amendment of 2026-12-24 that cites PD-144). Parts (1) and (3) of PRD OQ-107 stay open.

### Read with this amendment

- **Amendment "engineering records approved by the CTO session", bullet "Text that names the maintainers as the one who decides".** A decision named there also moves to the CTO session when it is none of the three kinds, if it is purely technical as defined above. The rest of the bullet stands: every other condition of the text stays, and a row about a guard stays with the maintainers when its answer would relax that guard.
- **The same amendment, the stop-and-ask cases of AGENTS.md section 9.** A disagreement between documents that the priority order does not settle, and a spike result that contradicts the design, go to the CTO session when the question is purely technical, a failure of `F1/SP-14` or `F1/SP-16` excepted. For these two only, being a case of section 9 does not by itself make the question fall under the section 8 case "settles a case section 9 sends to maintainers"; every other case still applies to it. A new dependency, a new process boundary, a new claim and a doubt whether something is a guard are still raised to the maintainers.
- **The paragraph "Maintainers also keep every ruling the records give them".** It keeps product and money, the ruling to merge after a round that Keel ends `stopped`, and an open blocking cryptography finding with the maintainers. For any other ruling, the rule above applies.
- **Text that calls PRD OQ-113 open.** Read: closed by PRD PD-144, with the rule of ADR 0058 kept.

### Unchanged

- The list of maintainer-approval cases in AGENTS.md section 8, word for word, with a change to a PRD requirement and the decision of an escalation (E-nn) among them. One case reaches less far than before: the one that points to section 9 no longer covers a purely technical disagreement between documents or a purely technical spike result that contradicts the design. It is narrowed by that and nothing else.
- "A change that is unsure to fall under one of these cases counts as falling under it."
- Every limit that a record or the maintainers set on the CTO session, the Keel pin and the dependency allowlist: they stay the maintainers' to change.
- The maintainers' own sign-off of a cryptography record on a change of which the CTO session wrote any part, their ruling on an open blocking cryptography finding, and their ruling to merge after a round that Keel ends `stopped`.
- No agent session other than the CTO session decides an engineering matter.

### Accepted compromises

The CTO session itself judges whether a question is purely technical and whether it may touch cryptography, and no check enforces either. The record of each decision makes the first judgement visible, so that the maintainers can check it later and reverse it; for the second, any doubt counts as touching cryptography.

### Evidence

The owner's decision in chat on 2026-12-24 (PRD PD-144). UNVERIFIED in the repository, since the chat is not in it.

### Revisit conditions

- A recorded decision turns out to have fallen under a case that stays with the maintainers.
- A second maintainer joins the project.

## Amendment (2026-12-25): kept stop-and-ask cases and doubts about cryptography

Accepted by the CTO session (2026-12-25); it takes effect when the pull request that adds it merges. Everything above stays as written and is read with this amendment. Both points concern the amendment "who decides a technical question". The first completes a sentence and changes no decision. The second only tightens: it gives the CTO session nothing and takes one judgement away from it.

- **The kept stop-and-ask cases.** That amendment reads the paragraph "Maintainers also keep every ruling the records give them" and lists what the paragraph keeps with the maintainers. The list leaves out the stop-and-ask cases of AGENTS.md section 9, which the bullet before it keeps. Read the list with them: the paragraph also keeps those cases with the maintainers, except the two that the bullet before it moves to the CTO session when the question is purely technical, and with the exception for `F1/SP-14` and `F1/SP-16` that the same bullet states. A new decision that is an engineering matter and falls under none of the maintainer-approval cases still goes to the CTO session, as the amendment "engineering records approved by the CTO session" says (PRD PD-112).
- **A doubt about cryptography that someone else states.** When any session, reviewer or maintainer states in a plain comment on the ticket or pull request a doubt whether a question touches cryptography, the question counts as touching it, and the CTO session does not set the doubt aside on its own judgement. A ruling given on that question in a plain comment alone, before the doubt or after it, carries nothing, and nothing rests on it, work done earlier included, until a pull request with a cryptography decision that covers the ruling has merged.

**Accepted compromise.** No check enforces the second point, and it helps only when someone reads the record and speaks up. The CTO session still makes the first judgement alone when nobody states a doubt.

**Revisit conditions.** A ruling that touched cryptography was given in a plain comment and nobody stated a doubt.

## Amendment (2026-12-25): M1 entry without the review-record check

Accepted by the maintainers (2026-12-25); it takes effect when the pull request that adds it merges. Everything above stays as written and is read with this amendment.

Item 10 makes a live review-record check a condition for the start of M1. That check, which would block a merge without a clean review record, is still not built. By the maintainers' decision of 2026-12-22 only a report-only version of it was cancelled, a CI report that would have blocked nothing (ticket #95, closed as not planned). On 2026-12-25 the maintainers decided that a live review-record check is no longer a condition for the start of M1. This amendment does not cancel the check.

- **Item 10 and decision 8.** The M1 entry added by this ADR is: the going-public checklist is done; the rulesets are on with an empty bypass list; the required check is live. No other entry criterion of M1 changes (IMPLEMENTATION_PLAN sections 2.7 and 7.1), and this amendment does not say that M1 entry is met.
- **Items 1 and 5, decisions 1 and 4, and "Item 5, roles and the review record" in the amendment "Keel review rounds".** Where these passages say that the required check includes the review-record check, or what that check accepts when it is built, they stay the design of a check that does not exist yet. Until it exists, the CTO session confirms each round by process.
- **Passages that keep the merge path off until the check is on.** These are item 6 ("Off until the gates are live"), decision 5, the owed item "Enabling the automatic merge path (item 6)" of the amendment "state after the harness landed", and the merge rule that the amendment "Keel review rounds" keeps. The amendment "merges by the CTO session" already replaced them on 2026-12-20 (PRD PD-104); nothing in them waits for the check.
- **Amendment "state after the harness landed".** The owed item "Review-record check (items 1 and 5)" stays open, and the start of M1 no longer waits for it. The reason that the entry "M1 entry (item 10)" gives for "Not met" no longer applies. The owed item "Reviewer identities (item 5)" is unchanged.
- **What stays.** Every merge still needs a clean review round recorded on the head commit or, after a round that Keel ends `stopped`, a recorded maintainer ruling to merge. The CTO session confirms before each merge that the round is recorded and came from a `/keel:review` run (AGENTS.md sections 8 and 10; amendment "merges by the CTO session"). The required checks, the rulesets and the cryptography decision are unchanged.

**Accepted compromise.** Nothing on the server stops a merge without a clean round, and M1 starts in that state. The control is the CTO session's confirmation, which is process and not a technical gate (RISK_REGISTER R-95).

**Evidence.** Ticket #95 asked for a CI report that blocks nothing, and it was closed as not planned on 2026-12-22 by the decision that its last comment records: VERIFIED 2026-12-25 from the GitHub REST API (`GET /repos/quiet-node/kexat/issues/95` and its comments). The review-record check is not built: VERIFIED 2026-12-25 from the files under `.github/` on `main`. The maintainers' decision of 2026-12-25 was given in chat: UNVERIFIED in the repository, since the chat is not in it.

**Revisit conditions.** A pull request merged with neither a clean round nor such a ruling on its head commit, or the review-record check is built.

## Amendment (2026-12-30): no macOS leg for a change of documents alone

Accepted by the maintainers (2026-12-30); it takes effect when the pull request that adds it merges, and the workflow changes only after that. Everything above stays as written and is read with this amendment.

**Context.** The `rust` job of the harness workflow runs the Rust checks on Linux and on macOS for every pull request. macOS runners are scarce: a job has waited up to an hour for one, or got none. A change of text alone then waits for a test of code that it does not touch.

**Decision.** By the maintainers' decision of 2026-12-30, the `rust` job leaves out its macOS legs for a pull request that changes only documents, within these limits:

- **A closed list that fails closed.** The documents are the `.md` files under `docs/`, and `README.md`, `CONTRIBUTING.md` and `SECURITY.md` at the root, each as a plain file, and both paths of a rename are judged. `docs/format/`, where the format document is to publish the test vectors (ADR 0016 rule 14), is not on the list. Every other path is not a document: settings, checks, workflows, scripts, code, test vectors and everything that the build or a test reads are never documents. A mixed change, a rename out of the list, an empty change or a diff that cannot be read runs the macOS legs.
- **Every other check still runs** on such a pull request, the Linux leg included. No other job changes.
- **`main` is always tested on macOS**, whatever changed.
- **The rule has tests, and a run takes it from the base commit,** not from the pull request.
- **The required check stays as item 1 sets it.** A left-out leg is not created, so no job is skipped. A job that is skipped, cancelled or failed still fails the required check.
- **A macOS failure on `main` after such a merge, or a macOS leg there that gives no result, is handled at once,** before the next merge.
- **A path leaves the list with the code that reads it.** A later code or test on macOS that reads one of these files takes that path off the list in the same change. A test fails on a plain reference to one of them from the code of the workspace; it does not see a path that the code builds at run time.

**Details from the CTO session.** The exact list of files, the rule on plain files and renames, and the form of the rule: a choice of the legs of the matrix, so that the required check needs no exception.

**Not chosen.** A macOS job of its own that the workflow skips: the required check would then have to accept a skipped job.

**Consequences.** Such a pull request merges without a macOS run of its own. It changes no code, so the code it is merged onto is that of `main`, which every push run tests on macOS.

**Evidence.** The maintainers' decision of 2026-12-30: UNVERIFIED in the repository, since it was given outside it.

## Amendment (2026-12-30): the review-record check

The rule under "Login of a reviewer" was accepted by the maintainers on 2026-12-30. The rest is Proposed until the CTO session accepts it under PRD PD-112, with an approval comment that names the head commit of the pull request that adds this section; accepted with that comment. Apart from the confirmation below, it takes effect when the job `review-record` is on `main`. Everything above stays as written and is read with this amendment.

The job `review-record` of `.github/workflows/harness.yml` is the review-record check of items 1 and 5. The job `required` needs it, so the required check is red while the job finds no valid record. "What it proves" and "Accepted compromise" below name what it does not see.

- **Review round.** The newest Keel round is `clean`, and its marker names the head commit and the merge base.
- **Cryptography.** For class S3, and for every pull request on which a cryptography decision was once posted, the newest decision names the full head commit. It says that the change touches no cryptography, or it is a review record that lists no open blocking finding, in the exact words of the templates of the `crypto-review` skill. A blocking finding is closed by a newer review record, not by a statement. A comment of a listed login that starts with `## Cryptography` is read as a decision even when the rest fits no template; it is then not valid, and the job does not fall back to an older one.
- **Maintainer ruling.** A ruling to merge counts when its comment starts with `## Maintainer ruling to merge`, has the line ``Head commit: `<all 40 characters>` ``, was posted after the record it covers, which names the same head commit, and has the line `Covers: review round that is not clean`, the line `Covers: open blocking cryptography finding`, or both. It covers nothing else. It covers a round that Keel ended `stopped`, or one that ended `not_clean` when at least six rounds stand on the pull request (amendment "at most six review rounds"); it covers no earlier round. The job counts every posted round and knows no exception, so the CTO session makes sure, before it records such a ruling, that six rounds count under that amendment. Who may write such a comment does not change.
- **Login of a reviewer.** A round, a decision or a ruling counts only when a login of `.github/review-allowlist.txt` posted it, read from the base commit. That login may be the login that opened the pull request, because the project has one GitHub account. What item 5 asks of the reviewing agents does not change.
- **Start.** The workflow `review-record-rerun.yml` starts the job again when a review or such a comment of the repository owner arrives.

**What it proves.** A listed login posted, for exactly this head commit, a clean record or a ruling that covers what is not clean. It proves nothing beyond that:

- Every agent session posts under the same login. So the job cannot tell who made a record or whether a review ran. It stops mistakes, not an agent that forges a record on purpose.
- GitHub runs the workflow files as the pull request has them, and the branch rules know the required check only by its name. On a pull request that changes, adds or removes a file under `.github/workflows/`, a green result therefore says nothing about the record.
- Below class S3, a missing decision on a change that may touch cryptography goes unnoticed when none was ever posted.
- It does not see whether a review record was signed off, or whether a newer record answers the findings of an earlier one.

So the confirmation by the CTO session before each merge stays (amendment "merges by the CTO session"). It does not rely on the green result: just before the merge the CTO session reads the records on the pull request itself, and it checks each of these points:

- **Records.** The newest round is clean for this head commit and the current merge base. The newest cryptography decision, where one is needed, names this head commit, lists no open blocking finding and, if it is a review record, is signed off as the merge rule asks. A valid ruling to merge may cover a record that is not clean.
- **Origin.** The items under "Confirmation" in that amendment hold, as later amendments have changed them (a round may come from any `/keel:review` run). In addition, the CTO session or a maintainer wrote each ruling to merge, and it rests on a decision that the maintainers gave, for a sixth round on their advance decision and its conditions (amendment "at most six review rounds").
- **Earlier findings.** Every blocking finding of an earlier cryptography review record is shown as closed in the newest one or has a ruling of the maintainers for this head commit.
- **Workflow files.** Where the pull request changes a file under `.github/workflows/`, `harness.yml` still has the only job named `required`. That job runs always, needs every other job of the file, `review-record` included, and fails unless each of them succeeded. The change does not remove or loosen the job `review-record` or `review-record-rerun.yml`.

These points apply from the merge of the pull request that adds this section, as far as the files and jobs that they name exist.

This adds no claim: there is no independent human review (ADR 0042, SEC 11.2).

**What it replaces.**

- Item 5: "never by the author of the change", where it is read as a rule about the login that posts a record.
- Amendment "Keel review rounds", item 5, and the comment in `.github/review-allowlist.txt`, which changes with the job: that a login on the allowlist "must differ from the pull request's author", and that the check is not built. A listed login still has to be in `project.owners` of `.claude/keel.toml`.
- Amendment "state after the harness landed": the owed items "Review-record check (items 1 and 5)" and "Reviewer identities (item 5)" are closed.
- Amendment "M1 entry without the review-record check": its statements that the check does not exist. M1 entry does not change.
- Amendment "merges by the CTO session", first revisit condition: it is met, and the confirmation stays, for the reason above.

**Accepted compromise.** When the job cannot be started again, the required check keeps its last result, so a later round that is not clean, or a later review record with an open blocking finding, can leave it green. The point "Records" of the confirmation covers this.

**Evidence.** The project has one GitHub account that opens pull requests and posts reviews: VERIFIED 2026-12-30 from the GitHub REST API (the last 60 merged pull requests have one author; the rounds and decisions of the last 30 were posted by the same login). With the earlier rule on the login the check could never pass. The maintainers' decision of 2026-12-30 was given in chat: UNVERIFIED in the repository, since the chat is not in it.

**Revisit conditions.** Before the public release, a second GitHub account for reviews is looked at again. A pull request merges without a valid record.

## Amendment (2026-12-30, PD-183): at most six review rounds

Accepted by the maintainers (2026-12-30, PRD PD-183); it takes effect when the pull request that adds it merges. Everything above stays as written and is read with this amendment.

**Context.** Keel lets a series of rounds go on without end. One pull request took eleven, and its last rounds turned up only small points while finished work waited.

**Decision.**

- **Limit.** Six review rounds are the most that a pull request gets. Every posted round counts, whatever its number in Keel's own series and also when a clean one came before it, except a round that "Rounds that do not count" below leaves out. The word of the CTO session for a further round (amendment "procedural rulings by the CTO session") reaches no further than the sixth that counts.
- **Sixth round without a clean result.** Keel may end it `stopped` or `not_clean`; both are treated alike. For this case the maintainers have ruled in advance that the change may merge, provided that the CTO session has looked at each finding still open and finds the merge safe. It opens a ticket for every one of them. Its ruling comment follows the amendment "the review-record check" (`Covers: review round that is not clean`), names the head commit of that round and this decision, and lists the findings with their tickets.
- **Otherwise.** Where the merge is not safe, or the CTO session is unsure, the maintainers decide how the pull request goes on. They also decide when the branch has to change after the sixth round, because the new head commit then has no round. A branch that only takes in `main` after a clean sixth round may have its next round, which does not count. The advance ruling holds for the sixth round alone: when any round after it is not clean, whether it counts or not, the maintainers decide. If they allow one more round, the job reads it like any other.
- **Cryptography.** The advance ruling never reaches a blocking finding that a cryptography review record holds open. That finding is for the maintainers to rule on, after any round.
- **What stays.** Every other condition of the merge rule, the maintainer-approval cases included. When Keel ends an earlier round `stopped`, a merge still needs a ruling of the maintainers for that pull request.

**Detail from the CTO session.** A merge counts as unsafe while an open finding could expose a secret or a key, weaken a guard of AGENTS.md section 3 rule 3, lose data, or loosen a gate. The same holds for an open finding about cryptography, except one that the cryptography review record for this head commit names and rates as not blocking. The first sentence applies to that finding too.

**Rounds that do not count.** By the maintainers' decision of 2026-12-31, a round is left out of the six when it only repeats a clean one for a newer `main`: since the clean round the branch has taken in `main` and nothing else. A conflict of that merge that is solved by hand is a change of the author, so the round after it counts.

**What it replaces.** The rule in the amendment "Keel round rules" and in ADR 0058 that this repository sets no round limit of its own (PRD PD-105 (b)), and, for a sixth round only, the rule that the ruling to merge is given for each pull request (PD-105 (d), PD-113). Where an earlier record lets a ruling to merge follow only a round that Keel ends `stopped`, a sixth or later round that is not clean counts too. Where it leaves that ruling with the maintainers, they have given it for a sixth round, within the limits above. This holds for every restatement of the merge bar in this ADR and in ADR 0058.

**Accepted compromise.** A small known defect can reach `main`. It has a ticket, and the CTO session judges alone that it is safe.

**Evidence.** Keel numbers its rounds from 1 again after a clean round, and ends a round 5 or later that is not clean as `stopped`, so the sixth round of a pull request can end either way: VERIFIED 2026-12-30 from the Keel README at the pinned release and from the round markers of pull requests #438 (eleven rounds) and #439. The maintainers' decision of 2026-12-30 was given in chat: UNVERIFIED in the repository, since the chat is not in it.

**Revisit conditions.** A defect that was merged this way turns out not to be safe, or Keel gets a round limit of its own.


## Amendment (2026-12-31): one check keeps the rules paths apart

Accepted by the maintainers (2026-12-31); it takes effect when the pull request that adds it merges. Everything above stays as written and is read with this amendment.

**Context.** Item 7 is checked twice: by the script of this repository and by Keel's required "Rules paths alone" check (ADR 0058). Keel's check covers every harness path that is a file or a folder. The script adds the `[lints]` and `[profile.*]` tables of every `Cargo.toml`, and there it stops a normal change: every package has to carry `[lints] workspace = true`, so a pull request that adds a package changes such a table together with other settings and code.

**Decision.** By the maintainers' decision of 2026-12-31:

- **The script and its step in CI are removed.** The one-concern rule is the rule that Keel checks: a pull request that changes a path of `paths.rules` in `.claude/keel.toml` changes nothing outside that list. This replaces "One concern" and "Allowed co-travel" of item 7.
- **The list that Keel reads is pinned.** A test fails when `paths.rules` lacks a harness path of AGENTS.md section 12 or another name of such a file that a program reads (for example `rust-toolchain`), or when that section and the test name different ones.
- **The two kinds of tables are no harness paths any more.** A test pins `[workspace.lints]` and `[profile]` of the root `Cargo.toml` instead: it accepts listed values only.
- **Checks still run from the base commit.** What item 7 says of its script holds for the scripts of the `checks` job, as the harness workflow already does it. The test of the two tables is no such script: it runs as the pull request has it, with the other tests, and holds because a pull request that changes the test cannot change `Cargo.toml`. The tests run with `python3 -I`, so a file at the root of the repository cannot stand in for a module of Python.
- **A test file is removed by name.** The `script-tests` job fails when a test of the base commit is missing at the head. The step now holds a list of full paths whose removal the maintainers have approved, today `.github/scripts/test_harness_paths.py` alone. Each name needs their approval and stands in an amendment of this ADR. The next pull request takes it out again, and no name is listed in advance. A name has effect only while nothing is at its path.

**What is no longer checked.**

- That a change of a `[lints]` or `[profile.*]` table stands alone. In the workspace a test demands the levels of the root manifest from every member, and Cargo reads profiles from the root manifest only. The manifests under `fuzz/` and `experiments/` are outside the workspace, so only review sees a change of these tables there.
- That the harness files stay apart from the decision records and the design documents. `paths.rules` lists both, so one pull request may now change a workflow and an ADR that is not about it.
- That a change of a `Cargo.toml` which alters no setting, such as a comment, stands alone.
- What a push to `main` brings. The script also ran after each merge; Keel's check judges the pull request only. The ruleset lets nothing reach `main` except by a pull request that passed it.

**Unchanged.** The other harness paths of item 7, the path classes, the merge rule with its maintainer-approval cases (a lowered lint level is one), and every other check.

**Consequences.** The test is a rules path and `Cargo.toml` is not, so a change of a pinned setting takes three pull requests: list the new value beside the old one, change `Cargo.toml`, take the old value off the list. Until the third one merges, the test accepts both values.

**Not chosen.** An exception in the script for a new package: it keeps a second check for work that Keel's check does.

**Evidence.** The maintainers' decision of 2026-12-31: UNVERIFIED in the repository, since it was given outside it. Cargo ignores `[profile.*]` in the manifest of a member: VERIFIED in The Cargo Book, chapters "Workspaces" and "Profiles" (https://doc.rust-lang.org/cargo/reference/workspaces.html, https://doc.rust-lang.org/cargo/reference/profiles.html), read 2026-12-31. `pr-check / check` and a pull request are required on `main`, with no bypass: VERIFIED 2026-12-31 from the rulesets of the repository.

## Amendment (2026-12-31): one git hook in place of the local agent hooks

Accepted by the maintainers (2026-12-31); it takes effect when the pull request that adds it merges. Everything above stays as written and is read with this amendment.

**Context.** Layer 2 of item 1 was two agent hooks with their own test script, about 2,300 lines of shell. They read the command line of an agent to find out what a commit would hold, and they kept a second copy of the secret patterns of CI, which a test held equal to the first. Every new way to write a command needed new code there.

**Decision.** By the maintainers' decision of 2026-12-31:

- **`commit-checks.sh`, `stop-checks.sh` and `test-hooks.sh` are removed**, with their entries in `.claude/settings.json`. The rules there that deny a push stay.
- **One git hook replaces them:** `.claude/hooks/pre-push`. Git runs it before a push, of an agent and of a person alike. For each ref that the push brings it runs three scripts of CI on the commits that are not yet in `main`: `check_secrets.py`, `check_commits.py` and `lint_text.py`. The first two judge each commit, and the text lint judges what the push adds to `main` in the end, all as in CI. So each rule stands in one place, and it makes no difference which command made a commit. The hook takes the scripts from `origin/main` and not from the checkout, as CI takes them from the base, so a branch cannot change the check that judges it. It refuses the push when a script finds something, is missing or fails, and when `origin/main` is missing or is not the newest `main` of the remote. A deleted ref, and a ref whose commits are all in `main`, bring nothing to judge.
- **Each clone installs it** with the commands of AGENTS.md section 4. The hook is copied, and `core.hooksPath` never points into the checkout, because git would then run every hook that a branch brings.
- **Its test runs in CI** with the tests of the check scripts. A second test, `test_agent_settings.py`, takes over what `test-hooks.sh` tested of `.claude/settings.json`: which pushes the rules there deny, and that Keel, pinned to one commit, is the only plugin.
- **The list of approved paths** in the step on missing tests (amendment of the same day on the rules paths) now holds `.claude/hooks/test-hooks.sh` alone, approved by the maintainers. The earlier name is out.

**A found secret.** The scan runs first and shows the place, the kind and at most the first 4 characters; the other checks, which can show a whole line, run only after it has passed. The hook does not judge a commit when it is made, so a secret can stay in a local commit until the push is tried. A later commit that deletes the value does not help, because the scan reads each commit: the author makes the commit that holds it again, with `git commit --amend` or `git rebase -i origin/main`. The old commit stays in the clone until git cleans up, so a real value counts as exposed.

**What is no longer checked on the machine of the author.**

- `cargo fmt` and `cargo check` before a commit, and Clippy and the tests before an agent ends its turn. The `rust` job runs them on every pull request.
- That a commit is signed. The ruleset of `main` requires signed commits.
- Any commit before it is pushed: the old hooks stopped a fault at the commit, the new one stops it at the push.
- A push with `git push --no-verify`, and a push from a clone that has not installed the hook. The `checks` job judges every commit of a pull request, but only after the push: a secret in such a commit has then left the machine and counts as exposed.
- The message of an annotated tag. The hook judges the commits of a tag, as CI does.
- The word "co-authored-by" in a title, and "generated with" in a title that does not start with it. Below the title every line with these words is still refused.

**Unchanged.** Layer 1, layer 3 and every check in CI.

**Not chosen.** A `commit-msg` hook: it runs earlier, but `git cherry-pick`, `git revert` and `git rebase` do not run it, and it would have to work out what git is about to commit from the options of each command. A hook with patterns of its own: two lists would have to be kept equal. A ready-made hook manager: one more outside program on every machine, for one file.

**Evidence.** The maintainers' decision of 2026-12-31: UNVERIFIED in the repository, since it was given outside it. The behaviour of the hook: VERIFIED by `.github/scripts/test_pre_push_hook.py` (2026-12-31).
