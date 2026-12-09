# ADR 0039: Quiet setup: secret-bearing hand steps first, with known agent programs quit

## Status

Accepted (CTO ruling on design review, 2026-12-07; SEC-03, T-090). The change to PD-14's order and steps: founder accepted 2026-12-07 (PD-32). Amended 2026-12-07 (founder answers, see Amendment). Amended 2026-12-08 (PD-45, see Amendment).

## Date

2026-12-07

## Context and problem

Setup is agent-assisted (D-16), so agent programs are usually running during the hand steps that show or take secrets: the recovery key, the device code and the Bitwarden export passphrase. An agent with Screen Recording reads the passphrase from the vault window; one with Input Monitoring captures it as typed, together with the Bitwarden master password if Bitwarden's export dialog asks for it (UNVERIFIED for the current release). Any owner process can copy the export file. The result is every secret in plain text before the vault protects anything (SEC-03, impact Critical).

## Requirements and constraints

- PD-14, PD-16, PD-20, D-16, PD-01, AC-27; SEC-03 (high); TM T-061, T-067, T-090.

## Options considered

1. **Run the secret-bearing hand steps first, before the agent's part, after asking the owner to quit known agent programs; override possible and logged (chosen).**
2. **Keep the current order with a warning:** leaves the capture window open during the riskiest moment of the product's life.
3. **Refuse setup while any agent program runs, with no override:** detection is best effort, so a hard block would fail open in practice and annoy honest owners.

## Trade-off analysis

Moving the secret-bearing steps before the agent takes part costs nothing in security and little in convenience, since the agent's setup work comes after anyway. Asking the owner to quit agent programs shrinks the capture window; the logged override keeps the owner in control without making the check a silent formality. Detection by process list is best effort and is said so.

## Security and operational implications

- Before the recovery key, the device code or the export passphrase is shown, the app lists running processes that match known agent hosts and terminal or automation apps and asks the owner to quit them. It refuses to show these secrets until they are gone or the owner explicitly overrides; the override is logged.
- Hand steps that show or take the recovery key, the device code and the Bitwarden passphrase finish before the step that hands control to the agent. The owner is told to finish the import before granting any agent program Screen Recording, Accessibility or Input Monitoring.
- After a successful import the app moves the export file to the Trash itself and reminds the owner to empty it, and shows the imported item count next to Bitwarden's count so a swapped file stands out.
- Setup also checks for Touch ID for `sudo`, automatic login and broad privacy grants (Accessibility, Screen Recording, Input Monitoring, Full Disk Access) to agent programs, and warns without blocking (T-090). Automatic login on is a conditional hand step (SA 6.2), because Touch ID is unavailable after a restart until a password login.
- Guided sorting of secrets into Free, Ask and Never is offered as the first step after setup (T-021).

## Evidence

- [Security review SEC-03](../architecture/review/security.md); [THREAT_MODEL T-061, T-067, T-090](../security/THREAT_MODEL.md); [SYSTEM_ARCHITECTURE 6.2](../architecture/SYSTEM_ARCHITECTURE.md); [CTO_WORKLOG, rulings on design review](../CTO_WORKLOG.md); [PRD PD-14, OQ-33](../product/PRD.md).

## Decision

Make the secret-bearing hand steps a quiet setup phase that runs first, before the agent's part, after asking the owner to quit known agent programs, with a logged override. Warn at setup about risky system settings and grants.

## Consequences and accepted compromises

- The hand-step order differs from PD-14 as written (founder item OQ-33).
- Process detection is best effort; a renamed or unknown agent is not detected.
- An owner who overrides accepts the capture risk, and the log says so.

## Revisit conditions

- The founder rejects the reordering (OQ-33).
- macOS offers a supported way to block screen capture of a window: add it and relax the quit request.

## Amendment (2026-12-07, founder answers)

On 2026-12-07 the founder accepted the CTO recommendation on PRD OQ-33 with no change; the decision is PRD PD-32, which amends PD-14 and PD-26. Item (c) is this ADR: the hand steps that show or take the recovery key, the device code and the Bitwarden export passphrase run first, before the agent's part of setup, and the app asks the owner to quit known agent programs first, with a logged override. Setup also warns, without blocking, about Touch ID for sudo and broad privacy grants to agent programs. Item (d) adds an extension-install hand step for owners who use browser fill only if spike F4/S5 shows an agent cannot install the extension without a person. "Founder item OQ-33" in the consequences now reads as decided by PD-32, and the revisit condition "The founder rejects the reordering (OQ-33)" no longer applies.

## Amendment (2026-12-08, PD-45 cut list)

PRD PD-45 (2026-12-08) removes the device code from the first release (ADR 0010 amendment). The secret-bearing hand steps are now the recovery key and the Bitwarden export passphrase; every mention of the device code in the context, the decision and the amendment above reads as removed. The ordering, the quit-agent-programs check and the logged override are unchanged.
