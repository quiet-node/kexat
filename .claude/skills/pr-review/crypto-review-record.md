# Cryptography review record

A change that touches cryptography needs the ADR 0042 review record (ADR 0047 item 4, AGENTS.md section 3 rule 1). The cryptography and vectors lens fills this template from what it read and ran, and returns it with its findings; the lead runs the form check of [round-comment.md](round-comment.md) on it (no line may look like a `## Review round`, `Head:` or `Result:` line, indented or not) and posts it on the pull request as its own comment, from `<d>/crypto.md`, after the round record. ADR 0042 does not say where the record is kept. **Skill's own rule:** it is posted on the pull request, as review records are (PD-58), until a maintainer ruling names another place.

The template has two parts:

- **Accepted rules:** ADR 0042's Decision and its amendment of 2026-12-09 (accepted), with AGENTS.md section 3 rule 1. These bind.
- **Proposed rules:** the ADR 0042 amendment of 2026-12-11. Its content is Proposed and waits for maintainers; it is recorded here and is not binding until they accept it. No field of this part may be cited as a passed gate.

Every field is filled. A field with nothing to report says `None.` and why. Whatever this record says, the project is not independently audited (ADR 0042, SEC 11.2), and this record makes no claim.

## Template

```markdown
## Cryptography review record

Pull request: #<n>
Reviewed commit: `<head, all 40 characters>`
Base: `<base, all 40 characters>`
Date: <YYYY-MM-DD>
Round: <N> of 3
Reviewer: the cryptography and vectors lens of that round (Opus, high), a fresh agent that did not author the change.

### Accepted rules (ADR 0042 Decision and amendment of 2026-12-09; AGENTS.md section 3 rule 1)
- Compositions and primitives touched: <each, by its SEC 5.7 name, with `<path>:<line>`>.
- Constructions: <only the ADR 0045 set and the modes of ADRs 0008, 0011, 0013, 0015, 0016 | not: which, where>. No invented primitive, mode, KDF, padding scheme or MAC: <confirmed | finding id>.
- HKDF labels: <each new derivation and its registered label (ADR 0016) | none added | unregistered: finding id>.
- Test vectors: <for each composition touched, the vector file path>; checked against independent implementations: <which implementation, and where it is pinned | not checked: finding id>.
- Library choice (amendment of 2026-12-09): <what was reviewed about the ADR 0045 crates used, and the result>.
- Internal adversarial review: <for each composition touched, what was tried against it and what happened>.
- Blocking findings: <none | finding ids>. A blocking internal finding blocks build and release (ADR 0042).

### Proposed rules (ADR 0042 amendment of 2026-12-11, Proposed, not binding until maintainers accept it)
- Blocking categories checked: key or plaintext recovery: <result>; forgery of an approval, a MAC, a tag, a marker or a wrapped value: <result>; bypass of a guard of AGENTS.md section 3 rule 3: <result>; nonce or key reuse where the construction forbids it: <result>.
- How each blocking finding closes: <by a design change or by a test that shows it cannot happen, recorded here | none open>.
- Reviewer independence: the reviewer is not the author, and for agent-written work runs in a model session that shares no context with the authoring session: <yes | no: why>.
- Composition specification (exact byte layout: inputs, order, lengths, labels, AAD, nonce rule): <path for each composition touched | missing>.
- Second implementation written only from that specification, test-only, matched byte for byte by the product code (TESTING_STRATEGY DF-08): <path | missing: the vectors are self-consistency checks only>.
- Maintainer sign-off of the recorded result: left for maintainers.

The project is not independently audited (ADR 0042, SEC 11.2). This record changes no claim.
```
