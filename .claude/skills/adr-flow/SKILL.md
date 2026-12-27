---
name: adr-flow
description: "Kexat decision records and document hierarchy. Use when code, a spike result or a review needs to differ from an ADR, a PD row, SA or SEC; before writing or amending a file in docs/adr/; when two documents disagree; when you need to know which document wins; when raising a PD row or an open question through PRD section 21; and when writing repository text (names, roles, working notes)."
---

# ADR flow

## Overview

How a decision changes in this repository, and which document wins when they disagree. Each rule is quoted or closely paraphrased from [AGENTS.md](../../../AGENTS.md) sections 2, 3 and 5 and from [ADR 0047](../../../docs/adr/0047-engineering-process-and-harness.md). The record wins over this file; never restate a rule more loosely than its source.

"No change to a decision without an ADR. If code needs to differ from an Accepted ADR, a PD row, SA or SEC, write the ADR first (section 5). Do not 'fix it quietly' in code." (section 3 rule 2)

## When to Use

- Code, a spike result or a review needs to differ from an Accepted ADR, a PD row, SA or SEC.
- Two documents disagree.
- You are about to edit anything under `docs/adr/`.
- You found a question no document answers, or a change that touches a decision row (PD-nn), an escalation (E-nn) or a PRD requirement.
- A change needs a new dependency, a new process boundary or a new claim (these need an ADR: section 3 rule 5, rule 9, section 9).
- Writing repository text that names a person or a role.

## Process

"Use this whenever code, a spike result or a review needs to differ from a decision." (section 5)

1. **Stop.** "Do not implement the difference. Record what you found and which document it contradicts."
2. **Check the register.** Search the ADR index (`docs/adr/README.md`), the risk register (`docs/architecture/RISK_REGISTER.md`, open concerns) and PRD section 21: "The question may already be open with an owner."
3. **Write the ADR** "as `docs/adr/NNNN-slug.md` with the next free number, in the existing MADR style: Status, Date, Context and problem, Requirements and constraints, Options considered, Trade-off analysis, Security and operational implications, Evidence, Decision, Consequences and accepted compromises, Revisit conditions. Evidence is labelled VERIFIED (source and date) or UNVERIFIED. Status starts as **Proposed**."
4. **Never edit an accepted ADR in place.** To change one, add a dated Amendment section (the original text stays) or write a new ADR that supersedes it, set the old status to "Superseded by NNNN", and update `docs/adr/README.md` (section 5 step 4).
5. **Update dependents in the same pull request:** "SA section 14 and the affected section, SEC (and SEC 11 if a claim changes, with TM synced), TM rows, the risk register, and the PRD if a requirement changes. When one pull request would exceed the Keel review diff limit (300000 bytes of diff or 150 files, set in Keel's review script), the dependents may land in linked pull requests merged back to back right after the ADR pull request, with the CTO session's ruling for that split recorded as a plain comment on the ticket (PD-113)."
6. **Review and rulings.** "The CTO session accepts or rejects an ADR, and decides a decision row (PD-nn) or a PRD section 21 ruling, that is an engineering matter under the merge rule of section 8 (PD-112); maintainers accept or reject every other one. A change that falls under the maintainer-approval cases of that rule, an escalation (E-nn) or a PRD requirement is raised to maintainers through PRD section 21, never decided by an agent. No agent session other than the CTO session decides an engineering matter. Keep working on other items while it is pending. A purely technical question goes to the CTO session even where a record names the maintainers as its decider (section 8, merge rule, PD-144)."
7. "Code that depends on the change merges only after the ADR is Accepted."

"Open questions stay in PRD section 21 only. Do not create other lists of open questions." (section 5)

### Which document wins (section 2)

"When documents disagree, the higher one wins. Do not guess: stop and raise it (section 5)."

1. `docs/adr/` (ADRs): decisions, with their amendments. "An ADR's own Status section wins over any index or summary."
2. `docs/product/PRD.md`: requirements (FR, NFR, AC, PD, OQ). "Section 21 is the only register of open questions."
3. Architecture and security documents: SYSTEM_ARCHITECTURE (SA), SECURITY_ARCHITECTURE (SEC), THREAT_MODEL (TM), IMPLEMENTATION_PLAN, TESTING_STRATEGY, RISK_REGISTER (risks, open concerns and spike gates), TECHNICAL_RESEARCH.

- "ADRs that are Proposed or pending an open question in PRD section 21 proceed on the stated recommendation; do not treat them as confirmed in user-facing text."
- "Facts you recall from memory are UNVERIFIED. Check Apple behaviour, Rust crate behaviour and crate audit claims against a fresh primary source or a spike result before relying on them."
- "Spike names are always qualified (`F1/SP-1`, `F2/S-6`, `SA/S-1`, `TM/SP-10`) because IDs collide across documents."

### Status words (ADR index key)

Accepted, Proposed, Pending, Amended, and "Superseded by NNNN" are defined in the [ADR index](../../../docs/adr/README.md) status key. "Where this index and an ADR file differ, the ADR file wins" (index, as AGENTS.md section 2 also says).

### Who may decide, and the harness rule

