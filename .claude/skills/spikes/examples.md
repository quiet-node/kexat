# Spikes examples

Short correct patterns. Names are placeholders; the real rows, criteria and paths are in IMPLEMENTATION_PLAN section 2. Rust and Swift snippets, where shown, are illustrative, not compiled. Values are throwaway generated markers. Rules are in [SKILL.md](SKILL.md).

## Citing a spike

Right: "`F1/SP-14` must pass before the key-confinement claim is written." The id is qualified.

Wrong: "SP-14 passed", "S-6 failed". The same short id appears in several documents.

## Layout of spike code

```text
experiments/
  F1-SP-14/        # one folder per spike row; never imported by crates/ or app/
    README.md      # the report, written from the template that the move into experiments/ adds (ticket #51)
    ...            # the spike's code
```

When the result is recorded, the code stays frozen beside its report as the archive. A product crate never lists a path into `experiments/` as a dependency.

## Pass criteria are copied, not paraphrased

A row says "0 uses in 20 attempts each". Right: run 20 attempts for each program and record the count of each. Wrong: run 5 attempts and write "0 uses, passes". Wrong: write "mostly 0" and call it a pass.

## Shape of a result entry

```markdown
# <qualified spike id>

- Date: <date>
- macOS versions and build: <list>
- Hardware and keyboard: <model, built-in Touch ID or Magic Keyboard with Touch ID>
- Toolchain versions: <Rust, Xcode and Swift, others>
- Place, account and identity: <place 1 with every item that "Recording" in the ADR 0042 amendment of 2026-12-28 asks for, such as the run link, number and attempt, the runner label, the image version, `csrutil status` and `fdesetup status`; or place 2 with the separate test account, the `csrutil status` of the guest and, where it applies, the words "on a Mac that is not the owner's"; or place 3 with the separate test account>; spike identity; ad hoc signed
- Exact steps and commands: <list>
- Raw outcome: <counts and observations; no secret values, and nothing that condition 8 of the ADR 0042 amendment of 2026-12-28 keeps out, such as a failing fuzz input>
- Result: pass | fail (named fallback taken) | fail (stop and escalate)
```

Any secret used was a generated throwaway, for example `THROWAWAY-GENERATED-0001`; no real value appears in the report.

## When a spike fails

1. Stop the work the spike gates.
2. Does the ADR or PD row name a pre-approved fallback for this row? If yes, take it only through a dated amendment of that ADR, accepted through the ADR flow by the maintainers or, for an engineering matter, the CTO session (PD-112), and update SA, SEC and the ADRs before the dependent work package starts.
3. If no fallback is pre-approved, or the result contradicts the design, stop and raise it with maintainers (use the `adr-flow` skill). For `F1/SP-14` and `F1/SP-16`, raise it through PRD section 21.
4. Narrow any claim in SEC 11 first; do not write the claim the spike was meant to support.

## Claim waits for the spike

A draft README sentence says a key cannot be used by another program. That depends on a Gate spike that has not run. The sentence is not written. When the spike passes, use only the exact SEC 11.1 wording, with its stated limit next to it, and change SEC 11 first if the result narrows it; then write the text.
