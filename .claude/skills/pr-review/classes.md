# Class and panel

The rules are ADR 0047 items 2, 4, 6 and 7 and AGENTS.md sections 8 and 12, as they stand on `origin/main`. When this file and those records disagree, the records win. A line marked **Skill's own rule** is a mechanic of this skill, not a record's wording.

## Inputs

- `<d>/paths.txt`, `<d>/raw.txt`, `<d>/numstat.txt` and `<d>/pr.diff` from steps 3 and 6 of [SKILL.md](SKILL.md).
- `<d>/path-classes.txt`, the path-to-class table, read from `origin/main` in step 4 of [SKILL.md](SKILL.md) (ADR 0047 item 2).
- The declared class: `gh pr view <n> --repo quiet-node/kexat --json body --jq .body > "<d>/body.md"; echo "exit $?"`, then `grep -n -o -E '\bS[0-3]\b' "<d>/body.md"`. Write down every S-class the description names, with its line, or `none`. The author states the class in the description (AGENTS.md section 8, ADR 0047 item 8). The lead records what the description says; the reviewers judge it.

## 1. The class of each changed path

- **Table present.** Apply each row of the table as the table's own header defines it. A path takes the highest class of every row that matches it. A path that no row matches, or a row whose meaning is unclear, gives that path S3: when unsure, the higher class applies (ADR 0047 item 2, PD-57). **Skill's own rule:** the lead does not invent a parse of the table; a format it cannot apply line by line counts as unclear.
- **Table absent or unreadable.** Every changed path is S3 (ADR 0047 item 2: when unsure, the higher class applies).
- **Raised, never lowered, by the panel.** Each reviewer re-derives the class from the diff (ADR 0047 item 2); step 9 of [SKILL.md](SKILL.md) raises the panel to the highest class any reviewer gives. Code that carries a guard of AGENTS.md section 3 rule 3 is at least S2 and gets the gate-weakening lens. A change that touches cryptography is S3 (AGENTS.md section 8: key hierarchy, wraps, approval statement, signing, among others); `Cryptography: unsure` counts as yes.

The **class set** is the set of classes the changed paths have. The **derived class** is the highest of the class set and every reviewer's re-derived class. The **applied class**, which picks the panel, is the higher of the derived class and the declared class.

**Declared class.** A mismatch between the declared and the derived class is a blocker (ADR 0047 item 2), in either direction: a declaration above the derived class is a mismatch too, though the higher class still applies to the panel. No declared class, or a description that names several classes without saying which one it declares, is a mismatch. Every reviewer checks it (see "Checks every reviewer makes"); the lead does not judge it.

## 2. Harness paths

A changed path is a harness path (ADR 0047 item 7) when this prints it:

```sh
grep -i -E '^"?(AGENTS\.md"?$|\.claude/|\.github/|\.cargo/|scripts/|deny\.toml"?$|supply-chain/|third_party/ALLOWLIST\.md"?$|rust-toolchain(\.toml)?"?$|clippy\.toml"?$|docs/adr/0047-)|(^"?|/)Cargo\.toml"?$' "<d>/paths.txt"; echo "harness $?"
```

`harness 0` means at least one harness path; `harness 1` means none; any other code is a stop. **Skill's own rule:** every changed `Cargo.toml` counts as a harness path, because the lead does not parse which tables (`[lints]`, `[profile.*]`) changed; the gate-weakening lens decides what it changes. A pull request with a harness path always gets the gate-weakening lens (ADR 0047 item 4).

**One concern (ADR 0047 item 7).** A pull request with a harness path changes nothing else, except (i) an ADR pull request carrying its dependents under AGENTS.md section 5 step 5 (the ADR files and `docs/adr/README.md`, AGENTS.md, the PRD, SA, SEC, TM, the risk register and the implementation plan), and (ii) a dependency admission carrying `Cargo.toml` and `Cargo.lock` with the allowlist files. Give every reviewer both lists: the harness paths and the other paths.

## 3. Maintainer approval

The round record states whether the paths put the pull request on the maintainer-approval list (ADR 0047 item 6). It is on the list when the applied class is S3, when step 2 printed a harness path, or when this prints a line:

```sh
grep -i -E '^"?(docs/adr/|docs/product/|docs/architecture/|docs/security/|docs/spikes/|Vectors/|vendor/|third_party/|Packaging/)' "<d>/paths.txt"; echo "approval $?"
awk -F '\t' '$2 != "0" && ($3 ~ /(^"?|\/)(fuzz|Vectors|tests)\// || $3 ~ /(^"?|\/)Fixtures\/compat\//) { print; found = 1 } END { exit !found }' "<d>/numstat.txt"; echo "evidence $?"
```

`approval 0` or `evidence 0` means a match; `1` means none; any other code is a stop. The second command prints each file under a `fuzz/`, `Fixtures/compat/`, `Vectors/` or `tests/` folder, at any depth, that loses lines (gate evidence removed or shrunk). **Skill's own rule:** any depth, not only the top level, because a crate's own `tests/` folder is gate evidence too. A test newly disabled or ignored is gate evidence too; the tests and simplicity lens and the gate-weakening lens report it. This line informs maintainers; merging stays outside this skill.

