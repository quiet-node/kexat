# ADR 0004: Sandboxed parser helper under its own role account, launchd socket-activated, one process per job

## Status

Accepted 2026-12-07 (decision panels F2 and F3). Launch shape proposed (SA-D2, SA-D9); pending spike SA/S-2. Amended 2026-12-07 (DP-1, DP-3, DP-9, see Amendment). Amended 2026-12-09 (PD-48, PD-50, PD-56, see Amendment): Rust helper `kexat-parse`; extension jobs removed; parsing-rule scope reopened for the Rust core. Amended 2026-12-11 (see Amendment): code-signature evaluation added to the IND-06 parsing scope. Amended 2026-12-11 (see Amendment): TLS and HTTP parsing leave the core for the courier (ADR 0050, proposed 2026-12-11, accepted 2026-12-12 pending SA/S-10). Amended 2026-12-11 (see Amendment, the update check and website login inputs): no TLS client stays in the core; signup password rules are parsed in the helper; extension messages are never parsed in the core. Amended 2026-12-12 (see Amendment, ADR 0050 and ADR 0052 accepted): ADR 0050 and ADR 0052 accepted (PRD PD-93), keeping their pending conditions; accepted with them: the amendments of 2026-12-11 "TLS and HTTP parsing leave the core (ADR 0050)" and "the update check and website login inputs". Amended 2026-12-13 (see Amendment, `http_resp` removed; Proposed with ADR 0057 and accepted only with it): the `http_resp` job is removed from the job list, because the courier decodes upstream response framing itself. Amended 2026-12-22 (see Amendment, the provider and the cut rule of ADR 0057; Proposed with ADR 0057 and accepted only with it): the helper and its job list do not change; the cut rule of ADR 0057 applies to the scrub passes of the courier and of the core. Superseded by 0059 ([ADR 0059](0059-agent-first-v01-scope.md), accepted 2026-12-21; see Amendment, agent-first 0.1 scope) for 0.1 only; returns in 0.2. Amended 2026-12-21 (see Amendment, agent-first 0.1 scope; accepted with ADR 0059 on 2026-12-21): 0.1 has no parser helper; agent-shaped data and the import file are parsed in `kexat`, backups and update manifests in the core. Amended 2026-12-27 (see Amendment, the package checksum in the output of the `manifest` job; Proposed): the output of the `manifest` job also carries `file_sha256`.

## Date

2026-12-07

## Context and problem

Agents control the bytes of URLs, headers, ssh-agent frames, native-messaging JSON, WebAuthn options, backup file names and the Bitwarden export. Under PD-04 any trap in the core locks Kexat for every agent, so these streams must not be parsed in the process that holds the vault key. F3's first draft deferred the helper; F2 made it mandatory; F3 RT-3 reversed the deferral.

## Requirements and constraints

- PD-04 (an agent-triggered parser crash must not lock Kexat), SEC-01, AG-04, FR-20 to FR-23, FR-34, T-007.
- F2 RT-5: a non-root core cannot `posix_spawn` under another uid, and `sandbox_init` is marked deprecated, so uid separation is the default and the sandbox is added on top.
- F2 RT-7: the helper needs concurrency limits.

## Options considered

1. **Own role account, launchd socket activation, one process per connection (chosen).** `inetdCompatibility` with `Wait` false; fallback `Wait` true with accept-and-spawn.
2. **Helper under the core account** (first F2 shape): isolation is sandbox plus rlimits only; a compromised helper can signal the core.
3. **No helper, parse in the core:** fails PD-04 and F2 L-1, L-3.
4. **Deferred helper** (F3 first draft): rejected by F3 RT-3.
5. **Rust helper (F2 option C):** held in reserve if F2/S-1 fails.

## Trade-off analysis

A separate account makes a compromised helper unable to signal the core or read its files, at the cost of a second role account and a launchd mechanism that the man page says "should be avoided" for new projects (SA 3.2). Socket activation gives one fresh process per stream without a resident server; the fallback shape is decided now so a failed spike does not reopen the design. One helper per stream and per session bounds cross-session contamination; caps (32 vault-wide, 8 per session, 2-second wait then `vault_busy`) bound spawn floods.

## Security and operational implications