- An ADR, a decision row (PD-nn) or a PRD section 21 ruling that is an engineering matter under the merge rule of AGENTS.md section 8 is decided by the CTO session, and by no other agent session. "A change that falls under the maintainer-approval cases of that rule, an escalation (E-nn) or a PRD requirement is raised to maintainers through PRD section 21, never decided by an agent." (section 5 step 6) "A change that is unsure to fall under one of these cases counts as falling under it." (section 8)
- "A purely technical question goes to the CTO session even where a record names the maintainers as its decider (section 8, merge rule, PD-144)." (section 5 step 6) Before anyone decides one, read the merge rule of section 8 (what counts as purely technical, how the decision is recorded and what a question that may touch cryptography needs) and the last paragraph of section 9 (what stays with the maintainers).
- An ADR pull request merges by the merge rule of AGENTS.md section 8, including its maintainer-approval cases, and may carry its dependents; ADR 0047 is itself a harness path (AGENTS.md sections 8 and 12).
- "A pull request that touches a harness path changes nothing else, with two exceptions: an ADR pull request may carry its dependents under section 5 step 5 (the ADR files and the ADR index, this file, the PRD, SA, SEC, TM, the risk register and the implementation plan), and a dependency admission may carry `Cargo.toml` and `Cargo.lock` with the allowlist files." (section 12) Keel's "Rules paths alone" check has no dependency-admission exception (section 12), so a dependency admission lands as two pull requests, the allowlist files first.
- "Raising a path's class never needs an ADR; lowering one does (ADR 0047)." (section 8)

### Repository text (PD-58)

- PD-58: "Working notes and review rounds stay out of the repository. Documents name two roles: 'the owner' (the person using Kexat) and 'maintainers' (the project)." (PRD, PD-58 row)
- ADR 0047 restates PD-58 as "no working notes, review rounds or personal names in the repository". So: write "the owner" and "maintainers", never a person's name; no session notes; no review-round records in files ("Round records never go in the repository", AGENTS.md section 10). A record that the CTO session decided says so: the ADR status reads "Accepted <date> by the CTO session" and the last column of the PD row reads "CTO session, <date>" (ADR 0047, amendment "engineering records approved by the CTO session").
- No em dashes in code, comments, docs, commits or PR text (section 3 rule 7). Commits: "Every commit uses `git commit -s` and carries a cryptographic signature; `main` requires signed commits, and release tags are signed (PD-97 (c)). The commit message is a single title line plus the `Signed-off-by` trailer ... No attribution footers." (section 3 rule 6)

## Common Rationalizations

| Thought | Answer |
|---|---|
| "The code only needs a tiny difference from the ADR." | Section 3 rule 2: write the ADR first. Do not fix it quietly in code. |
| "I will fix the typo in the accepted ADR directly." | Section 5 step 4: never edit an accepted ADR in place; add a dated Amendment or supersede it. |
| "The index says Accepted, so it is." | Section 2: an ADR's own Status section wins over any index or summary. |
| "I will list the open questions in this new doc." | Section 5: open questions stay in PRD section 21 only. |
| "The PD row is clearly wrong, I will change it." | Section 5 step 6: a PD row under the maintainer-approval cases of section 8 (unsure counts as under them), an escalation or a PRD requirement is raised to maintainers, never decided by an agent; any other PD row is decided by the CTO session, and by no other agent session. |
| "I will update the dependents in a follow-up." | Section 5 step 5: in the same pull request or, when one pull request would exceed the Keel review diff limit, in linked pull requests merged back to back right after the ADR pull request, with the CTO session's ruling for that split recorded as a plain comment on the ticket (PD-113). |
| "The ADR is Proposed, so I can promise it in the UI text." | Section 2: do not treat a Proposed ADR as confirmed in user-facing text. |
| "I remember how the Apple API works." | Section 2: recalled facts are UNVERIFIED until checked against a fresh primary source or a spike result. |

## Red Flags

- A diff that changes behaviour an Accepted ADR describes, with no ADR in the same change.
- An edit to the body of an Accepted ADR other than a dated Amendment section.
- A new ADR with a number already used, or a status other than Proposed.
- Evidence in an ADR with no VERIFIED or UNVERIFIED label, or a VERIFIED with no source and date.
- A second list of open questions anywhere other than PRD section 21.
- An escalation, a requirement, or a decision row under the maintainer-approval cases of section 8, changed by an agent without PRD section 21; or any ADR, decision row or ruling decided by an agent session other than the CTO session.
- A person's name, a session note or a review round in a repository file.
- A harness-path change that also changes something else.

## Verification

- The ADR has every section of the MADR list, in that order, and the status is Proposed.
- Every dependent named in section 5 step 5 that the decision touches is updated in the same pull request or, when one pull request would exceed the Keel review diff limit, in linked pull requests merged back to back right after the ADR pull request, with the CTO session's ruling for that split recorded as a plain comment on the ticket (PD-113), and `docs/adr/README.md` matches the ADR's own Status.
- Every citation in the text resolves: grep the ADR number, the PD row, the section number.
- Every external fact in Evidence is labelled VERIFIED (source and date) or UNVERIFIED.
- Run [checklist.md](checklist.md).
