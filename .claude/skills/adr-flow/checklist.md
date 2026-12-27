# ADR flow checklist

Walk this list before opening a pull request that touches `docs/adr/` or that needs to differ from a decision. Rules are in [SKILL.md](SKILL.md); citations are to [AGENTS.md](../../../AGENTS.md).

## Before writing

- Did I stop instead of implementing the difference, and record which document it contradicts?
- Did I search the ADR index, the risk register and PRD section 21, in case the question is already open with an owner?
- Is the thing I want to change an escalation (E-nn), a PRD requirement, or an ADR, a PD row or a ruling that falls, or may fall, under the maintainer-approval cases of section 8? If yes, it goes to maintainers through PRD section 21 and I do not decide it. If no, and it is an engineering matter, the CTO session decides it, and no other agent session does; this holds for a purely technical question even where a record names the maintainers as its decider (PD-144), only within the merge rule of section 8 and the last paragraph of section 9, which I read before deciding.
- When two documents disagree, did I apply the order: ADRs, then the PRD, then SA, SEC, TM, the plan, the testing strategy, the risk register and the research?

## The ADR file

- Is it `docs/adr/NNNN-slug.md` with the next free number?
- Does it have, in order: Status, Date, Context and problem, Requirements and constraints, Options considered, Trade-off analysis, Security and operational implications, Evidence, Decision, Consequences and accepted compromises, Revisit conditions?
- Is the Status Proposed?
- Is every item of Evidence labelled VERIFIED (source and date) or UNVERIFIED?
- Does it state its claims only as far as SEC 11 allows, with no new security claim?

## Changing an existing ADR

- Is the original text of an accepted ADR untouched, with only a dated Amendment section added, or a new ADR that supersedes it?
- If superseded: is the old status "Superseded by NNNN" and the ADR index updated?

## Dependents (same pull request)

- Are the dependents in the same pull request, or, where one pull request would exceed the Keel review diff limit, in linked pull requests merged back to back right after the ADR pull request, with the CTO session's ruling for that split recorded as a plain comment on the ticket (PD-113)?
- SA section 14 and the affected section updated?
- SEC updated, and SEC 11 if a claim changes, with TM synced?
- TM rows, the risk register and (if a requirement changes) the PRD updated?
- Does nothing that depends on the ADR merge before the ADR is Accepted?

## Repository text (PD-58)

- Roles are "the owner" and "maintainers" only, plus "the CTO session" wherever the records name that role, for example where it decided a record, merged or gave a ruling (ADR 0047); no personal names?
- No working notes and no review-round records in any file?
- No em dashes (section 3 rule 7)? One paragraph per line, not hard-wrapped (harness guidance, no record source)?
- Does every commit use `git commit -s` and carry a cryptographic signature (PD-97 (c)), with a message of one title line plus the `Signed-off-by` trailer and no attribution footer?

## Pull request shape

- Does a pull request that touches a harness path change nothing else, apart from the ADR-dependents exception? Is a dependency admission two pull requests, the allowlist files first, since Keel's "Rules paths alone" check has no admission exception (section 12)?
- Is the S-class stated, and are the S2 or S3 checklist answers in the description if they apply?
