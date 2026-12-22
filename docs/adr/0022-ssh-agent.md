# ADR 0022: SSH agent served by the core: one socket, bind-required signing, RSA owner-only

## Status

Accepted 2026-12-07 (decision panels F4 and F2); RSA narrowing accepted 2026-12-07 (PD-39, narrowing PD-12; formerly PRD OQ-41). Pending spikes F4/S4, F2/S-1. Amended 2026-12-07 (PD-39, see Amendment). Amended 2026-12-09 (PD-50, PD-51, see Amendment): Rust core; ECDSA signing and some host-key verification have no library in ADR 0045 yet. Amended 2026-12-21 (see Amendment, agent-first 0.1 scope; accepted with ADR 0059 on 2026-12-21): SSH signing is not part of 0.1 and is a later item, so spike F4/S4 does not gate 0.1.

## Date

2026-12-07

## Context and problem

FR-23 and PD-25 require SSH login signing, refused unless the server's key matches one the owner recorded, with no other SSH signing on day one (so no commit signing). The SSH protocol requires a Unix socket. OpenSSH has had fail-open agent-bind bugs (9.3, 9.6, 10.5 lessons per R4), so the core must fail closed.

## Requirements and constraints

- FR-23, INT-06, PD-25, PD-15, PD-12, SEC-02, SEC-03, AC-18, PD-10.
- F2 RT-6: RSA SSH keys cannot be imported with the allowed code bases (CryptoKit has no RSA signing for SSH).
- F3 RT-6 and F2 RT-7: no owner-side SSH bridge.

## Options considered

| Option | Summary | Outcome |
|---|---|---|
| S1 | Custom agent in the core with full bind enforcement, OpenSSH sign-time checks ported | **Chosen**; stock OpenSSH `ssh-agent` kept as a differential test oracle |
| S2 | Stock `ssh-agent` under the core account with `ssh-add -h` and `SSH_ASKPASS` | Confirm answer is an exit code, which PD-23 forbids; no PD-02 session approvals; prompt cannot name the destination |
| S3 | `kexat ssh` wrapper where the core is the SSH client | Full SSH client in the core; breaks tooling that shells out to `ssh` |
| S4 | Plain agent with no bind | Cannot meet PD-25 |

Attribution: one shared socket with an advisory ancestry label chosen over per-session sockets from a launcher (sessions carry no safety weight, PD-03). Owner-side SSH bridge rejected (SA Appendix B).

## Trade-off analysis

Serving the agent from the core removes a bridge process and lets the core verify the bind signature itself, at the cost of owning an SSH agent implementation parsed in per-connection helper jobs. Narrowing RSA to owner-only means imported Bitwarden RSA keys are not usable by agents, and Kexat offers a fresh Ed25519 key for the owner to register; this narrows PD-12 and is consistent with PD-15 (existing readable copies should be replaced anyway).

## Security and operational implications

- Socket `run/ssh/agent.sock`, node mode 0600 owned by the core account plus an ACL for the owner uid, `getpeereid` must equal the owner uid at accept. It exists while the core runs, locked or not.
- Served messages: `REQUEST_IDENTITIES`, `SIGN_REQUEST`, `EXTENSION` (`session-bind@openssh.com`, `query`); everything else `SSH_AGENT_FAILURE`.
- Sign-time rules (SA 4.7; rule 9 changed): no valid bind fails closed; exactly one non-forwarding bind per connection and any extra, forwarding or failed bind poisons the connection; binds are processed identically locked or unlocked; bound host key must be in the owner's recorded keys for that key; sign data must parse strictly as `SSH_MSG_USERAUTH_REQUEST` (no sshsig); session id and embedded host key must match the bind; user name must match any recorded user; caps from OpenSSH and at most 8 signs per connection; guard level and a current grant required.
- Agent-usable key types: Ed25519, ECDSA P-256, P-384, P-521 via CryptoKit. RSA keys are never agent-usable.
- Host-key trust sources and labels per SA 4.7 (built-in provider list, host CA, out-of-band fingerprint, weak labelled first-connection record); `known_hosts` is never a trust source.
- The SSH path never raises a popup; an Ask key needs `request_access` first. Refusal reasons are visible through `kexat why`, not in the SSH protocol. `ControlMaster` reuse is documented as after-access misuse (F4 RT-19).

