## Ticket

<!-- Name exactly one ticket of this repository written by an owner (ADR 0058): "Closes" when this pull request finishes it, or "Part of" followed by the number otherwise. -->

Closes #

## Overview

<!-- What this pull request does and why it exists. -->

## What changed

## How it works

## Testing

## Security class

Declared class: <!-- S0, S1, S2 or S3 (AGENTS.md section 8) -->

The class is derived from the changed paths by `.github/path-classes.txt`. The declared class must equal it, and any mismatch fails the check. A change that needs a higher class than its paths derive gets it only by a separate pull request that raises the path's class in that table (AGENTS.md section 8).

<!-- For S2 and S3, answer each question below. For S0 and S1, delete this list. -->

- Which TM threats (T-nn) and SEC controls does this touch, and does any score or claim change?
- What new input does it read, and where is the cap, the typed error and the corpus test?
- What secret does it hold, for how long, and in what type? Does any copy reach a log, error, file or crash report?
- Which guard did it add, and which did it leave unchanged? (Weakening a guard is not allowed; section 3 rule 3.)
- Which spike gates it, and has that spike passed?
- Which ADR authorises any behaviour that differs from the design?

A pull request that touches a harness path changes nothing else, except the two exceptions of AGENTS.md section 12.
