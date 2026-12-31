# ADR 0044: Rust core and a small Swift app over a local Unix socket

## Status

Accepted 2026-12-09 (maintainers; PRD PD-50). Supersedes ADR 0003 (Swift everywhere) and ADR 0006 (XPC listeners). Peer admission over the socket is pending spike F1/SP-16, which replaces F1/SP-15. No admission claim is made until F1/SP-16 passes. Amended 2026-12-11 (see Amendment): F1/SP-16 descriptor cases in both directions. Amended 2026-12-11 (see Amendment): dependency inventory revisit condition. Amended 2026-12-11 (see Amendment): a fourth Rust process, the courier, and a new boundary (ADR 0050, proposed 2026-12-11, accepted 2026-12-12 pending SA/S-10); dependency rule unchanged. Amended 2026-12-11 (see Amendment, the core without network and the browser bridge host): the courier is the only process that goes online, the update check included; a native messaging host for the Chrome extension joins, with peer checks on a socket of its own as recommended in ADR 0052 (pending SA/S-11 and F1/SP-16). Amended 2026-12-12 (see Amendment, ADR 0050 and ADR 0052 accepted): ADR 0050 and ADR 0052 accepted (PRD PD-93), keeping their pending conditions; accepted with them: the amendments of 2026-12-11 "the courier, a fourth Rust process (ADR 0050)" and "the core without network and the browser bridge host". Amended 2026-12-13 (see Amendment, async runtime; proposed with ADR 0055 and accepted with it on 2026-12-13): the open async runtime item is answered by ADR 0055, no runtime. Amended 2026-12-13 (see Amendment, CBOR; proposed with ADR 0056 and accepted with it on 2026-12-13): the CBOR part of the open CBOR and JSON item is answered by ADR 0056, no library; JSON stays open. Amended 2026-12-13 (see Amendment, ADR 0055 and ADR 0056 accepted): ADR 0055 and ADR 0056 accepted (PRD PD-101), keeping their pending conditions; accepted with them: the amendments of 2026-12-13 "async runtime" and "CBOR". Amended 2026-12-13 (see Amendment, HTTP and TLS client; Proposed with ADR 0057 and accepted only with it): the HTTP and TLS client item is answered by ADR 0057, linked into the courier only; no second Kexat `unsafe` or FFI site is added, and one `_exit` call joins the one reviewed crate. Amended 2026-12-21 (see Amendment, agent-first 0.1 scope; accepted with ADR 0059 on 2026-12-21): 0.1 has no Swift app, and the core admits socket peers by uid only; audit-token and code-identity admission applies again from 0.2, gated by F1/SP-16. Amended 2026-12-22 (see Amendment, the provider's build controls; Proposed with ADR 0057 and accepted only with it): the recommended TLS provider is unchanged, a build links no prebuilt object file of it, and its search for a system library is turned off; no crate is admitted. Amended 2026-12-22 (see Amendment, wire format for 0.1; its content is Proposed): ADR 0060 answers the open socket frame format for release 0.1. Amended 2026-12-24 (see Amendment, the SQLCipher source crate; accepted 2026-12-24 with the ADR 0013 amendment "the SQLCipher version and its source crate"): the allowlist gains `sqlcipher-src` `=421.0.0`, after its source passes the comparison with the signed SQLCipher release. Amended 2026-12-25 (see Amendment, crates for the F2/S-6 and SA/S-12 experiments only; Proposed): 20 crates may be built for those two experiments, not for the product, after a line-by-line reading of their build-time code; two more packages, `ring` 0.17.14 and `getrandom` 0.2.17, are downloaded and never compiled; with two exceptions, for generated source code inside two of the crates and for three parts of the dependency rule; it takes effect with the maintainers' approval that names the head commit of the pull request that adds it and covers the crates, the download of the two packages, the first exception and each of the three parts. Amended 2026-12-26 (see Amendment, SQLite calls in the FFI crate; accepted 2026-12-26 with the ADR 0013 amendment "a failed first start of SQLCipher is final"): the one FFI crate also holds the call that starts SQLite and, for one test program only, the call that sets its allocator. Amended 2026-12-28 (see Amendment, the core may end itself at a logout; Proposed with ADR 0061 and accepted only with it): the core ends itself at a logout, a Seal, the end of two root steps and after a failed close (rule 13), and `kexat-sys` holds the call for it. Amended 2026-12-30 (see Amendment, package source that a program wrote, and which packages must be reviewed; accepted by the maintainers, PRD PD-176): an admitted package may contain source files that a program wrote, when its review record names them; no real secret goes in until the packages that handle a key or a secret are reviewed. No package is admitted. Amended 2026-12-31 (see Amendment, packages are fetched by checksum, and the repository holds no copies; accepted by the maintainers, PRD PD-182): each job fetches the packages of the lockfile into an empty Cargo home and then builds offline; there is no `vendor/`. No package is admitted.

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

## Amendment (2026-12-25): crates for the F2/S-6 and SA/S-12 experiments only

Proposed 2026-12-25. Changing the allowlist and making an exception to a rule of AGENTS.md or to the dependency rule of this ADR need the maintainers' approval (AGENTS.md section 8).

- **The crates and exception 1.** The 20 crates below may be built for two experiments only, F2/S-6 and the courier build of SA/S-12, on GitHub's free hosted runners and in the disposable macOS guest, never on a development machine (the server on which agent sessions work included) and never in the product. Exception 1 is the generated source code inside `aws-lc-sys` 0.48.0 and `cc` 1.15.0. By the maintainers' decision of 2026-12-25 this is agreed, on the condition that research confirms the packages; the research of the same day does ("One provider" below; its sources are on ticket #298). That decision does not cover exception 2.
- **Two packages that are downloaded and never compiled.** `ring` 0.17.14 and `getrandom` 0.2.17. Cargo puts them in the lock file and downloads them although no build uses them ("The packages" below says why). They are not admitted for any build. The decision of 2026-12-25 does not cover their download.
- **Exception 2.** Three parts of the dependency rule, which no build of an experiment can meet yet, are replaced: (a) the download from crates.io with fixed checksums in place of vendored sources, (b) an advisory and licence check by hand in place of `cargo-deny`, and (c) the confirmed record of the reading in place of `cargo-vet`.

This amendment takes effect only with a maintainers' approval recorded on the pull request that adds it. The record names the head commit and covers the crates, the download of the two packages, exception 1 and each of the parts (a), (b) and (c) of exception 2. That record, and not this text, shows what was approved, and the pull request does not merge without it. None of these packages is fetched or built anywhere before the amendment is approved and on `main`.

F2/S-6 tests the courier's own HTTP/1.1 client over `rustls` with Apple's certificate evaluation, with `aws-lc-rs` as the only cryptography provider. SA/S-12 measures a courier that links the same code. Neither can be built without crates that the allowlist does not hold. This amendment admits them for these two experiments and for nothing else. It also says how the outside packages of both experiments are fetched and built, those already on the allowlist included.

### One provider

- **Choice.** The experiments use `aws-lc-rs` only. `ring`, the second candidate of ADR 0057, is not admitted, and neither is the older `getrandom` that only `ring` needs: Cargo downloads both, and no build compiles them.
- **Reason.** `rustls` marked its `ring` provider as deprecated in 0.23.48, with the note "no support for post-quantum algorithms", and has removed it from its main branch. A courier on `ring` could not follow `rustls` past the 0.23 line unless someone else maintains a provider for it.
- **What speaks for `ring`.** On `rustls` 0.23 alone it is the smaller and simpler of the two: a build compiles far less C and assembly (the counts are in ADR 0057, amendment of 2026-12-22). No defect of `ring` led to this choice.
- **If it fails.** If `aws-lc-rs` fails the experiment, the work on the courier's TLS stops until another provider has been read and admitted by another amendment. No second provider is ready.
- **What this does not settle.** The provider of the product stays open (PRD OQ-111), and ADR 0057 stays Proposed. Its text still names `ring` as the second candidate.

### Scope and places

- **Scope.** The 20 crates may be used by the code in `experiments/F2-S-6/` and by the courier build of SA/S-12 that links it. The conditions below hold for every outside package of every workspace in `experiments/F2-S-6/` and `experiments/SA-S-12/`. No crate is admitted for a product crate, and no entry here moves into the product's allowlist: ADR 0057 and the dependency rule above still decide that, crate by crate. AGENTS.md section 6 keeps the experiments' code out of the product.
- **Places.** Only GitHub's free standard runners, as far as AGENTS.md section 6 and ADR 0054 let such a build run there, and the disposable macOS guest of the spike rules. This amendment does not admit any `cargo` command to a hosted job, `cargo generate-lockfile` included. ADR 0054 decides that, and today it admits none for these experiments. An amendment of ADR 0054 (ticket #315) has to admit the commands, name the file that holds the entries described below and set the check that the hosted job makes, before any hosted job fetches or builds one of these packages. Every development machine is excluded, the server on which agent sessions work included: no fetch and no build there, `cargo check` and lint runs included, because the build scripts would run beside saved logins.
- **Targets.** `aarch64-apple-darwin` and `x86_64-unknown-linux-gnu`, each built on a machine of its own kind. A build for any other target is not covered.
- **The hosted job.** Once ADR 0054 admits its commands, it may fetch, build and test on an open pull request too, a draft included (PRD PD-152). It stands under every condition of the ADR 0042 amendment of 2026-12-25; condition 5 there fixes the runner, the time limit, the token, and that there is no secret, no artifact and no cache. It also keeps no saved credentials.
- **What the hosted job cannot enforce.** A pull request runs its own version of the workflow, the check, the tests and the build scripts before anyone has reviewed it. So the job cannot hold any condition of this amendment against a pull request that changes its own code: a changed test, for example, could fetch and build a package that nobody admitted. For a pull request these conditions are rules that the review checks, and a green run is no proof that they held. ADR 0054 (amendment of 2026-12-25, "What a pull request can change") states what such a run can reach.
- **What enforces the conditions.** The merge does: a pull request that breaks one does not merge. A run of either spike uses only code, a lock file and a record of the reading from one merged commit on `main`.

### Before the first build

- **Reading.** Code that runs at build time is every build script, every procedural macro, and every crate that one of them uses. For each outside package that a build selects, a first reader reads all such code line by line, from the published package, matched to its checksum below. That covers the build scripts of `rustls`, `aws-lc-rs`, `aws-lc-sys`, `libc` and `getrandom` and the whole source of the seven build helpers. It also covers the library source of `libc`, as far as a build for either target compiles it, because `cc` and `jobserver` call it inside the build script of `aws-lc-sys`; no other package outside the seven helpers is used in that way. None of the packages is a procedural macro. A second reviewer, who is not the first reader, confirms the reading. The record states what the code runs, which files and environment variables it reads, and whether it can reach the network. Code that fetches anything, or that builds from a file outside the package other than the compiler and the system SDK, stops the admission. A first search of the build scripts of `rustls`, `aws-lc-rs` and `aws-lc-sys` for download commands on 2026-12-25 found none; it does not replace the reading. No build script or procedural macro runs that is not in that record.
- **One admission for one lock file.** A workspace is admitted by an entry on `main` that names its `Cargo.lock` and the record of the reading, each with its SHA-256. Neither the file for the entries nor the check exists yet: the amendment of ADR 0054 has to set both. The record lists every outside package of the lock file with version and checksum, and puts it in one of three groups for each build, that is, for each target with TLS and without it:
  - **Compiled.** It must be in the first or the second table below, at that version and checksum.
  - **Fetched, never compiled.** The fetch brings it because the lock file names it for the target, but no feature of this build turns it on. `cargo fetch` chooses by target and not by feature. So every build downloads `ring` and `getrandom` 0.2.17, and a build without TLS also downloads the packages for TLS. SA/S-12 also downloads `cfg-if`, which only `getrandom` 0.2.17 needs there, and never compiles it. Such a package must be in one of the three tables below, at that version and checksum.
  - **In the lock file, never fetched.** Every chain of dependencies that leads to it from the workspace passes at least one platform condition that the target does not meet, so `cargo fetch` with that target leaves it out. Being listed here admits nothing.
- **What ends it.** Any change of the lock file or of the record ends the admission, and so does the removal of the entry. The entry is read from `main` as it is when the build starts, never from a pull request or from its base branch.
- **Sources.** Every outside package comes from crates.io and has a checksum in the lock file. A git source, another registry or a missing checksum stops the build.
- **Not listed means nothing happens.** If the lock file has no valid entry, or if the lock file and the record do not name the same outside packages with the same versions and checksums, nothing is fetched and nothing is built. Another package or another version in the first two groups is another amendment.
- **The first lock file.** It is made only after ADR 0054 admits the commands for it, on a hosted runner, which writes it to the job's log. `cargo generate-lockfile` takes the newest version that each requirement allows, and that can be newer than the tables below: `cc` 1.16.0 came out on 2026-12-25. So `cargo update` with `--precise` then sets every package of the tables that stands at another version to the version in the tables. Both commands read the registry's index only; they download no package and run no package code. The versions and checksums are compared with the tables below before the file is committed.

### Every build

- **Fetch first, then build offline.** The fetch is a step of its own: `cargo fetch --locked --target` with the one target of that build, into an empty Cargo home. A fetch without `--target` is not allowed, because it downloads the packages of every system. The fetch runs no code of a package. The packages it downloaded must be exactly those that the record puts in the first two groups for that build; otherwise the job stops. Every step after it that runs `cargo build` or `cargo test` has `--locked --offline`, and Cargo's own messages must name no package outside the first group as compiled.
- **Fixed lists.** The record of the reading also holds the exact Cargo command lines, the Cargo configuration keys with their values, and the environment variables with their values that a build may have, for each target. The second reviewer confirms them before the first build. The build starts from an empty environment plus that list and stops if it finds anything else.
- **What the lists may hold.** The limits that the ADR 0057 amendment of 2026-12-22 sets for the product bind these two experiments too. Cargo reads one configuration file, the repository's own, and the build stops if Cargo would read any other: in a parent folder, in the Cargo home or through `include`. The configuration list holds no `links` table, no `[env]` table and no key that names a program to run. No command line carries `--config` or passes flags to the compiler after `--`. The environment list holds no variable that names a Rust compiler, a wrapper of it, or a linker or a runner for Cargo; ADR 0057 names them. Flags for the Rust compiler name no linker and no library. The variables of the C compiler are the one exception to a fixed value: `CC`, `CFLAGS`, `CPPFLAGS` and `LDFLAGS`, in every form that a build script reads, are set only by the build's own workflow or script, never taken from the caller's environment, and their values are recorded with each build.
- **No system copy of the provider.** The variable `AWS_LC_SYS_USE_SYSTEM_aarch64_apple_darwin` or `AWS_LC_SYS_USE_SYSTEM_x86_64_unknown_linux_gnu`, the one for the target that is built, holds exactly `0`. The build stops if it is missing or holds anything else, or if `AWS_LC_SYS_USE_SYSTEM` or another variable that ADR 0057 refuses is set.
- **Features.** `rustls`: no default features; `std`, `tls12` and the provider's own feature. `log`, `brotli`, `zlib-rs`, `hashbrown` and `bindgen` are not built. The macOS crates are built for macOS only.

### Exception 1 (Proposed): generated source code

AGENTS.md section 3 rule 5 allows no generated code from outside this repository. Two of the 20 crates carry source text that a program wrote or changed and that a build compiles. The exception allows exactly this list, in these two experiments and in the two places above. Generated code that is not on it stays banned: no build may compile it.

| Package | Kind of generated source | Where it is in the package | Where it ends up |
|---|---|---|---|
| `aws-lc-sys` 0.48.0 | Rust bindings | `src/universal_crypto.rs` | In the courier under test |
| `aws-lc-sys` 0.48.0 | Assembly | `aws-lc/generated-src/ios-aarch64/` and `aws-lc/generated-src/linux-x86_64/`; the `native/` folders of `aws-lc/crypto/fipsmodule/ml_dsa/mldsa/` and `aws-lc/crypto/fipsmodule/ml_kem/mlkem/`; `aws-lc/crypto/hrss/asm/poly_rq_mul.S`; `aws-lc/third_party/s2n-bignum/s2n-bignum-imported/arm/sha3/sha3_keccak_f1600_alt2.S` | In the courier under test |
| `aws-lc-sys` 0.48.0 | C source and tables written by scripts | Files under `aws-lc/crypto/fipsmodule/ml_dsa/mldsa/` and `aws-lc/crypto/fipsmodule/ml_kem/mlkem/`; `aws-lc/generated-src/err_data.c`; `aws-lc/crypto/obj/obj_dat.h`; `aws-lc/include/openssl/nid.h`; `aws-lc/crypto/conf/conf_def.h`; in `aws-lc/crypto/fipsmodule/`: `bn/prime.c`, `curve25519/curve25519_tables.h`, `ec/builtin_curves.h`, `ec/p256-nistz-table.h`, `ec/p256_table.h`, `ec/p384_table.h`, `ec/p521_table.h` and the values in `ec/p224-64.c`; the values in `aws-lc/crypto/ec_extra/ec_brainpool.c` and `aws-lc/crypto/spake25519/spake25519.c` | In the courier under test |
| `aws-lc-sys` 0.48.0 | Error numbers that a script writes into headers otherwise written by hand | `aws-lc/include/openssl/`, the header of each library, `evp_errors.h` and `x509v3_errors.h` included | In the courier under test |
| `aws-lc-sys` 0.48.0 | Assembly of s2n-bignum, written by hand and changed by a script when it was imported | `aws-lc/third_party/s2n-bignum/s2n-bignum-imported/`; `aes-xts-dec.S` and `aes-xts-enc.S` in `aws-lc/third_party/s2n-bignum/s2n-bignum-to-be-imported/arm/aes/` | In the courier under test |
| `aws-lc-sys` 0.48.0 | C arithmetic from Fiat Cryptography | The headers in `aws-lc/third_party/fiat/` | In the courier under test |
| `aws-lc-sys` 0.48.0 | Headers that rename symbols | `generated-include/openssl/boringssl_prefix_symbols.h` and `generated-include/openssl/boringssl_prefix_symbols_asm.h` | In the courier under test |
| `aws-lc-sys` 0.48.0 | Rust lists of the C and assembly files to compile | `builder/cc_builder/`, 11 files | In build scripts only, never in the courier |
| `cc` 1.15.0 | Rust table of compiler targets | `src/target/generated.rs` | In build scripts only, never in the courier |

- **What the list does not cover.** The generated files for other targets, which these builds do not compile; every file of `ring` and `getrandom` 0.2.17, which no build compiles; and every prebuilt object file, which no build links.
- **How far the list is checked.** It comes from three things: a search of the packages' files for the marks that generators leave, the lists of files that the build script of `aws-lc-sys` compiles, and a comparison with the scripts in each package's own repository that generate or import files. The repository of `dunce` was not compared; the crate is one source file, which was read. A generated file could still be missed if it has no mark and its generator is not published. The reading looks for more; if it finds any, the build waits for another amendment.
- **No answer for the product.** This is an exception and no reading of the rule. PRD OQ-111 stays open, and a pass of either experiment does not answer it.

### Exception 2 (Proposed): three parts of the dependency rule

The dependency rule of this ADR and AGENTS.md section 3 rule 5 apply to the two experiments with their pinned version, lock file checksum, written reason, second reviewer, licence check and audit of build-time code. Three parts are replaced, for these two experiments only and for every outside package that they use, those already on the allowlist included, `libc` and `zeroize` for example:

| Part of the rule | What the experiments do instead | What is lost |
|---|---|---|
| (a) Builds are offline from vendored sources | The separate fetch step above, then an offline build | crates.io must be reachable for each build, and the checksum in the reviewed lock file is the only tie between the code that is built and the text that was read |
| (b) CI runs `cargo-deny` | The licence check of this amendment; the fixed list of packages, from which no build compiles one package in two versions; and an advisory check by hand of every package of the three tables, once before the first build and again before a result is recorded. Each check reads three sources, never fewer: the RustSec database, OSV.dev and the security advisories that the package's own repository publishes, which for `aws-lc-rs` and `aws-lc-sys` means `aws/aws-lc-rs` and `aws/aws-lc`. The record states the date, the sources and the result | An advisory that appears between two checks is not seen by a machine |
| (c) CI runs `cargo-vet` | The record of the reading, confirmed by the second reviewer. It covers build-time code only | No audit of the code that is only linked into the courier under test |

Neither tool runs in this repository yet. An advisory that touches a listed package stops further builds until the maintainers decide. The exception ends when milestone M1 runs both tools in CI, and it never covers the product.

### How a build shows that no prebuilt object file is linked

`aws-lc-sys` ships 26 such files, all for Windows, and `ring`, which is downloaded too, ships 17, all for Windows (ADR 0057, amendment of 2026-12-22). Every build with TLS does four things and stops if one of them fails:

1. Before the build, it lists every file in the fetched packages that is an object file, a static or dynamic library or an executable, found by its content and not by its name. The list must equal the expected list in the record of the reading: the exact path and SHA-256 of each known Windows object file of every fetched package, those of a package that is fetched and never compiled included. Any other such file stops the build.
2. After the build, Cargo's own messages must show that the provider's build script ran in this build.
3. It takes every member of every static library that the build scripts wrote. No member may have the SHA-256 of a listed file, and each must be in the object format and for the processor of the build target.
4. It records the build scripts' link instructions. They may name only the libraries checked in the step before. The dynamic libraries and frameworks that the finished program names must equal the fixed list for that target in the record of the reading.

This covers the fetched packages. It does not cover Rust's own standard library or the system SDK, which come compiled with the toolchain. The check is not written and has not run. If a build cannot show all four, its result does not count and exception 1 does not cover it.

### The packages

The 20 crates that this amendment admits:

| Crate and version | Group | Licence | Reason | Code that runs at build time | Checksum in the crates.io index |
|---|---|---|---|---|---|
| `rustls` `=0.23.49` | TLS | Apache-2.0 OR ISC OR MIT | The TLS protocol | `build.rs`, which does nothing in this feature set | `4f50569e424c72a5b49c9f321ca3ecde65f8eb362d4e4c97d651575eb6bec11f` |
| `rustls-webpki` `=0.103.17` | TLS | ISC | Reads the server certificate and checks signatures with its key | None | `e3a0760a887c14823fca5a1c970b01d47c328c696c0c64829d1df50e8f853fd5` |
| `rustls-pki-types` `=1.16.0` | TLS | MIT OR Apache-2.0 | Types shared by the two crates above | None | `102f35f7de7b06d8c61f1cff6592f5253e0dea431c74867aad5dfd70f44663fb` |
| `untrusted` `=0.9.0` | TLS | ISC | Byte reader of `rustls-webpki` | None | `8ecb6da28b8a351d773b68d5825ac39017e680750f980f3a1a85cd8dd28a47c1` |
| `once_cell` `=1.21.4` | TLS | MIT OR Apache-2.0 | Required by `rustls` | None | `9f7c3e4beb33f85d45ae3e3a1792185706c8e16d043238c593331cc7cd313b50` |
| `security-framework` `=3.7.0` | TLS | MIT OR Apache-2.0 | Safe calls to the macOS certificate evaluation | None | `b7f4bc775c73d9a02cde8bf7b2ec4c9d12743edf609006c7facc23998404cd1d` |
| `security-framework-sys` `=2.17.0` | TLS | MIT OR Apache-2.0 | Declarations for `security-framework` | None | `6ce2691df843ecc5d231c0b14ece2acc3efb62c0a398c7e1d875f3983ce020e3` |
| `core-foundation` `=0.10.1` | TLS | MIT OR Apache-2.0 | macOS base types for `security-framework` | None | `b2a6cd9ae233e7f62ba4e9353e81a88df7fc8a5987b8d445b4d90c879bd156f6` |
| `core-foundation-sys` `=0.8.7` | TLS | MIT OR Apache-2.0 | Declarations for `core-foundation` | None | `773648b94d0e5d620f64f280777445740e61fe701025087ec8b57f45c791888b` |
| `bitflags` `=2.13.2` | TLS | MIT OR Apache-2.0 | Required by `security-framework` | None | `3ded4057c258ba199e2d26386d3af3780957ecaee6c4ef4041c6b4b8b97c0b06` |
| `aws-lc-rs` `=1.20.0` | Provider | ISC AND (Apache-2.0 OR ISC) | Rust interface of AWS-LC | `build.rs`, which sets flags and compiles nothing | `2dbbdc8722ddc7f6da71858a981715a41419aec33c97fee383567cece1b67ba8` |
| `aws-lc-sys` `=0.48.0` | Provider | ISC AND (Apache-2.0 OR ISC) AND Apache-2.0 AND MIT AND BSD-3-Clause AND (Apache-2.0 OR ISC OR MIT) AND (Apache-2.0 OR ISC OR MIT-0) | The C and assembly source of AWS-LC | `builder/`, which runs the C compiler on C and pre-generated assembly in the package | `82ec955e13eec806cd038e664fd67b891ed5df90d973b525ce6b61464f0e2563` |
| `cfg-if` `=1.0.5` | F2/S-6, with and without TLS | MIT OR Apache-2.0 | Required by `getrandom` | None | `4e7648175b45a9a48536d676f68d918270699102aa8dab5496df06904c914600` |
| `cc` `=1.15.0` | Build helpers, never linked into the courier | MIT OR Apache-2.0 | Starts the C compiler for `aws-lc-sys` | Runs inside the build script of its user | `6bcc41d6ea6a5a81790848dd0b869637a838ca83a3947105d9d9e415cb25f915` |
| `shlex` `=2.0.1` | Build helpers, never linked into the courier | MIT OR Apache-2.0 | Required by `cc` | As `cc` | `f8fadd59c855ef2080decdef8ff161eb6661b86933c9d82e5ba29dc602a55aba` |
| `find-msvc-tools` `=0.1.18` | Build helpers, never linked into the courier | MIT OR Apache-2.0 | Required by `cc`; for Windows | As `cc` | `4bdf85a5bc8b49a7a104626cda0d7687a65acf630529b5486b88f92a0d1160c1` |
| `jobserver` `=0.1.36` | Build helpers, never linked into the courier | MIT OR Apache-2.0 | Required by `cc` as `aws-lc-sys` uses it | As `cc` | `a1cd2b3c7d559deea925c21c9ec750b70fccb124d77d9d66bdaad54796a61be2` |
| `cmake` `=0.1.58` | Build helpers, never linked into the courier | MIT OR Apache-2.0 | Required by `aws-lc-sys`; the CMake program is not needed for this build | As `cc` | `c0f78a02292a74a88ac736019ab962ece0bc380e3f977bf72e376c5d78ff0678` |
| `dunce` `=1.0.5` | Build helpers, never linked into the courier | CC0-1.0 OR MIT-0 OR Apache-2.0 | Required by `aws-lc-sys` | As `cc` | `92773504d58c093f6de2459af4af33faa518c13451eb8f2b5698ed3d36e7c813` |
| `pkg-config` `=0.3.34` | Build helpers, never linked into the courier | MIT OR Apache-2.0 | Required by `aws-lc-sys`; its search is turned off | As `cc` | `f6b464fbc74e149a392436b17d523f769e057cb6877f6a5c4618bc6f11800548` |

Packages that ADR 0045 or this ADR already allows, with the version and checksum that the experiments use:

| Package | Used by | Code that runs at build time | Checksum in the crates.io index |
|---|---|---|---|
| `libc` `=0.2.192` | Both experiments, with and without TLS | `build.rs`; its library source also runs inside the build script of `aws-lc-sys`, through `cc` and `jobserver` | `8cccbe505377e09edd634cc071be482879f2a2c6e8503a71693da34dba924308` |
| `zeroize` `=1.9.2` | Both experiments, with and without TLS | None | `85ccff8a4805aba1eaa4cd4afcd49f7557dd2cf5fd79ffc37f8959466effc5aa` |
| `getrandom` `=0.4.4` | F2/S-6 | `build.rs` | `5f75376cdd048a779756122d303fbc591883b726d51683b0d6f681990d188f3f` |
| `subtle` `=2.6.1` | `rustls` | None | `13c2bddecc57b384dee18652358fb23172facb8a2c51ccc10d74c157bdea3292` |

Packages that are downloaded and never compiled, in any build:

| Package | Why the lock file names it | Licence | Code that would run at build time | Checksum in the crates.io index |
|---|---|---|---|---|
| `ring` `=0.17.14` | The feature `alloc` of `rustls-webpki`, which `rustls` always turns on, contains `ring?/alloc` | Apache-2.0 AND ISC | `build.rs`; never run | `a4689e6c2294d81e88dc6261c768b63bc4fcdb852be6d1352498b114f61383b7` |
| `getrandom` `=0.2.17` | Required by `ring` | MIT OR Apache-2.0 | None | `ff2abc00be7fca6ebc474524697ae276ad847ad0a6b3faa4bcb027e9a4614ad0` |

- **Why Cargo downloads them.** `ring?/alloc` turns on a feature of `ring` only if something else turns on `ring`, and nothing does. Cargo still writes `ring` and what it needs to the lock file (Cargo issue 10801, open), and `cargo fetch` then downloads them. Every version of `rustls-webpki` that `rustls` 0.23.49 accepts, 0.103.14 to 0.103.17, has this feature. If Cargo's messages name either package as compiled, the build stops, as "Every build" says.
- **In a lock file, never fetched.** Cargo locks for every system. For both targets of both experiments, the group holds `r-efi` (for UEFI, through `getrandom` 0.4.4), `wasi` (through `getrandom` 0.2.17), and `windows-sys` 0.52 (for Windows on ARM, through `ring`) with `windows-targets` and its eight `windows_*` packages. In SA/S-12 it also holds `getrandom` 0.4.4, which only `jobserver` needs there, on Windows. In a build for Linux it also holds the five macOS crates of the first table. The rule for the group decides, not this list; the record lists every package of the lock file.
- **Licence check.** Every licence in the first and the third table is on the list of ADR 0032 or offers a choice that is. So is every licence of the second table: `subtle` has BSD-3-Clause, the other three MIT OR Apache-2.0.
- **Evidence.** VERIFIED 2026-12-25 from the `rustls` repository: pull request 3487, merged into the 0.23 line on 2026-12-03, deprecates the `ring` provider, with the version and the note given above; pull request 3499, merged into the main branch on 2026-12-07, removes it. VERIFIED 2026-12-25 from the crates.io index and API: versions, checksums, licences, dependencies, and that no pinned version of the three tables is yanked. VERIFIED 2026-12-25 from the crates.io index, by following every dependency for every system, weak features included, and without running Cargo: which packages each lock file will name once it holds the versions of the tables, and in which group each one stands. The same method gives exactly the packages of the lock file of the F2/S-6 code that is under review, which is without TLS. VERIFIED 2026-12-25 from Cargo's documentation of `cargo fetch`: without `--target` it fetches the dependencies of all targets, and with it those of the given target. VERIFIED 2026-12-25 from Cargo's documentation of `cargo update`: `--precise` sets a package to one given version. VERIFIED 2026-12-25 from the crates' `Cargo.toml` and source: which packages of the three tables have a build script, and that none is a procedural macro. VERIFIED 2026-12-25 from OSV.dev and from the RustSec database at commit `bc59f0e1a3b483937cc168f612e1fee83e0216ec`: no advisory applies to a pinned version of the three tables. VERIFIED 2026-12-25 from the security advisories published in the packages' own repositories on GitHub, `aws/aws-lc-rs` and `aws/aws-lc` included: none applies to a pinned version of the three tables. VERIFIED 2026-12-25 from the public GitLab project of `dunce` (`kornelski/dunce`): its root folder holds no security policy file, the titles of its nine issues name no security flaw, and no published advisory was found there. VERIFIED 2026-12-25 from Cargo's source (`src/ops/cargo_fetch.rs` at commit `64e6e5bc50d9a2a6f93436bba4e16e6e9bc8ed80`): `cargo fetch` takes every package that the lock file reaches for the target and does not look at features. VERIFIED 2026-12-25 from the source of the 20 crates, and from the scripts in their repositories, as exception 1 describes: the list of generated source. VERIFIED 2026-12-25 from the source on docs.rs, by a search and not yet by the reading: the build script of `aws-lc-sys` uses its prebuilt object files only for a Windows target on x86_64 (`use_prebuilt_nasm`, `builder/main.rs`). The feature that `rustls` turns on in `aws-lc-rs`, `prebuilt-nasm`, does not change this for macOS or Linux. UNVERIFIED until the reading: everything else about what the build scripts do. UNVERIFIED until the first build: that a build for either target compiles no package outside the first two tables, that a fetch brings the packages described and no other, that the lock file names the packages described and no other, that `cargo generate-lockfile` and `cargo update` download no package, that `cargo fetch` with a target leaves out the packages of other systems, and that an offline build then needs nothing more.
- **Unchanged.** The dependency rule for the product, the product's allowlist, and the one reviewed `unsafe` and FFI crate.

## Amendment (2026-12-26): SQLite calls in the FFI crate (ADR 0013, Proposed)

**Status of this amendment: Proposed**, with the ADR 0013 amendment "a failed first start of SQLCipher is final", and accepted only with it.

The item "Unsafe and FFI sites" above names four sites "and any other OS call without a safe binding". A call of SQLite is not an OS call, so that text does not cover it. This amendment adds two sites to the same crate, `kexat-sys`, each behind a Cargo feature of its own that is off by default:

- **In the core:** the checked call of `sqlite3_initialize()`, with no argument and an integer result, which `rusqlite` offers no safe function for.
- **In one test program, never in a release:** `sqlite3_config()` with `SQLITE_CONFIG_MALLOC`, and the functions of the allocator that it sets. With it the test makes the start of SQLCipher fail on purpose.

A third feature, for tests only and never in a release, lets a test hold back the first call of the function of the first site, set the result that it gives back instead of calling SQLite, or both, and counts the calls of that function. It adds no `unsafe` code and no site.

The reason for both sites, their limits, the checks that keep the first out of every released program except the core, and the second and the third feature each out of every released program, the core included, and the tests are in points 1 to 5 of that ADR 0013 amendment.

What stays as it is: one small reviewed crate holds every `unsafe` and FFI site, every other workspace crate uses `#![forbid(unsafe_code)]`, and a further site needs an ADR. This amendment is that ADR for these two sites. It allows no other call of SQLite or SQLCipher. No crate joins the allowlist.

## Amendment (2026-12-28): the core may end itself at a logout (ADR 0061, Proposed)

**Status of this amendment: Proposed** with ADR 0061, and accepted only with it. "Rule" means a rule of the Decision of ADR 0061.

**What REL-07 still says.** The core does not end itself because it hangs. A hang is reported, and the owner restarts the core. This stays.

**What is added.** The core ends itself on purpose in the cases of rule 1: at a Seal and at a logout (0.2), if it has held a key since its start, at the end of the root steps `restore` and `new-recovery-key` (0.1), and after a failed close (rule 13). launchd starts it again. Every connection to it ends, and every peer connects again and is checked again by the rules of this ADR. No session, grant or approval is carried over.

**One more call in `kexat-sys`.** The standard library has two safe functions that end a process. `std::process::exit` runs the exit handlers first. `std::process::abort` runs none, but it ends the process by a signal, which can cause a crash report that holds key material. `_exit` does neither, so the core calls it through `kexat-sys`. It takes one integer and does not return. It falls under "any other OS call without a safe binding" of "Unsafe and FFI sites" above. No crate joins the allowlist, because `libc` is on it.

## Amendment (2026-12-30): package source that a program wrote, and which packages must be reviewed

**Status of this amendment: Accepted** by the owner's decision in chat on 2026-12-30, which is the maintainers' approval of its substance (PRD PD-176, PD-129). It takes effect with the merge of the pull request that adds it. It admits no package.

**Context and problem.** Rule 5 of AGENTS.md section 3 bans code that a program outside this repository generated. Many ordinary packages hold tables or arithmetic that a program of their maker wrote before the package was published. In the cryptography set twelve packages do ([crypto-crates audit record](../../third_party/crypto-crates/AUDIT.md), "Generated source files"), and three such Rust files reach the SQLCipher build ([SQLCipher audit record](../../third_party/sqlcipher/AUDIT.md), "Generated source text"). No record said how the rule applies to them, so none of these packages could be admitted (PRD OQ-197, point 2; ADR 0045, amendment of 2026-12-26). A second gap: the dependency rule above lets every package enter with an exemption, and an exemption means that nobody has reviewed the package.

**Options considered.**

1. **Keep the ban without a condition.** Rejected: `curve25519-dalek`, `syn` and `typenum` fall under it, and the set of ADR 0045 cannot be built without them.
2. **Write every such file again in CI and compare.** Rejected: each package has a generator of its own, several are not published or not named, and each would bring a tool chain into CI. The search for this amendment found no incident that this would have stopped.
3. **Allow such a file when the review record of the version names it.** Chosen.

**Decision.**

1. **What is allowed.** A package on the allowlist may contain source files that a program wrote, on one condition. The review record of that exact version names each such file that a build of Kexat compiles, what wrote it, and what was checked. Where the file does not say what wrote it, the record says from what this was concluded. If it cannot be concluded, the package waits for the maintainers. The records are the audit records under `third_party/`, and the `cargo-vet` entry of the version points to them.
2. **Arithmetic.** When such a file holds arithmetic of a cryptographic algorithm that a program of Kexat uses, it is made again once, or compared once with a copy that its generator's authors publish. This happens during the review and not in CI. It is repeated only when a later version changes the file.
3. **A later version.** The version and its checksum in `Cargo.lock` keep the reviewed files in place. The review of a later version reads the difference to the reviewed one, and a changed generated file gets a new entry in the record.
4. **What stays as it is.** A build of Kexat fetches no code from outside, generated or not. Build scripts and macros are audited as before. This amendment is about source text only. It allows no prebuilt object file or library, and whether the TLS provider of the courier may bring its generated assembly stays open in PRD OQ-111. Item 6 covers that provider, because it handles the values that the courier sends. `sqlcipher.c` keeps the rules of ADR 0013. Exception 1 of the amendment of 2026-12-25 stays limited to its two experiments. Item 11 of the ADR 0054 amendment of 2026-12-30 says how long exception 2 of that amendment goes on.
5. **Review or exemption.** Every package version has one of two entries in `supply-chain/`: a review by the criterion `safe-to-deploy`, or an exemption with a written reason. For a package that comes in only through `dev-dependencies`, `cargo-vet` asks for the weaker `safe-to-run`, and that is enough, since no released program holds it. A package outside item 6 may enter with an exemption. The exemption holds for that version only.
6. **Packages that handle a key or a secret.** No real secret goes into Kexat until each of them has been reviewed as a whole and the review is on record. An exemption is not enough for them. Such a package is one whose code runs in a released program of Kexat and receives or produces a key, a secret, or a value from which either can be computed, random bytes for a key included; or that checks a signature or a tag on which a guard rests. It counts whether Kexat calls it directly or through another package. When in doubt, a package counts as one. `third_party/ALLOWLIST.md` marks them. The whole package means every source file that the build of Kexat compiles, with the generated files under items 1 and 2. From the day of the first real secret on, `supply-chain/config.toml` holds no exemption for any version of a marked package. A later version needs a review only of what changed since the version that was reviewed before it (item 3). This rule for the time after that day is an engineering reading of the owner's decision, which names only the time before it. The cryptography review of ADR 0042 is a separate condition, and neither stands in for the other.
7. **Who reviews.** A session that did not write the change that brings the package in. It reads the published package, not its repository. The entry names the reviewer by role, never by a person's name.
8. **Approval.** Every change of the allowlist, a new version of a package included, still needs the maintainers (AGENTS.md section 8).
9. **One file with another kind of review.** `sqlcipher.c`, the one large C file that `sqlcipher-src` carries, has 277,363 lines, and nobody can read that much with care. For this one file, the comparison byte for byte with the signed release of SQLCipher (ADR 0013, amendment "the SQLCipher version and its source crate", item 2) is accepted instead of the reading that item 6 asks for. It is made again for every new version. All other files of that package are read, and the entry of the package says that this file was compared and not read. No other package gets this treatment, and the TLS provider of the courier is not covered (PRD OQ-111). **The limit:** the comparison shows that the file equals the one made from the source that the makers of SQLCipher signed. It does not find a fault that SQLCipher itself has. How far the comparison reaches back to the makers is in the ADR 0013 amendment of 2026-12-26 on the result of the first comparison.

**Security and operational implications.** The condition of item 1 makes a generated file visible. It does not show that its content is right: a table can be read in full and still hold a wrong value. A review here is the work of an agent session, and every session acts under the same GitHub login. An entry therefore proves that an approved pull request contains it, and not that somebody read the code. It is no independent human review (SEC 11.2). `safe-to-deploy` asks for no full check of the program's logic.

**Evidence.**

- VERIFIED 2026-12-30: `safe-to-deploy` requires enough reading to judge all `unsafe` blocks and all use of powerful functions, and no full review of the logic (https://github.com/mozilla/cargo-vet/blob/main/src/criteria/safe-to-deploy.txt). `cargo-vet` has no identity check of its own (https://github.com/mozilla/cargo-vet/blob/main/book/src/faq.md).
- VERIFIED 2026-12-30, compared by script as text, without comments, attributes and white space: in `src/arithmetic/field/p521_64.rs` of `p521` 0.14.1, 17 of the 20 functions equal those of `src/p521_64.rs` in the package `fiat-crypto` 0.3.0. The other three, `carry_add`, `carry_sub` and `carry_opp`, are not in that package, so they are UNVERIFIED.
- VERIFIED 2026-12-30 by reading `age` 0.13.0, `age-core` 0.13.0 and `hpke` 0.15.2: `age` names the key exchanges X-Wing, ML-KEM-768 with P-256, and P-256. It names none with P-521, so item 2 asks for no further check of `p521` while no Kexat code calls it.
- A comparison with the upstream release in place of a reading has a precedent: Google's public list holds an entry for version 1.1.12 of `libz-sys`. Its note states that nobody audited the bundled C sources and that they were compared with their upstream. There was no difference for zlib, and for zlib-ng a small one, in files that only the package holds. The entry stands for the criterion `safe-to-run`, which asks for less than `safe-to-deploy`, so it shows that others work this way, and not that it reaches the stricter criterion. VERIFIED 2026-12-30, https://raw.githubusercontent.com/google/supply-chain/main/audits.toml
- `sqlcipher.c` of `sqlcipher-src` 421.0.0 has 277,363 lines. VERIFIED 2026-12-30, counted in the published package; its SHA-256 is the one that ADR 0013 records.
- The files of `curve25519-dalek` that this target compiles were computed again with an equal result (audit record, 2026-12-26).

**Consequences and accepted compromises.** PRD OQ-197 point 2 is answered, and its point 1 stays open. This is also the ruling for which the ADR 0045 amendment of 2026-12-26 lets twelve packages wait. The twelve packages and the SQLCipher build are no longer held back by rule 5, once AGENTS.md carries the same rule. Each still needs its own admission. A wrong value in a generated table that is no cryptographic arithmetic can stay unnoticed.

**Revisit conditions.** A fault is found in a generated file of an admitted package that this record named as checked; a package is proposed whose generated files cannot be traced to a program; a second person joins who can review.

## Amendment (2026-12-31): packages are fetched by checksum, and the repository holds no copies

**Status of this amendment: Accepted** by the owner's decision in chat on 2026-12-31, which is the maintainers' approval of its substance (PRD PD-182, PD-129). It takes effect with the merge of the pull request that adds it. It admits no package.

**Context and problem.** The dependency rule above asks for offline builds from vendored sources, that is, from copies of all packages in `vendor/`. ADR 0013 and ADR 0054 add a comparison of these copies with the published packages in each job that compiles one, and the `rust` job has this step. No package is admitted yet, so no copy exists. Three things speak against them now. `Cargo.lock` records the SHA-256 of every package already, and Cargo refuses a download with another one, so the comparison proves nothing that the lockfile does not. Published files fail required checks of this repository (the text lint, the refusal of rustfmt settings files and, in all likelihood, the secret scan), and no copy may be changed to pass them. And a pull request with the copies of one group of packages is larger than a review round accepts.

**Options considered.**

1. **Copies in `vendor/`, left out of these checks.** Rejected: it loosens three checks and leaves changes that no review round can hold.
2. **Fetch by checksum, then build offline.** Chosen. The two experiments with outside packages work this way already (exception 2 of the amendment of 2026-12-25).

**Decision.**

1. **Fetch first.** The repository holds no copy of an outside Rust package, and a folder `vendor/` fails `check-allowlist`. Each job that compiles an outside package, a release run included, starts with a Cargo home that does not exist yet. It fetches the packages of `Cargo.lock`, and of `fuzz/Cargo.lock` once that exists, with `cargo fetch --locked`, before anything compiles. Every later Cargo command of the job runs without network for Cargo, and with `--locked` where it reads the lockfile. Cargo takes a package that is already in its home without checking it again, so no cache and no artifact carries a package from one job to another.
2. **Other sources stay banned.** `[patch]`, `[replace]`, `paths`, git packages, other registries and folders that are not packages of Kexat stop the check as before. The one source replacement that ADR 0013 allows, from crates.io to `vendor/`, is banned too, and no check leaves out a folder `vendor/` any more.
3. **How the records are read.** Wherever a record speaks of vendored Rust packages, of `vendor/` or of its comparison with the published packages, item 1 applies instead. This concerns ADR 0013 (the amendment "conditions and checks for the SQLCipher pin", item 5, and points 1 and 2 of its corrections), ADR 0027, ADR 0045, ADR 0054, ADR 0057, ADR 0059 and the dependency rule of this ADR. The C sources that a package itself carries, and the Go modules of the age test tool, are not meant.
4. **Hashes of SQLCipher.** The recorded hashes of `rusqlite`, `libsqlite3-sys` and `sqlcipher-src` are compared with the lockfile before anything compiles, with the list of packages that are never built, as ADR 0013 asks. The comparison of `sqlcipher.c` with the signed release stays.
5. **Licences.** `check-allowlist` reads the licence that a package declares from the fetched package, for every outside package of both lockfiles. This step comes after the fetch and before any package compiles. The rest of the check still comes first and starts no Cargo.
6. **A package that disappears.** Each release carries the published `.crate` file of every outside package in its two lockfiles, with its SHA-256, so that it can be built again when crates.io no longer has a package. This part is built with the release work. From the admission of a package on, a copy of its `.crate` file is also kept outside GitHub.

**Security and operational implications.** The code that is built is tied to the code that was reviewed by the checksum in the lockfile, as before. A package that is harmful from the start has the right checksum: only reading finds it, with copies or without. While crates.io is down, the checks wait. With copies, Cargo hashes the files of a package again when it builds, and with fetched packages it does not; the Cargo manual says that this hash guards against accidental changes and is no security mechanism. Within one job, a build script could change the unpacked source of another package, and only the reading of every build script and macro covers that. Nothing here promises that a build script has no network: `--offline` binds Cargo and no other program.

**Evidence.**

- VERIFIED 2026-12-31 in the source of Cargo 1.100 (tag 0.101.0, `src/sources/registry/download.rs`): `finish_download` compares the SHA-256 of the download with the checksum and stops on a difference before it writes the file; `download` takes a file that is already in the Cargo home without this comparison.
- VERIFIED 2026-12-31 in the Cargo manual (https://doc.rust-lang.org/cargo/reference/source-replacement.html, "Directory Sources"): the file `.cargo-checksum.json` of a copied package protects against accidental modifications, is not a security mechanism and does not protect against malicious changes.
- VERIFIED 2026-12-30 in the top folder of the default branch: libsignal (`8e12b1526f34`), Bitwarden's sdk-internal (`6cd704406e44`), rage (`39ca692d9aa5`), ripgrep (`496a9db8afad`) and uv (`26bb5c78b06c`) hold a `Cargo.lock` and no `vendor/`. Bitwarden's workflow `_fetch-crates.yml` runs `cargo fetch --locked`, and its other jobs then run Cargo with `CARGO_NET_OFFLINE`. Firefox keeps copies (ADR 0054, amendment on the package check, Evidence).
- VERIFIED 2026-12-30 by reading the checks and the published files: an em dash in `shlex` and `rusqlite`, a file of 9,796,105 bytes in `libsqlite3-sys` 0.41.0 over the cap of the text lint, and a rustfmt settings file in `vcpkg`. The secret scan was not run on a package: UNVERIFIED.

**Consequences and accepted compromises.** A build needs crates.io. A change of the harness takes the step "Compare vendor/ with the published packages" out of the `rust` job and puts the fetch in its place; until then the step finds nothing to compare. The fetch has not run on GitHub yet: UNVERIFIED. No outside package enters `Cargo.lock` before that change is on `main` and runs on GitHub have shown that the fetch passes, and that it stops on a wrong checksum.

**Revisit conditions.** crates.io is unreachable often enough to hold up work; a package of a released version disappears; Cargo changes how it checks a download.
