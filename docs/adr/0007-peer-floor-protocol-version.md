# ADR 0007: Peer admission by build floor plus wire-protocol version

## Status

Accepted 2026-12-07 (decision panels F3 and F4). Admission shape proposed (SA-D5); pending spikes F3/S7 and F1/SP-16 (F3/S4 applied to XPC only). Amended 2026-12-07 (REL-03, OPE-02, OPE-11, see Amendment). Amended 2026-12-08 (PD-47, see Amendment): code identity pinned without a Team ID. Amended 2026-12-09 (PD-48, PD-50, see Amendment): admission over local sockets, pending F1/SP-16, which replaces F1/SP-15. Amended 2026-12-11 (see Amendment; its content is Proposed): pinned set of code directory hashes for N-1 peers, shim reconnect after a core restart, one live owner connection, pre-admission bound. Pending PRD OQ-63 (N-1 window of the pinned hash set). Amended 2026-12-11 (see Amendment, the fill listener returns): the native messaging host of ADR 0052 returns as an admitted peer on its own socket; the courier is never admitted on a core listener. Amended 2026-12-12 (see Amendment, ADR 0052 accepted): ADR 0052 accepted (PRD PD-93), keeping its pending conditions; accepted with it: the amendment of 2026-12-11 "the fill listener returns"; the amendment "pinned hash set, shim reconnect, one owner connection, pre-admission bound" stays Proposed, pending PRD OQ-63. Amended 2026-12-21 (see Amendment, agent-first 0.1 scope; accepted with ADR 0059 on 2026-12-21): in 0.1 the core admits peers by uid, not by audit token and code identity; the peer floor and protocol range stay, checked against what the peer declares. Amended 2026-12-22 (see Amendment, the hello for 0.1; its content is Proposed): the first message of a connection, with the protocol version in the header of every frame and one supported version in 0.1.

## Date

2026-12-07

## Context and problem

