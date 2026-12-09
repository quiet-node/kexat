# ADR 0004: Sandboxed parser helper under its own role account, launchd socket-activated, one process per job

## Status

Accepted (F2 ruling, F3 ruling). Launch shape proposed (SA-D2, SA-D9); pending spike SA/S-2. Amended 2026-12-07 (DP-1, DP-3, DP-9, see Amendment).

## Date

2026-12-07

## Context and problem

Agents control the bytes of URLs, headers, ssh-agent frames, native-messaging JSON, WebAuthn options, backup file names and the Bitwarden export. Under PD-04 any trap in the core locks the vault for every agent, so these streams must not be parsed in the process that holds the vault key. F3's first draft deferred the helper; F2 made it mandatory; F3 RT-3 reversed the deferral.

## Requirements and constraints

- PD-04 (an agent-triggered parser crash must not lock the vault), SEC-01, AG-04, FR-20 to FR-23, FR-34, T-007.
- F2 RT-5: a non-root core cannot `posix_spawn` under another uid, and `sandbox_init` is marked deprecated, so uid separation is the default and the sandbox is added on top.
- F2 RT-7: the helper needs concurrency limits.

## Options considered

1. **Own role account, launchd socket activation, one process per connection (chosen).** `inetdCompatibility` with `Wait` false; fallback `Wait` true with accept-and-spawn.
2. **Helper under the core account** (F2 6.3 first shape): isolation is sandbox plus rlimits only; a compromised helper can signal the core.
3. **No helper, parse in the core:** fails PD-04 and F2 L-1, L-3.
4. **Deferred helper** (F3 first draft): rejected by F3 RT-3.
5. **Rust helper (F2 option C):** held in reserve if F2/S-1 fails.

## Trade-off analysis

A separate account makes a compromised helper unable to signal the core or read its files, at the cost of a second role account and a launchd mechanism that the man page says "should be avoided" for new projects (SA 3.2). Socket activation gives one fresh process per stream without a resident server; the fallback shape is decided now so a failed spike does not reopen the design. One helper per stream and per session bounds cross-session contamination; caps (32 vault-wide, 8 per session, 2-second wait then `vault_busy`) bound spawn floods.

## Security and operational implications

- Helper account `_<vendor>vaultp`, UID 450 to 499, no files, home or shell. Socket `helper/parse.sock`, mode 0600 owned by the core account, in a root:wheel 0755 directory. Both ends check `getpeereid`.
- After start and before reading input the helper enters the sandbox (profile proven by F2/S-3) and sets `RLIMIT_NOFILE`, `FSIZE`, `NPROC`, `CORE` to restrictive values or zero.
- Timeouts: 2 s request fields, 30 s per SSH message, 10 min import. A crash, hang or lie ends that job only and never locks the vault (F4 RT-12).
- The core re-checks every helper result by byte comparison and never runs a second parser (SA 4.3).
- Never sent to the helper: the VMK or subkeys, secret values (except the import plaintext it produces itself, and echoed values on the fallback egress path), recovery key, device code, backup identity.
- Residual: a compromised helper can return hostile bytes; the core's non-trapping rules (ADR 0005) are the second line.

## Evidence

- [F2 sections 6.2, 6.3, 10 RT-1, RT-5, RT-7](../architecture/decisions/F2-language-runtime.md); [F3 10.2 RT-3](../architecture/decisions/F3-process-topology-install-update.md); [SYSTEM_ARCHITECTURE 3.2, 4.3, SA-D2, SA-D9, SA/S-2](../architecture/SYSTEM_ARCHITECTURE.md)
- `sandbox-darwin.c` from OpenSSH portable, sandbox usage: https://raw.githubusercontent.com/openssh/openssh-portable/master/sandbox-darwin.c
- `man launchd.plist` (`inetdCompatibility`, `Sockets`, `SockPathOwner`), VERIFIED (local) per SA 3.2. `sandbox_init` described as deprecated: F2 RT-5, UNVERIFIED for post-macOS 27 behaviour.

## Decision

Run a mandatory sandboxed helper `vault-parse` under its own role account `_<vendor>vaultp`, started by a launchd socket job (`inetdCompatibility`, `Wait` false) at `helper/parse.sock`, one process per stream and one per agent session for request fields, with a flat length-prefixed pipe protocol, fixed caps and the caps on concurrency above. Job types: `fields`, `ssh`, `nm`, `webauthn`, `import`, `names`, and `http_resp` on the egress fallback only. If SA/S-2 shows `Wait` false does not work, use the `Wait` true accept-and-spawn shape.

## Consequences and accepted compromises

- A second role account and plist to ship, sign and test on macOS 15, 26 and 27.
- About 20 ms p95 spawn cost per job (target, unmeasured).
- Helper-job granularity on the egress fallback path adds a spawn per request.

## Revisit conditions

- SA/S-2 or F2/S-3 fails (sandbox cannot enter, or spawn over 20 ms p95): use the fallback launch shape, then option C.
- Apple removes `sandbox_init` or changes its pure-computation profile: rely on uid separation plus a different sandbox.
- A memory-safety bug is found in core-side input handling: move that handling into the helper.

## Amendment (2026-12-07): parsing rule scope, restore and manifest jobs, network denial (DP-1, DP-3, DP-9)

CTO rulings on the blueprint decision points.

- **DP-1 (IND-06), scope of the parsing rule.** The core may use Apple system code for TLS, HTTP framing (URLSession or Network.framework) and XPC typed decoding, and may run non-trapping byte-substring scrubbing. Every hand-written parser of agent- or upstream-supplied structured data runs in the helper: JSON bodies, CBOR, SSH wire, the Bitwarden export, the update manifest and age restore input. Bugs in Apple's parsers are an accepted residual patched by macOS updates. The per-session `fields` job stays: it is the hand-written URL and header parser.
- **DP-1, new job `restore`.** The decrypted backup archive from the age child (snapshot, segment or delta) is parsed in the helper, which returns member boundaries and the JSON fields; the core verifies the `.hmac` member over the returned boundaries and re-checks the fields and hashes. The age binary itself stays a child of the core (ADR 0015, SA-D7).
- **DP-3, new job `manifest`.** The helper parses the update manifest after the core has verified its Ed25519 signature over the raw bytes (ADR 0041). Output: format version, build number, issue time, security flag, expected file name and size. The core re-checks by comparison only. The job list in the Decision becomes `fields`, `ssh`, `nm`, `webauthn`, `import`, `names`, `restore`, `manifest`, and `http_resp` on the egress fallback only.
- **DP-9 (FND-02), network denial.** If SA/S-2 and F2/S-3 show that the sandbox cannot deny the helper network access, the postinstall adds a packet-filter rule that blocks all network traffic for the helper role account's uid. Bitwarden import decryption stays in the helper in every case; moving it into the core is rejected.
