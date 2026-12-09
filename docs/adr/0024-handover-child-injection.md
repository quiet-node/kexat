# ADR 0024: Hand-over by child-process injection; model-context return is a labelled last resort

## Status

Accepted (F4 ruling, F4 RT-5). Amended 2026-12-07 (claims wording; founder answers, PD-35 c; see Amendments).

## Date

2026-12-07

## Context and problem

Some tools cannot work through a middleman. PD-11 lets the owner switch on a labelled hand-over per secret, but F4 RT-5 showed that returning the value in a tool result or CLI stdout puts it in the model's context, in the model provider's request and in the agent's transcript files on disk, which every same-user process can read. That conflicts with D-10's intent that the vault is the secret's only home.

## Requirements and constraints

- PD-09, PD-11, FR-24, FR-25, NFR-08, AC-57; F4 RT-5 (high, must change).

## Options considered

1. **`vault run --env NAME=<ref> -- <command>` and a stdin variant as the primary hand-over (chosen).** The CLI places the value only in the child's environment or stdin.
2. **`reveal` returning the value to the agent as primary (F4 first draft):** value enters the model context and transcripts.
3. **No hand-over:** leaves hardcoded-host tools unusable.

## Trade-off analysis

Child injection keeps the value out of the agent's own context, but the child's environment is still readable by same-user processes, so the "agent can see this" label stays. `reveal` remains for cases that need it, labelled in the popup and in the owner's switch warning as "sent to your model provider".

## Security and operational implications

- The per-secret hand-over switch is owner-only, set in the vault window (PD-11); without it a secret is never handed over, whatever its level. With it, the level still applies and an approval for blind use never covers a hand-over.
- `vault run` registers the command as a session root; with `--env` or `--stdin` the value goes only to the child. Values never travel in argv.
- Every hand-over is labelled and logged. Free hand-over is refused to non-console audit sessions by default (ADR 0030).
- Signed-request API keys (AWS SigV4 and similar) are hand-over on day one (C-5).

## Evidence

- [F4 10 RT-5, 6.10](../architecture/decisions/F4-agent-surface-protocols.md); [SYSTEM_ARCHITECTURE 4.5, 4.6](../architecture/SYSTEM_ARCHITECTURE.md); [PRD PD-09, PD-11](../product/PRD.md); [CTO_WORKLOG C-5](../CTO_WORKLOG.md)

## Decision

The primary hand-over is injection into a child process started by `vault run`. MCP `reveal` and `vault reveal` stay available as a last resort, with popup and switch text stating the value goes to the agent's model provider.

## Consequences and accepted compromises

- Hand-over values are readable by anything that can read the child's environment.
- Documentation must state plainly that a revealed value leaves the Mac in a model request.

## Revisit conditions

- A safer channel for tools that cannot work through a middleman appears (for example a name-constrained proxy mode, ADR 0018 revisit).
- Dogfooding shows `vault run` is not used and `reveal` dominates.

## Amendment (2026-12-07)

CTO ruling on design review, IND-01 (one claims list, synced with the threat model), applying THREAT_MODEL v2 section 15 and T-102. The claim "the value never reaches the agent's own stdout or the model context" is true only for an honest agent and must not be made. The wording is: "With `vault run`, the value goes to the program you start, not into the agent's replies. An agent that chooses the program can still read it; a hand-over is a disclosure." "Handed-over values never reach the agent" is added to the claims the product must not make (SECURITY_ARCHITECTURE section 11). The founder confirmation of this wording is tracked as PRD OQ-37.

The claim and its stated limit are those of SECURITY_ARCHITECTURE 11.1, which win over this ADR: hand-over is off until the owner switches it on with Touch ID; on Ask each hand-over needs an approval; whether other programs on the Mac can read a child's environment is UNVERIFIED (TM/SP-27), so `--stdin` is preferred (T-102). The trade-off sentence above that child injection "keeps the value out of the agent's own context" holds only for an honest agent and is read as "keeps the value out of the agent's replies"; the statement above that the child's environment is readable by same-user processes is UNVERIFIED until TM/SP-27.

## Amendment (2026-12-07, founder answers)

On 2026-12-07 the founder accepted the CTO recommendation on PRD OQ-37 with no change; the decision is PRD PD-35. Item (c) applies here: a hand-over is a disclosure to the agent, whatever the mechanism. Item (d) also touches hand-over: over Remote Login, Free hand-over is off by default (ADR 0030). "The founder confirmation of this wording is tracked as PRD OQ-37" above now reads as decided by PD-35. The claim wording stays that of SECURITY_ARCHITECTURE 11.1, and TM/SP-27 is still pending.