- Helper account `_kexat-parse` (originally `_<vendor>vaultp`), UID 450 to 499, no files, home or shell. Socket `helper/parse.sock`, mode 0600 owned by the core account, in a root:wheel 0755 directory. Both ends check `getpeereid`.
- After start and before reading input the helper enters the sandbox (profile proven by F2/S-3) and sets `RLIMIT_NOFILE`, `FSIZE`, `NPROC`, `CORE` to restrictive values or zero.
- Timeouts: 2 s request fields, 30 s per SSH message, 10 min import. A crash, hang or lie ends that job only and never locks Kexat (F4 RT-12).
- The core re-checks every helper result by byte comparison and never runs a second parser (SA 4.3).
- Never sent to the helper: the VMK or subkeys, secret values (except the import plaintext it produces itself, and echoed values on the fallback egress path), recovery key, device code, backup identity.
- Residual: a compromised helper can return hostile bytes; the core's non-trapping rules (ADR 0005) are the second line.

## Evidence

- Decision panels F2 (findings RT-1, RT-5, RT-7) and F3 (finding RT-3), as summarised in this ADR; [SYSTEM_ARCHITECTURE 3.2, 4.3, SA-D2, SA-D9, SA/S-2](../architecture/SYSTEM_ARCHITECTURE.md)
- `sandbox-darwin.c` from OpenSSH portable, sandbox usage: https://raw.githubusercontent.com/openssh/openssh-portable/master/sandbox-darwin.c
- `man launchd.plist` (`inetdCompatibility`, `Sockets`, `SockPathOwner`), VERIFIED (local) per SA 3.2. `sandbox_init` described as deprecated: F2 RT-5, UNVERIFIED for post-macOS 27 behaviour.

## Decision

Run a mandatory sandboxed helper `kexat-parse` under its own role account `_kexat-parse`, started by a launchd socket job (`inetdCompatibility`, `Wait` false) at `helper/parse.sock`, one process per stream and one per agent session for request fields, with a flat length-prefixed pipe protocol, fixed caps and the caps on concurrency above. Job types: `fields`, `ssh`, `nm`, `webauthn`, `import`, `names`, and `http_resp` on the egress fallback only. If SA/S-2 shows `Wait` false does not work, use the `Wait` true accept-and-spawn shape.

## Consequences and accepted compromises

- A second role account and plist to ship, sign and test on macOS 15, 26 and 27.
- About 20 ms p95 spawn cost per job (target, unmeasured).
- Helper-job granularity on the egress fallback path adds a spawn per request.

## Revisit conditions

- SA/S-2 or F2/S-3 fails (sandbox cannot enter, or spawn over 20 ms p95): use the fallback launch shape, then option C.
- Apple removes `sandbox_init` or changes its pure-computation profile: rely on uid separation plus a different sandbox.
- A memory-safety bug is found in core-side input handling: move that handling into the helper.

## Amendment (2026-12-07): parsing rule scope, restore and manifest jobs, network denial (DP-1, DP-3, DP-9)

Decisions on the implementation plan decision points.

- **DP-1 (IND-06), scope of the parsing rule.** The core may use Apple system code for TLS, HTTP framing (URLSession or Network.framework) and XPC typed decoding, and may run non-trapping byte-substring scrubbing. Every hand-written parser of agent- or upstream-supplied structured data runs in the helper: JSON bodies, CBOR, SSH wire, the Bitwarden export, the update manifest and age restore input. Bugs in Apple's parsers are an accepted residual patched by macOS updates. The per-session `fields` job stays: it is the hand-written URL and header parser.
- **DP-1, new job `restore`.** The decrypted backup archive from the age child (snapshot, segment or delta) is parsed in the helper, which returns member boundaries and the JSON fields; the core verifies the `.hmac` member over the returned boundaries and re-checks the fields and hashes. The age binary itself stays a child of the core (ADR 0015, SA-D7).
- **DP-3, new job `manifest`.** The helper parses the update manifest after the core has verified its Ed25519 signature over the raw bytes (ADR 0041). Output: format version, build number, issue time, security flag, expected file name and size. The core re-checks by comparison only. The job list in the Decision becomes `fields`, `ssh`, `nm`, `webauthn`, `import`, `names`, `restore`, `manifest`, and `http_resp` on the egress fallback only.
- **DP-9 (FND-02), network denial.** If SA/S-2 and F2/S-3 show that the sandbox cannot deny the helper network access, the postinstall adds a packet-filter rule that blocks all network traffic for the helper role account's uid. Bitwarden import decryption stays in the helper in every case; moving it into the core is rejected.