## Evidence

- Decision panels F4 (finding RT-19) and F2 (finding RT-6), as summarised in this ADR; [R4 recommendation 1, C-2, C-3, S1 to S7](../research/tech/R4-ssh-browser-fill.md); [SYSTEM_ARCHITECTURE 3.8, 4.7, 6.8](../architecture/SYSTEM_ARCHITECTURE.md)
- ssh-agent protocol: https://www.rfc-editor.org/rfc/rfc9987.txt ; OpenSSH `sshconnect2.c` and portable source: https://raw.githubusercontent.com/openssh/openssh-portable/master/ (`session-bind` behaviour VERIFIED from OpenSSH `PROTOCOL.agent` and source, checked before 2026-12-07).
- GitHub SSH fingerprints: https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/githubs-ssh-key-fingerprints
- Whether ProxyJump hops bind separately at runtime is UNVERIFIED (R4 T3). Fingerprints for providers other than GitHub are UNVERIFIED until checked at build time.

## Decision

The core serves the ssh-agent protocol on `run/ssh/agent.sock` with bind-required, host-key-bound signing under the rules above. Agent-usable keys are Ed25519 and ECDSA only; RSA keys from Bitwarden are imported owner-only and never listed to agents. Host-key recording is a Touch ID owner action with a visible trust source.

## Consequences and accepted compromises

- SSH from clients that never bind fails closed; each ProxyJump hop needs its own recorded key.
- First-connection host recording is weak and labelled.
- PD-12 is narrowed for RSA (PD-39).
- Git commit signing is not supported on day one (PD-25).

## Revisit conditions

- F4/S4 finds a needed client that does not bind, or OpenSSH changes `session-bind`: add a labelled owner-set exception or revisit rules.
- A vetted RSA signing path becomes available within the allowlist: revisit the narrowing.
- F2/S-1 shows interop failure with `/usr/bin/ssh`: fix parsing or move the helper to Rust.

## Amendment (2026-12-07, PD-39)

On 2026-12-07 PRD OQ-41 was decided as recommended, with no change; the decision is PRD PD-39. It narrows PD-12: imported RSA SSH keys are owner-only, and Kexat offers a fresh Ed25519 key for agent use; other imported SSH keys follow PD-12. The consequence on narrowing PD-12 above now reads as decided by PD-39. Spikes F4/S4 and F2/S-1 are still pending.

## Amendment (2026-12-09, PD-50, PD-51)

Read with ADR 0044 and ADR 0045. The Rust core `kexatd` serves the ssh-agent protocol on `run/ssh/agent.sock` under the rules above; the socket, its ACL, the bind-required signing rules, the trust sources and the per-connection helper `ssh` job are unchanged. Stock OpenSSH `ssh-agent` stays the differential test oracle.

- **Ed25519.** Agent-usable Ed25519 signing, including the fresh key Kexat offers under PD-39, uses `ed25519-dalek`; `session-bind` signatures by Ed25519 host keys are verified with `verify_strict` (ADR 0045).
- **ECDSA signing: open.** ADR 0045 has no library for ECDSA P-256, P-384 or P-521 signing (`p256` is verify-only). The agent-usable key types above are not narrowed by this amendment; the ECDSA part cannot be built until an amendment to ADR 0045 adds a vetted signing implementation under the ADR 0042 review. Narrowing the key types instead would change PD-12 and goes to PRD section 21.
- **Host-key verification: partly open.** `session-bind` signatures by ECDSA P-256 host keys can be verified with `p256`. Verification for ECDSA P-384, P-521 and RSA host keys has no library in ADR 0045 and is decided at M0 with the signing gap. Until then a bind whose host-key type cannot be verified fails closed, as every failed bind does under the rules above.
- **Revisit.** "Move the helper to Rust" in the revisit conditions is moot; an interop failure in F2/S-1 is fixed in the Rust parser.

## Amendment (2026-12-21): agent-first 0.1 scope (ADR 0059, Proposed)

ADR 0059 item 17 (PRD OQ-115) proposes that SSH signing is not part of 0.1 and is a later item. Spike F4/S4 does not gate 0.1 (item 18, OQ-129). The original decision stays in force for later releases, and for 0.1 too until ADR 0059 is accepted and OQ-115 and OQ-129 are ruled.