After an update, running agent processes keep an old shim, CLI or native host. The first F3 rule (peer build must equal the core's build) and the F1 and F4 rule (peer at or above a floor) conflicted. MCP clients do not reliably restart a stdio server that exits (R3 V2 is a protocol SHOULD; secondary Claude Code issue reports say stdio servers are not reconnected automatically).

## Requirements and constraints

- PD-04, PD-26, SEC-20, F3 RT-2 (high, must change), F4 RT-10, F1 downgrade protection, R2 C2.

## Options considered

1. **Floor plus protocol range, same rule on every listener (chosen).**
2. **Exact build equality (F3 first draft):** every update silently removes the Kexat tools from running agent sessions; little security value because shim and CLI are not principals.
3. **No version check:** allows downgrade to old genuine builds with known bugs.

## Trade-off analysis

Equality buys protection only against old builds with known bugs, which a floor already covers (F3 RT-2). The floor rises only on a security fix in the app, shim, CLI or host, so ordinary updates keep running agent sessions alive. A separate core floor protects the database against opening by an older core. The cost is two stored floors and a wire-protocol version to manage.

## Security and operational implications

- Admission requires: Developer ID code identity, hardened runtime without `get-task-allow`, owner uid, build at or above the effective peer floor, and `proto` within the core's supported range for that listener; otherwise `client_outdated` and close.
- Peer floor: compiled into each core release and stored as a MAC-protected trust anchor in the database; effective floor is the maximum. Pre-unlock checks use only the compiled-in floor (F1 RT-4).
- Core floor: lowest core build allowed to open the database; set to the running build at each unlock and raised to the writer build on restore; an older core relocks with "install build N or later". Bad releases are fixed forward.
- Security fixes in the app also bump the keychain access-group version (ADR 0009).

## Evidence

- Decision panels F3 (finding RT-2), F1 (section 6.5, findings RT-1, RT-4) and F4 (finding RT-10), as summarised in this ADR; [SYSTEM_ARCHITECTURE 4.1, 6.17, Appendix B](../architecture/SYSTEM_ARCHITECTURE.md); [R2 8.2 C2](../research/tech/R2-secure-enclave-approvals-keys.md)
- Claude Code MCP reconnect reports (secondary): claudeissues.com mirrors of issues 43177, 43847 and 82746, cited in finding F3 RT-2 (secondary sources).
- Code Signing Requirement Language: https://developer.apple.com/library/archive/documentation/Security/Conceptual/CodeSigningGuide/RequirementLang/RequirementLang.html (`info [key] >= "value"` verified for `CFBundleShortVersionString`; same form for `CFBundleVersion` is inferred, F1/SP-5).

## Decision

Apply one admission rule on all three listeners: code identity, build at or above the peer floor, and wire-protocol version inside the core's supported range. Keep a separate core floor for the database. "Same build" is only the packaging rule. The owner app may be held to a stricter rule because postinstall restarts it.

## Consequences and accepted compromises

- Old shims in long-running agent sessions get `client_outdated` when the floor rises and the user must restart the agent session.
- Two floors and a protocol range must be tested across updates (F3/S7: a still-running build N shim keeps working after N+1 when N is above the floor).

## Revisit conditions

- F3/S4 shows the version clause fails for command-line tools: use the accept-time signing-information check.
- Spike F3/S7 shows running shims break across an ordinary update: tighten protocol compatibility rules.

## Amendment (2026-12-07)

Design-review concerns REL-03 and OPE-02. The core floor is no longer raised to the running build at the start of every unlock when that build carries a schema or format migration. It is raised only after the migration is promoted as a new generation and verified (SA 5.7 item 5). Until then the previous build can still open the previous generation, which is kept until the first post-migration backup is acknowledged (SA 5.3.1 step 5). The migration and support-window rules are in ADR 0035.

Second change, OPE-11. Each listener supports the current and the previous wire-protocol version; a protocol bump needs a deprecation release first. The extension-to-host link follows the same range policy (OPE-08). A mixed-version install matrix (N-1 shim, host and app against the N core, and the reverse) runs in T2 for every release (SA 4.1, 4.8.1).

## Amendment (2026-12-08, PD-47 no paid Apple account)

Read with ADR 0043. The admission item "Developer ID code identity" is replaced by the code identity pinned without a Team ID (for example the code directory hash recorded at install from the single package, ADR 0002), as proven by spike F1/SP-15. The other admission items (hardened runtime without `get-task-allow`, owner uid, peer floor, protocol range) stand. Pass for F1/SP-15: 0 admissions of a non-genuine peer in 20 attempts each (re-signed or modified copy, library injection), and genuine peers admitted after an update. If it fails, dependent work stops and the maintainers choose between paying and a stated weaker guard.

## Amendment (2026-12-09, PD-48, PD-50)

Read with ADR 0044 and ADR 0046. The admission rule now applies to the core's local Unix-socket listeners (ADR 0044), not to XPC listeners. There is no fill listener and no extension-to-host link in the first release (PD-48, ADR 0046), so the listeners are the owner socket for the app and the agent socket for the CLI and shim; ssh-agent and the day-two gateway keep the owner-uid rule of ADR 0021 and ADR 0022.

- **Admission items.** Owner uid by `getpeereid`; the peer's code identity, pinned without a Team ID, and the hardened runtime without `get-task-allow`, both checked by the core from the peer audit token and its code signature (ADR 0044); build at or above the effective peer floor; and `proto` within the supported range. The items and the floors are unchanged; only who enforces them changes, from an XPC code-signing requirement to the core's own check.
- **Build number.** The core evaluates the same requirement form itself against the code it obtains from the audit token: the pinned code directory hash, `identifier`, and the `info [CFBundleVersion] >=` floor clause (SA 4.1). Whether the info-plist clause works for ad hoc signed command-line tools is part of spike F1/SP-16. A build number the peer only states about itself is not enough.
- **Spikes.** F1/SP-16 replaces F1/SP-15 for socket admission. Its criteria cover another process of the same user, a re-signed copy and PID reuse. The library-injection case of F1/SP-15 (code injected into a genuine peer) is not named in F1/SP-16 and stays open until a spike in [IMPLEMENTATION_PLAN section 2](../architecture/IMPLEMENTATION_PLAN.md) carries it. F3/S4 tested XPC requirements for command-line tools and no longer applies.
- **Mixed-version matrix.** The T2 matrix of the OPE-11 change covers the N-1 shim, CLI and app against the N core, and the reverse; the native host is not in the first release.

## Amendment (2026-12-11): pinned hash set, shim reconnect, one owner connection, pre-admission bound

The content of this amendment is **Proposed** (2026-12-11) and waits for maintainers to accept it; the Decision above and the earlier amendments stand until then. It adds cases and guards and removes none, except one widening that it states for maintainers to decide: the pinned hash set admits a genuine binary of the previous release on the agent socket (PRD OQ-63). It resolves three contradictions found in review: SA 4.1 pinned one code directory hash while this ADR promises that N-1 peers keep working; F3/S7 expected still-running build-N shims to be refused after N+1, against the Consequences above and SA 6.17 step 4; and no text said what the shim does after a core restart.

- **A pinned set of code directory hashes, not one hash.** The Consequences above promise that a still-running build-N shim keeps working after N+1 when N is at or above the peer floor (F3/S7), and the OPE-11 amendment promises that peers from release N-1 work against core N. One recorded code directory hash admits only the current build, so it cannot keep either promise. Admission on the agent socket therefore pins a root-owned set of code directory hashes that holds, for each peer binary, at most two builds: the current build and the release it replaced (N-1). Every entry is a genuine build recorded from the single package (ADR 0002) at install or at an update. Each update replaces the set with the new build and the build it replaced, so every older build leaves the set whatever the peer floor, and a rise of the peer floor also removes every entry below it. Every release that fixes a security bug in the app, the shim or the CLI raises the peer floor past the affected builds, so a fixed build never stays admitted as N-1. The owner socket admits only the current build of the app, the stricter rule the Decision above allows because postinstall restarts the app; the N-1 app case of the OPE-11 mixed-version matrix therefore expects refusal on the owner socket until postinstall has restarted the app. Stated widening: compared with one pinned hash, the set admits on the agent socket a retained or copied genuine binary of release N-1 until the next update or a floor rise; under ad hoc signing (PD-47) the hash travels with the file, so a same-user process can run a saved copy of that build. Maintainers decide whether to accept this window (PRD OQ-63). Where the set is stored is fixed at M0 with the F1/SP-16 result; only the package writes it. Under ad hoc signing (PD-47) the `identifier` and `info [CFBundleVersion]` clauses stay as checks, but any ad hoc binary can state them, so authenticity rests on the hash set alone. Whether a still-running N-1 process can still be validated after the package has replaced its file on disk is UNVERIFIED; F1/SP-16 and F3/S7 each now carry a retained N-1 peer case, F1/SP-16 also a copied build-N-2 binary and an N-1 app on the owner socket, both refused, and the promise holds only if they pass.
- **The shim after a core restart or update.** A core restart or update ends every session and every grant (the lock on restart, PD-04, is unchanged). The `kexat` shim reconnects with capped backoff, checks again with `getpeereid` that the peer is the core account, re-sends its hello (the first message, with `proto`, SA 4.1) and registers a new session. It never carries a grant across: the new session starts with none, and an Ask secret needs a new approval. Until the new session is registered, the shim's calls return `vault_unavailable` (SA 4.12). A shim below the new peer floor or outside the protocol range gets `client_outdated` and exits, as before.
- **F3/S7 criteria.** The F3/S7 row in IMPLEMENTATION_PLAN section 2 now agrees with this ADR and SA 6.17: after N+1 is installed, still-running build-N shims at or above the peer floor reconnect, register a new session with no grant and keep working; shims below the floor get `client_outdated`. The app is restarted by postinstall.
- **One live owner connection.** At most one admitted connection on the owner socket is live at a time: a second admitted owner connection is refused while one is live. A connection stops being live when it closes or its peer process exits, so the app's own reconnect after a drop is admitted. The core sends every core-to-app message (SA 4.2) only on the live owner connection, and accepts an `answer` only on the connection that received the matching `show`. The refused connection gets one fixed reply, `owner_channel_busy`, carrying the live connection's peer process id and executable path as the core read them at admission, and is then closed; the app shows them as reported, not as proof. That the executable path can be read from the audit token is UNVERIFIED (F1/SP-16). Stated limit: a same-user process that starts the genuine app first can hold the one slot; that denies the owner channel (availability only, shown to the owner by `owner_channel_busy`) and grants nothing, because every approval still needs a fresh Touch ID signature (ADR 0011).
- **Pre-admission bound.** On every core socket face (the owner socket, the agent socket, the ssh-agent socket, and the gateway socket on day two), the core caps the number of connections not yet admitted, per socket and per peer process id, and puts a deadline on the admission check, which on the owner and agent sockets includes the code-signature check; a connection over a cap or past the deadline is closed without a reply. On the owner socket one pending slot is kept for a connection whose peer the core matches to the current app build. On the owner and agent sockets, which check code identity, where the audit token gives the peer's code directory hash without parsing its signature, the core refuses a peer whose hash is not in the pinned set at once, before the full code-signature evaluation and before waiting for its hello; whether the hash can be read this way is UNVERIFIED (F1/SP-16), and until it is shown the kept slot and the early refusal rest on the full evaluation. The check runs off the accept path, so a slow or crafted code signature must not stall accepting other connections (to be shown by F1/SP-16). The caps and the deadline are starting values in SA 4.1 that F1/SP-16 measures, with a case in which 16 slow-signature or silent connectors do not stop the genuine app from being admitted within the deadline. The code-signature evaluation parses peer-chosen signature data with Apple system code, which on recalled Apple behaviour runs inside the core (UNVERIFIED; F1/SP-16 records where the evaluation runs); it is added to the IND-06 parsing scope (ADR 0004 amendment of 2026-12-11). Its cost and parser risk are UNVERIFIED.

## Amendment (2026-12-11): the fill listener returns

- The amendment of 2026-12-09 says there is no fill listener and no extension-to-host link in the first release. Under ADR 0052 (proposed 2026-12-11, built last, pending SA/S-11 and F1/SP-16) the native messaging host returns and talks to the core over a socket (recommended in ADR 0052: a dedicated socket of its own, for example `run/fill.sock`). The admission rule of this ADR (build floor, wire-protocol version and the pinned code identity, as amended) applies to it as to the other peers, together with the parent-process check that admits only a caller whose parent is the genuine Chrome (technical lead's ruling, recorded as PRD PD-78, which maintainers may revisit; an added guard for which no claim is made, UNVERIFIED until SA/S-11).
- The courier of ADR 0050 is not a listener peer: the core opens its job channel to the courier, with `getpeereid` checks on both sides, and the courier is never admitted on `run/owner.sock`, `run/agent.sock` or `run/ssh/agent.sock`.

## Amendment (2026-12-12): ADR 0052 accepted

- On 2026-12-12 the maintainers accepted ADR 0052 (PRD PD-93), keeping its pending conditions (its spikes, or design-only status, or open questions). Accepted with it, as tied to it: the amendment of 2026-12-11 "the fill listener returns" above; nothing in it that depends on a spike is claimed until it passes. Every other amendment above keeps its own status; the amendment "pinned hash set, shim reconnect, one owner connection, pre-admission bound" stays Proposed, pending PRD OQ-63.

## Amendment (2026-12-21): agent-first 0.1 scope (ADR 0059, Proposed)

ADR 0059 item 12 (PRD OQ-132) proposes that in 0.1 the core admits a peer on its sockets by the peer's uid (`getpeereid`) plus the peer floor and the wire-protocol version, not by audit token and code identity. The courier channel keeps its peer checks on both sides, by uid. With no app in 0.1 the owner socket `run/owner.sock` has no app peer. The code-identity admission item and the pinned hash set of this ADR return in 0.2 with F1/SP-16. The peer floor and the protocol range of this ADR are not changed, but in 0.1 they are checked against the build and protocol version the peer declares, so they refuse an honest older client and are not an admission control. The stated limit is that any program of the owner account counts as an agent in 0.1. Items 16 and 20 (OQ-128) propose that the root setup and restore steps reach the core over `run/owner.sock`, which the core serves for these steps only to a peer with euid 0 (uid check only; the peer's program is not checked in 0.1); the owner starts the step with `/usr/bin/sudo`. The original decision stays in force for 0.2, and for 0.1 too until ADR 0059 is accepted and OQ-128 and OQ-132 are ruled.

## Amendment (2026-12-22): the hello for 0.1 (ADR 0060, Proposed)

Proposed with ADR 0060 and accepted only with it. It sets how the version and floor checks of this ADR travel in release 0.1:

- **Protocol version.** It is a field in the header of every frame, not only of the first message. Each channel has its own number, 1 in 0.1, and 1 is the only version supported, since no earlier release exists. Any other version is refused with `client_outdated` and a close. The range policy (the current and the previous version) applies from the first version bump.
- **Build.** The client states its build in the hello, the first frame of a connection, and the core answers with its own build and the fields of the fixed lines, the state of the core among them (ADR 0060). A build below the peer floor is refused with `client_outdated` and a close.
- **Second owner connection.** The `owner_channel_busy` refusal of the amendment of 2026-12-11 is the hello reply, with the peer's process id and, when it could be read, its path.
- **Core restart.** `kexat` itself makes the reply-withheld code of PRD PD-82 when an `http_request` ends without a valid reply after its whole frame was written.
- **Fixed for good.** The frame header, the refusal frame and the numbers of its two codes, `client_outdated` and `invalid_request`, never change in later versions, so an old client and a new core can always tell each other so.
- **Not changed.** These checks read what the peer declares. They refuse an honest older client and are not an admission control (ADR 0059 item 12). The pre-admission bound and its 2-second deadline stay, and the hello must arrive inside it.
