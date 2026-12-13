# ADR 0047: Engineering process and project harness: review panel, merge gates and harness paths

## Status

Proposed 2026-12-13. Records PRD PD-57 (maintainers, 2026-12-09), PD-96 and PD-97 (maintainers, 2026-12-13); PD-58 applies throughout. The number was reserved for this subject on 2026-12-09. Carries dated amendments of 2026-12-13 to ADR 0036 and ADR 0042 (commands set at M1; repository public before M1).

## Date

2026-12-13

## Context and problem

PD-57 set the review process (reviewers by kind of change, at most 3 rounds, at most 5 notes a round, nitpicks never block, every finding with a file, a line and a concrete failure) and the model routing, and left both to be written down with the project harness. PD-58 keeps working notes and review rounds out of the repository. Neither is yet a rule an agent or a merge gate can follow.

Most code in this project will be written by AI coding agents (RISK_REGISTER R-47). AGENTS.md section 8 asks for a "security lead review", a "second reviewer" and a "maintainer sign-off", but the project has one maintainer and no paid reviewer (PD-46, ADR 0042), so these roles have no defined holder. Section 8 also says "branch protection requires signed commits and passing gates", which does not say whether "signed" means the DCO `Signed-off-by` trailer (PD-55) or a cryptographic signature, nor which gates. Written guidance alone does not hold an agent: a model can misread or skip it. And an agent that can edit the check, the hook or the rule that judges its own change can weaken the gate it is judged by.

Standard GitHub-hosted runners, macOS included, are free and unlimited only on public repositories; on a private repository they draw on the included usage and are then charged. Server-side merge rules on GitHub's Free plan are, by the maintainers' check of 2026-12-13, available only for public repositories (Evidence, where this is labelled). The plan kept the repository private until release (IMPLEMENTATION_PLAN M9) and placed LICENSE, the DCO sign-off check and CI in M1. With zero budget (PD-46) the maintainers ruled that the repository goes public before M1 (PD-96) and set the merge authority and commit signing rules (PD-97).

## Requirements and constraints

- AGENTS.md section 3: rule 2 (no change to a decision without an ADR), rule 3 (never weaken a guard), rule 5 (no third-party build-time code; new tools are admitted by ADR), rule 6 (sign-off, title-only commits), rule 7 (no em dashes); section 5 (ADR flow); section 8 (classes S0 to S3 and the S2 and S3 checklist).
- PD-46 and ADR 0042: zero cost; no independent human review of the code; SEC 11.2 and the README state that the project is not independently audited. This ADR makes no new claim.
- PD-54: test tiers and coverage floors, unchanged. PD-55: DCO sign-off on every commit. PD-57: review caps and model routing. PD-58: no working notes, review rounds or personal names in the repository.
- ADR 0027: third-party actions pinned by commit SHA, releases built from a git tag, protected release environments. ADR 0044: the dependency allowlist, cargo-deny and cargo-vet.
- PRD OQ-46 is open: until it is answered no outside contribution is accepted (the stricter IMPLEMENTATION_PLAN M9 gate).

## Options considered

1. **Three enforcement layers (guidance, local hooks, server-side merge gates), automatic merge of low-risk changes, and maintainer approval for the gate itself and for S3 changes (chosen).**
2. **Guidance only (AGENTS.md and skills):** no setup cost, but nothing stops a model that skips or misreads a rule.
3. **Maintainer review and merge of every pull request:** the strongest human control, but one maintainer becomes the bottleneck on every docs and test change, and approval at that volume turns into a formality. Kept for the subset where it matters (PD-97 (b)).
4. **Keep the repository private until release and run the gates locally:** a private repository pays for hosted macOS runner time past the included usage and, by the maintainers' check, gets no server-side merge rules on the Free plan; a paid plan breaks PD-46.

## Trade-off analysis

