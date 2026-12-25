# ADR 0044: Rust core and a small Swift app over a local Unix socket

## Status

Accepted 2026-12-09 (maintainers; PRD PD-50). Supersedes ADR 0003 (Swift everywhere) and ADR 0006 (XPC listeners). Peer admission over the socket is pending spike F1/SP-16, which replaces F1/SP-15. No admission claim is made until F1/SP-16 passes. Amended 2026-12-11 (see Amendment): F1/SP-16 descriptor cases in both directions. Amended 2026-12-11 (see Amendment): dependency inventory revisit condition. Amended 2026-12-11 (see Amendment): a fourth Rust process, the courier, and a new boundary (ADR 0050, proposed 2026-12-11, accepted 2026-12-12 pending SA/S-10); dependency rule unchanged. Amended 2026-12-11 (see Amendment, the core without network and the browser bridge host): the courier is the only process that goes online, the update check included; a native messaging host for the Chrome extension joins, with peer checks on a socket of its own as recommended in ADR 0052 (pending SA/S-11 and F1/SP-16). Amended 2026-12-12 (see Amendment, ADR 0050 and ADR 0052 accepted): ADR 0050 and ADR 0052 accepted (PRD PD-93), keeping their pending conditions; accepted with them: the amendments of 2026-12-11 "the courier, a fourth Rust process (ADR 0050)" and "the core without network and the browser bridge host". Amended 2026-12-13 (see Amendment, async runtime; proposed with ADR 0055 and accepted with it on 2026-12-13): the open async runtime item is answered by ADR 0055, no runtime. Amended 2026-12-13 (see Amendment, CBOR; proposed with ADR 0056 and accepted with it on 2026-12-13): the CBOR part of the open CBOR and JSON item is answered by ADR 0056, no library; JSON stays open. Amended 2026-12-13 (see Amendment, ADR 0055 and ADR 0056 accepted): ADR 0055 and ADR 0056 accepted (PRD PD-101), keeping their pending conditions; accepted with them: the amendments of 2026-12-13 "async runtime" and "CBOR". Amended 2026-12-13 (see Amendment, HTTP and TLS client; Proposed with ADR 0057 and accepted only with it): the HTTP and TLS client item is answered by ADR 0057, linked into the courier only; no second Kexat `unsafe` or FFI site is added, and one `_exit` call joins the one reviewed crate. Amended 2026-12-21 (see Amendment, agent-first 0.1 scope; accepted with ADR 0059 on 2026-12-21): 0.1 has no Swift app, and the core admits socket peers by uid only; audit-token and code-identity admission applies again from 0.2, gated by F1/SP-16. Amended 2026-12-22 (see Amendment, the provider's build controls; Proposed with ADR 0057 and accepted only with it): the recommended TLS provider is unchanged, a build links no prebuilt object file of it, and its search for a system library is turned off; no crate is admitted. Amended 2026-12-22 (see Amendment, wire format for 0.1; its content is Proposed): ADR 0060 answers the open socket frame format for release 0.1. Amended 2026-12-24 (see Amendment, the SQLCipher source crate; accepted 2026-12-24 with the ADR 0013 amendment "the SQLCipher version and its source crate"): the allowlist gains `sqlcipher-src` `=421.0.0`, after its source passes the comparison with the signed SQLCipher release. Amended 2026-12-25 (see Amendment, one SQLite call in the FFI crate; Proposed with the ADR 0013 amendment "a failed first start of SQLCipher is final" and accepted only with it): the one FFI crate also holds the call that starts SQLite.

## Date

2026-12-09

## Context and problem

ADR 0003 chose Swift for every component and ADR 0006 chose XPC Mach services for every peer of the core. No code exists yet. Linux and Windows are planned after the first release, and the Swift and XPC choice ties the core, the parser helper, the CLI and the MCP shim to macOS. Several established password managers ship a Rust core under thin platform apps (UNVERIFIED in this ADR; no primary source fetched). The question is which language each component uses and how the core talks to the owner app and to agents, without weakening any guard (AGENTS.md section 3 rule 3).

## Requirements and constraints

- PD-04 (a trap in the core locks Kexat for every agent), PD-23 (Secure Enclave approval key, Touch ID, native popup), PD-26 (core under its own system account), INV-03 (the agent channel never accepts a signature or an owner action), SEC-01, SEC-20, AG-04.
- Platform facts that do not change with the language: a system-domain daemon cannot use the data protection keychain, Touch ID or biometric keys (TN3137, ADR 0008), so the Secure Enclave keys and LocalAuthentication stay in an owner-session app.
- No custom cryptography (AGENTS.md section 3 rule 1); no third-party build-time code fetched from outside the repository (section 3 rule 5).
- Zero budget (PD-46); no paid Apple account (PD-47, ADR 0043), so no Team ID can be named in any code identity.

## Options considered

1. **Rust core, helper, CLI and shim; small Swift app; local Unix socket with peer checks between app and core (chosen).**
2. **Swift everywhere over XPC (ADR 0003, ADR 0006):** native XPC and Security framework access, but every component is macOS-only and a second implementation is needed for Linux or Windows.
3. **Rust core linked into the Swift app through FFI:** puts the vault master key in the owner session and overturns PD-26 and ADR 0008; rejected.
4. **Rust core reached over XPC through FFI bindings:** keeps the XPC per-message requirement but adds unsafe FFI at the most security-critical boundary, which ADR 0003 counted against Rust; still macOS-only at the transport.
5. **Go core:** no reliable secret wipe (ADR 0003 option D); rejected.

## Trade-off analysis

The Rust core gives memory safety without a garbage collector, portable logic for later platforms and one language for the core, the helper, the CLI and the MCP shim. The Swift app stays small: popup UI, Touch ID, Secure Enclave keys, and the backup courier role of ADR 0015. A Unix socket works on every planned platform and is already used for ssh-agent (ADR 0022) and the day-two gateway (ADR 0021).

The cost is the peer-identity argument that made ADR 0006 choose XPC. Research R1 F-14 found that on macOS `getpeereid` and `LOCAL_PEERCRED` are fixed at connect and reliable for uid and gid only, while `LOCAL_PEERPID` and `LOCAL_PEERTOKEN` report the last process that used the peer socket, not the connector. XPC gave a system-checked per-message code-signing requirement; a socket gives that only if the core reads the peer audit token and checks the peer's code signature itself, and only if the race in F-14 cannot be used to pass a genuine peer's identity to another process (for example by descriptor passing or inheritance). This ADR does not claim that it can. Spike F1/SP-16 decides it, and the owner channel and agent channel stay separate sockets so INV-03 does not rest on admission alone.

A Rust crate tree also runs build scripts and proc macros on the build machine (the reason ADR 0003 gave against Rust). The dependency rule below answers that with a short allowlist, audits of every build script and proc macro, and CI checks.

## Security and operational implications

- **Components.** Rust: the core `kexatd` (all policy, storage, cryptography, egress, ssh-agent), the parser helper `kexat-parse` (ADR 0004), and the CLI and MCP shim `kexat` (ADR 0018). Swift: `Kexat.app` with popup UI, Touch ID, the Secure Enclave approval and unlock keys (ADR 0009) and the backup courier (ADR 0015). The app holds no policy logic: it renders statements the core mints (ADR 0011) and returns signatures the core verifies.
- **No FFI between app and core, no XPC.** The app and the core are separate processes that exchange length-prefixed messages over a local Unix socket. The core keeps one listener per peer class, each in a directory the core account owns, with a node ACL for the enrolled owner uid: `run/owner.sock` for the app, `run/agent.sock` for the CLI and shim, `run/ssh/agent.sock` for ssh-agent (ADR 0022) and, on day two, `run/gateway.sock` (ADR 0021); SA 4.1 is normative. Only the owner socket accepts approval signatures and owner actions (INV-03). Clients check with `getpeereid` that the socket's peer is the core account before they send any byte (SA 4.1).
- **Peer admission (pending F1/SP-16).** At accept the core requires `getpeereid` uid equal to the enrolled owner uid, then reads the peer audit token (for example `LOCAL_PEERTOKEN`) and checks the peer's code signature against the code identity pinned without a Team ID (ADR 0043, ADR 0007 amendment), with the hardened runtime and no `get-task-allow`. F1/SP-16 must show that another process of the same user, a re-signed or modified copy, PID reuse, and descriptor passing or inheritance from a genuine peer are refused. Pass criteria are in [IMPLEMENTATION_PLAN section 2](../architecture/IMPLEMENTATION_PLAN.md). If F1/SP-16 fails, work that depends on the app-core channel stops and a new ADR is written; there is no silent fallback.
- **Wire format.** Every socket face has one decoder with a size cap, a depth cap and a typed error (AGENTS.md section 7). The core decodes socket frames from agent-reachable peers; the frame format and whether its decoder runs in the core or the helper are decided at M0 under the parsing-rule scope of ADR 0004.
- **Hung core.** The ADR 0006 amendment (REL-07) carries over to the socket: every call that is not a deliberate wait has a per-call deadline, the CLI emits `vault_unavailable` itself when the core does not answer, the app reconnects with capped backoff, and the core never kills itself.
- **Unsafe and FFI sites.** Sandbox entry in the helper, `mlock`, the audit-token read, the code-signature check and any other OS call without a safe binding are confined to one small reviewed crate. Every other workspace crate uses `#![forbid(unsafe_code)]`; unsafe code inside third-party dependencies is covered by the `cargo-vet` audit instead. A second unsafe or FFI site needs an ADR.
- **Dependency rule for Rust.** Runtime crates come only from the allowlist: the cryptography set of ADR 0045, `rusqlite` with `bundled-sqlcipher` (ADR 0013), and `libc`. Each entry has a pinned version and lockfile hash, a written reason, a second reviewer and a licence check against the AGPL-3.0 allowlist. CI runs `cargo-deny` (licences, advisories, duplicate and banned crates) and `cargo-vet` (every crate in the tree is audited or exempted with a reason). The `build.rs` and proc macros of every dependency, direct or transitive, are audited before the pin is accepted. Nothing fetches code at build time from outside the repository; builds are offline from vendored sources. Any other crate (for example an async runtime, the HTTP and TLS client of ADR 0020, a CBOR or JSON library, an MCP SDK, or Argon2 and PBKDF2 for Bitwarden import) needs its own ADR at M0 before use.
- **Test-only tools.** The pinned age reference binary stays as an independent cross-check of the age crate in tests (ADR 0045, ADR 0015 amendment) and is never shipped; CI checks that no shipped binary contains it.
- **Release builds.** The release profile and the panic strategy are set at M0; the non-trapping rules of ADR 0005 apply whichever is chosen.

## Evidence

- [R1 F-14 and the socket rows of the IPC comparison](../research/tech/R1-macos-isolation-ipc.md) (racy `LOCAL_PEERPID` and `LOCAL_PEERTOKEN`, read from XNU source per R1): the main counter-evidence to this decision.
- [R6](../research/tech/R6-stack-supplychain-priorart.md) (supply chain); [SYSTEM_ARCHITECTURE 3, 4.1, 4.2, 4.3](../architecture/SYSTEM_ARCHITECTURE.md); [SECURITY_ARCHITECTURE 8](../security/SECURITY_ARCHITECTURE.md).
- TN3137 (daemons and the keychain): https://developer.apple.com/documentation/technotes/tn3137-on-mac-keychains
- `cargo-deny`: https://github.com/EmbarkStudios/cargo-deny ; `cargo-vet`: https://github.com/mozilla/cargo-vet (tools named; behaviour as used here UNVERIFIED until M0).
- Rust cores in other password managers: UNVERIFIED (no primary source fetched for this ADR).
- Whether `LOCAL_PEERTOKEN` plus a code-signature check admits only genuine peers: UNVERIFIED until F1/SP-16.

## Decision

Build the core, the parser helper, the CLI and the MCP shim in Rust, and the owner app in Swift. The app and the core talk only over a local Unix socket with peer checks: owner uid by `getpeereid`, then the peer audit token and a code-signature check against the pinned code identity, pending F1/SP-16. There is no FFI between app and core and no XPC. Runtime crates come only from the allowlist above, under `cargo-deny`, `cargo-vet` and audited build scripts and proc macros. Every other crate needs its own ADR at M0.

## Consequences and accepted compromises

- The per-message code-signing filter that XPC gave is replaced by a check the core performs itself, which must be proven (F1/SP-16) before the app-core channel is built.
- Two languages and two toolchains. The Swift app stays small and holds no policy.
- Every ADR that names Swift, CryptoKit, XPC, URLSession or Network.framework for the core is read through an amendment that points here or to ADR 0045.
- The parsing-rule scope of ADR 0004 (Apple system code allowed in the core for TLS, HTTP framing and XPC decoding) no longer covers the core's transport and HTTP stack; both are open at M0 (ADR 0004 amendment, ADR 0020 amendment).
- Open at M0, each needing its own ADR: async runtime, HTTP and TLS client, CBOR and JSON handling, socket frame format, MCP layer dependencies, Bitwarden import key derivation and decryption crates.

## Revisit conditions

- F1/SP-16 fails: stop dependent work and write a new ADR (options include XPC through a reviewed FFI layer for the owner channel only).
- A needed platform binding cannot fit in the one reviewed unsafe crate.
- `cargo-vet` or a build-script audit finds a crate in the allowlist that runs unreviewable code at build time.
- Linux or Windows enters scope: write the platform seams for app, keys and peer identity as new ADRs.

## Amendment (2026-12-11): F1/SP-16 descriptor cases in both directions

This amendment changes no decision. It makes the F1/SP-16 cases match the requirement this ADR already states, and it corrects two texts that said more than this ADR does.

- **Cases the spike row lacked.** This ADR requires that descriptor passing or inheritance from a genuine peer are refused. The F1/SP-16 row in IMPLEMENTATION_PLAN section 2 listed no descriptor case. The row now carries a passed descriptor (`SCM_RIGHTS`) and an inherited descriptor.
- **The reverse direction.** R1 F-14 found that `LOCAL_PEERTOKEN` reports the last process that used the peer socket. A descriptor can therefore also travel the other way: another process of the same user opens the connection and a genuine binary then uses it, for example when the genuine binary is started with the connection as an inherited descriptor, or when the connecting process replaces itself with the genuine binary by `exec`. Whether such a borrowed connection is admitted is UNVERIFIED. It is a case of the race this ADR names, and F1/SP-16 now tests it. The descriptor cases depend on timing, so each runs at least 1,000 attempts.
- **Re-validation is not a per-message check.** SA 4.1 repeats the validation against the stored audit token before the core acts on each owner-socket message. That repeat stays. It is meant to show that the admitted process is still genuine (UNVERIFIED, F1/SP-16); it does not show which process wrote a message. SA 4.1 no longer says that it keeps the per-message strength of XPC, and F1/SP-16 now measures whether a message written by a non-genuine process on an admitted connection is refused.
- **One reading until the spike passes.** SA, SEC TB-02, TM TB-02 and T-003, and R-58 now state the same three things: this ADR requires refusal; refusal is unproven; until F1/SP-16 passes, assume a handed-on descriptor keeps its admission and a borrowed connection may be admitted. No admission claim is made (SEC 11).
- **Failure.** Unchanged: if F1/SP-16 fails, work that depends on the app-core channel stops and a new ADR is written (Revisit conditions). R-58, SEC 12 and SA Appendix C now name the new ADR next to the choice of ADR 0043.

## Amendment (2026-12-11): dependency inventory revisit condition

This amendment changes no decision. It adds one revisit condition that the list above lacked.

- **Revisit condition added.** The Rust dependency tree that M0 actually admits is larger than maintainers accept for the core: the transitive crate inventory recorded by F2/S-5, together with the crates admitted by the M0 ADRs (async runtime, HTTP and TLS client, CBOR) and by the ADR 0045 gaps (slot D P-256 key agreement and AES-GCM, ECDSA SSH signing, Bitwarden export). Then the Rust and Swift comparison is re-run with the measured numbers and recorded as a new ADR, as the F2/S-5 fallback already says. The size of that tree is UNVERIFIED until F2/S-5 runs.

## Amendment (2026-12-11): the courier, a fourth Rust process (ADR 0050)

The content of this amendment is **Proposed** (2026-12-11) and waits for maintainers to accept ADR 0050; the Decision above and the earlier amendments stand until then.

- **Components.** A fourth Rust process, the courier, joins the core, the parser helper and the CLI and MCP shim. It runs under its own role account and is the only Kexat process with outbound network reach for agent requests. The core list above loses "egress".
- **New boundary.** The core-courier channel is a one-way job hand-off from the core over a Unix socket that only the core account can open, with `getpeereid` checks on both sides before any byte is sent, as for the helper (SA 3.2). It is not one of the core's listeners: the courier is never admitted on `run/owner.sock`, `run/agent.sock` or `run/ssh/agent.sock`, and the owner and agent peer admission above (pending F1/SP-16) is unchanged.
- **Dependency rule unchanged.** The HTTP and TLS client still needs its own ADR at M0 and comes from the allowlist rule above; it is linked into the courier only, unless the answer to PRD OQ-67 keeps the update-manifest fetch in the core. The courier links the one reviewed unsafe crate for `mlock` and sandbox entry. Open: system trust evaluation and the system resolver that ADR 0050 recommends for the courier may need calls into Apple frameworks (for example Security.framework) through FFI, either inside the chosen TLS crate or in Kexat code (UNVERIFIED which). Recommended: any such call that Kexat code makes lives in the one reviewed unsafe crate, recorded with the client-choice ADR at M0; FFI inside a third-party crate is reviewed under that ADR. Until then this amendment adds no `unsafe` or FFI site of its own.

## Amendment (2026-12-11): the core without network and the browser bridge host

The content of this amendment is Proposed with ADR 0050 and ADR 0052 and is accepted only with them.

The amendment "the courier, a fourth Rust process" above stays Proposed with ADR 0050 (2026-12-11) and is accepted only with it, pending SA/S-10.

- **The core has no network reach.** The courier also performs the update check (ADR 0041 amendment of 2026-12-11; PRD PD-71, answering OQ-67), so the clause in the amendment above that would keep the HTTP and TLS client in the core does not apply: the courier is the only Kexat process with outbound network reach, and that client is linked into the courier only.
- **A further Rust process, the native messaging host (ADR 0052, proposed 2026-12-11).** Chrome starts it through a manifest that the installer package places, root-owned, in the system-wide location, with the host binary root-owned (technical lead's ruling, recorded as PRD PD-78, which maintainers may revisit). Recommended in ADR 0052: a small Rust binary that talks to the core over a dedicated socket of its own (for example `run/fill.sock`), never over `run/owner.sock`, `run/agent.sock` or `run/ssh/agent.sock`. The core admits it as it admits other peers: `getpeereid` equal to the enrolled owner uid, then the audit token and the code identity pinned without a Team ID, pending F1/SP-16; and the bridge admits only a caller whose parent process is the genuine Chrome, as an added guard for which no claim is made, UNVERIFIED until SA/S-11 (technical lead's ruling, recorded as PRD PD-78, which maintainers may revisit). That admission proves that the genuine host binary connected, not that a genuine browser started it (ADR 0052, T-046). The core reads only flat capped frames from it and treats them as hostile.
- **Unchanged.** No XPC and no FFI between the app and the core; the host is not the app. The dependency rule stands: a JSON crate for extension messages, if chosen, needs its own ADR, and the passkey signing algorithm needs its own ADR against ADR 0045 before any passkey signing is built.

## Amendment (2026-12-12): ADR 0050 and ADR 0052 accepted

- On 2026-12-12 the maintainers accepted ADR 0050 and ADR 0052 (PRD PD-93), each keeping its pending conditions (its spikes, or design-only status, or open questions). Accepted with them, as tied to them: the amendments of 2026-12-11 "the courier, a fourth Rust process (ADR 0050)" and "the core without network and the browser bridge host" above; nothing in them that depends on a spike is claimed until it passes. Every other amendment above keeps its own status.

## Amendment (2026-12-13): async runtime

The content of this amendment is Proposed with ADR 0055 and is accepted only with it. The async runtime item in the list of items open at M0 (Consequences) is answered by ADR 0055: no async runtime; the core and the other Kexat Rust processes use standard-library threads and blocking I/O, and no runtime crate joins the allowlist. The dependency rule is unchanged.

## Amendment (2026-12-13): CBOR

The content of this amendment is Proposed with ADR 0056 and is accepted only with it. The CBOR part of the item "CBOR and JSON handling" in the list of items open at M0 (Consequences) is answered by ADR 0056: no CBOR library; the core has a hand-written encoder for the approval statement and decodes no CBOR, and the app has a hand-written decoder. JSON handling stays open. The dependency rule is unchanged.

## Amendment (2026-12-13): ADR 0055 and ADR 0056 accepted

- On 2026-12-13 the maintainers accepted ADR 0055 and ADR 0056 (PRD PD-101), each keeping its pending conditions. Accepted with them, as tied to them: the amendments of 2026-12-13 "async runtime" (with ADR 0055) and "CBOR" (with ADR 0056) above. The other items open at M0 in Consequences, JSON handling among them, stay open. Every other amendment above keeps its own status.

## Amendment (2026-12-13): HTTP and TLS client

The content of this amendment is Proposed with ADR 0057 and is accepted only with it. The HTTP and TLS client item in the list of items open at M0 (Consequences) is answered by ADR 0057: no HTTP client crate; the courier's own HTTP/1.1 writer and response decoder over `rustls`, with Apple's trust evaluation and a cryptography provider that ADR 0057 asks maintainers to choose, all linked into the courier only. The Apple trust calls go through the safe API of `security-framework`, a third-party crate whose FFI is reviewed under ADR 0057, as the amendment of 2026-12-11 "the courier, a fourth Rust process" provides; Kexat adds no `unsafe` or FFI site for them. The courier's watcher thread ends the process with `_exit` through a safe wrapper in the one reviewed `unsafe` crate: one FFI call joins that crate, and no second site is added. The dependency rule is unchanged: each crate ADR 0057 names becomes an allowlist entry with its pin, reason, second reviewer and licence check only after acceptance.

## Amendment (2026-12-21): agent-first 0.1 scope (ADR 0059, Proposed)

ADR 0059 item 13 (PRD OQ-125) proposes that 0.1 has no Swift app: the Swift side of this ADR is not built in 0.1, and the owner uses the `kexat` command in a terminal. The owner socket `run/owner.sock` has no app peer in 0.1: the core serves it only to a peer with euid 0 (uid check only; the peer's program is not checked in 0.1), and only for these root steps: setup and restore (items 16 and 20), `kexat update` (item 23), `verify_backup`, setting the backup place, and setting the write-limit values (item 19). Item 15 (OQ-127) proposes that the import parser runs in that `kexat` process and hands the core only ordinary create requests. Item 12 (OQ-132) proposes that in 0.1 the core admits a peer on its sockets by the peer's uid only (`getpeereid`), the courier channel keeping uid checks on both sides; the peer floor and the protocol version are checked against the build the peer declares, so they are not an admission control. The audit-token and code-identity peer admission of this ADR is not removed: it applies again from 0.2, gated by F1/SP-16. Item 13 proposes that the terminal raw mode of the import checklist uses the termios calls of `libc` inside the one reviewed `unsafe` crate behind a safe wrapper, as this ADR allows for an OS call without a safe binding, and that no JSON crate is admitted. The Rust core, the other process boundaries and the no-FFI, no-XPC rules are unchanged. The original decision stays in force for 0.2, and for 0.1 too until ADR 0059 is accepted and OQ-125, OQ-127 and OQ-132 are ruled.

## Amendment (2026-12-22): the provider's build controls (ADR 0057)

The content of this amendment is Proposed with ADR 0057 and is accepted only with it.

- **Provider.** The recommended provider stays `aws-lc-rs`, pinned exactly at 1.20.0 with `aws-lc-sys` 0.48.0, in the courier only; `ring` stays second (PRD OQ-111). Neither is admitted to the allowlist by this amendment.
- **Build controls.** A build may link no prebuilt object file of the provider, whichever is chosen, and the provider's search for a library already on the machine is turned off, not left at its default. ADR 0057 names the variables.
- **Unchanged.** The dependency rule, the allowlist, and the one reviewed `unsafe` and FFI crate.

## Amendment (2026-12-22): wire format for 0.1 (ADR 0060, Proposed)

Proposed with ADR 0060 and accepted only with it. For release 0.1 it answers the item "socket frame format" of the open list under Consequences, and the sentence under Security and operational implications that leaves the frame format, and where its decoder runs, to M0:

- **Format.** Every message on `run/agent.sock`, `run/owner.sock` and the courier's socket is one frame of ADR 0060: a 16-byte header (length, protocol version, kind, operation id) and a flat list of tagged fields, with a size cap for each kind.
- **Decoder.** It runs in the core, as ADR 0059 item 12 already sets for 0.1. It is one bounded reader with a size cap, a depth of 1 and typed errors, and it admits no crate.
- **Not changed.** Peer admission, the client's check of the core account uid, and the other open items of that list (JSON handling and the MCP layer among them). The messages of the app return with 0.2 and are not set here.

## Amendment (2026-12-24): the SQLCipher source crate (ADR 0013)

The content of this amendment is Proposed with the ADR 0013 amendment of 2026-12-24 and is accepted only with it.

- **Allowlist.** The allowlist gains one crate, `sqlcipher-src`, pinned at `=421.0.0`. It is a build dependency of `libsqlite3-sys`. It carries the C source of SQLCipher and of LibTomCrypt (the second is not compiled) and a small Rust library that runs inside the build script of `libsqlite3-sys` and names the file to compile. That library is third-party build-time code and is audited as such, like a `build.rs`. `rusqlite` is pinned at `=0.44.0` and `libsqlite3-sys` at `=0.41.0`.
- **Condition.** The entry merges only after the check of the whole crate that the ADR 0013 amendment sets (item 2) has passed: the byte-for-byte comparison with the signed SQLCipher release, the path of the compiled file, and the reviewed list of every other file.
- **Licence check.** It covers every licence in the package. `blessing` and WTFPL are allowed for this crate only (ADR 0032 amendment of 2026-12-24).
- **Unchanged.** The rest of the dependency rule: written reason, second reviewer, `cargo-deny`, `cargo-vet`, the audit of every `build.rs`, and offline builds from vendored sources.

## Amendment (2026-12-25): one SQLite call in the FFI crate (ADR 0013, Proposed)

**Status of this amendment: Proposed**, with the ADR 0013 amendment "a failed first start of SQLCipher is final", and accepted only with it.

The item "Unsafe and FFI sites" above names four sites "and any other OS call without a safe binding". A call of SQLite is not an OS call, so that text does not cover it. This amendment adds one site to the same crate, `kexat-sys`: the checked call of `sqlite3_initialize()`, with no argument and an integer result, which `rusqlite` offers no safe function for. Its reason, its limits, the checks that keep it out of every program except the core, and its test are in points 1 to 5 of that ADR 0013 amendment.

What stays as it is: one small reviewed crate holds every `unsafe` and FFI site, every other workspace crate uses `#![forbid(unsafe_code)]`, and a further site needs an ADR. This amendment is that ADR for this one call. It allows no other call of SQLite or SQLCipher. No crate joins the allowlist.
