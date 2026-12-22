# ADR 0024: Hand-over by child-process injection; model-context return is a labelled last resort

## Status

Accepted 2026-12-07 (F4 decision panel, F4 RT-5). Amended 2026-12-07 (claims wording; PD-35 c; see Amendments). Amended 2026-12-09 (PD-49, PD-50, see Amendment): command names and the agent-vault scope. Amended 2026-12-11 (see Amendment, hand-over exceptions and databases): Free website logins and passkeys are an explicit exception to PD-11; database passwords stay a labelled hand-over. Amended 2026-12-21 (see Amendment, agent-first 0.1 scope; accepted with ADR 0059 on 2026-12-21): in 0.1 hand-over follows a blind or visible mark fixed at save, with no Touch ID switch; `kexat run`, `reveal` and environment injection are refused for blind records.

## Date

2026-12-07

## Context and problem

Some tools cannot work through a middleman. PD-11 lets the owner switch on a labelled hand-over per secret, but F4 RT-5 showed that returning the value in a tool result or CLI stdout puts it in the model's context, in the model provider's request and in the agent's transcript files on disk, which every same-user process can read. That conflicts with D-10's intent that the vault is the secret's only home.

## Requirements and constraints

- PD-09, PD-11, FR-24, FR-25, NFR-08, AC-57; F4 RT-5 (high, must change).

## Options considered

1. **`kexat run --env NAME=<ref> -- <command>` and a stdin variant as the primary hand-over (chosen).** The CLI places the value only in the child's environment or stdin.
2. **`reveal` returning the value to the agent as primary (F4 first draft):** value enters the model context and transcripts.
3. **No hand-over:** leaves hardcoded-host tools unusable.

## Trade-off analysis

Child injection keeps the value out of the agent's own context, but the child's environment is still readable by same-user processes, so the "agent can see this" label stays. `reveal` remains for cases that need it, labelled in the popup and in the owner's switch warning as "sent to your model provider".

## Security and operational implications

- The per-secret hand-over switch is owner-only, set in the Kexat window (PD-11); without it a secret is never handed over, whatever its level. With it, the level still applies and an approval for blind use never covers a hand-over.
- `kexat run` registers the command as a session root; with `--env` or `--stdin` the value goes only to the child. Values never travel in argv.
- Every hand-over is labelled and logged. Free hand-over is refused to non-console audit sessions by default (ADR 0030).
- Signed-request API keys (AWS SigV4 and similar) are hand-over on day one (a 2026-12-07 ruling held by this ADR).

## Evidence

- F4 red-team finding RT-5 (plain id; spike criteria in [IMPLEMENTATION_PLAN section 2](../architecture/IMPLEMENTATION_PLAN.md)); [SYSTEM_ARCHITECTURE 4.5, 4.6](../architecture/SYSTEM_ARCHITECTURE.md); [PRD PD-09, PD-11](../product/PRD.md)

## Decision

The primary hand-over is injection into a child process started by `kexat run`. MCP `reveal` and `kexat reveal` stay available as a last resort, with popup and switch text stating the value goes to the agent's model provider.

## Consequences and accepted compromises

- Hand-over values are readable by anything that can read the child's environment.
- Documentation must state plainly that a revealed value leaves the Mac in a model request.

## Revisit conditions

- A safer channel for tools that cannot work through a middleman appears (for example a name-constrained proxy mode, ADR 0018 revisit).
- Dogfooding shows `kexat run` is not used and `reveal` dominates.

## Amendment (2026-12-07)

IND-01 (design review: one claims list, synced with the threat model), applying THREAT_MODEL v2 section 15 and T-102. The claim "the value never reaches the agent's own stdout or the model context" is true only for an honest agent and must not be made. The wording is: "With `kexat run`, the value goes to the program you start, not into the agent's replies. An agent that chooses the program can still read it; a hand-over is a disclosure." "Handed-over values never reach the agent" is added to the claims the product must not make (SECURITY_ARCHITECTURE section 11). Confirmation of this wording was tracked as PRD OQ-37.