Each layer covers a gap in the one before it. Guidance tells an agent what is expected but cannot enforce it. Local hooks run on the author's machine and stop most mistakes before a commit, but anyone who controls that machine can bypass them, so they catch errors, not an adversary. Server-side rules on `main` cannot be bypassed from the author's machine and are the only layer that binds a merge. Automatic merge on a green required check plus a clean review round keeps the maintainer out of routine changes; maintainer approval is kept for the paths that define the gate (so an agent cannot loosen the rule that judges it), for the decision records and the dependency allowlist, and for S3 changes. Going public early costs some exposure of design and spike work before code exists; the project is open source (AGPL-3.0) and the documents already hold no secret (AGENTS.md section 3 rule 4), and a history scan runs before the flip.

## Security and operational implications

### 1. Three enforcement layers

- **Layer 1, guidance:** AGENTS.md and the project skills (a pull request review skill follows in a later change). A model can ignore it; layers 2 and 3 exist for that reason.
- **Layer 2, local gates:** Claude Code hooks under `.claude/`: a commit check that runs before each commit, and a stop check that runs before an agent ends its turn. What each checks is set by the change that adds it. Each hook has tests, and those tests run in CI.
- **Layer 3, merge gates:** one required CI check on `main`, an aggregator job that depends on every other job and fails when any of them fails, is cancelled or is skipped, so a skipped job never reads as a pass; and repository rulesets on `main` (pull request required, the aggregator check required, signed commits required, no force push, no deletion, squash merge only).

### 2. Review process (PD-57)

- **Reviewers by kind of change:** the panel in item 3.
- **Rounds:** round 1 reviews the whole change against its base. Each later round reviews only the commits added since the head commit of the previous round. A pull request gets at most 3 rounds, and the count never restarts, including after new commits, a rebase or a reopened pull request.
- **Findings:** a round reports at most 5 findings in all. Every finding names a file and a line and a concrete failure: the input, state or sequence that goes wrong and what then happens. A finding without them is not counted.
- **Levels:** **blocker** (a concrete failure of correctness or security, a broken hard rule of AGENTS.md section 3, or a record that becomes false; fixed before merge), **should-fix** (a real, bounded failure; fixed before merge), **note** (information; never blocks). Nitpicks (style or wording preference with no failure) are not findings and never block.
- **Skeptic:** an independent Opus agent with fresh context, never one of the reviewers of that round, tries to refute each blocker and should-fix. A refuted finding is dropped and the refutation is recorded; a finding that survives stands.
- **Clean round:** a round on the head commit whose surviving findings include no blocker and no should-fix.
- **After round 3:** a blocker or should-fix that still survives goes to maintainers, who rule; the pull request does not merge on the automatic path until they do.
- **Records:** round records live on the pull request, never in the repository (PD-58).

### 3. Review panel by security class

The class is the one stated in the pull request description (AGENTS.md section 8). A pull request that meets several classes gets the union of their panels.

| Class | Panel (model) |
|---|---|
| S0 | Records lens (Sonnet): references resolve, the documents agree in the priority order of AGENTS.md section 2, no claim outside SEC 11, PD-58 respected |
| S1 | Correctness lens (Sonnet); tests and simplicity lens (Sonnet) |
| S2 | Correctness lens moves to Opus; tests and simplicity lens (Sonnet); security and hostile-input lens (Opus) |
| S3 | The S2 panel plus a cryptography and vectors lens (Opus); the skeptic always runs; the review record of ADR 0042 is required where cryptography is touched |

A pull request that touches a harness path (item 7) always also gets a gate-weakening lens (Opus), which asks whether the change loosens, skips or bypasses any check, hook, rule, ruleset or required approval.

### 4. Roles in a project with one maintainer