## 4. The panel

A pull request in several classes gets the union of their panels; the correctness lens and the tests and simplicity lens appear once (ADR 0047 item 4).

| Class in the class set | Lenses |
| --- | --- |
| S0 | records |
| S1 | correctness; tests and simplicity |
| S2 | correctness; tests and simplicity; security and hostile input |
| S3 | correctness; tests and simplicity; security and hostile input; cryptography and vectors |
| Any harness path, or code that carries a guard | gate weakening |

**Model and effort.** Every lens on an S2 or S3 change runs on Opus (ADR 0047 item 4), so when the applied class is S2 or S3, every lens on the panel, records included, runs on Opus. Every agent names its model and effort (AGENTS.md section 11).

| Lens | Applied class S0 or S1 | Applied class S2 or S3 |
| --- | --- | --- |
| records | `model: sonnet`, `effort: medium` | `model: opus`, `effort: high` |
| correctness | `model: sonnet`, `effort: medium` | `model: opus`, `effort: high` |
| tests and simplicity | `model: sonnet`, `effort: medium` | `model: opus`, `effort: high` |
| security and hostile input | not on the panel | `model: opus`, `effort: high` |
| cryptography and vectors | not on the panel | `model: opus`, `effort: high` (S3) |
| gate weakening | `model: opus`, `effort: high` | `model: opus`, `effort: high` |
| skeptic | `model: opus`, `effort: high` | `model: opus`, `effort: high` |

**Skill's own rule:** the effort levels (`high` with Opus, `medium` with Sonnet) are this skill's choice; ADR 0047 names the model of each lens and requires an effort level, but sets none.

## 5. The text of each lens

Give the reviewer its lens text exactly as written here.

- **records:** "Check the records: references resolve, the documents agree in the priority order of AGENTS.md section 2, no claim outside SEC 11, PD-58 respected (no working notes, review rounds or personal names in the repository)." (ADR 0047 item 4)
- **correctness:** "Check that the change is correct and does what its description says: no input, state or sequence leads to a wrong result, and the code follows AGENTS.md section 7 where it applies."
- **tests and simplicity:** "Check that tests prove the behaviour the change adds, that test-first code (AGENTS.md section 4, standing rules) has its tests, vectors or fuzz harness, that no test is disabled, ignored, weakened or removed and no gate evidence under `fuzz/`, `Fixtures/compat/`, `Vectors/` or `tests/` is deleted or shrunk without a stated maintainer approval (ADR 0047 item 6), that any coverage or test exception is written and justified (PD-54), and that nothing needless, dead or commented out was added (AGENTS.md section 7.4)."
- **security and hostile input:** "Check the change against AGENTS.md section 3 and sections 7.2 and 7.3: hostile input fails closed with caps and typed errors and never panics, secrets stay in the secret buffer type and reach no log, error, file or crash report, no guard is weakened, no claim outside SEC 11 is made, and the S2 and S3 checklist of AGENTS.md section 8 is present in the description and true." (ADR 0047 item 4, AGENTS.md section 8)
- **cryptography and vectors:** "Check AGENTS.md section 3 rule 1: only the constructions of ADR 0045 and the modes named there, no invented primitive, mode, KDF, padding or MAC, every new derivation with a registered HKDF label (ADR 0016), and test vectors for every composition touched. When the change touches cryptography, fill the ADR 0042 cryptography review record from `crypto-review-record.md` and return it. Each field of its accepted part that the change cannot fill (a composition with no test vectors, vectors not checked against an independent implementation, an unregistered label, a construction outside ADR 0045) is a blocker at the path that lacks it, and so is each blocking finding the record lists." (ADR 0047 item 4, ADR 0042, AGENTS.md section 3 rule 1)
- **gate weakening:** "Ask whether the change loosens, skips or bypasses any check, hook, rule, ruleset or required approval, or weakens a guard of AGENTS.md section 3 rule 3, or removes or weakens gate evidence (ADR 0047 item 6), or breaks the one-concern rule (ADR 0047 item 7)." (ADR 0047 item 4)

## 6. Checks every reviewer makes

Whatever its lens, every reviewer:

- Re-derives the class from the diff and the S-class examples of AGENTS.md section 8, and answers with `Class:`, `Guard:` and `Cryptography:` lines (ADR 0047 item 2).
- Reports a mismatch between the declared class and the derived class as a blocker, at the first changed path that carries the derived class, line 1 (ADR 0047 item 2).
- Reports a harness path changed together with a path outside the allowed co-travel as a blocker, at the first non-harness path, line 1 (ADR 0047 item 7).
- Reports an S2 or S3 pull request whose description lacks the checklist of AGENTS.md section 8 as a blocker: AGENTS.md section 8 rejects such a change.

**Skill's own rule:** these findings have no line in the changed file that shows the failure, so they name line 1 of the path that carries it, which meets the path and line rule of ADR 0047 item 3.