The claim and its stated limit are those of SECURITY_ARCHITECTURE 11.1, which win over this ADR: hand-over is off until the owner switches it on with Touch ID; on Ask each hand-over needs an approval; whether other programs on the Mac can read a child's environment is UNVERIFIED (TM/SP-27), so `--stdin` is preferred (T-102). The trade-off sentence above that child injection "keeps the value out of the agent's own context" holds only for an honest agent and is read as "keeps the value out of the agent's replies"; the statement above that the child's environment is readable by same-user processes is UNVERIFIED until TM/SP-27.

## Amendment (2026-12-07, PD-35)

On 2026-12-07 PRD OQ-37 was decided as PRD PD-35. Item (c) applies here: a hand-over is a disclosure to the agent, whatever the mechanism. Item (d) also touches hand-over: over Remote Login, Free hand-over is off by default (ADR 0030). "Confirmation of this wording was tracked as PRD OQ-37" above now reads as decided by PD-35. The claim wording stays that of SECURITY_ARCHITECTURE 11.1, and TM/SP-27 is still pending.

## Amendment (2026-12-09, PD-49, PD-50)

- **Names.** The CLI is `kexat` (ADR 0044, PD-56), so the commands above are `kexat run` and `kexat reveal`; the earlier `vault run` and `vault reveal` names are replaced in place. The behaviour is unchanged.
- **Scope (PD-49).** Kexat is the agent vault only; the owner keeps their existing password manager for daily use. The context sentence that the vault is "the secret's only home" (D-10) is read as "the home of the secrets the owner gives to agents". Hand-over still breaks that intent for the secret handed over, so the switch, the labels and the logging above are unchanged.
- **Runtime (PD-50).** `kexat run` and the MCP `reveal` path run in the Rust CLI and core of ADR 0044. The child is started by the CLI with the value passed only in its environment or stdin, never in argv, exactly as above.

## Amendment (2026-12-11): hand-over exceptions and databases

- **Free website logins and passkeys.** A Free website login or passkey is an explicit, recorded exception to PD-11 (technical lead's ruling, recorded as PRD PD-80, which maintainers may revisit, answering OQ-82; ADR 0051 rule 5): any program of the owner account can obtain a Free website login through the extension bridge with no hand-over switch and no label. The fill is not a hand-over under this ADR and carries none of its labels; its limit is stated in ADR 0052.
- **Until fill ships** agent use of a website login stays a labelled hand-over under this ADR (ADR 0046 amendments of 2026-12-11).
- **Databases.** A database password stays a labelled hand-over under this ADR until a database pathway exists (ADR 0053).
- Everything else in this ADR is unchanged.

## Amendment (2026-12-21): agent-first 0.1 scope (ADR 0059, Proposed)

ADR 0059 item 10 (PRD OQ-122) proposes that each secret carries a mark, blind or visible to agent, fixed at save and never changed. A blind secret, such as an API key, is never returned to an agent, and a visible secret, such as a website password, is returned to it. Child-process injection and the courier path keep their rules, and 0.1 has no Touch ID switch for a hand-over. The original decision stays in force for 0.2, and for 0.1 too until ADR 0059 is accepted and OQ-122 is ruled.

Item 28 (PRD OQ-122) proposes that hand-over (`kexat run`, `reveal` and environment injection) is refused for blind records, with no switch, and that a secret value is never accepted in argv, only from a no-echo prompt or stdin. Environment-variable hand-over exists in 0.1 for visible records only (item 10). Stated limits: a value the owner enters passes through the owner's account first, and blind starts once it is in Kexat; a key that can create keys gives the agent a working key. The add and import guidance flags admin-scope keys. The original decision stays in force for 0.2, and for 0.1 too until ADR 0059 is accepted and OQ-122 is ruled.