- **Security lead and second reviewer (AGENTS.md section 8, S2 and S3):** filled by the security and hostile-input lens and the Opus correctness lens, each an independent reviewer agent with fresh context that did not author the change and cannot push to its branch. The second reviewer of an allowlist entry (ADR 0044) is filled the same way, and the entry also needs maintainer approval (item 5).
- **One reviewer (S0, S1):** filled by the panel of item 3.
- **Maintainer sign-off (S3):** the maintainers' approval of PD-97 (b).
- **What this does not give:** no independent human review of the code. The reviewer agents may share blind spots with the agents that wrote the change. This is the position of ADR 0042 and SEC 11.2 (not independently audited), unchanged; no new claim is made.

### 5. Merge rules (PD-97)

- **Automatic path (PD-97 (a)):** a pull request merges without maintainer action when the required aggregator check is green on its head commit and a clean review round is recorded on that same commit. The squash merge is pinned to that head commit, so a commit pushed after the review cannot merge with it.
- **Maintainer approval (PD-97 (b)):** required for a pull request that touches any harness path (item 7), `docs/adr/`, `docs/product/PRD.md` or the dependency allowlist (`deny.toml`, `supply-chain/`, `third_party/ALLOWLIST.md`), and for every S3 change. An approval counts only for the head commit it was given on. Reason: an agent must not be able to change the gate it is judged by.
- **Mechanism (UNVERIFIED):** GitHub does not count a pull request author's own approval, so the way the rulesets require a maintainer approval on agent-authored pull requests (for example a separate agent identity) is UNVERIFIED and is settled in the change that switches the rulesets on.
- **Accepted gap:** until the rulesets are on, PD-97 (b) is enforced only by layers 1 and 2.

### 6. Model routing (PD-57)

Opus for security-sensitive and high-stakes work, Sonnet for other code and docs, Haiku for searches; work that may be security-sensitive counts as security-sensitive. Every agent spawn names its model and its effort level.

### 7. Harness paths and the one-concern rule

- **Harness paths:** `AGENTS.md`, `.claude/`, `.github/`, `.cargo/`, `scripts/`, `deny.toml`, `supply-chain/`, `third_party/ALLOWLIST.md`, `rust-toolchain.toml`, `clippy.toml`, every `[lints]` and `[profile.*]` table in any `Cargo.toml`, and this ADR.
- **One concern:** a pull request that touches a harness path changes nothing else.
- **Allowed co-travel:** (i) an ADR pull request may carry its dependents under AGENTS.md section 5 step 5: the ADR files and `docs/adr/README.md`, AGENTS.md, the PRD, SA, SEC, TM, the risk register and the implementation plan; (ii) a dependency admission may carry `Cargo.toml` and `Cargo.lock` with the allowlist files.
- **Check from the base:** the script that enforces this rule runs in the version from the pull request's base commit, so a pull request cannot weaken its own check. A change to the list above is itself a harness-path change.

### 8. Commits, branches and pull request descriptions

- **Commits (PD-97 (c), AGENTS.md section 3 rule 6):** every commit carries the DCO `Signed-off-by` trailer (PD-55) and a cryptographic signature; the message is a single title line plus the trailer. `main` requires signed commits. Release tags are signed, and releases are built from a tag only (ADR 0027).
- **Branches:** named `<type>/<slug>`, for example `docs/adr-0047-engineering-process`.
- **Pull request descriptions:** state the S-class and, for S2 and S3, answer the checklist of AGENTS.md section 8.

### 9. CI tooling owed

The coverage tool, the secret scanner (for the history scan before going public and for pull requests), the toolchain and sanitizers the fuzz runs use, and the installers used by GitHub Actions are named in no record yet. Each is admitted by its own ADR when first needed (AGENTS.md section 3 rule 5). This ADR decides none of them; the history scan of the going-public checklist is the first need.

### 10. Milestones and the going-public order (PD-96)

