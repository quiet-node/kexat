# ADR flow examples

Short correct patterns. The ADR bodies below are placeholders to show shape, not real decisions. Rules are in [SKILL.md](SKILL.md).

## Code needs to differ from an Accepted ADR

Situation: while implementing, you find the code needs a read timeout different from the one an Accepted ADR sets.

Wrong: set the different timeout in code and mention it in a commit.

Right:

1. Stop. Write down which ADR and which sentence the code would contradict.
2. Search the ADR index, the risk register and PRD section 21 for an open question on it.
3. Write `docs/adr/NNNN-slug.md` (next free number) with status Proposed, or add a dated Amendment section to the existing ADR with the original text left in place.
4. In the same pull request, update the dependents the change touches (SA, SEC, TM rows, risk register, PRD). If one pull request would exceed the Keel review diff limit (300000 bytes of diff or 150 files), the dependents may instead land in linked pull requests merged back to back right after the ADR pull request, with the CTO session's ruling for that split recorded as a plain comment on the ticket (PD-113).
5. Keep working on other items. The code that depends on the change merges only after the ADR is Accepted, with the one exception of PD-186 (code for five layouts).

## Shape of a new ADR

```markdown
# ADR NNNN: <title>

## Status

Proposed

## Date

<date>

## Context and problem

## Requirements and constraints

## Options considered

## Trade-off analysis

## Security and operational implications

## Evidence

- <fact>. VERIFIED <date> at <source>.
- <fact>. UNVERIFIED.

## Decision

## Consequences and accepted compromises

## Revisit conditions
```

## Amending an accepted ADR

Wrong: rewrite the Decision paragraph.

Right: leave the original text and add a dated section after it.

```markdown
## Amendment <date>

<what changed and why; the original Decision above stands as history>
```

If a new ADR replaces the old one instead, set the old Status to "Superseded by NNNN" and update the ADR index.

## A question no document answers

Do not start a list of open questions in the new document. Raise it through PRD section 21, which is the only register. An ADR, a decision row (PD-nn) or a ruling that falls, or may fall, under the maintainer-approval cases of AGENTS.md section 8, an escalation (E-nn) or a PRD requirement is decided by maintainers, never by an agent. An ADR, a decision row or a ruling that is an engineering matter and falls under none of those cases is decided by the CTO session, and by no other agent session.

## Repository text (PD-58)

Wrong: "Thanks to <a person's name> for the review in round 2."

Right: "the owner approves each grant with Touch ID", "maintainers decide the escalation" and "Accepted <date> by the CTO session". No names, no notes about how the work was done, no review rounds in the file.