## Amendment (2026-12-09, PD-48, PD-50, PD-56)

Read with ADR 0044, ADR 0045 and ADR 0046.

- **Language.** The helper is the Rust binary `kexat-parse` (option 5 is now the language of every component, ADR 0044). The role account `_kexat-parse`, launchd socket activation, one process per stream, the sandbox, the rlimits, the timeouts, the caps and the rule that the core re-checks every helper result are unchanged. The sandbox entry call sits in the one reviewed unsafe crate (ADR 0044).
- **Jobs.** `nm` and `webauthn` are not in the first release: the browser extension, website fill and passkeys are out (PD-48, ADR 0046). The job list for the first release is `fields`, `ssh`, `import`, `names`, `restore`, `manifest`, and `http_resp` on the egress fallback only. The `restore` job now parses the archive the core decrypts with the `age` crate, in place of output from an age child (ADR 0015 amendment).
- **Parsing-rule scope (DP-1) reopened for the Rust core.** The allowance for Apple system code in the core (URLSession or Network.framework for TLS and HTTP framing, XPC typed decoding) no longer describes the core: there is no XPC (ADR 0044), and the HTTP and TLS client is open (ADR 0020 amendment). The rule that every hand-written parser of agent- or upstream-supplied structured data runs in the helper stands. Whether a vetted third-party Rust parser may run in the core on agent- or upstream-shaped bytes (the HTTP client, the socket frame decoder, the `age` crate on restore input) is open, tracked as IND-06 in [RISK_REGISTER](../architecture/RISK_REGISTER.md), and is decided at M0 with those ADRs. Until then nothing moves into the core by default.
- **Revisit.** "Then option C" in the revisit conditions no longer applies; a failed SA/S-2 or F2/S-3 uses the fallback launch shape, then a new ADR.

## Amendment (2026-12-11): code-signature evaluation in the parsing scope

This amendment changes no decision. It adds one item to the open scope question of the 2026-12-09 amendment.

- **The item the list missed.** Peer admission over the local socket (ADR 0044, SA 4.1) has the core's platform crate evaluate the code signature of the connecting process through Apple's code-signing API: its requirement, its flags and its entitlements. Any same-user binary can connect, so that signature data is chosen by a possibly hostile peer, and, on recalled Apple behaviour, Apple system code parses it inside the core, which holds the VMK (UNVERIFIED; F1/SP-16 records where the evaluation runs). The 2026-12-09 amendment named the HTTP client, the socket frame decoder and the `age` crate as the parsers whose place in the core is open; it did not name this one.
- **Scope.** The code-signature evaluation joins IND-06 in [RISK_REGISTER](../architecture/RISK_REGISTER.md) and is decided at M0 with the others. DP-1 accepted bugs in Apple's parsers as a residual for TLS, HTTP framing and XPC typed decoding; whether that acceptance carries over to this path is part of the IND-06 decision, not assumed here. Its cost and its parser risk are UNVERIFIED; F1/SP-16 measures the cost of one admission check.
- **Bound meanwhile.** The check runs off the accept path, with a cap on connections waiting for admission and a deadline on each check (SA 4.1; ADR 0007 amendment of 2026-12-11, Proposed), so it cannot stall accepting or serving other connections.

## Amendment (2026-12-11): TLS and HTTP parsing leave the core (ADR 0050)

The content of this amendment is **Proposed** (2026-12-11) and waits for maintainers to accept ADR 0050; the Decision above and the earlier amendments stand until then.