- **M0:** the Phase 0 spikes, plus this ADR and the harness (hooks, skills, a harness-only CI workflow, rulesets) and the going-public checklist.
- **Going-public checklist, in order:** a secret scan of the full history; LICENSE, a README with the "not independently audited, no warranty" text (PD-46 (d)), SECURITY.md and CONTRIBUTING.md, each true for a public repository (CONTRIBUTING.md says no outside contribution is accepted until OQ-46 is answered); the visibility flip; then rulesets, secret scanning, push protection and private vulnerability reporting switched on.
- **M1:** the Cargo workspace and production CI (T1, T2, cargo-deny, cargo-vet and the checks of IMPLEMENTATION_PLAN 3.4). Product code still waits for M1 entry; the spike rules and the PD-54 tiers are unchanged, and T2 moves to hosted macOS runners once the repository is public, as PD-54 already says.

## Evidence

- Maintainers' rulings: PD-57 (2026-12-09), PD-96 and PD-97 (2026-12-13).
- Hosted runners: "Use of the standard GitHub-hosted runners is free and unlimited on public repositories"; for private repositories they draw from included compute and are then charged. VERIFIED 2026-12-13 at https://docs.github.com/en/actions/reference/runners/github-hosted-runners (also cited by ADR 0042).
- Private vulnerability reporting is for public repositories. VERIFIED 2026-12-13 at https://docs.github.com/en/code-security/security-advisories/working-with-repository-security-advisories/configuring-private-vulnerability-reporting-for-a-repository
- Protected branches, required reviewers and code owners in private repositories are listed for the paid Pro and Team plans. VERIFIED 2026-12-13 at https://docs.github.com/en/get-started/learning-about-github/githubs-plans
- The ruleset rules "Require signed commits", "Require status checks to pass before merging" and "Require a pull request before merging" exist. VERIFIED 2026-12-13 at https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/available-rules-for-rulesets
- Which plans give rulesets on which repository visibility: the rulesets page (https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/about-rulesets, read 2026-12-13) refers to Team and Enterprise customers but does not state the Free plan case in one sentence. Rulesets on a public repository under the Free plan rest on the maintainers' check of 2026-12-13 and are UNVERIFIED in this ADR until they are switched on.
- Secret scanning "runs automatically for free" on public repositories. VERIFIED 2026-12-13 at https://docs.github.com/en/code-security/secret-scanning/introduction/about-secret-scanning. Push protection on a public Free repository: UNVERIFIED (not stated on that page).
- How a maintainer approval is required on agent-authored pull requests, and whether a squash commit made by GitHub keeps a valid signature and the DCO trailer: UNVERIFIED until the rulesets change.

## Decision

The engineering process of PD-57 is enforced in three layers: guidance, local Claude Code hooks with tests in CI, and server-side merge gates (one required aggregator check and rulesets on `main`). Reviews follow item 2 with the panel of item 3, filled by independent reviewer agents as in item 4. A pull request merges without maintainer action on a green required check and a clean review round on its head commit; harness paths, the decision records, the dependency allowlist and S3 changes also need maintainer approval (PD-97). Harness-path pull requests carry one concern, checked from the base commit. Every commit carries the DCO trailer and a cryptographic signature. The repository goes public during M0, before M1, by the going-public checklist (PD-96).

## Consequences and accepted compromises

- No independent human review of the code; the panel is agents (ADR 0042, SEC 11.2 unchanged).
- The one maintainer approves every harness, ADR, PRD, allowlist and S3 pull request, which bounds how fast those can move.
- Until the rulesets are on, maintainer approval and the one-concern rule rest on guidance and local hooks only.
- The design documents and spike results are public before any product code exists.
- No outside contribution is accepted until OQ-46 is answered, though the repository is public.
- Each CI tool still needs its own ADR before use (item 9).

## Revisit conditions

- A second maintainer joins: fill the security lead and second reviewer roles with people for S2 and S3.
- Outside contributions open (OQ-46): review the panel, DCO enforcement and CI approval rules for outside authors.
- The project moves to a paid plan: rulesets on a private repository and other approval mechanisms become available.
- A defect merges that a rule of this ADR should have stopped: tighten the rule (never loosen it without a new ADR).
