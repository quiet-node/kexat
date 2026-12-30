---
name: crypto-review
description: "For every pull request of class S3 and any other that may touch cryptography; a session that did not author the change starts a fresh Opus agent that writes either the ADR 0042 review record or a statement that the change touches no cryptography, from this skill's templates, and that session posts it on the pull request."
---

# Cryptography review record

A change that touches cryptography needs the ADR 0042 review record (AGENTS.md section 3 rule 1; ADR 0047 amendment of 2026-12-20); a change this skill runs on that touches none needs the statement instead. A Keel review round produces neither. The rules are ADR 0042 with its amendments and the ADR 0047 amendment of 2026-12-20; where this file and those records differ, the records win.

## When it runs

No seat of a Keel round decides whether a change touches cryptography, so this skill does (ADR 0047 amendment of 2026-12-20). It runs on every pull request whose declared or derived class is S3, and on every other pull request that its author, a reviewer or the maintainers think may touch cryptography. The agent decides whether the change touches cryptography; any doubt counts as touching it. If it does, the agent fills the record. If it does not, the agent fills the statement template below instead, which also names the commit it covers and follows the same head-commit rule as the record. A pull request this skill runs on does not merge without one of the two on the pull request.

## Who writes it

- A session that wrote, committed or pushed no part of the change starts one fresh agent with the Agent tool, `subagent_type: general-purpose`, `model: opus` and `effort: high` (AGENTS.md section 11). The agent is read-only, runs no `gh` command and never pushes.
- The agent reads the change at the pull request's head commit, fills every field of the record template or of the statement template below from what it read and ran, and returns it. A field with nothing to report says `None.` and why.
- The session writes the record or statement to a file outside the repository, checks that no line of it contains `keel-review` or `keel-defect` (so it cannot be read as a Keel round marker: `grep -n -E 'keel-(review|defect)' <file>` prints nothing), and posts it with `gh pr comment <n> --repo quiet-node/kexat --body-file <file>`. Review records live on the pull request, never in the repository (PD-58).
- A change that touches cryptography is S3: it also needs sign-off of the recorded result, by the maintainers when the record lists an open blocking finding or the CTO session wrote or committed, or may have written or committed, any part of the text of the change ("A change that is unsure to fall under one of these cases counts as falling under it", AGENTS.md section 8), and by the CTO session otherwise, also when the change carries rulings that the CTO session gave, and maintainer approval in the other cases of the merge rule (AGENTS.md section 8; ADR 0042 amendments of 2026-12-22 and 2026-12-24), and it does not merge without the record. A pull request this skill runs on merges only with a record or statement on its head commit; after any later commit, write the record or statement again on the new head. While the latest record lists an open blocking finding, it does not merge until a new record shows the finding closed or the maintainers rule on it (ADR 0047 amendment of 2026-12-20).
- The review-record check reads the heading, the line `Reviewed commit:` and the result line, so they keep the exact words of the template. With no blocking finding the result line is `- Blocking findings: none. A blocking internal finding blocks build and release (ADR 0042).`, and any note goes on another line.
- The record or statement is a plain comment under the owner login that agent sessions also use, so no session other than one running the `crypto-review` skill posts a comment headed `## Cryptography review record` or `## Cryptography decision`, and before merging the CTO session confirms that the record or statement on the head commit came from a `crypto-review` session it started (ADR 0058, Consequences, "One account", and its amendment "merges by the CTO session").

The record template has two parts:

- **Accepted rules:** ADR 0042's Decision and its amendments of 2026-12-09, 2026-12-22 and 2026-12-24 (accepted), with AGENTS.md section 3 rule 1. These bind.
- **Rules of the amendment of 2026-12-11:** the ADR 0042 amendment of 2026-12-11. They bind only when the Status section of ADR 0042 and its amendments record that amendment as accepted (AGENTS.md section 5 step 6). Read that status in the ADR itself, and treat any doubt as not accepted. Until it is accepted, no field of this part may be cited as a passed gate.

Whatever this record says, the project is not independently audited (ADR 0042, SEC 11.2), and this record makes no claim.

## Record template

```markdown
## Cryptography review record

Pull request: #<n>
Reviewed commit: `<head, all 40 characters>`
Base: `<base, all 40 characters>`
Date: <YYYY-MM-DD>
Reviewer: a fresh agent (Opus, high effort) that did not author the change.

### Accepted rules (ADR 0042 Decision and amendments of 2026-12-09, 2026-12-22 and 2026-12-24; AGENTS.md section 3 rule 1)
- Compositions and primitives touched: <each, by its SEC 5.7 name, with `<path>:<line>`>.
- Constructions: <only the ADR 0045 set and the modes of ADRs 0008, 0011, 0013, 0015, 0016 | not: which, where>. No invented primitive, mode, KDF, padding scheme or MAC: <confirmed | finding>.
- HKDF labels: <each new derivation and its registered label (ADR 0016) | none added | unregistered: finding>.
- Test vectors: <for each composition touched, the vector file path>; checked against independent implementations: <which implementation, and where it is pinned | not checked: finding>.
- Library choice (amendment of 2026-12-09): <what was reviewed about the ADR 0045 crates used, and the result>.
- Internal adversarial review: <for each composition touched, what was tried against it and what happened>.
- Blocking findings: <none | each finding>. A blocking internal finding blocks build and release (ADR 0042).
- Sign-off of the recorded result (amendments of 2026-12-22 and 2026-12-24): <left for the maintainers: open blocking finding | no open blocking finding: left for the CTO session, or for the maintainers when the CTO session wrote or committed, or may have written or committed, any part of the text of the change>.

### Rules of the ADR 0042 amendment of 2026-12-11 (they bind only when ADR 0042 records that amendment as accepted)
- Blocking categories checked: key or plaintext recovery: <result>; forgery of an approval, a MAC, a tag, a marker or a wrapped value: <result>; bypass of a guard of AGENTS.md section 3 rule 3: <result>; nonce or key reuse where the construction forbids it: <result>.
- How each blocking finding closes: <by a design change or by a test that shows it cannot happen, recorded here | none open>.
- Reviewer independence: the reviewer is not the author, and for agent-written work runs in a model session that shares no context with the authoring session: <yes | no: why>.
- Composition specification (exact byte layout: inputs, order, lengths, labels, AAD, nonce rule): <path for each composition touched | missing>.
- Second implementation written only from that specification, test-only, matched byte for byte by the product code (TESTING_STRATEGY DF-08): <path | missing: the vectors are self-consistency checks only>.

The project is not independently audited (ADR 0042, SEC 11.2). This record changes no claim.
```

## Statement template

```markdown
## Cryptography decision

Pull request: #<n>
Reviewed commit: `<head, all 40 characters>`
Base: `<base, all 40 characters>`
Date: <YYYY-MM-DD>
Reviewer: a fresh agent (Opus, high effort) that did not author the change.

Decision: the change touches no cryptography.
Reason: <for each changed path that the path-to-class table marks S3, and each changed path named as a reason this skill runs (every changed path when the doubt named none), `<path>`: why it touches no composition, primitive, key, nonce, HKDF label, wrap, MAC, signature, approval statement or test vector>.

Any doubt counts as touching cryptography; with any doubt, the record above is written instead. The project is not independently audited (ADR 0042, SEC 11.2). This statement changes no claim.
```