- **Scope change.** Under ADR 0050 the TLS stack and upstream HTTP response framing run in the courier, a separate process under its own role account that holds no vault key. They leave the core, so the HTTP client is no longer one of the parsers whose place in the core is open under IND-06, unless the answer to PRD OQ-67 keeps the update-manifest fetch, and with it a TLS client, in the core. The socket frame decoder, the `age` crate on restore input and the code-signature evaluation stay in that open question.
- **New core input.** The core reads the courier's reply (status, headers, body, `scrubbed` flag) through one decoder with a size cap, a depth cap and a typed error, like a helper reply, and treats it as hostile (ADR 0005).
- **Helper jobs.** The `fields` job for agent request parts stays in the helper unchanged. Whether the `http_resp` job (fallback engine only) is still needed is open with the courier's client choice.
- **Unchanged.** The helper's role account, launch shape, sandbox with no network, rlimits, caps and the rule that the core re-checks every helper result. The helper never receives a job from the courier, and the courier never receives one from the helper.

## Amendment (2026-12-11): the update check and website login inputs

The content of this amendment is Proposed with ADR 0050 and ADR 0052 and is accepted only with them.

The amendment "TLS and HTTP parsing leave the core" above stays Proposed with ADR 0050 (2026-12-11) and is accepted only with it, pending SA/S-10.

- **No TLS client in the core.** The update check runs in the courier as a job with no secret (ADR 0041 amendment of 2026-12-11; PRD PD-71, answering OQ-67), so the exception in the amendment above for an update-manifest fetch kept in the core does not apply: the core runs no TLS stack and no HTTP framing. The `manifest` job is unchanged: the helper parses only bytes whose signature the core has verified.
- **Signup password rules (ADR 0052, proposed 2026-12-11).** The site's password rules an agent passes with a signup (a length and an enumerated symbol flag) are agent-supplied structured data and are parsed in the helper, capped, as data (ADR 0051 rule 1), like the `fields` job. Recommended: a new job kind or an extension of `fields`, decided with the signup tool.
- **Extension messages never reach a core parser.** The browser extension's messages are read by the native messaging host, a separate process, through one capped decoder with a typed error that joins the fuzz gate; the core reads only flat capped frames from the host and treats them as hostile, like helper replies (ADR 0052 (h)). Whether that decoder is hand-written in the host or a JSON crate admitted by its own ADR is open with the fill work; neither runs in the core.
- **Unchanged.** Everything else in this ADR and its amendments.

## Amendment (2026-12-12): ADR 0050 and ADR 0052 accepted

- On 2026-12-12 the maintainers accepted ADR 0050 and ADR 0052 (PRD PD-93), each keeping its pending conditions (its spikes, or design-only status, or open questions). Accepted with them, as tied to them: the amendments of 2026-12-11 "TLS and HTTP parsing leave the core (ADR 0050)" and "the update check and website login inputs" above; nothing in them that depends on a spike is claimed until it passes. Every other amendment above keeps its own status.

## Amendment (2026-12-13): `http_resp` removed (ADR 0057)

The content of this amendment is Proposed with ADR 0057 and is accepted only with it. It answers the item that the amendment of 2026-12-11 "TLS and HTTP parsing leave the core" left open with the courier's client choice.

- **Job list.** The `http_resp` job, kept for the egress fallback only, is removed from the job list: under ADR 0057 the courier decodes upstream response framing with its own code, and the helper never receives a job from the courier. Every other job is unchanged.
- **Scope.** Upstream response framing runs in the courier, as the amendment of 2026-12-11 already says; DP-1's rule for every other hand-written parser of agent- or upstream-supplied structured data is unchanged. Whether DP-1's accepted residual for Apple's system parsers covers Apple's certificate trust evaluation in the courier is proposed in ADR 0057 for maintainers to accept with it.
- **Unchanged.** Everything else in this ADR and its amendments.

## Amendment (2026-12-21): agent-first 0.1 scope (ADR 0059, Proposed)

ADR 0059 item 12 (PRD OQ-124) proposes that the parser helper `kexat-parse` and its role account are not part of 0.1, and that agent requests use one strict format read by one decoder with a size cap, a depth cap and a typed error. Item 15 (OQ-127) proposes that the parser for the owner's import file runs in the `kexat` process the owner starts, under the owner's user, never in the core and never in the courier. On acceptance ADR 0059 supersedes this ADR for 0.1 only: agent-shaped data (the `fields` and `names` jobs, the signup password rules, TOTP seed intake) is parsed in `kexat`; the core reads only flat, length-prefixed frames through one capped decoder, which places the frame decoder in the core and closes IND-06 for 0.1; and the `restore` and `manifest` jobs run in the core: before the `.hmac` member verifies under K_auth, the core runs only the age header parse and decryption and a capped, fuzzed read of the ustar framing up to the `.hmac` member, which are the unauthenticated residual, and every other parse runs only after the `.hmac` member verifies or the manifest signature verifies, as the restore wording below states (OQ-131), which narrows DP-1. The helper's protocol, sandbox profile and role account stay designed and unbuilt. The original decision stays in force for 0.2 and later, and for 0.1 too until ADR 0059 is accepted and OQ-124, OQ-127 and OQ-131 are ruled.

Restore wording (cryptography record). Age encryption to a public recipient gives no sender authentication, so a decrypted backup is not thereby authenticated: in 0.1 backups sit in a folder the owner account can write, and they are hostile bytes. The authentication is the `.hmac` member of each file (`manifest.hmac`, `segment.hmac`, `delta.hmac`; HMAC-SHA256 under K_auth, ADR 0015), and that member is found only by reading the ustar framing. The 0.1 core therefore holds a capped, fuzzed ustar framing reader that reads only the framing up to the `.hmac` check, then verifies the member under K_auth before any other parse. The age header parse and decryption and the framing read before that check are the unauthenticated residual (ADR 0015 names the age part; where decryption runs stays open in PRD OQ-53). After the `.hmac` verifies, the core's hand-written decoder of `manifest.json`, `segment.json` and `delta.json` joins the F2/S-1 24-hour fuzz gate. For 0.1 this wording replaces the order of the DP-1 `restore` job above, in which the helper parses the decrypted archive and the core verifies the `.hmac` member over the boundaries the helper returns. The update manifest half of OQ-131 is unchanged: it is parsed in the core only after its Ed25519 signature verifies.

Item 27 (OQ-124) proposes that the core's one strict decoder checks the method allowlist and the body cap and parses no header bytes and not the path and query, carrying them as length-capped opaque fields; the courier's request writer (ADR 0057) alone checks the path and query grammar, the dropped-header list and the injected header rule, at send time, once per job, refusing the job (ADR 0057 amendment of 2026-12-21; ADR 0050 amendment). Host, port, scheme and the private flag are fixed together, and agents cannot set the private flag in 0.1. The helper stays designed and unbuilt. These changes apply to 0.1 only, and for 0.1 too only after ADR 0059 is accepted and OQ-124 and OQ-131 are ruled.

## Amendment (2026-12-22): the provider and the cut rule of ADR 0057

The content of this amendment is Proposed with ADR 0057 and is accepted only with it.

No change to the parser helper or its job list. The provider that the ADR 0057 amendment of 2026-12-22 recommends concerns the courier only. The cut rule it recommends (PRD OQ-112) applies to both scrub passes, the courier's and the core's: each scrubs all the bytes it holds before any byte is cut off. These parts are in the courier alone: the fixed dropped tail, the cap on the header line at send, and the refusals of `Range`, `If-Range` and a reply that is a byte range. The response decoder stays in the courier, and no response byte is parsed in the helper.

## Amendment (2026-12-27): the package checksum in the output of the `manifest` job (Proposed)

The amendment of 2026-12-07 (DP-3) lists the output of the `manifest` job as format version, build number, issue time, security flag, expected file name and size. The list leaves out `file_sha256`, the SHA-256 of the whole package file, which is a field of the signed manifest (ADR 0041) and which SA 4.3 already names in the output of this job.

The output of the `manifest` job is: format version, build number, issue time, security flag, expected file name, size and `file_sha256`. The core uses the field as ADR 0041 says: a missing or malformed `file_sha256` fails closed, and no update is offered. The core does not trust the reply of the job: before it uses a field, it encodes the returned fields again and compares the result with the signed body byte for byte, and a difference is the error `manifest_helper` (ADR 0041, amendment of 2026-12-25, Proposed, before its step 5). The input of the job stays as it was. In 0.1 there is no parser helper and the core parses the manifest itself (amendment of 2026-12-21), so this output applies from 0.2.
