# System Architecture

**Status:** integrated design, design phase only, 2026-12-07; revised the same day to close the accepted findings of the design review. Amended 2026-12-08 for PD-45 (first-release cuts): no device code, slot L, break-glass or 24-hour wait, and no passkey sign-in, in the first release. Amended 2026-12-09 for PD-48 to PD-56: the product name is Kexat; a Rust core with a small Swift app over local Unix sockets replaces Swift everywhere and XPC (ADR 0044); a Rust cryptography set replaces CryptoKit in the core (ADR 0045); the browser extension, website fill, signup fill and passkeys are out of the first release (ADR 0046); there is no idle auto-lock (PD-52); backups are simplified (PD-53, ADR 0015 amendment); test tiers and coverage are fixed (PD-54, ADR 0036 amendment). Amended 2026-12-11 for PD-59 to PD-86 and ADRs 0048 and 0050 to 0053, proposed that day (the PD rows hold the decisions): the core (the vault) never contacts an outside server, and a separate courier process is the only part of Kexat that goes online, for agent web requests and the update check (3.14); website login fill, signup and passkeys return to the first release through a Chrome extension and a native messaging host, built last (3.6, 3.7, 4.8); the owner's containment control is the Seal (6.21); the record structure lives in ADR 0051 (5.1); databases and other non-web connections are design-only (ADR 0053). Amended 2026-12-12 for PD-87 to PD-93: the maintainers accepted ADRs 0048 (as amended), 0050, 0051, 0052 and 0053 with their pending spike conditions (PD-93); what an agent made is the agent's (PD-87); with the owner's starting-level setting on, an API key an agent created is usable at once at the host the agent recorded, frozen at creation (PD-88, a labelled exception to courier rule (1)), and a passkey an agent creates needs no Touch ID and starts at Free (PD-89); a Free passkey sets user presence and never user verification without Touch ID (PD-90); every Ask passkey signature needs Touch ID (PD-91); the courier's resident starter stays held back (PD-92). Amended 2026-12-13 for PD-94 and PD-95: with the setting on, a passkey the owner registers through the bridge also starts at Free with no Touch ID, a stated limit of which the owner window warns (PD-94); the SA/S-11 item (12) user-presence criterion applies to Ask passkeys (PD-95). Amended 2026-12-13 for PD-98 and PD-99: spikes need no backup, a spike row that needs root or system-wide state runs only in a disposable local macOS guest, and spikes use the spike identity (section 14). Nothing here has been built or run. **Owner:** maintainers (architecture).

**What this document is.** One consistent architecture that merges decision panels F1 to F5 as accepted on 2026-12-07, with every cross-fork inconsistency raised by the red-team reviews resolved. Where an accepted decision left a sub-decision open, this document decides it and gives the reason. The companion document [../security/SECURITY_ARCHITECTURE.md](../security/SECURITY_ARCHITECTURE.md) holds trust boundaries, authorization, cryptography, supply chain, claims and the verification plan.

**Sources, in priority order.** (1) The ADRs in [../adr/](../adr/README.md), which hold every accepted decision, including the decisions on panels F1 to F5 and on the blueprint decision points DP-1 to DP-13. (2) [../product/PRD.md](../product/PRD.md): PD-01 to PD-86 and requirement IDs; PRD section 21 is the only register of open questions. (3) [../security/THREAT_MODEL.md](../security/THREAT_MODEL.md) and research R1 to R6 in [../research/TECHNICAL_RESEARCH.md](../research/TECHNICAL_RESEARCH.md). (4) [IMPLEMENTATION_PLAN.md](IMPLEMENTATION_PLAN.md) section 2 for the pass criteria of every spike, and [RISK_REGISTER.md](RISK_REGISTER.md) for open concerns. Appendix D maps every design review finding to the section that closes it, or gives the reason it is not closed here.

**Conventions.**

- Kexat is the product name (PD-56). `<TEAMID>` was the Apple Developer Team ID; the first release has none (PD-47, ADR 0043), so every `<TEAMID>` use below is void until a paid account exists. `<id>` is the reverse-DNS prefix, chosen at M0 once a domain is registered.
- Red-team items of the decision panels are cited as plain ids with their panel, for example `F3 RT-7`, and so are panel section numbers, for example F4 6.7. The accepted content of the panels is held by the ADRs in section 14, and spike criteria by IMPLEMENTATION_PLAN section 2. "Fn ruling" names the accepted decision on panel Fn, held by the ADRs that cite it. Appendix A maps every red-team item to the section that resolves it.
- Spike IDs collide across documents (F1 SP-6, F5 SP-6 and threat model SP-06 are different tests). They are always cited qualified and never renumbered: `F1/SP-n`, `F2/S-n`, `F3/Sn`, `F4/Sn`, `F5/SP-n`, `TM/SP-nn`. New spikes added here are `SA/S-n`. F1/SP-15 is replaced by F1/SP-16 (ADR 0044) and its id is never reused.
- Threat model components are written "component E-01" to "component E-20". E-1 to E-8 are former escalation items, decided as PD-29 to PD-43 except E-6 and E-8, whose question OQ-36 closed as moot (PD-48). As cited in these documents: E-1 the hardware and macOS floor; E-2 a Mac whose Touch ID fails cannot unlock (the break-glass trade, ADR 0010); E-3 passkeys need Touch ID at every sign-in; E-4 browser fill in Ego Lite is unproven; E-5 stated limits (an administrator defeats the account isolation, recent log entries can be lost with the Mac, a Free website login is readable by any owner program); E-6 builds from source or forks need their own Apple Developer team; E-7 setup secrets printed by the owner (ADR 0010); E-8 distribution of the browser extension. C-1 to C-6 are early design decisions, recorded in the ADRs that cite them.
- "The courier" means only the network process of ADR 0050 (3.14). The app's role of copying backup files to the owner's folders (ADR 0015, 3.3) is called the "backup courier" wherever both could be meant; the two are unrelated (ADR 0050).
- UNVERIFIED marks any fact not confirmed against a primary source. VERIFIED (local) marks a fact read on a Mac on 2026-12-07 without running any experiment.
- Design review findings keep their IDs as plain concern ids; open ones are tracked in [RISK_REGISTER.md](RISK_REGISTER.md). Because the security review's `SEC-01` to `SEC-11` collide with PRD security expectations `SEC-01` to `SEC-21`, security review findings are always written "review SEC-nn"; a bare `SEC-nn` is the PRD requirement. `REL-nn`, `OPE-nn`, `IND-nn` and `FND-nn` do not collide.

---

## 1. Overview and goals

### 1.1 What the system does

Kexat is a local, self-hosted secrets vault for one owner on one Apple silicon Mac (PD-27, DEP-01, DEP-02, E-1). AI agents are its primary users (NFR-02, AG-01). It is the agent vault only: the owner keeps their existing password manager for daily use (PD-49). Kexat is two parts (PD-59, ADR 0050): the vault (the core) stores and guards secrets, makes every decision, signs, and never contacts an outside server; the courier, a small separate process, is the only part of Kexat that goes online (PD-71). Agents use secrets through Kexat, mostly without receiving them, by three pathways (PD-60): the core signs SSH logins only for recorded server keys (FR-23); the agent writes a web request without the key and the courier adds an API key to it and sends it to the recorded host, which is the owner's record except for a record an agent created with the owner's starting-level setting on, whose host the agent recorded and which is frozen at creation, a labelled exception (PD-25, FR-22, FR-52, PD-88); and a Kexat Chrome extension fills website passwords (FR-20), runs signup with a vault-generated password (FR-26, FR-58) and serves passkeys whose private key stays in the vault (FR-21, PD-66). Website login, signup and passkeys are in the first release, built last, with the wide stated limit of PD-75: any program of the owner account can obtain a Free website login through the bridge, and an agent that controls the browser can read a filled password (PD-63, ADR 0052). Databases and other non-web connections are design-only; a database password is a labelled hand-over (PD-76, ADR 0053). Where a tool cannot work through a middleman, the owner may switch on a labelled hand-over (PD-11, FR-24). Every secret has one guard level, Free, Ask or Never (FR-04). Free works unattended, also with the screen locked (FR-08, FR-09). Ask needs a popup approved with a fresh Touch ID signature from a Secure Enclave key (PD-23, FR-11). Never is invisible to agents (PD-10, FR-16). There is no idle auto-lock: Kexat locks on restart, logout, crash and update (PD-52), and the owner can seal it with one click on the menu bar item, which needs Touch ID to undo and persists across a restart (PD-64, 6.21). There is no vendor server (NFR-03).

**How to read the 0.1 notes.** The paragraphs of this document that start with "0.1", and section 4.5.1, state what the accepted records set for the 0.1 release. Where they also give the content of a record that is not accepted, or a recommended name, they mark it as Proposed or recommended, and it is not decided. The ADR amendments of 2026-12-22 for 0.1 are Proposed. Each states what it waits for: the maintainers' ruling, in most cases on a PRD section 21 question, and, where it touches cryptography, its ADR 0042 review. They would answer several points that these notes call open or not set, and would change some statements here; a note names the question where that matters most. Where a note says that no record sets a point, it means that no accepted record does.

### 1.2 Architectural goals, in priority order

| Goal | Requirement basis |
|---|---|
| G1. An agent running as the owner cannot read, change or delete vault files, cannot approve anything, and cannot change policy. | PD-26, PD-23, SEC-01, SEC-20, AG-10, DEP-11 |
| G2. Every rule is enforced by the core, never by an agent, a client binary or the owner-session app. | AG-04, SEC-01, D-14 |
| G3. The restart lock is cryptographic: after any start the core holds no copy of the vault key until a fresh Touch ID (claim wording and its limit on allocator, operating system, swap and sleep-image copies: SEC 11.1). | PD-04, FR-40, AC-42 |
| G4. Free keeps working unattended after unlock, and nothing an agent does can crash the process that holds the vault key. | D-07, FR-09, AC-03, PD-04 |
| G5. Never state a protection stronger than evidence supports. | NFR-08, NFR-10, PD-25 |
| G6. Smallest design that meets the requirements: one release train; a Rust core and a small Swift app (PD-50); runtime crates only from the allowlist, with SQLCipher the only C compiled at build time; no third-party build-time code fetched from outside. | ADR 0044, ADR 0045, R6 R-8 |
| G7. Nothing blocks teams, cloud agents, a phone, Linux or Windows later. | NFR-05, NFR-06, PD-50 |

### 1.3 Decisions this document takes that no ruling fixed

These are sub-decisions the rulings left to the architect. Each has its reason in the section cited and an ADR in section 14.

| ID | Decision | Section |
|---|---|---|
| SA-D1 | Logout lock: the core locks when the owner's GUI login session is gone, detected by the exit of the owner's session `loginwindow` process pinned at unlock by pid and start time (review SEC-08), polled every 2 seconds and woken by console-user notifications. Never on app disconnect. Pre-approved fallback: a small root session watcher. | 3.1, 6.18, 7.1 |
| SA-D2 | Parser helper launch: a launchd socket-activated job under its own role account, one process per connection, socket owned by the core account with mode 0600. | 3.2, 4.3 |
| SA-D3 | Fallback egress shape (if F2/S-6 fails): TLS and request serialisation with a dial-time pin, HTTP/1.1 response framing decoded outside the process that holds the VMK, scrubbing repeated by the core. Under ADR 0050 this shape runs in the courier, not the core; whether the `http_resp` helper job and this shape survive in another form is open with the courier's TLS and HTTP client choice (ADR 0020 amendment, decided at M0). | 4.9.2, 4.9.3 |
| SA-D4 | No local recovery slot. The recovery key opens backups only. Amended 2026-12-08 (PD-45): there is no device code, no slot L and no break-glass in the first release; when Touch ID cannot unlock, or after a fingerprint change or missing keys, the owner restores from backup with the recovery key (6.14, 6.16). | 5.2, 6.15, 6.16 |
| SA-D5 | One peer admission rule on every core socket: code identity read from the peer's audit token and checked against the pinned code identity (F1/SP-16, ADR 0044), build at or above the peer floor, and wire-protocol version inside the core's supported range. | 4.1 |
| SA-D6 | The owner app lives inside the root-owned tree, not in `/Applications`. | 3.3, 11 |
| SA-D7 | Superseded by ADR 0045. Was: the reference age binary runs as a short-lived child of the core for encrypt and decrypt. Now: backup encryption and decryption use the Rust `age` crate inside the core; the pinned Go reference binary is a test-only cross-check. | 3.10, 4.11 |
| SA-D8 | Superseded by DP-3 (ADR 0041). Was: Sparkle stays, informational only and stripped, with a core-fetched signed manifest as fallback. Now: no Sparkle; the courier fetches an Ed25519-signed update manifest from one fixed URL for the core, as a job with no secret (PD-71, ADR 0041 amendment of 2026-12-11); the core verifies the signature over the raw bytes, has the helper parse it and pushes the notice to the app, which opens a compiled-in download URL. | 3.11, 3.14, 4.3, 6.17, 6.23 |
| SA-D9 | Helper job granularity: one helper process per stream (SSH connection, import, gateway connection) and one per agent session for request-field parsing. Extension messages are decoded by the native messaging host, never by the helper or the core (ADR 0004 amendment of 2026-12-11, ADR 0052). | 3.2 |
| SA-D10 | Per-unlock slot D rotation is two-phase with a `pending_epoch` anchor; old Secure Enclave keys are deleted only after the core confirms the new state is durable (REL-01). | 5.3.2, 6.3 |
| SA-D11 | Every key-changing or schema-changing operation builds a complete generation directory and commits it with one atomic rename of a `CURRENT` pointer (REL-02). | 5.3, 5.3.1 |
| SA-D12 | Schema and format migration is forward-only, staged as a new generation after a snapshot, and raises the core floor only after verified promotion; formats and keychain access groups share one 12-month support window (REL-03, OPE-02, OPE-03); access groups need a Team ID and are void in the first release (PD-47). | 5.7, 6.3, 6.17 |
| SA-D13 | Log volume controls: use-rate token buckets, per-minute aggregation of identical successful uses and a vault-wide refusal-row budget (REL-05, REL-12). The hourly encrypted log-delta files of REL-06 are removed (PD-53, ADR 0015 amendment). | 4.4, 5.4, 5.5 |
| SA-D14 | Core liveness: per-call socket deadlines, a client-side `vault_unavailable` code, a `degraded` core state instead of refusing to start (one exception, Proposed, ADR 0036 amendment of 2026-12-22: a failed check of the install identity), and no automatic self-kill (REL-07). | 4.1, 4.12, 7.1, 8 |
| SA-D15 | Uninstall: a root-owned `kexat-uninstall` tool with keep-data and remove-everything modes; remove-everything is confirmed with Touch ID and crypto-erases first (OPE-01). | 6.19 |
| SA-D16 | Owner secret management: owner-action kinds for add, edit, value change, place and injection change, version restore and delete as tombstone, each Touch ID kind bound to a digest of the change (IND-02, review SEC-02). | 6.20 |
| SA-D17 | Test seam: key operations sit behind a `DeviceKeys` protocol in the app; a software implementation exists only in a separate test bundle under a separate test identity; the core binary is identical in test and production (OPE-04), and reads its install identity from root-owned install state (Proposed, ADR 0036 amendment of 2026-12-22). | 3.3, 3.13 |
| SA-D18 | Re-decided in ADR 0052 (j) under ADR 0043 and ADR 0044 (ADR 0040 stays superseded); recommended, not decided: Ask website fills (a grant never serves a passkey signature, PD-91) are delivered only to a channel whose host's parent is the genuine Chrome that was connected when the grant was created (review SEC-01). The bridge's parent-process check itself is decided as an added guard with no claim (PD-78 (b)), UNVERIFIED until SA/S-11. | 4.8.1 |

---

## 2. System context

```mermaid
flowchart LR
  subgraph Owner["Owner's macOS account (uid = owner)"]
    AG["Agent hosts<br/>(Claude Code, Codex, local models)"]
    SHIM["kexat binary (Rust)<br/>MCP shim + CLI"]
    APP["Kexat.app (Swift)<br/>(popups, Kexat window, Seal menu item,<br/>Touch ID, backup courier, update notices)"]
    CHR["Agent Chrome profile<br/>with the Kexat extension"]
    NMH["Native messaging host (Rust)<br/>(started by Chrome)"]
    KC["Owner keychain:<br/>Secure Enclave approval key<br/>and unlock key"]
    CLOUD["Backup copy 1<br/>(iCloud Drive or Dropbox folder)"]
    DRIVE["Backup copy 2, advised<br/>(external drive)"]
    SSHC["ssh client"]
  end
  subgraph Core["Core account _kexat (system domain)"]
    CORE["Core daemon kexatd (Rust)<br/>(policy, keys, DB, log, checks,<br/>ssh-agent, signing, age encryption)"]
    DB[("data/: SQLCipher DB,<br/>slot files, log segments")]
  end
  subgraph Helper["Helper account _kexat-parse (sandboxed)"]
    HLP["Parser helper kexat-parse (Rust)<br/>(one process per job)"]
  end
  subgraph Courier["Courier role account (sandboxed)"]
    COU["Courier (Rust)<br/>(one fresh process per request)"]
  end
  SE["Secure Enclave + Touch ID sensor"]
  NET["Upstream API hosts,<br/>SSH servers"]
  REL["Release infrastructure:<br/>unsigned .pkg of ad hoc signed binaries,<br/>signed update manifest"]

  AG -->|stdio MCP / exec| SHIM
  SHIM -->|Unix socket run/agent.sock| CORE
  APP -->|Unix socket run/owner.sock, held open;<br/>core pushes popups and blobs| CORE
  APP --- KC
  KC --- SE
  APP -->|ciphertext files| CLOUD
  APP -->|ciphertext files| DRIVE
  SSHC -->|Unix socket run/ssh/agent.sock| CORE
  CORE -->|socket helper/parse.sock| HLP
  CORE --> DB
  CORE -->|job socket, one job per connection| COU
  COU -->|HTTPS, system trust, recorded host only| NET
  COU -->|HTTPS, fixed URL: signed update manifest, no secret| REL
  CHR -->|native messaging, stdio| NMH
  NMH -->|Unix socket, fill socket| CORE
  REL -.->|owner downloads in a browser| APP
```

**Reading the diagram.** Solid arrows are runtime channels. The only channels that cross from the owner account into the core account are the core Unix sockets `run/owner.sock` and `run/agent.sock` (ADR 0044), the ssh-agent Unix socket, the fill socket of the native messaging host once the website work ships (ADR 0052; recommended `run/fill.sock`), and, on day two, the gateway Unix socket. The helper account and the courier account can be reached only by the core. The core opens no outbound connection at all (PD-59, PD-71): the courier sends every agent web request and performs the update check. No Kexat component listens on TCP (F3 ruling, F4 ruling).

**Actors and their standing.**

| Actor | Standing | Basis |
|---|---|---|
| Owner | Sole principal. Approves with Touch ID at the Mac. | HA-09, PD-05 |
| Agent (honest or tricked) | Untrusted. Runs as the owner's uid. Gets exactly what the guard levels allow. | D-14, AG-03, AG-04 |
| Other owner-account programs (malware, scripts) | Same standing as an agent: anything an agent can do, they can do. | PD-03, SEC-06, E-5 |
| Other local macOS accounts | Refused at every listener. | T-005, TB-10 |
| Root or the owner's admin password | Out of scope, stated. | E-5, T-023, SEC-01 |
| Upstream hosts, websites, SSH servers | Untrusted. | TB-01 |
| Courier | The least trusted Kexat component that ever holds a secret value: trusted for nothing except having sent bytes to the host it was told; its replies are hostile input to the core. | PD-59, ADR 0050 |
| Browser extension and native messaging host | Untrusted: any owner process can start the genuine host or change the unpacked extension's files; the website name they report is claimed, not verified. | PD-65, PD-66, PD-75, T-046 |
| Release infrastructure | Trusted, single point of total compromise, controlled in SECURITY_ARCHITECTURE section 8. | T-072, SW-3 |

---

## 3. Components

Each component lists responsibility, account, launch mechanism, interfaces, state owned, what it trusts, failure behaviour, and the requirements that need it. Paths are relative to the install root `/Library/Application Support/Kexat/` unless absolute (section 11).

### 3.1 Core daemon `kexatd`

| Field | Content |
|---|---|
| Responsibility | The only enforcement point, written in Rust (PD-50, ADR 0044). Holds the vault master key (VMK) in memory after unlock; opens the database; runs the check order (section 4.4); mints approval statements and verifies their signatures; keeps grants, sessions, the popup queue and the cut-off; runs every check for `http_request` and hands each approved request to the courier as one job, then decodes and scrubs the courier's reply (3.14, 4.9; ADR 0050); has the courier perform the update check and verifies the manifest (3.11); serves the ssh-agent socket and signs; serves website login fill, signup and passkey requests of the native messaging host on its fill socket (3.6, 4.8; ADR 0052; passkey signing only once its algorithm ADR exists); serves the Seal (6.21); seals and unseals values; encrypts and decrypts backups with the `age` crate (ADR 0045); writes the log; builds and encrypts backups; detects rollback; detects owner logout; enforces version floors and trust-anchor integrity. Never shows UI, never prompts (C-6, R1 8.3). |
| Account | Core role account `_kexat` (namespaced per F3 RT-7), UID chosen in 450 to 499, hidden, no shell, home `/var/empty`, no password. |
| Launch | Legacy LaunchDaemon plist `/Library/LaunchDaemons/<id>.kexatd.plist` with `UserName` and `GroupName`, `KeepAlive` true, no `MachServices` (the core binds its own sockets, ADR 0044), `SpawnConstraint` pinning the signing identifier and, if the gate spikes of ADR 0043 and ADR 0044 and gate spike F3/S5 (its code directory hash case for launchd, ADR 0001 amendment of 2026-12-09) show it works without a Team ID, the code directory hash recorded at install; no Team ID (PD-47, F3 6 item 4), `AssociatedBundleIdentifiers` naming the app. Binary `bin/kexatd`, root:wheel 0755. |
| Interfaces | Unix sockets `run/owner.sock` and `run/agent.sock` (4.1, 4.2); Unix socket `run/ssh/agent.sock` (4.7); the fill socket of the native messaging host (4.1, 4.8; recommended `run/fill.sock`); day two `run/gateway.sock` (4.10); client of `helper/parse.sock` (4.3) and of the courier socket (3.14, 4.3.1). No outbound network connection of any kind, the update check included (PD-59, PD-71); no TLS or HTTP client is linked into the core (ADR 0050). |
| State owned | `data/` (core account, 0700): the `CURRENT` pointer and the generation directory it names (SQLCipher database and WAL, closed log segment files, `slot_d.bin`, `floor.hint`, `owner.hint`), `tmp/`, `state/` and the disk reserve file (section 5.3). In memory: VMK and subkeys, grants, sessions, popup queue, statement store, refusal buffers, helper pool, courier jobs in flight and their wait (3.14), the redacted operational event ring (section 10). On disk, a seal persists across a restart (PD-64); its form is open (recommended: a marker committed under the rules of 5.3, PRD OQ-65). |
| Trusts | The kernel's uid checks; the peer's audit token and the code-signature check against the pinned code identity (4.1); Secure Enclave signatures from the pinned approval key; its own compiled-in floor and protocol range. It does not trust: any client's claims, helper replies (parsed as hostile, F2 ruling), file names in backup folders, the app's reports except for availability, upstream responses. |
| Failure behaviour | Any exit is restarted by launchd and comes back `locked` (PD-04). There is no idle auto-lock (PD-52). All input handling follows the non-trapping rules (F2 RT-2): a malformed input yields a refusal, never a trap. If the database or log cannot be written, uses that release a value or a signature are refused (fail closed, INV-05). Owner logout drops the VMK (SA-D1), and so does a seal, which stays in force across a restart until the owner unseals with Touch ID (PD-64, 6.21). A courier crash, hang or malformed reply ends that job only (3.14, section 8). The core never refuses to start, with one exception (Proposed, ADR 0036 amendment of 2026-12-22: if its install identity fails a check, it exits before it creates a socket): a condition that makes the vault unusable (SQLCipher runtime guard failure, crash loop, failed migration, missing data) puts it in the `degraded` state, which stays up, answers every agent with `vault_locked`, never opens the database for agents, and shows the reason in the Kexat window (SA-D14, 7.1). The core never kills itself: a hung core is reported, not restarted automatically (REL-07, section 8). |
| Requirements | PD-04, PD-10, PD-23, PD-25, PD-26, PD-52, PD-59, PD-64, PD-71, FR-04 to FR-31, FR-40, FR-42 to FR-44, FR-52, FR-55, SEC-01 to SEC-12, SEC-20, DEP-11, AG-04, AG-10 |

**Logout detection (SA-D1, resolves F3 RT-1).** A non-root daemon cannot watch another user's audit session (XNU `audit_session.c`, F3 RT-1). The core therefore uses unprivileged facts:

1. **Owner session present** is true when a process exists whose uid is the enrolled owner uid and whose executable path is `/System/Library/CoreServices/loginwindow.app/Contents/MacOS/loginwindow`. Each GUI login session runs its own `loginwindow` as that user (VERIFIED (local): `ps` on this Mac shows `loginwindow` owned by the logged-in user). Fast user switching leaves the switched-out user's `loginwindow` running, so it is not a logout.
2. The core evaluates the predicate every 2 seconds and immediately on each `SCDynamicStore` console-user change notification (public API). Two consecutive false results lock the vault: the VMK and every subkey are wiped, grants and popups end, state becomes `locked`. This meets the 5-second bound of F1/SP-9.
3. The app's socket connection dropping never locks. It only suspends popups, unlock and backups (F3 4.2).
4. **Failure direction.** A spurious lock is denial of service that the owner clears with one Touch ID. A missed lock leaves the vault as it would be with the owner still logged in and the screen locked, which D-07 already accepts for Free. The design prefers neither but accepts both as bounded.
5. **Spoofing.** An owner process can make the predicate false only by ending the owner's real `loginwindow`, which logs the owner out (a real logout, so locking is correct). It can try to keep the predicate true after logout only by running a process at the system `loginwindow` path that survives logout, for example one created with `POSIX_SPAWN_START_SUSPENDED` (review SEC-08). To close that, the core **pins** the owner's session `loginwindow` at each unlock: the process at the system path, with the owner's uid, whose parent is launchd (pid 1) and whose start time precedes the app's connection for this unlock. The predicate is then "the pinned process (pid plus start time) still exists"; a second process at the same path never satisfies it. Whether `proc_pidpath` and the start time of another user's process are readable by a non-root daemon is UNVERIFIED (spike SA/S-1, which now includes the suspended-spawn case and the pinned-process rule).
6. **Pre-approved fallback, accepted 2026-12-07 (PD-35 e)** (F3 RT-1 asked that it be named now): if SA/S-1 fails, add a minimal root LaunchDaemon, `<id>.sessiond`, that opens the audit session device with all-sessions set, accepts no input from any user process, and reports only "audit session N of uid U ended" to the core over a fourth core socket `run/session.sock` whose peer check pins that binary (4.1). Its input surface is the kernel only. If the watcher also fails, the question returns to PRD section 21 (PD-35 e); the last resort, lock on app disconnect, lets any agent stop Free at will and needs a new decision through PRD section 21 (F3 4.2).

### 3.2 Parser helper `kexat-parse` and its role account

| Field | Content |
|---|---|
| Responsibility | Runs every hand-written parser of agent- or upstream-supplied structured data (F2 ruling as scoped by DP-1, ADR 0004): request fields that need parsing (URLs, header names and values, method tokens), ssh-agent messages and userauth sign data, the Bitwarden export (whole import job, including KDF and decryption), backup file names, the decrypted restore archive, the update manifest, the site's password rules passed with a signup (ADR 0004 amendment of 2026-12-11), and on the S-6 fallback path upstream HTTP/1.1 response framing (whether that job survives under ADR 0050 is open). Extension messages are decoded by the native messaging host, never by the helper or the core (ADR 0004 amendment of 2026-12-11). DP-1 let the core use Apple system code for TLS, HTTP framing and XPC typed decoding; under ADR 0044 there is no XPC, and under ADR 0050 the core runs no TLS or HTTP stack at all, so TLS and HTTP parsing happen in the courier (3.14). The socket frame format, and whether its decoder runs in the core or the helper, are decided at M0 under this parsing scope; for 0.1 the decoder runs in the core (ADR 0059 item 12) and ADR 0060 (Proposed) sets the format. The core may run non-trapping byte-substring scrubbing; bugs in a system or library parser the core uses are an accepted residual patched by updates. Returns flat, length-prefixed structured results. Holds no vault key and opens no file, except `.accounts` and the folders on its path, once, before sandbox entry, for the core account's UID (Proposed, ADR 0036 amendment of 2026-12-22). Written in Rust (ADR 0044). |
| Account | Helper role account `_kexat-parse`, UID in 450 to 499, owns no files, no home, no shell (F2 RT-5: uid separation is the default, sandbox on top). |
| Launch (SA-D2) | LaunchDaemon `/Library/LaunchDaemons/<id>.parse.plist`, `UserName` set to the helper account, `Sockets` with one Unix stream socket at `helper/parse.sock` (`SockPathOwner` = core account uid, `SockPathMode` = 384, that is 0600), and `inetdCompatibility` with `Wait` false so launchd accepts each connection and starts one fresh helper process with the connection on its standard descriptors (`man launchd.plist`, VERIFIED (local)). The directory `helper/` is root:wheel 0755. Only the core account (and root) can connect. Binary `bin/kexat-parse`, covered by its own `SpawnConstraint`. |
| Why this launch shape | A non-root core cannot `posix_spawn` under another uid (F2 RT-5). A launchd job is the only supported way to get a different uid without root code. Socket activation with one process per connection gives the "one job per process" property without a resident server. The man page says `inetdCompatibility` "should be avoided" for new projects (VERIFIED (local)). Fallback, decided now: the same socket with `Wait` true, and `kexat-parse --accept` accepts each connection and `posix_spawn`s a fresh copy of itself per connection, passing the connected descriptor; the child enters the sandbox before reading. Both shapes are tested in SA/S-2. |
| Mutual authentication | The helper knows its peer is the core because only the core account can open the socket node (mode 0600, owner core account) and the helper checks `getpeereid` uid equals the core account uid recorded at install. The core knows the helper is genuine because launchd starts only the root-owned, `SpawnConstraint`-pinned binary at that path; the core additionally checks `getpeereid` returns the helper account uid, and does so before it sends any byte on the connection (a squatted socket never receives a job). Neither side trusts the other's bytes beyond that: the core treats every reply as hostile. |
| Sandbox | After start and before reading input: enter the sandbox (App Sandbox entitlement with no network, file or IPC entitlements; or `sandbox_init` pure computation, deprecated per F2 RT-5, whichever F2/S-3 proves), set `RLIMIT_NOFILE`, `RLIMIT_FSIZE`, `RLIMIT_NPROC` and `RLIMIT_CORE` to zero, then read. If SA/S-2 and F2/S-3 show the sandbox cannot deny network access, the postinstall adds a packet-filter rule that blocks all network traffic for the helper account's uid; import decryption stays in the helper in every case (DP-9, ADR 0004; FND-02). The sandbox call is one of the FFI sites of the reviewed platform crate (3.13). |
| Job granularity (SA-D9) | One process per stream: an SSH client connection, an import, a gateway connection (day two), a response stream (fallback). One process per agent session for request-field parsing, ended with the session or after 5 minutes idle. No process ever serves two sessions. |
| Concurrency caps | Vault-wide 32 helper processes, 8 per session. Of the 32, 8 are reserved for `fields` jobs, which stream jobs cannot take, so idle SSH streams cannot block `http_request` (REL-10). Beyond the cap a request waits up to 2 seconds for a slot, then gets `vault_busy` (4.12). The core never spawns beyond the cap (F2 RT-7). The stream helper of an SSH connection is released after 60 seconds without a message and respawned on the next one; the connection's bind state lives in the core. Per owner uid the core accepts at most 64 ssh-agent connections and 32 connections per core socket; beyond that new connections are closed at accept. An SSH connection refused for helper capacity raises a Kexat window notice "SSH busy" so the owner can tell it from a key problem. The core plist sets `SoftResourceLimits` and `HardResourceLimits` `NumberOfFiles` to 4096. Sustained spawn rate (20 a second for 60 seconds, a 100-connection burst) is added to SA/S-2. |
| Interfaces | Helper pipe protocol (4.3). |
| State owned | None. |
| Trusts | Nothing. It parses and reports. |
| Failure behaviour | A crash, hang (per-job timeout: 2 s for request fields, 30 s per SSH message, 10 min for import) or malformed reply ends that job only. The core refuses the request (`invalid_request` or `ssh` failure) and logs it. Kexat never locks because of a helper (F4 RT-12). |
| Requirements | PD-04 (an agent-triggered parser crash must not lock the vault), SEC-01, AG-04, FR-22, FR-23, FR-34, T-007 |

0.1 (ADR 0059): the parser helper and its role account are not in the 0.1 release; agent requests use one strict format read by the core's one decoder with a size cap, a depth cap and a typed error, the core holds no hand-written parser of structured data from agents or upstreams, the courier handles web data, and the design above stays unbuilt for later (PRD OQ-124). The 0.1 core does also parse two inputs, each only after its check, as stated residuals and not as parsers of agent bytes (PRD OQ-131). Backup archive: age to a public recipient does not authenticate its sender, and in 0.1 backups sit in a folder the owner account can write, so they are hostile bytes. The core holds a capped, fuzzed ustar framing reader that reads only the framing up to the `.hmac` member of each file (`manifest.hmac`, `segment.hmac`, `delta.hmac`), verifies it under K_auth (ADR 0015), and only then parses anything else; its decoder of `manifest.json`, `segment.json` and `delta.json` joins the F2/S-1 fuzz gate. The age header parse and decryption and the framing read before that check are the unauthenticated residual (PRD OQ-53). Update manifest: parsed only after its signature check (ADR 0049).

### 3.3 Owner app `Kexat.app`

| Field | Content |
|---|---|
| Responsibility | Everything that needs the owner's login session, in a small Swift app (PD-50, ADR 0044): Touch ID and the two Secure Enclave keys (approval key, unlock key), unlock, popups rendered only from core-minted statement bytes, the Kexat window (list, log, settings, owner actions, view and copy), setup and restore screens, backup courier for files in the owner's home (copy 1, copy 2, restore reads, Bitwarden export read; unrelated to the network courier of 3.14), informational update notices. It also carries the **Seal** as a menu bar item, the only place the Seal is reached (PD-64, ADR 0048; 6.21); in the Kexat window, the **list of records agents created**, shown apart from the owner's own records, with unconfirmed ones never mixed in (PD-73, ADR 0051); the plain warning on Free for website logins and passkeys (PD-65 (c)); and, when the owner turns on the setting "accounts created by agents start as Free", the fixed warning texts recommended in ADR 0051 (PD-68, PD-72). Holds no security state in owner-writable files (R2 8.2 C4). |
| Account | Owner uid, in the owner's Aqua session. |
| Launch | Root-owned global LaunchAgent `/Library/LaunchAgents/<id>.app.plist`, `LimitLoadToSessionType` Aqua, `KeepAlive` with `SuccessfulExit` false. If its uid is not the enrolled owner (the core refuses its connection by `owner.hint`, or, before setup, another account already enrolled) it exits 0 and is not restarted (F3 RT-10). Bundle at `Kexat.app` inside the root-owned install root, not in `/Applications` (SA-D6, F3 RT-8): the admin group can rename entries in `/Applications`, and a root-owned LaunchAgent would launch whatever sits at that path. It runs as a menu bar app. |
| Interfaces | Client of `run/owner.sock`. Before it sends any byte it checks with `getpeereid` that the socket's peer is the core account uid recorded at install; only the core account can create a node in `run/`, so a same-user look-alike server is never reached (ADR 0044). It holds the connection open, and the core pushes popups, unlock, backup blobs and update notices on it; file descriptors pass over the socket as `SCM_RIGHTS` ancillary data (4.2). On disconnect (for example a core restart) the app reconnects with exponential backoff capped at 5 seconds and re-sends `hello`; it shows the unlock prompt after a reconnect only if the owner is in the Kexat window or a login has just happened, never as an unprompted Touch ID sheet (REL-07). |
| Key operations seam (SA-D17) | All Secure Enclave and LocalAuthentication calls go through one small `DeviceKeys` protocol: create the two keys, return public keys, decrypt `outer`, sign statement bytes, report biometry state and the domain-state hash, delete keys. The release app links only the Secure Enclave implementation. A software implementation exists only in a separately named test bundle under the test identity (3.13); it is never compiled into a release target (OPE-04). |
| State owned | The two Secure Enclave keys in the data protection keychain, key confinement without a Team ID access group, decided by spike F1/SP-14 (PD-47; the earlier versioned group `<TEAMID>.<id>.k<N>` is void, F1 RT-1). Nothing else that matters: preferences are cosmetic. |
| Trusts | The core's identity (checked on connect). Statement bytes from the core. Nothing on disk in the owner account. |
| Failure behaviour | Killed or crashed: launchd relaunches it; the core logs the disappearance and shows it in the Kexat window (F1 RT-10). While it is down no popup can show (open popups end as `no_answer`), no unlock and no backup can happen; Free keeps working. |
| Hardening | Hardened runtime, no `get-task-allow`, no DYLD or library-validation exceptions, no actions from launch arguments, URL schemes, Apple Events or Services (R1 8.3 items 5 and 6). The Touch ID sheet is the only "yes": no separate click button (F1 RT-11). Views that show a revealed value, the recovery key or the import passphrase are marked not accessible to assistive technology and request exclusion from window sharing; whether ScreenCaptureKit honours `NSWindow.sharingType` on macOS 15 and later is UNVERIFIED, so no claim is made either way (review SEC-02 item 2). |
| Popup timing (T-020) | A newly shown popup starts its Touch ID evaluation only after a non-activation delay of 1.5 seconds (starting value), so a popup that appears just before the one the owner expects cannot catch a touch meant for another. The popup shows "N more waiting" from the queue length the core sends with `show`. |
| Requirements | PD-05, PD-06, PD-13, PD-14, PD-16, PD-18, PD-20, PD-23, PD-64, PD-65, PD-72, PD-73, FR-11, FR-12, FR-19, FR-33 to FR-36, FR-41, FR-42, FR-46, FR-55, FR-56, HA-01 to HA-13, SEC-20 |

0.1 (ADR 0059): the 0.1 release has no Swift app and no localhost web app; the owner uses the `kexat` command in a terminal, and Touch ID, the Secure Enclave keys and the popups return with the app in 0.2 (PRD OQ-125).

### 3.4 Global LaunchAgent for the app

| Field | Content |
|---|---|
| Responsibility | Start the app in every Aqua session and restart it if killed. |
| Account | Plist root:wheel 0644; the job runs as the logged-in user. |
| Launch | Loaded by launchd in each GUI session from `/Library/LaunchAgents/<id>.app.plist`. |
| Interfaces | None beyond launchd. |
| State owned | None. |
| Trusts | That the bundle path is root-owned (it is, SA-D6). |
| Failure behaviour | Whether the owner can `launchctl bootout` or disable it without admin rights is UNVERIFIED (F3/S13). If disabled, the app does not run: denial of service of Ask, unlock and backups only. The core shows "app not running" on next contact and the Kexat window explains. |
| Requirements | PD-04 (unlock after login), PD-07 (popups need a running app), PD-18 (backups need the backup courier), PD-64 (the Seal is on the app's menu bar item) |

0.1 (ADR 0059 items 13 and 21): there is no app and no app LaunchAgent. The only LaunchAgent is the one that runs `bin/kexat` as the backup copier (5.4, 11).

### 3.5 `kexat` binary: MCP shim and CLI

| Field | Content |
|---|---|
| Responsibility | One signed binary, written in Rust (ADR 0044), two modes. `kexat mcp` is the MCP stdio server (hand-written, both protocol eras, tools-only, F2 6.1, F4 6.4). Every other subcommand is the CLI (F4 6.10, 4.6). Converts MCP JSON or CLI arguments into the common envelope and sends it over the agent socket `run/agent.sock`. Holds no secrets, except a value handed over by `kexat run --env` or `--stdin` in flight. Never writes to a caller-chosen path, never extracts archives, never updates anything (R1 8.3 item 5). |
| Account | Owner uid. Child of the agent (MCP) or of a shell (CLI). |
| Launch | Registered by absolute path `bin/kexat` in each MCP client during setup (D-16); never through `npx` or a script. |
| Interfaces | Client of `run/agent.sock` (checks with `getpeereid` that the peer is the core account uid before sending, 4.1). MCP JSON-RPC on stdio. CLI on argv, stdin, stdout and exit codes. |
| State owned | None. MCP sessions are stateless; the shim registers its session with the core on start, and registers a new one after each reconnect to a restarted core (Failure behaviour). |
| Trusts | Nothing. The core does not trust it either: it is "a Kexat binary", not "an honest agent" (R1 S6). |
| Failure behaviour | Exit ends nothing in the core; a restarted shim under the same root rejoins the session (F4 6.6.2). A core restart or update is different: it ends every session and every grant (PD-04). The shim then reconnects with exponential backoff capped at 5 seconds, checks again with `getpeereid` that the peer is the core account (4.1), re-sends its hello (the first message, with `proto`) and registers a new session; it never carries a grant across, so an Ask secret needs a new approval. Until the new session is registered its calls return `vault_unavailable` (4.12; ADR 0007 amendment of 2026-12-11, Proposed). If refused as `client_outdated` it exits with a message telling the user to restart the agent session (4.1). If the core does not answer within the per-call deadline (4.1), or the socket connection fails, the shim itself returns `vault_unavailable` (4.12) instead of hanging or passing a raw socket error to the agent (REL-07). |
| Requirements | AG-01, AG-02, AG-11, AG-13, INT-01, FR-22, FR-24, FR-25, FR-44, NFR-01 |

0.1 (ADR 0059 items 12, 13, 19 and 21): `kexat` also parses import files and `otpauth` URIs, runs the root steps (4.6) and runs as the backup copier. It holds a secret value for one call only, in the secret buffer type. After a core restart the shim registers a new session as above; there is no grant to lose and no owner unlock to wait for.

### 3.6 Native messaging host (the browser bridge, ADR 0052)

In the first release, built last, after the SSH signing work and the courier (PD-63, ADR 0052). It replaces the Swift `vault-nmhost` of the XPC design, which is not shipped (ADR 0002 amendment of 2026-12-11); its channel to the core is a core socket under ADR 0044, never XPC.

| Field | Content |
|---|---|
| Responsibility | Relay between the Kexat Chrome extension (Chrome native messaging framing, 4-byte length prefix) and the core's fill socket. It relays only: it decides nothing, never starts a password fill on its own, and holds a value only for one fill or one signature. It reads the extension's messages, which are page-influenced input, through one decoder with a size cap, a depth cap and a typed error that joins the fuzz gate (`F2/S-1`), and sends the core only flat capped frames (4.3), which the core treats as hostile like helper replies; whether that decoder is hand-written or a JSON crate admitted by its own ADR is open with the fill work (ADR 0004 amendment of 2026-12-11, ADR 0052 (h)). Recommended: a small Rust binary, name set with the fill work. |
| Account | Owner uid (started by Chrome). |
| Launch | Started by Chrome through a native messaging manifest that names the Kexat extension id in `allowed_origins`, which cannot contain wildcards (ADR 0052 (a)). The installer package installs the host binary and its manifest, both root-owned, in the system-wide location `/Library/Google/Chrome/NativeMessagingHosts/` (PD-78 (a)); Kexat writes no user-level manifest. Chrome also reads a user-level manifest under `~/Library/Application Support/Google/Chrome/NativeMessagingHosts/`, which any owner process can write; which one Chrome prefers when both exist is UNVERIFIED until SA/S-11 (PD-78 (a)). |
| Interfaces | Native messaging on stdio with Chrome; client of the core's fill socket (4.1; recommended a dedicated socket such as `run/fill.sock`, never `run/owner.sock`, `run/agent.sock` or `run/ssh/agent.sock`). Before it sends any byte it checks with `getpeereid` that the socket's peer is the core account uid recorded at install (4.1). |
| Admission | The core admits it as it admits every peer (4.1): owner uid, then the audit token and the code identity pinned without a Team ID, pending F1/SP-16 (ADR 0007 and ADR 0044 amendments of 2026-12-11). Added guard (PD-78 (b)): the bridge admits only a caller whose parent process is the genuine Chrome, checked against Chrome's own code signature through the one reviewed unsafe crate. No claim is made for it: it stops a host started directly from a shell; it does not stop a program that starts its own Chrome or drives one, and whether it can be read and checked reliably is UNVERIFIED until SA/S-11 (ADR 0040 already called a parent check reported and racy). |
| State owned | None. |
| Trusts | Nothing. The core does not trust it either: admission proves that the genuine host binary connected, not that a genuine browser started it; any owner process can start the genuine host with a chosen first argument (T-046, F4 RT-2). Stated limit (PD-75): any program of the owner account can obtain a Free website login through the bridge, an Ask website login while any session's approval for it is live until a pin is shown to hold, and a passkey signature for a site of its choosing on the same terms (PD-66, PD-80). |
| Failure behaviour | Exit breaks fill until Chrome reconnects; the agent gets `browser_not_connected`. A malformed or over-cap message ends that message with a typed error; a crash ends that connection only. Kexat never locks because of the host. |
| Requirements | FR-20, FR-21, FR-26, FR-58, INT-02, PD-63, PD-65, PD-66, PD-75, PD-78, PD-80, AC-69 |

### 3.7 Browser extension (Chrome, ADR 0052)

In the first release, built last (PD-63). Chrome first; other browsers, a Chrome Web Store listing, password change by agents and authenticator code (TOTP) fill are later, on demand (PD-65 (a), PD-70).

| Field | Content |
|---|---|
| Responsibility | Locate the target tab, fill fields in the isolated world, re-check the origin immediately before writing, and report results; for passkeys, wrap `navigator.credentials.create` and `navigator.credentials.get` in the page so the vault can sign, and hand any request Kexat holds nothing for, and conditional requests, to the browser's own flow (PD-66, ADR 0052 (c)). Kexat does not submit the login form (PD-84; submit after fill is open, PRD OQ-85). Stores nothing secret. Plain JavaScript, no npm, no bundler (DP-11, AGENTS.md section 3 rule 5). The manifest asks for the smallest permission set that fill and passkeys need, stated before build and checked by SA/S-11 (ADR 0052 (b); recommended: native messaging and content-script access to `https` pages only, with no cookie, debugger, request-interception, history or download permission). |
| Account | Runs in the Chrome profile where the owner loaded it; recommended: a profile used only by the agent, never the owner's personal profile (F4 RT-9). This is owner guidance, not enforced, and a Free login reaches any profile where the extension is loaded. |
| Launch | Loaded unpacked from the source tree through "Load unpacked" in `chrome://extensions` with Developer mode on; no fee and no store listing (PD-65 (b)). Owners who use website login do this by hand at setup (ADR 0039 amendment of 2026-12-11; 6.2 step 11). It is not in the package (ADR 0002 amendment of 2026-12-11). Stated limit (PD-65 (b), ADR 0052): its files sit where programs of the owner account can change them, which for a program with only a shell is an escalation to browser control at the next reload. Whether "Load unpacked" stays available in branded Chrome builds, whether the extension persists across restarts, and how its id is derived and whether another extension can claim it are UNVERIFIED until SA/S-11. |
| Interfaces | One `connectNative` port per profile to the host (3.6); messages in 4.8. |
| State owned | None that matters. |
| Trusts | The browser's `sender` origin for frames it serves. The core does not trust the extension: its `hello` is unauthenticated, its messages are page-influenced input, and the website name or relying party it reports is shown as claimed, not verified (PD-65 (c), PD-66). |
| Failure behaviour | Service worker suspension or a closed port returns `browser_not_connected` to the agent. |
| Requirements | FR-20, FR-21, FR-26, FR-58, INT-02, PD-63, PD-65, PD-66, PD-67, AC-20, AC-21, AC-22, AC-46 |

### 3.8 ssh-agent socket

| Field | Content |
|---|---|
| Responsibility | Serve the ssh-agent protocol (RFC 9987) with bind-required signing, served by the core itself (F3 2.6, F4 6.7). There is no owner-side SSH bridge (F2 RT-7, F3 RT-6). |
| Account | Socket created by the core (core account) in `run/ssh/` (core account 0755). |
| Launch | Bound by the core at start; it exists while the core runs, also while locked (binds are processed the same way locked or not, F4 6.7.2 rule 3). |
| Interfaces | `run/ssh/agent.sock` (one name for all documents; F3 RT-6). Socket node mode 0600 owned by the core account plus an ACL granting connect to the enrolled owner uid only (F3 RT-10), so other local accounts fail at connect, and `getpeereid` uid must equal the owner uid at accept. At start the ACL uses `owner.hint`; after unlock it is re-checked against the anchor (4.1). |
| State owned | Per connection: bind state, sign count, helper job. |
| Trusts | Nothing from the client; the bind signature is verified by the core. |
| Failure behaviour | Any rule failure answers `SSH_AGENT_FAILURE` and records the reason for `kexat why`. A helper failure fails that connection only. |
| Requirements | FR-23, INT-06, PD-25, SEC-02, SEC-03, AC-18 |

### 3.9 HTTP gateway (day two)

| Field | Content |
|---|---|
| Responsibility | Data-plane blind HTTP for SDKs that take a base URL, sharing the checks and the courier path of `http_request` (F4 6.5; ADR 0021 amendment of 2026-12-11: when it is designed, it sends through the courier). Not shipped on day one (F4 ruling); day two and design only. |
| Account | Served by the core. |
| Launch | Bound by the core when the feature ships. |
| Interfaces | Unix socket `run/gateway.sock` only, same node ACL and `getpeereid` rule as SSH, plus a per-session `vgw_` token. No loopback TCP listener on any day (F3 ruling, F4 RT-10); TCP is a revisit item only. Request heads parsed in a per-connection helper; bodies pass through the core to the courier, and responses come back through the core's decoder and scrubber (4.3.1). |
| State owned | Per-session tokens in memory. |
| Trusts | Nothing from the client. |
| Failure behaviour | As `http_request`. |
| Requirements | FR-22, INT-04, INT-05 (SDK coverage beyond the MCP tool and CLI) |

### 3.10 age encryption in the core

| Field | Content |
|---|---|
| Responsibility | Encrypt each backup snapshot, change delta and closed log segment to the vault's single `mlkem768x25519` recipient; decrypt at setup verification and restore (F5 ruling, as amended by ADR 0045). |
| Implementation | The Rust `age` crate, linked into the core (ADR 0045); there is no child process. The crate's source names the `mlkem768x25519` stanza in its post-quantum recipient types (VERIFIED from source, 2026-12-09, ADR 0045); interoperability with the Go reference binary is UNVERIFIED until the cross-check test passes. The pinned Go reference binary, built from pinned upstream source with vendored modules, is a test-only dependency: tests decrypt every file the crate writes with the reference binary, and the reverse (ADR 0045). It is not installed. |
| Account | Core account, inside `kexatd`. |
| Interfaces | 4.11. |
| State owned | None. |
| Trusts | Nothing. The core checks the result: after encryption it parses the age text header and requires exactly one stanza of type `mlkem768x25519` (F5 RT-9); after decryption it verifies the manifest HMAC before parsing anything else. |
| Why in the core (SA-D7 superseded) | ADR 0045 replaces the child process with the crate, which removes the spawn, the code-identity check of a second installed binary and the descriptor-passing question of F5/SP-6. Decryption of agent-writable files happens only at setup verification (the database holds only a canary) and at owner-started restore (before or instead of the live database). Stated residual: the crate's header and stream decoding now runs in the process that holds the VMK, where a panic is a lock (PD-04). The decrypted archive is still parsed only in the helper's `restore` job (4.3), the crate's decoding joins the fuzz gate (F2/S-1), and the internal review of ADR 0042 covers it. |
| Failure behaviour | An error or a header check failure: the backup is not written and the Kexat window warns; restore fails with a reason. |
| Requirements | PD-18, PD-19, PD-20, FR-35 to FR-38, FR-39, SEC-13 |

### 3.11 Installer and update path

| Field | Content |
|---|---|
| Responsibility | Install and replace every Kexat binary as one release train (F3 option A, C-6). Announce updates without installing them. |
| Install | One unsigned, not notarized `.pkg` holding ad hoc signed binaries (ADR 0043) with a published SHA-256 checksum, which the owner downloads in a browser no agent drives and opens once through System Settings, Privacy and Security, Open Anyway (PD-24, PD-47, C-6). The macOS Installer asks once for administrator credentials. Preinstall (root): `launchctl bootout` of every Kexat LaunchDaemon (core, helper, courier) and the owner's LaunchAgent, so no old process runs while the payload replaces its binary (OPE-06). Postinstall (root): creates or validates each role account (core, helper and courier, 3.14) per the marker table below (F3 RT-7); re-chowns `data/` and `run/` to the current core account on every install (covers Migration Assistant copies), following no link, entering no other file system and changing only folders and regular files with one link (Proposed, ADR 0036 amendment of 2026-12-22); lays down directories and plists; once the website work ships, installs the native messaging host and its Chrome manifest root-owned in the system-wide location (3.6, PD-78 (a)); `launchctl bootstrap` for every Kexat LaunchDaemon; starts the LaunchAgent for the console user if that user is the enrolled owner (from `owner.hint`) or, before setup, for the console user; with no console user (an SSH or MDM install) it starts nothing and the agent starts at the next login. Never raises any other admin prompt (F3 RT-4). The postinstall is ordered and idempotent: re-running it after a failure at any step converges on the same end state, and a failed install is repaired by installing again (fault-injection case in SA/S-8). Proposed, ADR 0036 amendment of 2026-12-22: the postinstall first runs the file and folder checks of the core and starts no daemon until they pass and `.accounts` holds every role of the release; when `.accounts` is missing, malformed or fails a file check while a role account exists, or is valid but lacks a role whose account exists, installing again is not enough and an administrator deletes those accounts first. |
| Role-account marker table | Marker `.accounts` records, per role account, its name (Proposed, ADR 0036 amendment of 2026-12-22), `GeneratedUID` and UID. UIDs are chosen as the first free value in 450 to 499 and recorded. Marker absent, account absent: create the account, write the marker (Proposed, ADR 0036 amendment of 2026-12-22: write the line first, then create the account with the UID and `GeneratedUID` of that line). Marker absent, account present: fail with "an account named `_kexat` exists that this product did not create" (manual clash). Marker malformed, or failing its owner, mode, link or access control check: treated as absent, never repaired in place (Proposed, ADR 0036 amendment of 2026-12-22). Marker valid but without a line for a role of this release (an earlier release, or an interrupted install): keep the recorded accounts and handle that role alone as marker absent. Each role's line is written, by replacing the whole file in one rename, before its account is created (both Proposed, same amendment). Marker present, account absent (no account has the recorded name or the recorded `GeneratedUID`; Proposed, same amendment; typical after an erase-install that kept `/Library` or a partial copy): create the account with the recorded UID if free, else the first free UID, rewrite the marker, and re-chown `data/` (Proposed, same amendment: when the UID changes, the line is rewritten first and the account created after it; every re-chown of `data/` and `run/` follows no link, enters no other file system and changes only folders and regular files with one link). Marker present, account present, name, `GeneratedUID` and UID all match (name and UID Proposed, same amendment): keep. Marker present, account present, mismatch: fail with a clear message (F3 RT-7). |
| Uninstall | `bin/kexat-uninstall`, root:wheel 0755, shipped in the `.pkg`, run by the owner with `sudo` in Terminal (one admin prompt). Two modes, no other arguments, no path arguments (flow 6.19, SA-D15). |
| Update notices | No Sparkle (DP-3, ADR 0041, superseding ADR 0025). The core has the courier fetch a small manifest from one fixed HTTPS URL compiled into the core, at start and then about once a day, as a job that carries no secret (PD-71, ADR 0041 amendment of 2026-12-11; 3.14, 6.23): no cookies, no cache, no redirect followed (a 3xx is a failed fetch), a response cap of a few KiB, a per-request deadline, and the courier's dial rules (system trust with the host name validated, the private-address check and the dial-time pin); the request carries no vault data (AC-38). Recommended: the URL is named in the job, so the courier holds no destination of its own. The core opens no outbound connection for it and links no TLS or HTTP client. The courier returns the raw bytes and never interprets them. The response is a fixed-length Ed25519 signature followed by the manifest bytes; the core splits it at the fixed offset and verifies the signature with `ed25519-dalek` `verify_strict` (ADR 0045) against the public key compiled into the core, over the raw bytes, before anything parses them. Verified bytes go to the helper's `manifest` job (4.3); the core re-checks the fields by comparison and pushes `notice{kind: update_available}` to the app (4.2). The app shows no URL from the manifest and opens a download page compiled into the app (F3 RT-5). Each notice names the expected file name, size and SHA-256 checksum (a `file_sha256` manifest field, ADR 0041 amendment) and tells the owner to check the downloaded file against the checksum before opening it; there is no Team ID to check (PD-47, F3 RT-4). That hand check reads a file in a folder the owner's account can write, so a same-user process can swap the file after a correct check and before the Installer opens it (TM T-107). Proposed (ADR 0049, Proposed; unproven until F3/S15 passes): the app sends the bytes of the file the owner picks to the core over the owner socket, capped at the manifest size; the core hashes its own copy, in a directory the owner account cannot write, against `file_sha256`, never parses it, and only on a match does the app open the Installer on that copy; the hand check stays as a second check. Until then the hand check is the only check in force. The Kexat window warns when the newest valid manifest is older than 45 days, and the core never accepts a manifest whose build or issue time is older than the last one accepted (F3 RT-9), nor, with the ADR 0041 amendment of 2026-12-23 (Proposed, PRD PD-121), one whose build number or issue time runs more than a fixed bound ahead of the running build's own compiled-in build number and build time (not of the last one accepted), whose values are set before the first release that compiles in the key; such a refusal shows the owner a fixed text that the update check cannot be relied on and to look at the releases page by hand. |
| Former fallback (SA-D8) | Superseded: the signed manifest above, fetched through the courier, is now the only update-notice path (DP-3, PD-71). Spike F3/S6 is retired. A compromised courier can withhold or alter the manifest: an altered one fails the signature check and is discarded, and a withheld one meets the 45-day stale-manifest warning (ADR 0041 amendment of 2026-12-11). |
| Floors | Section 4.1 and 6.17. |
| Requirements | PD-24, PD-26, PD-71, PD-78, DEP-10, DEP-11, AC-38, AC-55, AC-56, AC-69, C-6 |

0.1 (ADR 0059 items 2, 12, 19 and 23): the install checks FileVault and refuses when it is off. The core itself parses the update manifest, after its signature check, and there is no helper. There is no app, so the `notice` push and the Kexat window do not exist; no record sets how 0.1 shows an update notice or the 45-day warning to the owner (PRD OQ-149). The owner installs an update through `kexat update <file>` (4.6).

### 3.12 What each component is needed for (summary)

| Component | Exists because |
|---|---|
| Core daemon | PD-26 (separate account), AG-04 (vault enforces), PD-23 (core checks signatures) |
| Parser helper and its account | F2 ruling; PD-04 makes any core trap a vault-wide lock, so agent bytes must not be parsed in the core |
| Owner app | Touch ID and the data protection keychain exist only in the login session (TN3137, R2 F9); PD-18 cloud folders are per-user |
| Global LaunchAgent | PD-04 unlock after every login; PD-07 popups; F1 RT-10 relaunch |
| `kexat` shim and CLI | AG-01, D-08, D-16 |
| Native messaging host | PD-63, PD-66, FR-20, FR-21, INT-02 (a browser cannot talk to a core socket directly; ADR 0052) |
| Extension | PD-63, PD-65, PD-66, PD-67, FR-20, FR-21, FR-26 (ADR 0052) |
| Courier and its account | PD-59, PD-71 (the core never contacts an outside server, so a separate process sends agent web requests and performs the update check); PD-69 (one fresh process per request); ADR 0050 |
| ssh-agent socket | FR-23, PD-25 (the SSH protocol requires a Unix socket) |
| Gateway (day two) | FR-22 coverage for SDKs that need a base URL |
| age encryption | PD-18, PD-19, FR-37, F5 ruling (standard format, no custom crypto), ADR 0045 |
| Installer and update path | PD-24, PD-26, C-6, security fixes reach owners |
| Uninstall tool | OPE-01: the product must be removable without guessing at root-owned files |

### 3.13 Test seam and test identity (SA-D17, OPE-04, architecture side)

The core only ever verifies P-256 signatures from a pinned public key and opens an unlock layer sealed to a public key (4.2, 5.2). That makes the key holder replaceable without changing the core, so tests replace the key holder, never the core's rules.

1. **Seam, not flag.** The `DeviceKeys` protocol (3.3) has two implementations: Secure Enclave (release) and software keys (test bundle only). The core binary is byte-for-byte the same build in test and in production; only the enrolled public keys and the root-owned install state differ. Its prefix, role accounts and paths come from root-owned install state outside the binary, which carries names and no rule (Proposed, ADR 0036 amendment of 2026-12-22). No "test mode", "trust anything" or "skip Touch ID" path is compiled into any release binary, and the release build gate fails if the software implementation's symbols appear in a release artifact.
2. **Separate test identity.** A test install uses a different reverse-DNS prefix `<id>`, different role account names, a different install root, different plist names and socket paths, and is signed ad hoc; an Apple Development identity is used only on Macs that hold no production vault (SECURITY_ARCHITECTURE 8, F1 RT-5). An ad hoc test install can sit beside a production install on the same Mac without sharing a socket, keychain access group or data directory. The production peer requirement pins the production identifiers and the code identity recorded at install (4.1, F1/SP-16), so it is intended never to match a test build, and a test core never admits a production peer.
3. **Clock seam.** Expiry logic reads time through one clock interface backed by `mach_continuous_time` in release builds, so grant and popup expiry (AC-41, the one-hour rule) can be tested without waiting an hour in the pure-logic tier.

   0.1 (ADR 0059 M2): TOTP code generation (RFC 6238) needs wall time, so the clock interface has a named second method that reads the wall clock for that one use; the call takes no caller time or counter, and each code costs a bucket token. Expiry logic keeps `mach_continuous_time` and never uses the wall-clock method (PRD OQ-123).
4. **Three test tiers (PD-54, ADR 0036 amendment).** T1, in CI on Linux and macOS: the pure-logic Rust crates (policy, check order, statement encoding, key hierarchy, backup format, log chain, helper protocol, parsers) under `cargo test`, with known-answer tests for every cryptographic format, fuzzing with cargo-fuzz and a 24-hour zero-crash gate run overnight, and secret-leak scans; the cryptography set of ADR 0045 runs the same way on Linux, so no test-only cryptography substitute is needed. T2: a macOS virtual machine with the test identity (a local virtual machine while the repository is private, then free GitHub-hosted macOS runners once it is public; ADR 0042): installer, postinstall, uninstall, accounts, launchd, socket peer admission, ssh-agent against a local `sshd`, `http_request` through the courier against a local TLS server with a test CA, the update check through the courier, backup courier into a temporary folder, update, migration and version skew, and the Swift app's tests. T3: the owner's Mac with Touch ID and a person present, in a separate macOS user account used only for testing, with the test identity, ad hoc signing and a full Time Machine backup first (PD-46, ADR 0042), for Secure Enclave, `biometryCurrentSet`, sleep and logout, run per release candidate. Coverage floors are 95 percent for decision logic and 85 percent elsewhere, with a test-first list whose catch-all is "unsure means test-first" and no silent exceptions (PD-54). Stated gaps: there is no real power-cut test and no cross-hardware restore test; Migration Assistant and real second-Mac restore need a second Mac and are deferred to the roadmap. Whether virtual machines expose a Secure Enclave or Touch ID is UNVERIFIED and not relied on. The courier and the browser bridge join the test identity and the tiers after their spikes (ADR 0036 amendment of 2026-12-11; SA/S-10, SA/S-11), and Chrome joins the T3 matrix with the website work (ADR 0052). The testing strategy owns the per-criterion split; about a quarter of the acceptance criteria need T3.
5. **Repository shape (ADR 0044).** One Cargo workspace holds pure-logic crates with no platform dependency, so contributors and forks can build and run T1 on any Mac or Linux machine without an Apple Developer team (E-6, PD-47); the binaries `kexatd`, `kexat`, `kexat-parse`, the courier (3.14) and, with the website work, the native messaging host (3.6); and one reviewed platform crate that holds every `unsafe` and FFI site (sandbox entry, `mlock`, the audit-token read, the code-signature check, the logout predicate, the continuous clock). Every other crate uses `#![forbid(unsafe_code)]`; a second `unsafe` or FFI site needs an ADR. The Swift app is a small separate project that holds the popup UI, Touch ID and the `DeviceKeys` seam. Runtime crates come only from the allowlist of ADR 0044 and ADR 0045, each pinned, with cargo-deny and cargo-vet in CI and the proc macros and `build.rs` of every dependency audited. Platform code stays behind the narrow seams named in section 12.

### 3.14 Courier (ADR 0050)

The only part of Kexat that goes online (PD-59, PD-71). It is unrelated to the app's backup courier (3.3, conventions).

| Field | Content |
|---|---|
| Responsibility | Serves two kinds of job from the core, one job per process. (1) An approved `http_request` (4.9, 6.4): it receives the request as the agent wrote it after the core's checks (method from the allowlist; path and query after the helper's parse and the core's grammar check; the headers left after the drop list of 4.9.1; the body within its cap), the recorded host and port, the recorded header name and prefix, and the one secret value for that job, and nothing else (no handle, no other value, no vault key). It builds the request to the recorded host only, compares the job's host with the recorded host and refuses a mismatch (a second check; the core's comparison at 4.4 steps 5 and 6 stays the authority, so PD-10 holds), applies every guard of ADR 0020 (4.9.1 to 4.9.4), returns status, headers, body and the `scrubbed` flag to the core, and wipes the value. Any status code is returned as a result (PD-60). (2) The update check of ADR 0041, as a job that carries no secret: one request to the one fixed HTTPS address, raw bytes returned uninterpreted (3.11, 6.23). It cannot list, read or query the vault, and saving a record never goes through it: `create_secret`, the signup tool and owner actions use the intake path, which parses hostile input in the helper and has no network reach (PD-59). It does not judge whether a valid request is harmful: that is misuse, not theft (T-038, NG-01). |
| Account | Its own role account (a name such as `_kexat-courier`, recommended in ADR 0050), UID in 450 to 499, hidden, no home, no shell, owns no vault files and cannot read `data/` (uid separation first, sandbox on top, F2 RT-5). |
| Launch (PD-69, PD-85) | One fresh courier process per request, with no connection reuse. The core starts no courier itself (it cannot start a process under another uid without root code, F2 RT-5): it opens one job connection per job. If SA/S-10 shows that launchd does not delay it, the helper pattern of 3.2 is used: a LaunchDaemon with `UserName` set to the courier account, socket-activated so launchd starts one fresh process per connection, with the socket node owned by the core account with mode 0600 (plist and socket names set at M0). Whether launchd's `ThrottleInterval` (10 seconds by default, VERIFIED on manual copies, ADR 0050) or any other throttling applies to socket-activated per-connection instances on macOS 15 and later is UNVERIFIED until SA/S-10. The one named fallback of PD-69 and PD-85, a small resident starter that starts one fresh worker per job and holds no value, stays held back by ruling (PD-92, technical lead's ruling of 2026-12-12; ADR 0050 amendment of 2026-12-12): no starter shape is chosen and the fallback is not used; if SA/S-10 shows that per-request launch by launchd is too slow, the work stops and is raised to maintainers through PRD section 21. Its account and shape stay open (PRD OQ-94, ADR 0050): under the workers' uid a hostile worker can signal it and may attach to or replace it (UNVERIFIED; SA/S-10 item (1) in the chosen shape); a starter under another account that is not root cannot start workers under their uid (F2 RT-5); a resident root starter is a new privileged boundary that needs its own threat row and ADR. If maintainers later choose a shape, SA/S-10 tests it the same way, including attacks from a hostile worker. The `Wait` true shape that 3.2 names for the helper is not a courier option. |
| Mutual authentication | As for the helper (3.2): only the core account can open the socket node; the courier checks that `getpeereid` returns the core account uid recorded at install; the core checks that `getpeereid` returns the courier account uid before it sends any byte, so a squatted socket never receives a value, conditioned on SA/S-10 item (10). Under launchd socket activation, which peer credentials and audit token the core sees for the courier end (the courier's or launchd's) is UNVERIFIED; SA/S-10 item (10) records it, and if launchd's show, the fallback check of ADR 0050 applies (the socket node in a directory only the core and root can write, and a check of credentials the core reads from the kernel for the connection, never a value the peer reports about itself; which credential identifies a fresh courier is UNVERIFIED until SA/S-10). The courier has no channel to the core except the reply on its job's connection, and it is never admitted on `run/owner.sock`, `run/agent.sock`, `run/ssh/agent.sock` or the fill socket (ADR 0007 amendment of 2026-12-11). |
| Isolation | `RLIMIT_CORE` zero; hardened runtime; a sandbox that allows outbound network, the system services that name resolution and system trust evaluation need, and no other file or IPC reach beyond its own socket, except `.accounts` and the folders on its path, read once before sandbox entry for the core account's UID (Proposed, ADR 0036 amendment of 2026-12-22). Which services those are, and whether the macOS sandbox can express this for a Rust daemon, are UNVERIFIED; SA/S-10 records them. Recommended: the system resolver and system trust, not a resolver or trust store of its own (ADR 0050). "Network only to the job's host" is enforced by the courier's own code; no OS layer is claimed to enforce it per job, and the packet-filter rule of DP-9 is not relied on for it (ADR 0050). It holds the value only in the secret buffer type (not `Clone`, `mlock`, `zeroize` on drop) and links the one reviewed unsafe crate for `mlock` and sandbox entry (ADR 0044 amendment of 2026-12-11); it is a sink on the `F2/S-2` list. |
| Cap and wait (PD-69, PD-85) | A cap on couriers running at once, vault-wide with a per-session share, so one agent session cannot take every slot; within a session requests wait in order; a request that waits past the waiting limit gets a plain busy reply (4.12). The cap, the share and the waiting limit come from SA/S-10; no number is set here (FR-53, AC-68). The cap comes in addition to the egress caps of 8 per session and 32 vault-wide (4.9.1), never in place of them. Stated limit: an agent that opens several sessions (PD-03) gets a share for each and can still fill the vault-wide cap. Required (ADR 0050 (b), it only adds a guard): a request joins the wait only after every check of 4.4 has passed and its log entry is committed, so a busy reply reveals nothing the upstream reply would not, and the busy reply is logged. Recommended, not decided (ADR 0050): a waiting request counts toward the egress caps of 4.9.1. After a seal no waiting request is handed out (PD-64). Added guard (ADR 0050): at hand-off the core checks a waiting request again against current state (lock and seal, visibility, level, place, grant) and refuses it with the ordinary refusal if anything changed. One slot is kept for the update check outside every session's share (6.23); a starved check is logged. |
| Deadline and wipe (PD-69, PD-82) | 55-second total and 20-second idle deadline per job (4.9.1). A courier that runs past its deadline is ended. The core cannot rely on signalling it, since it runs under another uid (that this holds unchanged under the sandbox is UNVERIFIED). Recommended (ADR 0050): the courier enforces both deadlines itself, wiping the value and exiting; the core closes the job connection at the deadline and discards anything sent later; the launch mechanism's own limit backs both (UNVERIFIED). Decided (PD-82): a courier wipes its value and exits when its connection to the core ends, whatever the cause, a core crash included. SA/S-10 tests a courier that ignores its closed connection. |
| Interfaces | Courier job protocol (4.3.1); outbound HTTPS. |
| State owned | None on disk. In memory at most the value of the one job it serves, for at most the job's deadline. |
| Trusts | Nothing it receives from upstream. The core trusts it for nothing except having sent bytes to the host it was told, and decodes its reply as hostile with its own header removal and scrubbing (4.3.1, 4.9.4). |
| Failure behaviour | A crash, a hang past the deadline or a malformed reply ends that job only, and the log entry already committed states that the upstream outcome is unknown (4.9.1, section 8). Recommended: the agent gets `upstream_error` with a reason, as for a timeout today, and a courier start that launchd refuses or delays past the waiting limit gives the busy reply. Kexat never locks because of a courier. |
| Compromise bound (stated, UNVERIFIED until SA/S-10) | A compromised courier reaches the value of the job it serves and the network, and can re-encode an echoed value into a form neither scrubber recognises; it reaches no other value and no vault file; whether it can reach a concurrent courier under the same role account (signal, attach, read memory) is UNVERIFIED until SA/S-10 item (11). This replaces the residual "the HTTP stack parses upstream bytes in the process that holds the VMK" (SEC 13.1, T-007; ADR 0050). For the update check it can withhold or alter the manifest, which the signature check and the stale-manifest warning cover. |
| Requirements | PD-59, PD-60, PD-61, PD-64, PD-69, PD-71, PD-82, PD-85, FR-22, FR-52, FR-53, FR-54, INT-04, SEC-02, AC-15, AC-17, AC-38, AC-67, AC-68 |

---

## 4. Interfaces and protocols (contract level)

### 4.1 Core sockets and peer admission

| Socket | Peer class | Peer binary | Allowed operations |
|---|---|---|---|
| `run/owner.sock` | Owner | `Kexat.app` | Unlock, signature submission, owner actions (the Seal included, 6.21), view and copy, setup, restore, backup courier, update notices. The only socket that accepts a signature (ADR 0011 and its 2026-12-09 amendment; INV-03). |
| `run/agent.sock` | Agent | `bin/kexat` (shim and CLI) | Envelope operations in 4.5. Never a signature, never an owner action (INV-03). |
| Fill socket (ADR 0052; recommended `run/fill.sock`) | Bridge | The native messaging host (3.6) | Password fill and signup fill for outstanding single-use agent request ids only, and page passkey requests (4.8). Never a signature from the owner, never an owner action, never an agent envelope (INV-03). Added guard: the parent-process check of PD-78 (b), UNVERIFIED until SA/S-11. Built last, with the website work. |

The core creates its listener sockets in `run/` (core account 0755) with node mode 0600 plus an ACL granting connect to the enrolled owner uid only, as for the ssh-agent socket (3.8), so other local accounts fail at connect. There is one peer requirement per socket (ADR 0044). Clients check with `getpeereid` that the socket's peer is the core account uid recorded at install before they send any byte; only the core account can create a node in `run/`, so a same-user look-alike server is never reached (the socket form of F4 RT-10). Messages on these sockets are length-prefixed frames. The frame format, and whether its decoder runs in the core or the helper, are decided at M0 under the parsing scope of ADR 0004 (ADR 0044); whatever is chosen has one decoder with a size cap, a depth cap and a typed error, never traps on hostile input (ADR 0005), and sets caps per socket (an agent frame carries at most the 1 MiB request body of 4.9.1 plus a fixed allowance for the other fields). **For 0.1 ADR 0060 (Proposed) sets this format:** a 16-byte header (length, protocol version, kind, operation id), a flat list of tagged fields, a cap for each kind, one request open on a connection, and a hello as the first frame.

**The courier channel is not a listener (ADR 0050, ADR 0007 amendment of 2026-12-11).** The core is the client of the courier's socket (3.14, 4.3.1), as of the helper's: it opens one connection per job, checks with `getpeereid` that the peer is the courier account uid before it sends any byte, and the courier checks the core account uid. The courier is never admitted on any core listener, and nothing in the admission rule below applies to it.

**Peer admission rule (SA-D5; resolves F3 RT-2, F4 RT-10, F1 6.5; one rule on every core socket; ADR 0044).** A connection is admitted only if all of these hold:

1. **Code identity, from the peer's audit token.** At accept the core first requires the `getpeereid` uid to equal the enrolled owner uid (rule 3), then reads the peer's audit token (for example with `LOCAL_PEERTOKEN`), obtains the peer's code from it through the code-signing API, and validates it against a requirement that pins no Team ID (PD-47): a code directory hash in the root-owned pinned set of genuine builds, plus `identifier "<peer id>"`, plus `info [CFBundleVersion] >= "<peer floor>"`. The pinned set holds, for each peer binary, at most the current build and the release it replaced (N-1); every entry is recorded from the single package at install or at an update, only the package writes the set, each update removes every build older than N-1 whatever the peer floor, a rise of the peer floor removes every entry below it, and every release that fixes a security bug in the app, shim or CLI raises the peer floor past the affected builds. The owner socket admits only the current app build, since postinstall restarts the app. Stated widening: on the agent socket a retained or copied genuine N-1 binary stays admitted until the next update or a floor rise (ADR 0007 amendment of 2026-12-11, Proposed; PRD OQ-63). Under ad hoc signing any binary can state the `identifier` and version clauses, so authenticity rests on the hash set; the clauses stay as checks. Whether a still-running N-1 peer can still be validated after the package has replaced its file on disk is UNVERIFIED (retained N-1 peer case of F1/SP-16 and F3/S7). Another process of the same user, a re-signed or modified copy, a reused process id, a descriptor passed or inherited from a genuine peer, and a connection opened by another process and then used by a genuine binary are refused; that this holds is UNVERIFIED (research R1 found the socket peer-identity options racy) and is the pass criterion of gate spike F1/SP-16, which replaces F1/SP-15 (ADR 0044). On the owner socket the core repeats the validation against the stored audit token before it acts on each message. That repeat is meant to show that the admitted process is still the genuine peer (UNVERIFIED, F1/SP-16); it does not show which process wrote the message, so it is not the per-message check that XPC gave (SEC TB-02). Until F1/SP-16 passes, assume that a descriptor which reaches another process keeps its admission, and that a connection opened by another process and then used by a genuine binary may be admitted. F1/SP-16 tests both directions (a genuine peer's descriptor reaching another process, and a connection opened by another process and then used by a genuine binary, R1 F-14) and measures the cost of the repeat. If F1/SP-5 or F3/S4 shows the version clause does not work for a command-line tool, the core reads the peer's signed Info.plist through the code-signing API at accept time and refuses below the floor.
2. **Runtime flags.** Hardened runtime present, no `get-task-allow` entitlement (F1 6.5).
3. **Owner uid.** Effective uid, read from the audit token, equals the enrolled owner uid; the audit session id is logged (R1 8.3 item 3). Before unlock the core takes the uid from the plaintext `owner.hint` (5.3), because the anchor is inside the encrypted database. This pre-unlock exposure is harmless: the only non-refusal reply before unlock is `outer`, which opens only with the owner's Secure Enclave unlock key and a current finger. 0.1 has no `outer`, since a key file takes the place of `slot_d.bin` (ADR 0059 item 2). Before unlock the 0.1 core gives the hello reply (ADR 0060, Proposed), which carries the core's build or the peer fields of a busy owner socket, with the state of the core, its reason and the flags of the fixed lines, and no vault content; the answers to the backup copier on the agent socket (ADR 0059 amendment pending PRD OQ-165, Proposed); and, only to a peer with euid 0 on the owner socket, the replies of the root steps that run before unlock, setup and restore among them (ADR 0059 items 19 and 20). After unlock the core compares `owner.hint` with the anchor; on mismatch it fails closed (relocks), rewrites the hint from the anchor on the next owner action, and re-applies the socket ACLs.
4. **Wire protocol.** The first message carries `proto` (an integer per socket); in 0.1 the header of every frame carries it and 1 is the only version (ADR 0060, Proposed). The core supports a range `[min, max]` per socket. Outside it, the core replies `client_outdated` and closes; the peer exits with "Kexat updated, restart this agent session" (F3 4.2). **Range policy (OPE-11):** each socket supports the current and the previous protocol version; a protocol bump ships first in a release that accepts both, so peers from release N-1 always work against core N, except the app on `run/owner.sock`, which rule 1 holds to the current build and which postinstall restarts (ADR 0007 amendment of 2026-12-11, Proposed). A mixed N-1 and N install matrix runs in T2 for every release (3.13).

**One live owner connection (ADR 0007 amendment of 2026-12-11, Proposed).** At most one admitted connection on `run/owner.sock` is live at a time; a second admitted owner connection is refused while one is live. A connection stops being live when it closes or its peer process exits, so the app's own reconnect after a drop (3.3) is admitted. Every core-to-app message of 4.2 goes only to the live owner connection, and an `answer` is accepted only on the connection that received the matching `show`. The refused connection gets one fixed reply, `owner_channel_busy`, carrying the live connection's peer process id and executable path as read at admission, and is closed; the app shows them as reported, not as proof. That the path can be read from the audit token is UNVERIFIED (F1/SP-16). Stated limit: a same-user process that starts the genuine app first can hold the slot; that denies the owner channel (availability only, shown by `owner_channel_busy`) and grants nothing, since every approval still needs a fresh Touch ID signature (ADR 0011).

**Pre-admission bound (ADR 0007 amendment of 2026-12-11, Proposed).** On every core socket face (`run/owner.sock`, `run/agent.sock`, the ssh-agent socket of 3.8, the fill socket once the website work ships, and the gateway socket on day two), at most 16 connections per socket and at most 2 per peer process id may be waiting for admission at once, and the admission check has a 2-second deadline; a connection over a cap or past the deadline is closed without a reply. On `run/owner.sock` one of the 16 pending slots is kept for a connection whose peer the core matches to the current app build. On the owner and agent sockets, where the audit token gives the peer's code directory hash without parsing its signature, a peer whose hash is not in the pinned set is refused at once, before the full code-signature evaluation and before its hello; whether the hash can be read this way is UNVERIFIED (F1/SP-16), and until then the kept slot and the early refusal rest on the full evaluation. On the owner and agent sockets the admission check includes the code-signature evaluation of rules 1 and 2. The check runs off the accept path, so a slow or crafted code signature must not stall accepting or serving other connections (REL-07; to be shown by F1/SP-16). All three numbers are starting values that F1/SP-16 measures, including a flood of 16 slow-signature or silent connectors that must not stop the genuine app from being admitted within the deadline. The code-signature evaluation is Apple system code parsing peer-chosen signature data, inside the core on recalled Apple behaviour (UNVERIFIED; F1/SP-16 records where it runs); it is in the IND-06 parsing scope (ADR 0004 amendment of 2026-12-11), and its cost and parser risk are UNVERIFIED.

**Per-call deadlines (REL-07).** Every call over a core socket from the shim, CLI and app has a deadline: 10 seconds for calls that are not deliberate waits. Deliberate waits have their own bounds and are exempt: `request_access` blocks at most 50 seconds, `http_request` at most its total deadline (4.9.1, 55 seconds), and `kexat run` hand-over waits for the child. On a missed deadline or a broken connection the shim and CLI return `vault_unavailable` themselves (4.12); the app shows "Kexat not responding" (section 8). For 0.1 `http_request` has one exception (ADR 0060, Proposed): once the whole request frame is written, a missed deadline or a broken connection gives the reply-withheld code of 4.12 instead, which `kexat` makes itself, because the request may have been sent. The exception holds wherever sections 3.5, 7 and 8 say that the shim or CLI returns `vault_unavailable`.

**Floors.**

| Floor | Meaning | Where held | Rises when |
|---|---|---|---|
| Peer floor | Lowest peer build admitted on any core socket | Compiled into each core release as a constant; also stored in the database as a MAC-protected trust anchor (F1 RT-4). Effective floor = max(compiled, stored). | A release fixes a security bug in the app, shim or CLI. Not on every release, so long-running agents keep their shim across ordinary updates (F3 RT-2). |
| Core floor | Lowest core build allowed to open this database | Database (anchor). A plaintext `floor.hint` in the current generation is used only to word the pre-unlock message. | Raised to the running core's build only after the unlock has completed any pending migration and its verified promotion (5.7); in a release with no schema change that is the end of the unlock. Raised to the writer build on restore (F3 6 item 8). Never raised before the database is known to open correctly under the new build (REL-03, OPE-02). |

Pre-unlock checks use only the compiled-in floor (F1 RT-4). After unlock the core verifies every anchor (section 5.1, including the anchor MAC) before it accepts any approval or rewrites any slot. A core whose own build is below the core floor relocks with "install build N or later" (fail closed). "Same build" is the packaging rule (one `.pkg` installs everything); it is not the admission rule.

0.1 (ADR 0059 items 12, 16, 19 and 20; PRD OQ-132): the core admits a peer by the uid that `getpeereid` returns, and then checks the build floor and protocol version the peer declares; an older client gets `client_outdated`. The declared values are a compatibility check for honest clients, not an admission control. The audit-token and code-signature rules of this section (SA-D5) return in 0.2 behind F1/SP-16. `run/agent.sock` serves the owner uid. `run/owner.sock` has no app peer: it serves only a peer with euid 0, and only for the root steps of 4.6. The courier channel keeps the uid checks on both sides. The fill, ssh-agent and gateway sockets do not exist.

### 4.2 Owner channel (`run/owner.sock`)

The app opens the connection at launch and holds it open; the core pushes its messages on the same connection, because the core never connects into the owner session (F3 4.1). Only one admitted owner connection is live at a time; a second is refused with `owner_channel_busy` while one is live, and every core-to-app message goes to the live one (4.1, ADR 0007 amendment of 2026-12-11, Proposed). Messages (contract level; fields are length-prefixed frames with fixed caps, in the format decided at M0 (ADR 0044), which ADR 0060 (Proposed) sets for the root steps of 0.1 and not for the app messages of this table; file descriptors travel as `SCM_RIGHTS` ancillary data):

| Direction | Message | Purpose |
|---|---|---|
| app to core | `hello{proto, biometry_state_hash, touch_id_status, keys_status}` | Admission; core learns Touch ID availability (including any LocalAuthentication unavailability error since boot), whether the Secure Enclave keys are present and usable, and the domain-state hash. These reports drive the locked-vault reason shown to the owner and the restore guidance (6.16); there is no break-glass. A report of no biometric hardware at all also makes an Ask request end at once with `touch_id_unavailable`, without a popup and not counted (PD-40, 4.4 step 7). |
| app to core | `environment_report{agent_hosts_running[], sudo_touch_id, auto_login, broad_grants[], screen_locked}` | Best-effort facts for quiet setup (6.2), the T-090 setup checks and the status page. Treated as availability hints only; never trusted for a security decision. The one use of `screen_locked` outside setup chooses between an immediate `owner_away` refusal and the normal popup path (PD-29, 4.4 step 7); neither value grants anything. |
| core to app | `unlock_request{outer}` | Start of unlock (6.3). |
| app to core | `unlock_inner{inner}` / `unlock_failed{reason}` | Inner ciphertext after one Touch ID, or the LocalAuthentication reason. |
| core to app | `show{request_id, statement_bytes, waiting_count}` | Popup content. The app renders only from decoded statement bytes with the fixed template for `format` and `kind`, and shows "N more waiting" from `waiting_count` (T-020). |
| app to core | `answer{request_id, signature}` / `answer{request_id, refused, why}` | Signed yes, or anything else (refusal). |
| core to app | `withdraw{request_id, reason}` | Popup taken down. `reason` is `ended` (expiry, lock, outcome) or `preempted` (an owner action took the slot; the request is re-queued, not ended, DP-2). |
| app to core | `owner_action_begin{kind, params}` | Owner starts an action in the Kexat window; the core mints a statement and replies with `show`. Kinds that only tighten need no Touch ID and get no statement: `seal`, sent only from the app's menu bar item (PD-64, 6.21), and `end_grants_and_sessions`, still proposed in ADR 0048 since PD-64 does not name it, on the owner channel only (recommended in ADR 0048: from the Kexat window). Turning on the setting "accounts created by agents start as Free" is a Touch ID kind; turning it off is not (PD-72, ADR 0037 amendment of 2026-12-11). The agent socket, the CLI and the MCP server carry no owner action (INV-03, ADR 0018 amendment of 2026-12-11). |
| core to app | `backup_write{fd, name, destinations}` | Read-only descriptor of a finished ciphertext file to copy. |
| app to core | `backup_ack{name, destination, written_at}` | Backup courier acknowledgement (availability only). |
| core to app | `list_destination{destination}` | Request file names and, for the newest three files, read-only descriptors (F5 RT-5). |
| app to core | `destination_listing{names[], fds[]}` | Raw names (hostile, parsed in the helper) and descriptors (hashed by the core). |
| app to core | `restore_open{fd}`, `import_open{fd, passphrase}` | Owner-chosen files; the passphrase is typed in the app's secure field. |
| core to app | `display_secret{kind, value}` | Recovery key for display only (setup, re-issue, restore), or a value for view and copy after Touch ID (PD-13). |
| core to app | `notice{kind, text}` | Kexat window banners: app was killed, rollback held, backups stale, update available, disk low, Touch ID unavailable or keys missing (restore needed), degraded with reason, backup check pending, sealed by the owner at a time (6.21), courier failures and busy replies by count (section 10). |
| core to app | `keys_durable{epoch}` | The new anchors and re-wrapped slot D are committed with full fsync; only now may the app delete old Secure Enclave keys (6.3 step 9, SA-D10). |
| core to app | `owner_channel_busy{holder_pid, holder_path}` | Sent once to a second admitted owner connection while one is live, which is then closed (4.1; ADR 0007 amendment of 2026-12-11, Proposed). Values are as reported, not proof; reading the path from the audit token is UNVERIFIED (F1/SP-16). |
| app to core | `status_request{}` / core to app `status{state, reason, events[]}` | Served even while `locked` or `degraded`, without the database: lock state, reason codes and the bounded ring of redacted operational events (section 10). |

0.1 (ADR 0059 items 12, 19 and 20): the app messages of this section do not exist. The owner socket carries only the root steps of 4.6: setup, restore, update, `verify_backup`, the backup place and the write-limit values. No record sets their message names or fields. The backup copier runs as the owner, so it cannot use the owner socket, which serves only a peer with euid 0. No record sets the channel on which the core hands it a finished file and it acknowledges the copy; that needs a ruling (PRD OQ-165; 6.13, 0.1 note).

### 4.3 Helper pipe protocol (core to `kexat-parse`)

- **Transport.** One Unix stream connection per helper process (launch shape in 3.2). Both directions use frames: `u32 length (big-endian) || u8 type || payload`. Payload is a flat list of fields `u16 tag || u32 len || bytes`. No nesting, no optional reordering, unknown tags refused. Caps: request frame 256 KiB (OpenSSH `AGENT_MAX_LEN`), import stream chunks 1 MiB, total import 64 MiB, response frames 64 KiB.
- **Core side decoder.** A single bounds-checked reader type that returns typed errors instead of panicking; checked arithmetic on every length; no `unwrap`, `expect`, `panic!`, unchecked indexing or `unsafe` on this path (F2 RT-2, ADR 0005). Fuzzed with cargo-fuzz together with the rest of the core's request handler.
- **Job types.** Each connection begins with `job{kind, limits}`.

| Job | Input from core | Output to core | Core re-check (by byte comparison, never a second parser) |
|---|---|---|---|
| `fields` (per session) | Raw URL, method, header lines, place strings | Scheme, host, port, path, query, method, header name/value pairs, each as bytes | Syntax only, with no lookup of vault contents (4.4 step 3): host, path and query are checked for form, and the comparison of the host with a recorded host (byte for byte, C-4; the owner's record, or the host frozen at creation of a record an agent created with the starting-level setting on, PD-88) happens at check step 5 or later, so it cannot reveal whether a Never item is recorded for a host (PD-10); path and query match the strict grammar (path starts with `/`, no `\`, no `#`, no raw `@` before the first `/`, no `/../`, no `%2f` in the first segment); the core rebuilds the URL from parts and reads the host back with the same URL parser the HTTPS client uses (4.9.2; F2 RT-4, F4 RT-16). |
| `ssh` (per connection) | Raw ssh-agent frames | Message type and fields; for sign requests the userauth fields and their byte offsets | Core verifies the bind signature itself; checks host key bytes equal a recorded key; checks the sign data starts with the bound session id and embeds the bound host key, by fixed-offset comparison (F2 6.3). |
| `nm` (withdrawn) | None: extension messages are decoded by the native messaging host (3.6) and reach the core only as flat capped frames, never through the helper or a core parser (ADR 0004 amendment of 2026-12-11) | | The core accepts host frames only for outstanding request ids; nothing can widen a request (F4 6.8.2). |
| `webauthn` (passkey work, ADR 0052) | Passkey options as relayed by the host, if the flat frames of the host do not already carry them as fields; decided with the passkey work | `rpId`, challenge, allowCredentials, userVerification, mediation, origin, top origin, cross-origin flag, each as claimed by the extension | WebAuthn client checks over claimed values (4.8.3). |
| signup rules (name open: a new job or an extension of `fields`; ADR 0004 amendment of 2026-12-11) | The site's password rules an agent passes with a signup | A length and an enumerated symbol flag | Caps; the floor of 15 characters and 80 bits of entropy (PD-77 (a)); rules are data, never a pattern (ADR 0051 rule 1). |
| `import` | Export bytes, passphrase | Decrypted item records (type, fields, URIs, TOTP, keys) | Counts and sizes bounded; levels assigned by the core (cards, notes, identities at Never; everything else at Ask); places marked "imported, not yet confirmed" (F2 RT-8), an imported passkey's site included, usable only after the owner confirms it with Touch ID (PD-79 (b)); imported match rules and linked fields kept as inert owner-only text (PD-81, ADR 0051). |
| `names` | Backup file names from the app | Parsed fields (vault id short, epoch, log count, time, segment marker, tag), with known conflict suffixes stripped (F5 RT-13) | Core recomputes the HMAC tag and rebuilds the canonical name from the fields; both must match byte for byte. |
| `restore` (DP-1) | Decrypted backup archive from the core's age decryption (snapshot, segment or change delta), within the size limit the core sets in `job{kind, limits}` for this job (at least the largest padded snapshot, about 80 MiB by SA 9.3, final after F5/SP-3) | Member boundaries (offsets and lengths) and the parsed fields of `manifest.json`, `segment.json` or `delta.json` | The core verifies the `.hmac` member over the bytes at the returned boundaries, then checks every returned field against those authenticated bytes and recomputes the SHA-256 values the manifest names. |
| `manifest` (DP-3) | Update manifest bytes returned by the courier (6.23), only after the core has verified their Ed25519 signature (3.11) | Format version, build number, issue time, security flag, expected file name and size | Build newer than the running build and not older than the newest accepted; issue time not older than the newest accepted; with the ADR 0041 amendment of 2026-12-23 (Proposed, PRD PD-121), build number and issue time not more than the fixed bound ahead of the running build's own compiled-in build number and build time; the file name equals the name the core builds from the build number, byte for byte. |
| `http_resp` (S-6 fallback only; its fate under ADR 0050 is open with the courier's client choice) | Raw upstream bytes after TLS | Status, headers, decoded body chunks | Scrubbing and filtering (4.9). Under ADR 0050 upstream framing is parsed in the courier, which needs no helper job for it. |

- **Never sent to the helper:** the VMK or any subkey, secret values (except when an upstream response echoes one, fallback path only, and import plaintext produced by the helper itself), the recovery key, the backup identity. The `restore` job sees value payloads and the wrapped K_val only in their sealed form, as stored, never opened.

0.1 (ADR 0059 item 12): there is no helper pipe. The agent's request fields are parsed in `kexat` and checked by the core's one decoder; backup file names, import files and `otpauth` URIs are parsed in `kexat`; the `restore` job is parsed in the core, where the age header parse, the decryption and the capped framing read up to the `.hmac` member run on unauthenticated bytes, and every other parse of the file waits for the `.hmac` check (PRD OQ-53, OQ-131); the header parse and the framing read are capped and join the F2/S-1 fuzz gate; and the `manifest` job is parsed in the core after its signature check.

#### 4.3.1 Courier job protocol (core to courier, ADR 0050)

- **Transport.** One Unix stream connection per job, opened by the core to the courier's socket (3.14); one fresh courier process per connection (PD-69). Both sides check `getpeereid` before any byte (3.14). Frame format recommended, not decided: the flat frames of 4.3 with their caps, set at M0. For 0.1 ADR 0060 (Proposed) sets the frame, the job and reply fields and their caps.
- **Job kinds (names recommended).** `send`: the request as the agent wrote it after the core's checks (method, path and query, the headers left after the drop list of 4.9.1, the body within 1 MiB), the recorded host and port, the recorded header name and prefix, the "recorded as private" flag of the place (ADR 0051), the deadlines and the response cap, and the one secret value for that job. `update_check`: the one fixed HTTPS address compiled into the core (recommended), the response cap of a few KiB and the deadline; no secret and no vault data (PD-71, AC-38).
- **Reply.** Status, headers, body, the `truncated` and `scrubbed` flags, `redirect_location` for a 3xx, or a typed error (`upstream_error` with a reason, `unscannable_response`, `forbidden_request` from a check of the courier's writer, `invalid_request` when the two hosts of the job differ, or a refusal when every resolved address fails the private-address check of 4.9.3 step 1, its code and text recommended in 4.12 and its number on the wire set by ADR 0060, Proposed); for `update_check`, the raw bytes only.
- **Core-side decoder.** One decoder with a size cap, a depth cap and a typed error reads every reply, as for helper replies (ADR 0005). The core treats the reply as hostile and runs its own removal of `Set-Cookie` and upstream `Vault-*` headers and its own scrubbing over the decoded reply before any byte reaches the agent (4.9.4, ADR 0050); dropping that pass would loosen a guard.
- **Never sent to the courier:** the VMK or any subkey, a handle or handle list, an item id beyond what the log needs, any value other than the current job's, the recovery key, the backup identity, and, for `update_check`, any vault data.
- **A seal or a core restart while a job is in flight (PD-82).** At a seal the core hands out no further job; the job connection stays open, so the job finishes or hits its deadline (PD-64), and the core discards its reply unread, because its scrub pass needs the value the seal wiped. After a core restart the connection is gone and the courier wipes its value and exits. In both cases the agent gets the fixed code meaning "sent, reply withheld, outcome unknown" (4.12; in 0.1 the code says that the request may have been sent; ADR 0060, Proposed; PRD OQ-175), and the job is logged as sent with its outcome unknown. How the code reaches an agent whose core restarted is set with the shim design (ADR 0007 amendment of 2026-12-11); for 0.1 `kexat` makes it itself (ADR 0060, Proposed). Recommended, not ruled (PRD OQ-60): the core closes every job connection on logout and shutdown, and a logout withholds the reply the same way.

0.1 (ADR 0059 item 2): there is no Seal, so the core itself withholds a reply only by restarting or, if PRD OQ-169 is ruled as recommended, when it finds a hold during service (ADR 0017 amendment of 2026-12-22, Proposed); `kexat` also makes the reply-withheld code for any `http_request` that ends without a valid reply after its whole frame was written (4.1).

### 4.4 Order of checks (every operation, every face)

From F4 6.3, extended. No step before 5 may depend on vault contents in a way the agent can observe (PD-10, INV-04).

1. **Transport:** pre-admission bound, listener requirement, owner uid, protocol range, one live owner connection (4.1); bind state (SSH); token (gateway); on the fill socket, the parent-process check of PD-78 (b) as an added guard.
2. **Rate and capacity:** per-connection refusal rate limit (10 per second, TM 11.2) gives `rate_limited`; use-rate token buckets (below) give `rate_limited`; helper cap and egress concurrency cap (4.9.1) give `vault_busy`; vault-wide agent write limit (TM 11.1 L-1 to L-3) gives `agent_write_limit` for write operations. All independent of vault contents.
3. **Syntax:** helper parse plus core re-check of form and canonical encoding only, with no lookup of vault contents. `invalid_request`, or `bad_host` for a host that is malformed; never for a host that is merely not recorded, which is decided at step 5.
4. **Lock:** `vault_locked` (PD-04), Free included; the same while the vault is sealed (PD-64, 6.21). During the write hold of a staged operation (5.3.1 step 7) every agent request gets `vault_busy` here, before any step that reads vault contents, so the answer is the same for every secret (PD-10).
5. **Visibility:** one "not visible" result for no match, Never, an imported place not yet confirmed, unknown handle, Never handle. `nothing_available` with identical bytes and side effects (5.5 fixed-length log entries; F5 RT-4). For `http_request` the request host is first compared here, byte for byte, with the recorded hosts (C-4; the owner's record, or, for a record an agent created with the setting "accounts created by agents start as Free" on, the host frozen at its creation, PD-88): without a `ref`, a host that no visible item records gives `nothing_available`, the same reply for a host never recorded, a host recorded only for a Never item and an imported host not yet confirmed; with a `ref`, a Never or unknown handle gives `nothing_available` and a visible item goes on to step 6. A place an agent supplied for a record it created is not "not visible" (PD-83, ADR 0051 rule 3): pending means not yet reviewed by the owner, not unusable, so at Ask the record goes on to step 7, whose approval also confirms the place, and at Free it is usable on the place it was created for. This holds for an API key sent by the courier too (PD-88, decided 2026-12-12, closing PRD OQ-91; ADR 0050 amendment of 2026-12-12): with the setting on, an API key or other record an agent created is usable at once at the host the agent recorded, with no owner approval, so that host never gets the `nothing_available` reply of an unknown host; the reply remains for imported places not yet confirmed. This is an explicit, labelled exception to courier rule (1) of PD-59: for such a record the destination comes from the record as created, never from the request; the host is frozen at creation and any later change of it is an owner action (PD-08). With the setting off (the default) the record starts at Ask and its first approval also confirms the place. Records the owner made are unaffected. Stated limit: the agent already holds a key it created, so this protects nothing from that agent, and the courier sends that key to the host the agent chose. Whether PD-08 still keeps a second record that an agent creates for a place already covered unused until the owner approves it is PRD OQ-86; whatever the answer, a place covered only by a Never record counts as uncovered for that rule, so the result reveals no Never record (PD-10, PD-73). A website login or passkey request is matched against the recorded website host or relying party the same way (ADR 0051, 4.8).
6. **Place:** recorded place must match: `wrong_place`.
7. **Level and grant:** Free proceeds (an agent-typed value is a popup under C-1; a Free passkey signs with no popup, PD-65 (c)); an Ask passkey needs the owner's Touch ID for every signature and no grant serves a passkey signature (PD-91); that Touch ID and the one Touch ID at an agent's passkey creation with the setting "accounts created by agents start as Free" off are C-1 popups (PD-74 as amended by PD-89, ADR 0019 amendment of 2026-12-11), and with the setting on creation needs no Touch ID (PD-89); Ask needs a live grant for (session, secret, purpose), else `approval_required`; only `request_access` creates a popup. A `request_access` for an Ask secret that would open a new request (no live grant for that secret in this session, no open request to join, not a re-read by `request_id`) is refused here, at once, without a popup and not counted, in two cases: while the app reports the screen locked, `owner_away` (PD-29); when the app reports no biometric hardware at all, `touch_id_unavailable` (PD-40). Both come after step 5, so Never and unknown secrets still get `nothing_available` with identical bytes, and both refusals use the fixed-length log entry (5.5). Every hand-over re-reads the secret's hand-over switch at this step, so switching it off takes effect at once (review SEC-10).
8. **Log before act:** entries that release a value or a signature are committed durably before release (F5 6.2); for `http_request` the entry is committed before the value is handed to the courier, and for a fill or re-fill before the host receives it. Release entries are group-committed (5.5): every request waits for the fsync of its own batch, so log-before-act holds per request.
9. **Execute.** For `http_request`, the core hands one job to the courier (3.14, 4.3.1); the courier cap's wait comes here, only after step 8 (required, ADR 0050 (b)), and a request that waits past the waiting limit gets the busy reply (4.12). For a fill, a re-fill or a signup fill, the core sends the value to the one host connection the request is bound to (4.8). The courier's host comparison and the extension's origin re-check are second checks; steps 5 and 6 stay the authority, so PD-10 holds.

The order is unchanged in substance by ADR 0050 and ADR 0052: every check runs in the core, before any value leaves it, and the courier and the host only carry out an approved request.

**Use-rate token buckets (REL-05, SA-D13).** Buckets are charged by operation kind, never by outcome, so step 2 stays independent of vault contents (PD-10): every `http_request`, SSH sign request, hand-over call (`kexat run`, `reveal`), fill, re-fill, signup and passkey request (ADR 0052) takes one token, whatever its target and whether it later succeeds, from two buckets: the session's (refill 2 per second, burst 100) and the vault's (refill 5 per second, burst 200). An empty bucket gives `rate_limited` with `retry_after_s`, not counted toward the cut-off, logged as a refusal. The numbers are derived from a log budget, not picked by feel: the vault-wide sustained rate of 5 a second is at most 432,000 entries a day, about 216 MB at 500 bytes an entry, and before aggregation; honest heavy use of 5,000 uses a day averages 0.06 a second and is never throttled, and the burst covers a parallel tool-call fan-out. Starting values for F5/SP-3 to confirm; raising them is the existing owner action `raise_write_limit`.

0.1 (ADR 0059 items 2, 3, 9, 10, 12, 19 and 27; PRD OQ-116, OQ-117, OQ-121, OQ-122, OQ-124): the order stands, with these readings. Step 1 admits by uid, then refuses an honest older client with `client_outdated`. Step 2 applies the write limits of ADR 0059 items 6, 22 and 25, with the storage budget in place of L-3. Step 1 also runs the frame checks of the core's one decoder: the header and every frame rule, on a field alone or across fields (ADR 0060 section 1, Proposed). Step 3 has no helper: `kexat` parses the agent's data, and the core checks the form and canonical encoding of each field's value, except the content of the headers and of the path and query and the form of an injected header name and prefix, which the courier's writer alone checks (4.9.1, ADR 0059 item 27); the core checks only the lengths of that name and prefix, and that they are valid UTF-8, when the record is saved (ADR 0016 amendment of 2026-12-22). Under the ADR 0059 amendment of 2026-12-23 on the injected header rule (Proposed) the core also checks the injected header rule when the record is saved, and the writer's check at send stays the one relied on. Step 4 answers `vault_locked` only while the core has not opened the vault or is `degraded` or `held` (7.1); there is no Seal. At step 5 there is no Never record and no imported place that waits for a confirmation; a deleted record is not visible except to a restore, and a host-only match on more than one record is refused with `ambiguous_secret`. At step 7 every record is Free, so there is no grant and no popup; in place of the hand-over switch the core checks the mark of the record and, for a hand-over or the return of a visible website password or, as item 10 recommends, of a current TOTP code, the Remote Login rule (4.5.1). `raise_write_limit` is absent.

### 4.5 Common envelope and MCP tools

**Envelope** (F4 6.2, unchanged): request `v`, `op`, `args`, plus core-filled `session`, `face`, `received_at`, and later `principal`; reply `ok`, `code`, `message`, `request_id`, `retry_after_s`, operation fields.

**MCP server** (F4 6.4, with these changes):

- Era detection, tools-only, no elicitation, no resources, logs to stderr: unchanged.
- **Tools:** `find_secrets`, `session`, `request_access`, `http_request`, `create_secret`, `set_value`, `reveal`, and, with the website work, built last, `fill` and a signup tool (name open, ADR 0018 amendment of 2026-12-11) (ADR 0052). Neither `fill` nor the signup tool ever returns a secret. Passkey requests start in the page through the extension, not as a tool (PD-66). Whether `confirm_change` ships in the first release is open as PRD OQ-84; ADR 0018 (amendment of 2026-12-09) lists it as first-release.
- `session` no longer returns `VAULT_GATEWAY_TOKEN`; tokens come only from `kexat env` so they stay out of model context (F4 RT-14).
- `request_access`: a call from a session that already has an open request for the same (`ref`, `purpose`) joins it and returns the same `request_id`, with or without the id (F4 RT-7, C-3). Per session at most one open request per (`ref`, `purpose`) and at most 3 open in total; beyond that `vault_busy`. Tasks (2026-07-28 era) and the 50-second polling floor unchanged.
- `set_value` with an agent-typed value starts its own Touch ID request bound to that value's digest (flow 6.6); `request_access` with purpose `change_typed` is removed, because a grant issued before the value is known could not bind it (`operation_digest`, position 9 of the statement, ADR 0011 amendment of 2026-12-11). `change_generated` grants are unchanged.
- `confirm_change` (pending OQ-84) with `site_accepted: false` only marks the pending version "not confirmed"; no agent call deletes a version (F4 RT-6). Pending generated passwords are always stored as versions (F4 ruling).
- `reveal` remains a labelled last resort; its popup and the switch warning say the value is sent to the agent's model provider (F4 RT-5). The primary hand-over is `kexat run --env` (4.6).
- `http_request` is served through the courier (3.14, ADR 0050): the core runs the check order of 4.4 unchanged and the courier sends; the tool's shape is unchanged. Its description states the limits of 4.9.1 (55-second total deadline, 20-second idle timeout, 1 MiB request body, 1 MiB response cap); streaming responses are accumulated into a truncated result (F4 RT-17, REL-09). The total deadline is below the 60-second default tool timeout of common MCP clients, so the client does not give up while the upstream call continues; the courier wait (3.14) counts toward the same deadline (recommended). Two fixed-text codes are added, both outside the PD-10 refusal set (4.12): the busy reply past the courier's waiting limit, and "sent, reply withheld, outcome unknown" for a job in flight at a seal or a core restart (PD-82; in 0.1 the code says that the request may have been sent; ADR 0060, Proposed; PRD OQ-175), which is distinct from `vault_locked` so that the agent does not blindly resend a non-idempotent call.
- `fill` is rate-limited: 30 per session per hour and 120 vault-wide per hour (starting values; F4 RT-3; PD-84, ADR 0028 amendment of 2026-12-11), counting every fill and every re-fill of a pending signup value; excess gives `rate_limited`. Logins fill on the exact recorded host only and Kexat does not submit (PD-84; base-domain opt-in and submit after fill are open, PRD OQ-85).
- **Signup tool (name open; ADR 0052 (d), PD-67, PD-73, PD-77).** The agent names the signup page, a display name, a username (required) and optionally the site's password rules (a length and whether symbols are needed). The vault generates the password (20 letters and digits by default, from `getrandom`), refuses rules that allow fewer than 15 characters or fewer than 80 bits of entropy (PD-77 (a)), saves the item, a version in the state "pending generated" and the agent-proposed place in one commit with the log entry first, and only then has the extension fill the page (6.7). The reply never contains the value. A matching record is one with the same site and the same username, compared after trimming and case-folding (PD-77): if it is Free or Ask the signup is refused; stated limit: the refusal tells the agent that a Free or Ask record with that username exists at that site, a username probe (T-134, PRD OQ-89), so the match opens only the Free and Ask payloads at the exact site, never a Never payload, with work and reply of constant shape (ADR 0052 (d)); if it is Never the vault behaves exactly as if nothing exists and saves a new pending record (PD-73). Creating a record needs no Touch ID; the agent write limits of TM 11.1 cap flooding (ADR 0028). The record starts at Ask, or at Free when the owner has turned on the setting "accounts created by agents start as Free" (PD-68, PD-72).
- **First use of a record an agent created (PD-83, ADR 0051 rule 3).** Such a record, made by `create_secret` or the signup tool, is pending in the sense of not yet reviewed by the owner, not unusable. At Ask its first use shows the Ask popup, and that approval also confirms its place of use, so the statement shows the place as the `confirm_place` statement does (ADR 0011 amendment of 2026-12-11). At Free it is usable on the place it was created for without owner confirmation, an API key sent by the courier included: it is usable at once at the host the agent recorded, frozen at creation (PD-88, the labelled exception to courier rule (1) of PD-59; 4.4 step 5). Stated limit: with the setting on, an agent can create and use accounts on any site it chooses, a look-alike site included, and the courier sends an API key an agent created to the host the agent recorded, with no owner approval; the only secret exposed is the one it created there, which the agent already holds (PD-87, PD-88). A pending signup value may be filled again into the same recorded origin until the owner confirms or removes the record (PD-77 (c)); each re-fill is a fill with its own single-use request id, logged before it acts, counted against the fill limits and subject to the record's guard level, so at Ask it shows the Ask popup unless a grant for that session is live (PD-83; a bounded re-fill with no popup is PRD OQ-87). Recommended: the agent asks for a re-fill with the fill tool and the `ref` the signup returned. The pending version becomes current only when the owner confirms; the agent's own report is not evidence (PD-67). The owner sees records agents created in their own list (PD-73, 3.3).

**Merged tool contract (normative; supersedes F4 6.4.2).** All tools return `structuredContent` (the envelope) and one `content` line equal to `message`; refusals set `isError: true`; `queued`, `awaiting_owner` and `pending_owner` are not refusals; JSON-RPC errors only for protocol faults.

| Tool | Inputs | Output on success | Notes |
|---|---|---|---|
| `find_secrets` | `place` (URL, host, or `ssh://[user@]host[:port]`); `kind` optional (`login`, `api_key`, `ssh`) | `matches`: `{ref, name, level}` for Free and Ask; empty list with the PD-10 message otherwise | Only discovery path. Owner-only items (RSA SSH keys, and imported passkeys until the owner confirms their site with Touch ID, PD-79 (b)) and Never secrets never appear. A record an agent created appears as PD-83 states. |
| `session` | none | Reported session label; vault state (`locked`, `unlocked`, `approvals_paused`, Touch ID `available`, `unavailable`, `absent`); live grants; pending requests; `recent_refusals`; `env` with `SSH_AUTH_SOCK` only | No gateway token (F4 RT-14). |
| `request_access` | `ref`; `purpose` (`use`, `handover`, `change_generated`); `reason` (at most 280 characters, untrusted); `request_id` optional | `granted` with `expires_at`; or `queued` / `awaiting_owner` with `request_id` and `retry_after_s`; or a refusal. Also used to poll a typed-change request by `request_id`. | Free `use`, Free `change_generated` and Free `handover` (switch on) are granted at once. Auto-join on (session, ref, purpose); caps per 7.3. Tasks on 2026-07-28 when declared; otherwise blocks at most 50 seconds. |
| `http_request` | `method`; `url`; `headers`; `body` or `body_base64` (at most 1 MiB decoded); `ref` optional; `max_response_bytes` (default 256 KiB, cap 1 MiB) | `status`, filtered `headers`, `body` or `body_base64`, `truncated`, `scrubbed`, `redirect_location` | Never waits for the owner. Limits of 4.9.1 stated in the description. |
| `fill` (ADR 0052, built last) | `mode` (`login`); `page_url`; `ref` optional (the `ref` a signup returned, for a re-fill) | `filled` roles (never values), `second_step`, `label` | Exact recorded host only; no submit (PD-84, OQ-85); rate-limited. The `code` (TOTP) and `new_password` modes are later, on demand (PD-70). |
| Signup tool (name open, ADR 0052, built last) | `page_url`; `name`; `username` (required); `rules` optional (`length`, `symbols`) | `filled` roles (never the value), `ref`, the fixed pending message | Refused for a matching Free or Ask record; a matching Never record behaves as if nothing exists (PD-73). Rules below 15 characters or 80 bits refused (PD-77). Fill only into an `https` top-level frame and field frame on the exact named host (ADR 0052 (d)). |
| `confirm_change` (open, PRD OQ-84) | `change_id`; `site_accepted` | `confirmed` or `not_confirmed` | Never deletes a version (F4 RT-6). |
| `create_secret` | `place`; `name`; `kind` (`login`, `api_key`); `username`; `password` or `generate: true`; `totp_uri`; for `api_key`: `value`, suggested `header` and `prefix` | Always `pending_owner` with a `ref` and the fixed message | Identical reply whether or not the place is covered. Starts at Ask, or at Free when the owner's setting is on (PD-72); first use as PRD PD-83 states (above). Label set for typed values. A suggested `header` must pass the injection allowlist of 4.9.1 and a `prefix` its rule, else `invalid_request`; an `api_key` value under 8 bytes is refused the same way (Proposed, ADR 0020 amendment of 2026-12-22 on the exact forms); both are shown in the `confirm_place` statement as agent-written fields (review SEC-07). |
| `set_value` | `ref`; `value` (typed) or `generate: {length, charset}` | Generated: `changed` with version number. Typed: `queued` or `awaiting_owner` with `request_id`, then `changed` after a signed yes (6.6). | Never on Never (`nothing_available`). TM 11.1 limits. For an `api_key` record, a new value under 8 bytes is refused with `invalid_request`, but only after every check of steps 5 to 7 of 4.4 that applies has passed, never at step 3, and for a typed value before its popup opens, so a Never or unknown `ref` still gets `nothing_available` (Proposed, ADR 0020 amendment of 2026-12-22 on the exact forms). |
| `reveal` | `ref` | `value`, `label_set: true` | Last resort; popup and switch warning say the value goes to the model provider. Prefer `kexat run --env`. |

#### 4.5.1 The 0.1 contract (ADR 0059)

0.1 (ADR 0059 items 3 to 5, 7, 9 to 12, 19, 21, 22, 24, 25, 27 and 28; PRD OQ-117 to OQ-124): this subsection is the normative tool contract of the 0.1 release. The table above stays the 0.2 contract. The envelope, the MCP server rules and the limits of `http_request` above apply unchanged where this subsection does not differ.

**Rules for every call.**

- **Names.** ADR 0059 sets what a call carries, not every field name. A field name of this subsection that neither ADR 0059 nor the table above uses is recommended and needs a ruling.
- **Level.** Every record is Free, so no reply carries `level`, a grant or a pending request, and no call waits for the owner. Create, change, delete and restore take effect at once.
- **Shared space.** Every agent sees and uses every record. The creator is a label, not a lock.
- **`ref`.** A `ref` resolves to an immutable record id that is never reused after a delete.
- **`version` and `expected_version`.** `version` is the number of the record's current version. No accepted record says where an agent learns it. That the reply of every call that writes the record carries it, and that `find_secrets` returns it, are both Proposed (PRD OQ-161): ADR 0051 lists the version number under owner reads, and FR-44 allows `find_secrets` only the name and guard level. Every `version` in a reply of the table below is Proposed on the same question. `set_value`, `delete_item` and `restore_version` require `expected_version`; when it is not the current version the call is refused with `version_conflict` and nothing is written. The same check on `edit_item` is Proposed (PRD OQ-161): ADR 0059 item 24 names only the other three calls.
- **Changed values.** Each session's first reply shows "value changed `<time>` by `<label>`", in the field `value_changed`: the first reply with code 0 in which the session gets that record, since a refusal carries only the common fields (ADR 0059 amendment of 2026-12-22 pending PRD OQ-160, item 6; ADR 0060, Proposed). The label is the session label as reported, not a proven identity. ADR 0059 item 24 says that `kexat list` shows it too. That command is not an agent call here, because agents get no list of secrets (PRD FR-44); who may run it is PRD OQ-160 (Proposed).
- **Fields of `edit_item`.** The records differ. ADR 0059 item 19 makes `edit_item` of 6.20 an agent command, and 6.20 gives it name, username, notes and custom fields; ADR 0051 marks username, notes and custom fields as Owner only and lets only the owner change the name. This contract lists only `name` and, for a login, `username`, as Proposed; PRD OQ-161 settles it.
- **Backup warning.** While copy 1 of the backup is older than 24 hours, every reply, a refusal included, carries a fixed staleness banner (item 21). Recommended, set by no record and in need of a ruling: the field name `backup_warning`, the text "The backup copy is more than 24 hours old. Tell the owner.", and a second `content` line that repeats it in an MCP result.
- **Blind records.** An API key is always saved blind. A blind value is never returned and never handed over, with no switch: the call is refused with `handover_not_enabled`. A website password is returned to the agent and is visible to it (item 10); in an import the checklist shows the mark of each row (item 26). The mark is fixed at save, and no call changes it. The description of `create_secret` and the import checklist flag API keys with administrator scope (item 28).
- **Remote Login.** A request whose audit session is not the console session is refused with `remote_session` when it is a hand-over (`kexat run` with `--env` or `--stdin`, `reveal`) or would return a visible website password; a refused create writes nothing. Item 10 recommends the same rule for a current TOTP code, and this contract follows it (PRD OQ-174). Blind use through the courier still works and is logged with the audit session id. No setting turns this off in 0.1. The rule is a default, not a claim (ADR 0030).
- **TOTP.** `kexat` parses the `otpauth` URI and sends the core the seed with the algorithm, digits and period as separate fields; the core refuses parameters outside the accepted set of ADR 0045 (amendment, TOTP for 0.1) with `invalid_request`. After the save no reply carries the seed. No TOTP code is built before that amendment is accepted and its ADR 0042 review is recorded.
- **Codes of every call.** `invalid_request`, `rate_limited`, `vault_busy`, `vault_locked`, `storage_error`, `client_outdated` and `vault_unavailable` can answer any call; the table lists the others.

| Tool | Request fields | Success reply | Further codes |
|---|---|---|---|
| `find_secrets` | `place` (URL or host); `kind` optional (`login`, `api_key`) | `matches`: `{ref, name, version}` for every record at the place that is not deleted; `version` here is Proposed (PRD OQ-161) | `nothing_available`, `bad_host` |
| `session` | none | Reported session label; vault state; `recent_refusals` | none |
| `http_request` | As in 0.2, except that a request with a header on the dropped list of 4.9.1 is refused, not sent without it | As in 0.2 | `nothing_available`, `wrong_place`, `ambiguous_secret` (no `ref`, and more than one record covers the host), `unsupported`, `bad_host`, `forbidden_request` (a send-time check of the courier's writer, 4.9.1, or a recorded header name or prefix outside its frame cap, an empty name included, ADR 0060 section 4), `upstream_error`, `unscannable_response`, the courier-busy code, the reply-withheld code, the private-address refusal |
| `create_secret` | `place`; `name`; `kind` (`login`, `api_key`); `username`; `password` or `generate: true`; `totp_uri`; for `api_key`: `value`, `header` and `prefix` | `changed` with `ref` and `version`; for a generated website password also `value`, returned only after the version is committed with a full fsync | `bad_host`, `agent_write_limit`, `storage_full`, `remote_session`, `signup_match` |
| `set_value` | `ref`; `value`; `expected_version` (item 24). No `generate`: ADR 0059 gives only these three fields and outranks the PRD, where FR-28 allows a generated value and OQ-84 is open | `changed` with `version` | `nothing_available`, `version_conflict`, `agent_write_limit`, `storage_full` |
| `edit_item` | `ref`; the fields to change: `name` and, for a login, `username`; `expected_version` (all Proposed, PRD OQ-161) | `changed` with `version` | `nothing_available`, `version_conflict` (Proposed, PRD OQ-161), `agent_write_limit`, `storage_full` |
| `delete_item` | `ref`; `expected_version` | `changed` with `ref` and `version`, the two values a later restore needs; every version is kept. No call lists deleted records (see the gap below the table) | `nothing_available`, `version_conflict`, `agent_write_limit`, `storage_full` |
| `restore_version` | `ref`; `version` (the version to restore); `expected_version` | `changed` with the new `version`. The restored value is appended as a new version under the same id, host and mark. On a deleted record the same call also ends the deletion. | `nothing_available`, `version_conflict`, `agent_write_limit`, `storage_full` |
| `reveal` | `ref`; `field` optional (`password`, the default, or `totp`) | `password`: `value`, `label_set: true`. `totp`: `totp_code`, the code of the current time step, never the seed. The call takes no time and no counter, and each code costs one token of the use-rate buckets (4.4). | `nothing_available`, `handover_not_enabled`, `remote_session`, `unsupported` (the record holds no seed), `clock_error` |
| `write_headroom` | none | What is left of each write limit: `writes_day`, `writes_minute`, `writes_session`, `bytes_day`, `bytes_kept`, and `undo` for the undo budget that restores of rows from the last 24 hours use. Also `value_max`, the size limit of one value. These field names are recommended; no record sets them | none |
| Hand-over (`kexat run` with `--env` or `--stdin`) | One `ref` per value handed over | The value, to the `kexat` process only, which gives it to the child program and never prints it (item 10; flow 6.11). The core commits the log entry first. | `nothing_available`, `handover_not_enabled`, `remote_session` |
| Staged import (`kexat import`) | Each chunk: the import id and rows, each row an ordinary create request (items 15 and 26). Final message: the import id, bound to the hash of the parsed set the owner saw | After the final message: the summary of what the core committed, which `kexat` prints | `bad_host`, `import_too_large`, `storage_full` |

**Not set for the last two rows.** No record gives the socket message names, whether the MCP server also offers the hand-over, the chunk size, the reply to a chunk, the field names of the summary, or the code for a final message whose hash does not match the staged set. A builder does not choose them; each needs a ruling (4.12).

**Gap: finding a deleted record.** ADR 0059 item 5 keeps every deleted record restorable, but no record names a call that lists deleted records with their `ref` and `version`. As the contract stands, any caller that knew the `ref` before the delete, the deleting agent included, can restore the record: `version_conflict` tells a wrong `expected_version` from the right one, so the version number can be found by trying. A caller that did not keep the `ref` has no call that finds it. Whether such a call exists, and its form, needs a maintainers' ruling (PRD OQ-159, OQ-160); none is chosen here.

**What a caller must not send.** The host, the injected header and its prefix are fixed when the record is saved. There is no call that changes them and no copy to a new host. As ADR 0059 was accepted, the form of a `header` or `prefix` is checked by the courier's writer at send time, not at save; the save checks only their lengths, 1 to 64 bytes for the name and 0 to 32 bytes for the prefix, and that they are valid UTF-8 (ADR 0016 amendment of 2026-12-22). The ADR 0059 amendment of 2026-12-23 on the injected header rule (Proposed) also checks the injected header rule of 4.9.1 at save, where a break is refused with `invalid_request`, and keeps the writer's check at send, which stays the one relied on. A request that carries the private flag is refused with `invalid_request`.

**Absent in 0.1.** `request_access`, `confirm_change`, `fill`, the signup tool, the `ssh` kind and the gateway token have no tool, no socket message and no code path. `create_secret` with `generate: true` is how an agent gets a password for a new account.

### 4.6 CLI

Merged contract (normative; supersedes F4 6.10). Output is the JSON envelope on stdout with `message` as the human line; exit codes per 4.12; values never travel in argv; no flag writes to a path.

| Command | Equivalent |
|---|---|
| `kexat find <place> [--kind K]` | `find_secrets` |
| `kexat session` | `session` |
| `kexat env [--shell zsh\|bash\|fish]` | Prints `SSH_AUTH_SOCK` and, on day two, `VAULT_GATEWAY_SOCKET` and `VAULT_GATEWAY_TOKEN` for the current session; the only source of gateway tokens |
| `kexat request <ref> --purpose P --reason TEXT [--id REQUEST_ID] [--wait SECONDS]` | `request_access` (`--wait` at most 50) |
| `kexat http <METHOD> <url> [-H 'Name: value'] [--data-stdin] [--ref R]` | `http_request` |
| `kexat fill login --page URL [--ref R]` | `fill` (ADR 0052; no submit, PD-84) |
| Signup command (name open, with the signup tool): `--page URL --name N --username U [--length L] [--symbols]` | Signup tool (ADR 0052) |
| `kexat confirm-change <change_id> --accepted\|--rejected` | `confirm_change` (open, PRD OQ-84) |
| `kexat create <place> --name N --kind K [--username U] [--generate] [--header H --prefix P]`, value on stdin | `create_secret` |
| `kexat set-value <ref> (--generate \| value on stdin)` | `set_value` |
| `kexat run [--env NAME=<ref>]... [--stdin <ref>] -- <command...>` | Starts the command as a registered session root; with `--env` or `--stdin`, the **primary hand-over**: the value goes only to the child (F4 RT-5) |
| `kexat reveal <ref>` | `reveal`, last resort, labelled |
| `kexat why` | Recent refusals for this session |
| `kexat mcp` | Starts the MCP shim on stdio |

0.1 (ADR 0059 items 10, 14, 19, 23, 24, 26 and 28; PRD OQ-118, OQ-122, OQ-125 to OQ-127): the table below replaces the one above for the 0.1 release. The output rule and the exit codes stand. A secret value, and an `otpauth` URI, is read only from a prompt that does not echo or from standard input, never from argv.

| 0.1 command | Equivalent (4.5.1) |
|---|---|
| `kexat find <place> [--kind K]` | `find_secrets` |
| `kexat session` | `session` |
| `kexat http <METHOD> <url> [-H 'Name: value'] [--data-stdin] [--ref R]` | `http_request` |
| `kexat create <place> --name N --kind K [--username U] [--generate] [--totp] [--header H --prefix P]` | `create_secret`; `--totp` also reads the `otpauth` URI, on its own line after the value |
| `kexat set-value <ref> --expected-version V` | `set_value` |
| `kexat edit <ref> --expected-version V`, with the fields to change on standard input | `edit_item`; `--expected-version` is Proposed (PRD OQ-161) |
| `kexat delete <ref> --expected-version V` | `delete_item` |
| `kexat restore-version <ref> --version N --expected-version V` | `restore_version` |
| `kexat run [--env NAME=<ref>]... [--stdin <ref>] -- <command...>` | Hand-over (4.5.1), for visible records only; a blind record gives `handover_not_enabled`. It hands over the password of a login, never its TOTP seed. |
| `kexat reveal <ref> [--totp]` | `reveal`; `--totp` asks for the current code |
| `kexat write-headroom` | `write_headroom` |
| `kexat why` | Recent refusals for this session |
| `kexat mcp` | Starts the MCP shim on stdio |
| `kexat import [--format F] <file>`, or `-` for a pipe | Staged import (4.5.1): the import checklist, for the owner in a terminal, by absolute path. `F` is `bitwarden-json`, `1password-csv` or `csv`. The core gets the rows in capped chunks under one import id and commits them all on the final message, or writes nothing; over the import cap it answers `import_too_large`. |

`kexat env`, `kexat request`, `kexat fill`, the signup command and `kexat confirm-change` are absent in 0.1. `kexat list`, which ADR 0059 item 24 names, is left out of the 0.1 table until PRD OQ-160 (Proposed) settles who may run it.

**Root steps (0.1).** These commands are not agent calls and have no MCP tool. The owner runs each one from `zsh -f` as `/usr/bin/sudo "/Library/Application Support/Kexat/bin/kexat" <command>`, types the administrator password, and runs `/usr/bin/sudo -k` right after it. The core serves them only on the owner socket (`run/owner.sock`), only to a peer with euid 0.

| Root command | Input | What it does and shows |
|---|---|---|
| `setup` | Terminal only: the recovery key typed back, and the backup folder | First setup. Shows the recovery key once, on the alternate screen of the terminal (6.2). It stops while automatic login is on, until the owner turns it off |
| `restore` | Terminal only: the recovery key | Restores from a backup, then makes a new recovery key and shows it once under the rules of `setup` (PD-110). It stops at the first gap in the chain and names the records whose latest changes are lost |
| `update <file>` | The package file, streamed to the core | The core hashes the package against the signed manifest and writes it to a core-owned directory; the owner opens only that copy (ADR 0059 item 23) |
| `verify-backup` (name recommended) | Terminal only: the recovery key | `verify_backup` of the ADR 0059 item 19 table |
| `backup-place` (name recommended) | The backup folder | Sets the backup place, stored root-owned |
| `write-limits` (name recommended) | The limit values | Sets the write-limit values, stored root-owned |

A root command answers with text in the owner's terminal, never with a value of a record. `vault_busy`, `storage_error` and `vault_unavailable` (4.12) can answer any of them. The refusals of the root steps that have no code, such as a wrong recovery key, are in the list of unset refusals in 4.12.

Uninstall and remove-everything run only from the separate root tool `kexat-uninstall` (6.19, 0.1 note).

### 4.7 SSH agent

F4 6.7 applies, with these changes:

- Socket path `run/ssh/agent.sock`; node ACL for the owner uid (3.8).
- Messages served: `REQUEST_IDENTITIES`, `SIGN_REQUEST`, `EXTENSION` with `session-bind@openssh.com` and `query`. Everything else `SSH_AGENT_FAILURE`.
- Sign-time rules 1 to 11 of F4 6.7.2 unchanged, except rule 9: **RSA keys are never agent-usable.** RSA SSH keys from Bitwarden are imported owner-only (not listed to agents), and Kexat offers a fresh Ed25519 key for the owner to register (F2 ruling, F2 RT-6, PD-15). This narrows PD-12 for RSA (accepted as PD-39). Agent-usable imported keys are Ed25519, signed with `ed25519-dalek` (ADR 0045). ECDSA P-256, P-384 and P-521 keys were agent-usable under CryptoKit; the ADR 0045 set has P-256 for signature verification only and nothing for P-384 or P-521, so ECDSA signing has no allowlisted library. Until an ADR adds one, or PRD section 21 decides otherwise, imported ECDSA keys are treated as owner-only like RSA keys (fail closed); this further narrows PD-12 and is open, with how owner-only items fit the one-level rule, as PRD OQ-61.
- Bind verification needs the server host key's algorithm. The ADR 0045 set verifies Ed25519 and ECDSA P-256 host keys; a bind signed by an RSA, P-384 or P-521 host key cannot be verified with it and is refused (fail closed) until an ADR adds a verifier. Open item for M0.
- Host-key trust sources and labels unchanged (F4 6.7.3). `known_hosts` is never a trust source.
- `ControlMaster` reuse is documented as after-access misuse (F4 RT-19).

### 4.8 Native messaging and browser (ADR 0052)

In the first release, built last, after the SSH signing work and the courier (PD-63; ADR 0052, accepted 2026-12-12 by PD-93, pending SA/S-11, F1/SP-16 and the re-scoped browser spikes; ADR 0052 supersedes ADR 0046 in part). ADR 0023, ADR 0026 and ADR 0040 stay superseded; their designs are the starting point, re-decided under ADR 0043 and ADR 0044 as below. Fill and signup send nothing through the courier, and the core still contacts no website.

#### 4.8.1 Channel

The extension talks to the native messaging host (3.6) over native messaging; the host talks to the core over the fill socket (4.1) in flat capped frames (4.3), which the core treats as hostile. F4 6.8.1 and 6.8.2 messages (`locate`, `fill`, the passkey request) are the starting point; their exact frames are set with the fill work. The core accepts a `locate_result` or `fill_result` only for an outstanding request id; nothing a host sends can widen a request (F4 6.8.2). Each password fill, and each re-fill of a pending signup value, is bound one to one to a single-use agent request id from `run/agent.sock` (ADR 0019), consumed once, and delivered to one host connection only; the host never starts a fill (ADR 0052 (h)). With several host connections and no pin, which one receives is the open part of channel pinning below. The binding does not stop a program of the owner account that makes the agent request itself, through the genuine CLI, and starts the host by hand to receive the fill (PD-75). The core records, for each connected host, its parent program as read at admission and shows a Kexat window notice (not an alert; FR-19 reserves alerts for the cut-off) when two channels are connected (F4 RT-2, RT-3).

**Parent-process check (PD-78 (b)).** The bridge admits only a caller whose parent process is the genuine Chrome, checked against Chrome's own code signature through the one reviewed unsafe crate. It is an added guard and no claim is made for it: it stops a host started directly from a shell; it does not stop a program that starts its own Chrome or drives one, and whether the core can read and check it reliably is UNVERIFIED until SA/S-11.

**Extension protocol version (OPE-08).** The extension's first message carries `proto`; the core applies the same range policy as on its listeners (4.1: current and previous version) and answers `client_outdated` outside it, which the extension shows as "update Kexat or the extension". Whether an unpacked extension can keep a fixed extension id through a manifest `key`, and whether another extension can claim it, is UNVERIFIED until SA/S-11 (ADR 0052 (i)); test builds have their own id and their own manifest under the test identity (3.13).

**Ask fill channel pinning (SA-D18, review SEC-01; re-decided in ADR 0052 (j), recommended, not decided).** Free website logins are deliverable to any admitted host connection (PD-75, stated). For an Ask secret, recommended:

1. When a `use` grant for a login is created (6.5 step 6; no grant ever serves a passkey signature, PD-91, 4.8.3), the core records the set of **qualifying channels** connected at that moment: host connections whose parent is the genuine Chrome, checked against Chrome's own code signature. The grant is pinned to that set, identified by the parent browser process (pid plus start time), not by the native-messaging port, so an MV3 service-worker restart that reconnects the same browser process keeps the pin.
2. A fill under that grant sends `locate` and `fill` only to channels in the pinned set. A channel whose parent is a different process never receives an Ask value, even if it is the only one connected; the agent gets `browser_not_connected` and the log entry records the refused channel's parent.
3. If no qualifying channel was connected when the grant was created, the grant cannot be used for fill (`browser_not_connected`); the agent connects the browser and asks again.
4. The Kexat window log entry of every Ask fill shows the delivering channel's parent.

Residual, stated: the parent is read, not proven, and may be racy; a process that was already connected as a qualifying channel when the owner approved, or that launches a real Chrome binary as the host's parent (T-109), is pinned with it. Until a pin is shown to hold, the public wording keeps the broad form of PD-75: any program of the owner account can obtain an Ask website login while any session's approval for it is live. The claim wording is owned by SECURITY_ARCHITECTURE section 11.

#### 4.8.2 Fill rules (changes to F4 6.8.3; PD-84)

- **Site match is the exact recorded host**, plus extra hosts the owner records in the place (ADR 0051). Registrable-domain (base-domain) matching and submit after fill are open as PRD OQ-85: until maintainers decide them, logins fill on the exact recorded host only and Kexat does not submit the form.
- The exact-host tab targeting of ADR 0023 returns unchanged: exactly one tab must match, else `ambiguous_page` or `no_matching_page`.
- Signup fills the generated password only when the top-level frame and the field's frame are both `https` and both on the exact host the agent named; otherwise it fills nothing (ADR 0052 (d)). The pending value may be filled again into the same recorded origin until the owner confirms or removes the record, each re-fill under its own single-use request id and the record's guard level (PD-77 (c), PD-83; OQ-87).
- Every fill reply carries the "agent can see this" label, the item's current version gets the agent-exposed flag, and the Ask screen carries its warning (PD-22, PD-84); the log records the site and outcome, never values.
- Rate limits: 30 fills per session and 120 vault-wide per hour, re-fills included (PD-84, ADR 0028 amendment of 2026-12-11).
- Remote Login: Free hand-over and fill to non-console audit sessions are off by default; an owner setting turns them on; every request logs its audit session (F4 RT-18, decided as PD-35 d; ADR 0030 amendment of 2026-12-11).
- Authenticator code (TOTP) fill and password change by agents are later, on demand (PD-70). Email confirmation links, CAPTCHAs and phone codes are never Kexat's job (PD-65 (d), FR-48).

#### 4.8.3 Passkeys (changes to F4 6.8.4; PD-66, PD-74, PD-79)

Passkeys are in the first release through the extension, built last (PD-66): the vault holds the private key and signs, and the key never leaves the vault and is never handed over. No passkey signing is built before an ADR adds the signing algorithm to the ADR 0045 set, with test vectors from independent implementations and the internal review of ADR 0042 (ADR 0052 (k)). Stated limit (PD-66): the bridge can be imitated by any program of the owner account, so the vault cannot verify which website asks, and a passkey here is no stronger than a password; the guard level with Touch ID is the only real guard.

The core acts as the WebAuthn client over the values the extension claims, and applies, with test vectors (F4 RT-4), these checks as added guards, never as verification of the site:

- `rpId` must equal, or be a registrable domain suffix of, the effective domain of the claimed origin.
- The core builds `clientDataJSON` itself (`type`, `challenge`, `origin`, `crossOrigin`, `topOrigin`).
- Cross-origin frames are refused unless the top-level page delegated `publickey-credentials-get` (as reported by the extension).
- `allowCredentials` is honoured. User verification is asserted only when Touch ID actually happened for that signature, so never on Free (PD-79 (a)); this is a guard and stays unchanged (PD-90). A Free passkey sets the user-presence flag (UP) on its signatures, on the reading that the agent is the account's user (PD-90, technical lead's ruling of 2026-12-12, closing PRD OQ-92; ADR 0052 (l) as amended 2026-12-12). Stated limits: no presence test by a person happens on Free, so the flag reports the agent's action (WebAuthn requires the authenticator to test presence on every sign-in, VERIFIED, research R4 P1, so this departs from the specification); a site that requires user verification refuses an agent acting alone, which is accepted; how relying parties treat user presence without user verification is UNVERIFIED and is observed by SA/S-11 item (12), and no claim is made that sites accept it. Free stays offered for passkeys.
- The popup shows the website name and the relying party in the agent-written area with the fixed label meaning "claimed, not verified" (PD-65 (c), ADR 0011 amendment of 2026-12-11), never as Kexat's own record.
- The bridge's parent-process check applies (PD-78 (b)), as an added guard with no claim.
- A request for a relying party Kexat holds nothing for, and conditional mediation, go to the browser's own flow (ADR 0052 (c)).
- **Creation (PD-74 as amended by PD-89; ADR 0052 (m) as amended 2026-12-12).** With the setting "accounts created by agents start as Free" on, an agent creates a passkey with no Touch ID and it starts at Free. With the setting off (the default), creation needs one Touch ID through the approval statement with the website name marked as claimed, and the passkey starts at Ask. Every creation that arrives through the bridge is classed as created by an agent, since a page request carries nothing that tells an owner registration from an agent's (PD-89, closing PRD OQ-93); so, with the setting on, a passkey the owner registers through the page also starts at Free with no Touch ID, a stated limit (PD-94). Stated limits (PD-89): (a) Free means usable by every agent and every program of the owner account through the bridge, not only by the agent that created it (PD-75, PD-80); (b) "an agent created the record" is not "the agent owns the account": an agent that drives a browser in which the owner is logged in can add a passkey to the owner's real account, and the vault cannot tell; the real guard is which browser profile the owner hands to an agent.
- **Imported passkeys (PD-79 (b)).** A passkey item imported from Bitwarden becomes usable only after the owner confirms its site with Touch ID; until then it gives the same reply as an unknown place.
- **Levels (PD-65 (c)).** The owner chooses Free, Ask or Never; Free signs with no popup, after the owner has seen the plain warning that any program of the owner account can obtain signatures through the bridge (PD-80); Ask needs the owner's Touch ID for every signature (PD-91). Stated limit (ADR 0052 (h)): an imitating program obtains signatures for any relying party it claims at any time on Free. Rule, since it only adds a guard and log before act carries over (ADR 0019): every passkey signature, Free included, is logged before it is returned. A page request has no agent session, so a grant cannot be bound to the session that asked; decided (PD-91, 2026-12-12, closing PRD OQ-88; ADR 0052 amendment of 2026-12-12): a grant never serves a passkey signature, so the once-per-session approval of PD-52 does not apply to passkey signatures, and every Ask passkey signature needs its own Touch ID. Free passkeys are unaffected. The recommended matching of a signature to a pending agent request id was not taken.

### 4.9 Blind HTTP egress (`http_request` through the courier)

Under ADR 0050 the core runs every check and the courier (3.14) builds and sends the request; the core opens no outbound connection. Every rule below carries over unchanged; what moved is where the TLS and HTTP code runs. Nothing about API keys is called blind until F2/S-6 and SA/S-10 pass and results are published (PD-25, NFR-10).

#### 4.9.1 Request construction

Every outbound request is built from parts (F2 RT-4), the core checking the parts and the courier building the request from them and the record: scheme `https`, host and port from the owner record (never agent bytes), path and query from the helper after the core's grammar check, method from an allowlist (`TRACE` and `CONNECT` refused; proposed list, ADR 0020 amendment of 2026-12-22 on methods: exactly `GET`, `HEAD`, `POST`, `PUT`, `PATCH` and `DELETE`, in upper case), headers from a parsed model. Agent `Authorization`, `Proxy-Authorization`, `Cookie`, the recorded header, `Vault-*`, hop-by-hop, `Forwarded`, `X-Forwarded-*`, `Host`, `Content-Length`, `Transfer-Encoding` and `Expect` are dropped (proposed, ADR 0020 amendment of 2026-12-22 on header names: `Accept-Encoding` too, and the ten names that "hop-by-hop" means); framing is the core's own (F4 RT-15). `Accept-Encoding: identity`. Exactly one injected header as recorded (PD-25). Redirects never followed; a 3xx is returned with `redirect_location`. One fresh courier process and one fresh connection per request, with no connection reuse (PD-69); the earlier pooling of up to 4 connections per (session, secret) pair is gone, an accepted cost that SA/S-10 measures. No upstream connection is shared across sessions or secrets (F4 RT-15).

0.1 (ADR 0059 item 27): with no parser helper, the core's one strict decoder checks the method allowlist and the body cap, each with a typed error, and parses no header bytes and not the path and query, carrying them as length-capped opaque fields. The courier's writer alone checks the dropped-header list and the injected header rule, at send time per job (ADR 0057 amendment), and the path and query grammar (ADR 0057, still Proposed as a dependency; ADR 0050). The ADR 0059 amendment of 2026-12-23 on the injected header rule (Proposed) adds a check of the injected header rule by the core at record save, and the writer's check at send stays. Host, port, scheme and the private-address flag are fixed together by the record; an agent cannot set the private flag in 0.1 (PRD OQ-124). Where the text above says a listed header is dropped, 0.1 refuses the job with a typed error: the header is not dropped and the job is not sent (ADR 0057 amendment of 2026-12-21).

**Injected header rule (review SEC-07).** The recorded header name is `Authorization` or matches `^X-[A-Za-z0-9-]{1,48}$`, excluding `X-Forwarded-*`, `X-Real-IP` and `X-Original-*`, or is on the reviewed list of vendor API-key headers (SEC 4.8; its four entries and the exact refused names are in the ADR 0020 amendment of 2026-12-22 on header names, Proposed); framing and hop-by-hop headers, `Host`, `Cookie`, `Referer`, `User-Agent`, `Origin`, `Forwarded` and `Via` are refused. The prefix is printable ASCII with no control characters, at most 32 bytes. The rule applies to agent suggestions (`create_secret`) and to owner edits (`set_injection`, 6.20).

**Egress limits (REL-09).** At most 8 in-flight egress requests per session and 32 vault-wide, then `vault_busy`; the courier cap with its per-session share comes in addition (3.14, PD-85). Request body at most 1 MiB. Total deadline 55 seconds from the moment the request joins the courier wait to the last byte, the wait counted (so `http_request` stays within the bound of 4.9.1 and the client timeout) and an idle timeout of 20 seconds after the first byte; on either, the courier closes the upstream connection, wipes the value and exits, and the core closes the job connection and returns `upstream_error` with a timeout reason (the log entry already committed stays, stating that the upstream outcome is unknown). The core's egress memory is bounded by these caps: 32 in flight times (1 MiB response plus scrubber window plus request body) is under 100 MiB worst case, stated in 9.2.

#### 4.9.2 Primary engine (open, ADR 0020 amendment; ADR 0057 proposed)

Which TLS and HTTP stack the courier uses is not decided. The ADR 0020 amendment of 2026-12-09 (decided at M0, with its own ADR under the dependency rule of ADR 0044) weighs rustls with a RustCrypto crypto provider and an allowlisted HTTP client crate against Apple's TLS through a small FFI layer in the platform crate (3.13); ring and aws-lc-rs are rejected for the cryptography set (ADR 0045), and no async runtime is admitted (ADR 0055): a client that needs one amends ADR 0055 for the courier alone, with the runtime's own admission under ADR 0044 (ADR 0055 Decision item 11). The chosen crates are linked into the courier only, never into the core (ADR 0050, ADR 0044 amendment of 2026-12-11). Whichever is chosen must give an ephemeral configuration, system trust, and no cookies, cache or credential storage (F2 6.1); it must show that it can dial a given, checked address while validating the recorded host name, so the dial-time pin of 4.9.3 step 1 holds on every path (ADR 0050); and it is valid only if spike F2/S-6, re-scoped to the courier, passes, including: `Authorization: Bearer` and `Basic` sent byte for byte across HTTP/1.1 and HTTP/2, repeated requests, after a 401 and with redirects refused, on macOS 15, 26 and 27 (F2 RT-3, F4 RT-1). Proposed with ADR 0057, pending maintainers: the stack is the courier's own HTTP/1.1 request writer and response decoder (the shape of 4.9.3) over `rustls`, with Apple trust evaluation and its network fetches turned off and a cryptography provider for maintainers to choose; the rejection of ring and aws-lc-rs is read as scoped to the core's cryptography set, the courier's provider being chosen by the client ADR (ADR 0045 amendments of 2026-12-11 and 2026-12-13); and the HTTP/2 condition above is read as byte-for-byte injection over every HTTP version the client speaks, which is HTTP/1.1 only, with F2/S-6 showing that HTTP/2 and upgrades are refused (ADR 0020 amendment of 2026-12-13). The same proposal reads elsewhere in this document as follows: in G6, if maintainers choose a C cryptography provider for the courier, "the only C compiled at build time" holds for the core's binaries, not for the workspace build; SA-D3's shape becomes the courier's engine; under the `fields` job of 4.3 the courier parses no URL, since host, port and server name come from the record and the request-target from the parts the core checked, so no second URL parser exists whose reading could differ; the `http_resp` job is removed; and in Appendix C, SA/S-3 becomes a co-gate with F2/S-6, with the courier decoding the responses.

On this path the HTTP stack parses upstream response framing inside the courier, never in the core (ADR 0050, review SEC-11). To narrow that: any response whose `Content-Encoding` is not identity is refused as `unscannable_response`; HTTP/3 is disabled (whether Alt-Svc upgrades can be fully disabled on the chosen stack is UNVERIFIED); a hostile-response corpus is added to F2/S-6. The residual "the HTTP stack parses upstream bytes in the process that holds the VMK" is replaced by "a compromised courier reaches the value of its own job (isolation from concurrent couriers UNVERIFIED until SA/S-10 item (11) passes) and the network, and can re-encode an echo past both scrubbers" (3.14; SECURITY_ARCHITECTURE 13.1, threat T-007).

#### 4.9.3 Fallback engine (SA-D3), decided now

If S-6 fails, this shape runs in the courier, not the core (ADR 0050); whether the `http_resp` helper job and the rest of this shape survive in another form is open with the courier's client choice. Step 1 (the private-address check and the dial-time pin) is a requirement on the courier on every path, not only this one (ADR 0050). Proposed with ADR 0057, pending maintainers: this shape is the courier's primary engine, not a fallback, with response framing decoded by the courier's own code, and the `http_resp` helper job does not survive.

1. The courier resolves the recorded host, refuses loopback, private, link-local and metadata ranges unless the owner recorded the host as private, and dials the chosen address with the TLS stack of 4.9.2, server name and certificate validation set to the recorded host, and never resolves again for that job. This gives a real dial-time pin. SA/S-10 tests a recorded host whose answer is private or turns private between check and dial.
2. The courier serialises the HTTP/1.1 request bytes itself from the parsed model (serialisation, not parsing).
3. The raw response bytes after TLS are decoded (status line, headers, `Content-Length` and chunked framing) outside the process that holds the VMK: in the earlier shape by an `http_resp` helper job; under ADR 0050 by the courier, which needs no helper job, where it runs being open with the client choice (ADR 0057, Proposed: the courier's own code, in a crate that forbids `unsafe`). Any `Content-Encoding` other than identity is refused as `unscannable_response`.
4. The courier removes `Set-Cookie` and any upstream `Vault-*` response header (ADR 0020 amendment of 2026-12-11) and scrubs the headers and the decoded stream with the non-trapping reader; the core repeats both over the courier's decoded reply (4.9.4).
5. HTTP/1.1 only on this path; one connection per request.

Reason: keeps upstream-shaped framing out of the process that holds the VMK (F2 ruling: an echo endpoint makes upstream bytes agent-shaped), a property ADR 0050 now applies to the whole egress path, and keeps a real dial-time pin. Cost: as measured by SA/S-3, re-scoped to the courier. Residual: a compromised courier that sees an echoed key could re-encode it to evade both scrubbers; this needs a bug in the courier's TLS or HTTP code (3.14).

#### 4.9.4 Scrubbing

Run twice: by the courier over the upstream reply, and by the core over the courier's decoded reply before any byte reaches the agent (ADR 0050); the core no longer sees the raw upstream bytes, so T-037's reliance on the core scanning them no longer holds. As the ADR 0020 amendment of 2026-12-11 restores from F4 6.5.1, over the response headers and the body: raw, base64, base64url (padded and unpadded), percent and JSON-escaped forms; the base64 and base64url forms at all three byte alignments and lower-case and upper-case hex, of the value and of the full injected header line (ADR 0020 amendment of 2026-12-11 on alignments, Proposed); every form is defined exactly, with the `[hidden]` marker and a shortest API key of 8 bytes, in the ADR 0020 amendment of 2026-12-22 on the exact forms (Proposed, PRD OQ-154); carry-over window across chunks, flushed early when the trailing bytes cannot begin any encoded form (F4 RT-19), except that a base64 character that may stand next to a match is held back too (ADR 0020 amendment of 2026-12-22 on the exact forms, Proposed); `scrubbed: true` on the reply. Stated limit: transformed echoes are not caught.

### 4.10 Gateway (day two, contract only)

F4 6.5.2 to 6.5.4 apply to the Unix socket only. Removed: the TCP listener, the `Host` rules for TCP, and every statement about ports. Token minted per session, returned only by `kexat env`, sent in `Vault-Token` or in place of the key in the recorded header. `Origin` present or `Sec-Fetch-Site` other than `none` is refused (defence in depth; browsers cannot reach a Unix socket). Request heads parsed in a per-connection helper job. When it is designed, the gateway sends through the courier too (ADR 0021 amendment of 2026-12-11); it stays day two and design only.

### 4.11 age encryption interface (ADR 0045)

- **Encrypt** (snapshot, change delta or closed log segment): the core streams the plaintext ustar archive through the `age` crate's encryptor to the single recipient held in memory and writes the ciphertext to a core-owned temporary file in `tmp/`. No key material is in argv, the environment or a file.
- **Decrypt:** the core derives the identity from the typed recovery key in memory (5.2) and streams the ciphertext through the crate's decryptor. The plaintext archive and its JSON members are parsed in the helper's `restore` job (4.3, DP-1), and the core verifies `manifest.hmac` over the returned boundaries before using any field.
- **Post-encrypt check:** the core parses the age header (text lines up to `---`) and requires exactly one stanza, of type `mlkem768x25519`.
- **Cross-check:** format tests encrypt with the crate and decrypt with the pinned Go reference binary, and the reverse (ADR 0045). The reference binary's `age -d -i -` form (identity on standard input; VERIFIED 2026-12-07, F5 10.1) is also the documented emergency decrypt path (5.4).

### 4.12 Refusal and status vocabulary

Merged vocabulary (normative; supersedes F4 6.9). Codes are fixed, vault-written and identical across faces. Messages never contain values, usernames, notes or custom fields (PD-10). Every refusal is logged (aggregated per 5.5).

| Code | Kind | Message (exact text; placeholders in angle brackets) | Counts toward cut-off | Exit |
|---|---|---|---|---|
| `granted` | status | "Approved until `<time>` for this session." | a signed yes resets the count | 0 |
| `changed`, `confirmed`, `not_confirmed` | status | States the result and the version number where relevant | no | 0 |
| `pending_owner` | status | "Saved. The owner has not reviewed it yet. If it is an Ask secret, its first use asks the owner at the Mac." (text changed with PD-83, since a record an agent created is not unusable while pending; exact wording recommended) | no | 0 |
| `awaiting_owner` | status | "Waiting for the owner to approve at the Mac (up to 5 minutes). Call again with request_id `<id>`." | | 6 |
| `queued` | status | "Another approval is on screen. This request is queued and expires in 15 minutes if never shown. Call again with request_id `<id>`." | | 6 |
| `invalid_request` | error | Schema detail | no | 2 |
| `nothing_available` | refusal | "Nothing here is available to agents; ask the owner." | no | 3 |
| `wrong_place` | refusal | "This secret is recorded for a different place. Kexat uses it only at its recorded place." | no | 3 |
| `denied` | refusal | "The owner denied this request. Do not retry unless the owner asks you to." | yes | 4 |
| `no_answer` | refusal | "No answer from the owner within 5 minutes. This is not a denial. Ask the owner before trying again." | yes, unless never shown (C-2) | 5 |
| `vault_locked` | refusal | "Kexat is locked. It locks every time it starts and when the owner seals it (PD-64), and opens only when the owner unlocks it with Touch ID at the Mac. Every request, Free included, waits until then." The way back (Touch ID, or a restore from backup) is explained only in the Kexat window, never to agents (IND-14). | no | 7 |
| `approvals_paused` | refusal | "Approval popups are paused because 3 requests in a row ended without a yes. Free secrets still work. Only the owner can resume popups, in the Kexat window." | no | 8 |
| `touch_id_unavailable` | refusal | "Ask approvals need Touch ID at this Mac, and Touch ID was not available, so this request could not be approved. Free secrets still work. The owner must restore Touch ID (built in, or Apple's Touch ID keyboard connected and paired). A Mac without any Touch ID cannot use Ask at all." | yes if a popup was shown; no when the app reports no biometric hardware at all, which ends the request at once without a popup (PD-40) | 9 |
| `approval_required` | refusal | "This is an Ask secret with no current approval for this session (approvals last at most one hour and end with the session). Call request_access first." | no | 10 |
| `handover_not_enabled` | refusal | "The owner has not allowed this secret to be handed over. Use it through Kexat instead." | no | 11 |
| `no_second_step` (website fill, ADR 0052) | refusal | PD-17 text (6.9) | no | 12 |
| `ambiguous_secret`; with website fill (ADR 0052): `ambiguous_page`, `no_matching_page`, `browser_not_connected`, `fill_failed` | refusal | Names the problem and the fix | no | 12 |
| `unsupported` | refusal | "This secret cannot be used through Kexat this way. Only the owner can allow a labelled hand-over." | no | 13 |
| `upstream_error`, `bad_host`, `invalid_token`, `forbidden_request`, `unscannable_response` | error | Technical detail only | no | 13 |
| `session_required` | refusal | "This call is not part of a lasting agent session, so an approval could never be used by your next call. Use Kexat's MCP server, or start your agent with `kexat run -- <command>`." | no | 14 |
| `rate_limited` | refusal | "Too many requests from this connection, this session or this Mac's agents. Wait `<retry_after_s>` seconds and try again." | no | 15 |
| `agent_write_limit` | refusal | "The vault-wide limit on agent changes has been reached. Ask the owner." (TM 11.1) | no | 16 |
| `vault_busy` | refusal | "Kexat is busy. Try again in a few seconds." | no | 17 |
| `storage_error` | refusal | "Kexat cannot record this use right now, so it did not perform it. Ask the owner to check the Mac's free disk space." | no | 18 |
| `client_outdated` | refusal | "Kexat was updated. Restart this agent session so it uses the new Kexat program." | no | 19 |
| `vault_unavailable` | refusal, emitted by the shim or CLI itself (REL-07) | "Kexat is not running or did not answer in time, so the result of this request is unknown. Ask the owner before retrying a change." | no | 20 |
| `owner_away` | refusal (PD-29) | "The owner is away from the Mac (the screen is locked), so this Ask request cannot be approved now and no popup was shown. Free secrets still work. You may ask again after the owner returns." | no | 21 |
| Courier busy (a name such as `courier_busy`, recommended; ADR 0050, PD-69) | refusal, outside the PD-10 refusal set | Fixed text set with the code, meaning: Kexat's sending process is busy, the request was not sent, try again in a few seconds | no | 22 (recommended) |
| Reply withheld (a name such as `reply_withheld`, recommended; PD-82) | status, outside the PD-10 refusal set | Fixed text set with the code, meaning: the request was sent, its reply is withheld because Kexat was sealed or restarted, and its outcome is unknown; check before resending. For 0.1 the text below replaces this meaning | no | 23 (recommended) |
| Signup match (name set with the signup tool; PD-73) | refusal | Fixed text set with the tool, meaning: a Free or Ask record with this site and username already exists | no | 24 (recommended) |

`owner_away` and the immediate `touch_id_unavailable` (4.4 step 7) are given only for Ask secrets, whose names and levels agents can already learn (PD-10), so they say nothing about Never secrets; stated limit: `owner_away` tells an agent that the owner is away (PD-29). While the core is `degraded` (7.1) every agent request answers `vault_locked`, and so does every agent request while the vault is sealed (PD-64). The courier-busy reply, the reply-withheld code and the signup-match refusal are not refusals of the PD-10 set and never replace one: the core gives the reply-withheld code only after every check of 4.4 has passed and the request was sent (for 0.1 `kexat` also makes it itself, without knowing either, see below); the busy reply too, since the wait starts only after step 8 (3.14); and the third only for a Free or Ask record, whose name agents can already learn (PD-73). The reply-withheld code is distinct from `vault_locked`, because a refusal tells the agent that nothing was sent and invites a duplicate of a non-idempotent call (ADR 0048, PD-82).

0.1 (ADR 0059 items 24 and 27, ADR 0060, Proposed): `private_address` and `owner_channel_busy`, which the wire format numbers, have no row above, the reply-withheld code gets a text that also fits when `kexat` makes it, and the signup-match refusal gets a name and a text for the one case that 0.1 has (PRD AC-85). The names `private_address`, `reply_withheld` and `signup_match`, the texts and the exit codes are recommended. None of the four, nor `version_conflict` below, belongs to the PD-10 refusal set or replaces a refusal of it: `version_conflict` is given only after steps 1 to 7 of 4.4 have passed, and `private_address` only after all of 4.4 has.

| Code | Kind | Message (exact text; placeholders in angle brackets) | Exit |
|---|---|---|---|
| `private_address` | refusal | "Every address of the recorded host is a private or local one, and this record does not allow that, so the request was not sent. Ask the owner." | 13 |
| `owner_channel_busy` | refusal, on the owner socket only (4.1) | "Another owner step of Kexat is connected, reported as process `<peer_pid>`, program `<peer_path>`. Let it finish, then run this step again." When the core could not read the path, `<peer_path>` is the word unknown. Each byte of the path outside 0x20 to 0x7E is shown as `?`, so a path cannot send control codes to the terminal | 17 |
| `reply_withheld` | status | "Kexat did not deliver the reply. The request may have been sent, and its outcome is unknown. Check the outcome before you send it again." | 23 |
| `signup_match` | refusal | "A record with this site and username already exists, so nothing was created and no password was generated." | 24 |

`kexat` makes the reply-withheld code itself when an `http_request` ends without a valid reply after its whole frame was written (4.1). A refusal frame that decodes counts as a valid reply: its code, `client_outdated` or `invalid_request`, is reported as received, since the core refused the frame before step 2 of 4.4 and sent nothing (ADR 0060, Proposed). When `kexat` makes the code itself, it knows neither whether the checks of 4.4 passed nor whether the request was sent, so the code tells the agent nothing about the record.

0.1 (ADR 0059 items 10, 11, 22, 24 to 26 and 28; PRD OQ-118 to OQ-120, OQ-122, OQ-123, OQ-126): the 0.1 release also adds the codes of the first table below and gives in the second table below the 0.1 text or use of each code that differs in 0.1. `clock_error` follows the ADR 0045 amendment for TOTP and waits for it, as the TOTP call does (4.5.1). A code that none of the three 0.1 tables names keeps its text and exit code. There is no cut-off in 0.1, since there are no popups.

| New 0.1 code | Kind | Message (exact text; placeholders in angle brackets) | Exit |
|---|---|---|---|
| `version_conflict` | refusal | "This record changed after you read it, so nothing was written. Read its current version, then decide whether your change still applies." | 25 |
| `storage_full` | refusal | "Kexat's storage for records is full, so nothing was written. Saved secrets still work. Ask the owner." Given at the retained ceiling C; nothing is pruned. | 26 |
| `import_too_large` | refusal | "This import has `<rows>` rows and `<bytes>` bytes. The limit now allows `<rows_left>` rows and `<bytes_left>` bytes. Nothing was imported." | 27 |
| `remote_session` | refusal | "This session is not at the Mac's own screen, so Kexat does not hand over or show a value here. API keys used through Kexat still work." | 28 |
| `clock_error` | refusal | "The clock of this Mac is out of range, so Kexat made no code. Ask the owner to check the date and time." | 29 |

| Code | 0.1 text and use |
|---|---|
| `changed` | Also the status of a create, an edit, a delete and a restore |
| `vault_locked` | "Kexat cannot open its vault now, so it refuses every request. If this does not stop, ask the owner to check Kexat at the Mac." |
| `handover_not_enabled` | "This secret is blind: Kexat never returns its stored value and never hands it over. Use it with http_request." |
| `ambiguous_secret` | "More than one record covers this host. Call again with the ref of the record to use." |
| `unsupported` | "This secret cannot be used through Kexat this way." |
| `agent_write_limit` | "A limit on agent changes has been reached, so nothing was written. Check write_headroom before you try again." Given for the limits on writes in 24 hours, per minute and per session, for the daily byte budget, for the undo budget and for the size of one value, which `write_headroom` gives as `value_max`. |
| `storage_error` | Text unchanged; also given when the free-disk floor refuses a new write |

These codes are never given in 0.1: `granted`, `confirmed`, `not_confirmed`, `pending_owner`, `awaiting_owner`, `queued`, `denied`, `no_answer`, `approvals_paused`, `touch_id_unavailable`, `approval_required`, `session_required`, `owner_away`, `invalid_token` and the website-fill codes.

**Every refusal ADR 0059 names.** The first table below gives the refusals that have a code in this section. The second lists every refusal that has none in any record.

| Refusal (ADR 0059 item) | Code | Exit |
|---|---|---|
| Hand-over or `reveal` of a blind record (10, 28) | `handover_not_enabled` | 11 |
| Client below the floor or outside the protocol range (12) | `client_outdated` | 19 |
| Malformed or over-cap request (12), a request that carries the private flag (27), TOTP parameters outside the accepted set | `invalid_request` | 2 |
| Method outside the allowlist, a field over its length cap or a body over its cap (27) | `invalid_request`: the item asks for a typed error and names no code; this is the existing code whose meaning fits | 2 |
| Host the strict parser refuses at create or in an import row (26) | `bad_host` | 13 |
| The three checks of the courier's writer (27) | `forbidden_request` | 13 |
| Match by host alone on more than one record (24) | `ambiguous_secret` | 12 |
| Write limits per minute, session and day, the byte budget and the undo budget (22, 25) | `agent_write_limit` | 16 |
| Free-disk floor (22) | `storage_error` | 18 |
| Generated password for a site and username that a record already has (10) | `signup_match` (recommended) | 24 (recommended) |
| Stale `expected_version` (24) | `version_conflict`: the item fixes the name; the text and exit code are recommended here | 25 |
| Retained ceiling C (22) | `storage_full` (recommended) | 26 (recommended) |
| Import over its cap (26) | `import_too_large` (recommended) | 27 (recommended) |
| Hand-over, `reveal` or return of a visible website password, or (recommended in item 10) of a current TOTP code, over Remote Login (10) | `remote_session` (recommended) | 28 (recommended) |
| Clock out of range for a TOTP code (M2; ADR 0045 amendment, TOTP for 0.1) | `clock_error` (recommended) | 29 (recommended) |

No ADR or PD row sets a name, a text or an exit code marked recommended, or the 0.1 texts of the table of changed codes above; they need a ruling.

| Refusal with no code, text or exit code in any record | ADR 0059 item |
|---|---|
| FileVault is off at install | 2 |
| Automatic login is on at setup | 20 |
| Standard input or standard output of setup is not a TTY | 20 |
| The recovery key typed back does not match | 16, 20 |
| Wrong recovery key at restore or `verify-backup` | 16, 19 |
| A peer on `run/owner.sock` whose euid is not 0 | 16, 20 |
| A backup file whose `.hmac` member fails, or whose age header or ustar framing is malformed or over its cap | 12 |
| Restore stops at the first gap and names the lost records | 21 |
| Update manifest whose signature fails | 12 |
| Update package whose hash does not match the manifest | 23 |
| Password-protected Bitwarden export | 13 |
| Import file in a format 0.1 does not read | 14 |
| Import file that is malformed or over a parser cap | 13, 15 |
| Import path that is a symlink, is not a regular file or has more than one link | 26 |
| `-` given while standard input is not a pipe | 26 |
| Import with an ambiguous column mapping | 26 |
| Final import message whose hash does not match the staged set | 26 |
| Import file that could not be deleted (a report, not a refusal) | 26 |
| A secret value given in argv | 28 |

Each of these stops the step it names, except the report. Its code, text and exit code need a maintainers' ruling through PRD section 21; none is chosen here.

---

## 5. Data architecture

### 5.1 Entities

From F5 6.3, with the changes the rulings and red-team items require. Entities, not schemas. [ADR 0051](../adr/0051-vault-record-structure.md) is the one home of the record structure: the fields of each type, which sit inside the sealed payload, which an agent can read, and the six rules that bind every field (a record is data only and never executed; each version sealed on its own; a secret bound to its place of use; the injection point owner-only; agent-readable and owner-only fields; nothing overwritten). The Item, Item version and Place of use rows below are read through it, and where they differ ADR 0051 wins.

| Entity | Key contents | Notes and sources |
|---|---|---|
| Vault | vault id (128-bit random), schema version, key epoch, owner uid, trust anchors (5.2), backup recipient, K_auth, wrapped K_val (F5 RT-8), current and retired K_name, backup places, agent write limits L-1 to L-3 (TM 11.1), Remote Login setting, the setting "accounts created by agents start as Free" (off by default; when on, everything an agent creates starts at Free: an API key an agent created is usable at once at the host the agent recorded, frozen at creation (PD-88), and a passkey created through the bridge needs no Touch ID and starts at Free (PD-89); turned on only by an owner action with Touch ID, never by an agent; PD-68, PD-72, PD-87), the seal state (form open: recommended a marker committed under 5.3 and cleared in the unseal commit, PRD OQ-65) | One row. Vault id is in every derivation from MK and in every AAD (NFR-06); derivations from the recovery key omit it on purpose, because a new Mac must derive them from the recovery key alone (IND-13). |
| Trust anchors | approval public key and `key_id`, unlock public key, keychain access-group version, owner uid, peer floor, core floor, slot epoch, `pending_epoch` (empty except during a slot rotation, SA-D10), biometry domain-state hash, policy digest, sequence number and entry hash of the latest policy-change log entry, verified heads of closed log segments, anchor MAC | In the encrypted database. Authenticated by SQLCipher's page HMAC and, as the F1 ruling requires, by a dedicated anchor MAC: HMAC-SHA256 under K_anchor (5.2) over the anchors, a canonical digest of every policy row (guard levels, hand-over switches, places, injection headers and prefixes, recorded host keys, fill hosts and match modes, website hosts and passkey relying parties, Remote Login setting, and, recommended, the starting-level setting of PD-68, which ADR 0051 recommends storing with the policy rows), and the named policy-change entry. Updated in the same transaction as each policy change. Checked at every unlock (6.3 step 5), before any request is served (Free included), any approval is accepted or any slot rewritten: the MAC must verify, the named entry must be in the verified chain, and no later policy-change entry may exist. Any mismatch fails closed (F1 RT-4, F1 ruling, review SEC-05). This catches a page-level replay of policy rows, which page HMACs alone do not, because they carry no freshness. Whole-state rollback of database and log together stays the stated T-025 residual. The 0.1 fields and their bytes: ADR 0016 amendment of 2026-12-22, Proposed. |
| Item | item id, type (closed set: API key, SSH key, website login, passkey, card, note, identity; ADR 0051), name (agent-readable, PD-10), guard level, hand-over switch, current version id, created by (owner, agent, import), status (active, pending owner confirmation, deleted), fill match mode (exact host only until PRD OQ-85 is decided; extra hosts in the place; F4 RT-8), injection header and prefix for API keys, optional owner-only expiry date that only shows a reminder and never acts (PD-81); notes and custom fields sit in the sealed payload (ADR 0051) | Owner-only fields per PD-08. For a record an agent created, "pending owner confirmation" means not yet reviewed by the owner, not unusable (PD-83). The owner window lists records agents created apart from the owner's own, from `created by` and status, and unconfirmed ones never mix in (PD-73). RSA SSH keys carry an "owner-only" flag (F2 ruling); how owner-only items fit the one-level rule is open (PRD OQ-61). A deleted item is a tombstone: id, deletion log entry, no payloads, invisible to agents (6.20). |
| Item version | version id, item id, number, created at, origin (owner, agent-typed, vault-generated, import), state (current, pending generated, not confirmed, cleared), creating session, sealed payload, agent-exposed flag and the log entry that set it | Append-only. Pending generated passwords are always versions (F4 RT-6); a signup saves its password as a version in the state "pending generated", which becomes current only when the owner confirms (PD-67). Nothing is overwritten (ADR 0051 rule 6). Whether a vault-generated value that replaces the value of an existing Free record may become current with no popup, against the note that every agent change stays pending, is PRD OQ-84. Clearing removes the payload and keeps a tombstone; the UI says "cleared", never "erased" (F5 RT-16). |
| Place of use | place id, item id, kind (exact API host and port per C-4, with the owner-only flag "recorded as private"; website host or host list, `https` only; passkey relying party id as claimed by the extension; SSH host plus recorded host key and its trust source), status (owner-set, agent-supplied not yet reviewed, imported not yet confirmed, approved), approving log entry | PD-08 as relaxed by PD-83, F4 6.7.3, F2 RT-8, ADR 0051 rule 3. An agent-supplied place of a record the agent created is usable as PD-83 states (4.4 step 5); an imported place, an imported passkey's site included, stays unusable until the owner confirms it with Touch ID (PD-79 (b)). A place is never a pattern: no regular expression, prefix or several-host matching (PD-81). |
| Session | session id, reported program identity, pid and start time of the root, parent chain summary, audit session id, console or not, started, ended | Labels only (PD-03). Root rule in 6.6.2 of F4 plus "nearest ancestor that is not a shell or known wrapper" (F4 RT-13). |
| Approval record | approval id, request id, session, item, kind, statement hash, signature, given at, grant end | For the log. Live grants are memory only. |
| Cut-off state | consecutive no-yes count, active flag, sessions that asked | Persisted (F5 6.3). |
| Log entry | sequence number, time, actor, event type, outcome-dependent fields as fixed-width blobs (item, version, place, reason code), aggregation count and first and last times, approval reference, agent text (capped, marked untrusted), previous hash, entry hash | Section 5.5; bytes, layout version and actor content: ADR 0014 amendment of 2026-12-22, Proposed. |
| Log segment | segment id, first and last sequence, head hash, state (open, closed), ciphertext SHA-256 of its backup file | F5 RT-1 (c). |
| Backup record | file name, kind (snapshot, segment, change delta, marker), epoch, log count, ciphertext SHA-256, size, written at, per-destination acknowledgements, restore-tested at | Drives PD-18 warnings, retention and the F5 RT-5 hash check. |
| Agent write counters | rolling 24-hour count, retained agent-originated records and bytes | TM 11.1. |
| Popup queue, grants, statement store, sessions' helper jobs | | Memory only (C-2, C-3). |

0.1 (ADR 0059 item 24): deleting an item sets status `deleted` and keeps every version payload, which amends the tombstone rule of the Item row for 0.1; the record stays invisible to agent reads except by an explicit restore, which is in place: same item id, same host, same mark, the restored value appended as a new version. A ref resolves to an immutable record id that is never reused after a delete, and a host-only match is refused when more than one record covers the host. A generated (signup) password version is current at once and is committed with full fsync before the value is returned to the agent, because the pending state of PD-67 has no exit in 0.1 (PRD OQ-119).

### 5.2 Key hierarchy

Every derivation uses HKDF-SHA256 (the `hkdf` and `sha2` crates, ADR 0045) with the labels below. One registry, published with test vectors in the format document, shared by F1 and F5 (F5 RT-2). Every MAC, AAD and HKDF info input in it is an injective encoding of its fields (fixed-width integers, length-prefixed variable fields, one fixed time encoding), recorded per label before its vectors (ADR 0016 amendment of 2026-12-11, Proposed; on acceptance replaced by the wider rules of the ADR 0016 amendment of 2026-12-13, Proposed). The 0.1 layouts, seven further labels, the byte form of RK, the output lengths and the absence of K_opd in 0.1 are in the ADR 0016 amendment of 2026-12-22, Proposed; the other owning ADRs are 0008, 0013, 0014, 0015, 0017 and 0045 (amendments of 2026-12-22, Proposed).

| Key | Origin | Held by | Purpose |
|---|---|---|---|
| Recovery key RK | 130 bits, system CSPRNG, at setup, recovery and re-issue | Paper only. In core memory only while shown, typed back or used for restore. | Opens backups. Nothing else (SA-D4). |
| Backup identity seed | HKDF(IKM = RK as 17 bytes, salt = `recovery-salt/v1`, info `backup-age-identity/v1`), 32 bytes | Never stored | age `mlkem768x25519` identity |
| Backup recipient | Computed from the seed | Database only, secret | age encryption target |
| K_auth | HKDF(RK, `recovery-salt/v1`, `backup-auth/v1`) | Database | Manifest HMAC, and the delta and segment HMACs (ADR 0015 amendment of 2026-12-22, Proposed) |
| K_bk | HKDF(RK, `recovery-salt/v1`, `backup-kval-wrap/v1`) | Never stored; used once at setup, rotation and re-issue | Wraps K_val for the manifest (F5 RT-8) |
| Vault master key MK (VMK) | 256 bits, CSPRNG, at setup and at every rotation | Core memory after unlock (locked pages, no core dumps); wrapped in slot D | Root of local keys |
| Inner key K_e | 256 bits, CSPRNG, new at every unlock | `slot_d.bin` | Inner layer of slot D (F1 C2) |
| Unlock key | Secure Enclave P-256, `biometryCurrentSet` plus `privateKeyUsage` | Owner keychain; confinement without a Team ID access group per F1/SP-14 (PD-47) | Outer layer of slot D (ECIES cofactor X9.63 SHA-256 AES-GCM; HPKE fallback per F1 6.2; the library for the core side is open, see library coverage below) |
| Approval key | Secure Enclave P-256, `biometryCurrentSet` plus `privateKeyUsage` | Same group, separate key | ECDSA P-256 signatures over statements |
| K_db | HKDF(MK, salt = vault id, `sqlcipher-key/v1`) | Core memory | SQLCipher raw key |
| K_val | HKDF(MK, vault id, `item-payload/v1`) | Core memory; wrapped under K_bk in the database and every manifest | Per-version ChaCha20-Poly1305 seal (`chacha20poly1305`, ADR 0045) |
| K_opd | HKDF(MK, vault id, `op-digest/v1`) | Core memory | HMAC for `operation_digest` of agent-typed values and of owner value changes (ADR 0011 amendment of 2026-12-11 position 9, 6.20) |
| K_anchor | HKDF(MK, vault id, `anchor-mac/v1`) | Core memory | Anchor MAC (5.1; F1 ruling, review SEC-05). Goes on the ADR 0033 review list (internal review, ADR 0042). |
| K_name | 256 bits, CSPRNG at setup and every rotation; retired keys kept | Database | Backup file-name tags |
| Gateway tokens (day two) | 256 bits per session | Core memory | Session authentication on the gateway |

Retired from F1 and F5: local `slot_r.bin` and the reserved label `break-glass-wrap/v1` (SA-D4). Retired from the first release by PD-45 (2026-12-08): the device-local unlock code DC, its key pair and slot L (HPKE wrap), the re-enrolment state row (24-hour wait, break-glass use count) and the `device-code-hpke/v1` label; they return only through a new ADR if break-glass is added later.

**Why no local recovery slot (SA-D4).** F1 kept slot R for re-enrolment and break-glass. Keeping it means a found recovery key plus a read of the core account's files opens the live vault (the F5 RT-2 seam). The recovery key opens backups only; on the same Mac, an owner who lost the Touch ID keys, or whose fingerprints changed, restores from backup, which rotates everything. The F5 ruling's "including F1 slot R" is satisfied because there is no slot R to leave stale. This deviates from F1 6.1 text and was acknowledged as FND-04.

**Slot L removed (PD-45, 2026-12-08).** The F1 ruling's device-local code (slot L, an HPKE wrap of MK to a key derived from the device code) is not in the first release. This is ADR 0010 option 3, its pre-named fallback. The HPKE composition no longer goes to the ADR 0033 cryptography review (an internal review, ADR 0042) for this release. Stated costs: any fingerprint change means a restore from backup, and the recovery key is typed on this Mac in that event (F1 RT-3 residual, accepted).

**Library coverage (ADR 0045).** In the core: HKDF-SHA256 and HMAC-SHA256 from `hkdf` (with `hmac`) and `sha2`; the value seal and slot D's inner layer from `chacha20poly1305`; approval statement signatures from the Secure Enclave key verified with `p256` (verification only, on public data; the crate has no audit, UNVERIFIED); update-manifest signatures verified with `ed25519-dalek` `verify_strict`; SSH signing with `ed25519-dalek`; constant-time comparison with `subtle`; zeroing with `zeroize`; randomness from `getrandom`; backups with `age`; storage with SQLCipher through `rusqlite` with `bundled-sqlcipher`. Open items, each needing an ADR 0045 amendment or its own ADR at M0 before the dependent work starts: (1) slot D's outer layer seals MK to a Secure Enclave P-256 public key, which needs P-256 key agreement and an AEAD in the core, while the set has P-256 for verification only and no AES-GCM (whether a P-256 suite of `hpke` fits is UNVERIFIED); (2) ECDSA signing for imported SSH keys and verification of RSA, P-384 and P-521 host keys (4.7); (3) the Bitwarden import job's KDFs (PBKDF2-SHA256, Argon2id) and AES-256-CBC with HMAC-SHA256 in the helper; (4) the TLS and HTTP stack, which under ADR 0050 is linked into the courier only, never the core (4.9.2); (5) the passkey signing algorithm, which needs its own ADR against ADR 0045 before any passkey creation or signing is built (ADR 0045 amendment of 2026-12-11, ADR 0052 (k)). Every audit claim about these crates is UNVERIFIED until a primary source is fetched (ADR 0045). The no-custom-cryptography rule and the review gate of ADR 0042 stand: nothing here is built from primitives by hand.

### 5.3 Storage layout

`/Library/Application Support/Kexat/data/`, core account, 0700, excluded from Time Machine (hygiene; local APFS snapshots still contain it for up to 24 hours, so the claim is worded accordingly, F5 RT-12).

The directory holds a pointer, one committed **generation** directory, and files that belong to no generation (SA-D11, REL-02):

| Path in `data/` | Content |
|---|---|
| `CURRENT` | Small file naming the committed generation, for example `g7`. Written only as `CURRENT.tmp`, `F_FULLFSYNC`, rename, directory fsync. Its rename is the single commit point of every staged operation (5.3.1). |
| `g<n>/` | The committed generation: every file in the table below. Only the generation `CURRENT` names is ever opened. |
| `tmp/` | Ciphertext files awaiting the backup courier (the app); never plaintext; bounded (5.4). |
| `state/` | Plaintext counters that must survive a crash and need no key: the crash-loop counter (5.7), the last `degraded` reason, and the backup high-water mark (epoch, log count, name tag and date of the newest backup file the backup courier acknowledged for the committed generation; a backup of a staged generation advances it only after that generation commits; rewritten at every such acknowledgement by temporary name, `F_FULLFSYNC`, rename and directory fsync; read before a restore on this Mac, 5.6; ADR 0017 amendment of 2026-12-11, accepted by PRD PD-124). Outside every generation, so a restore does not replace it. Nothing secret. |
| `reserve` | A 64 MiB reserve file released on the first `ENOSPC` so log-before-act entries for owner actions and slot rotation can still commit (REL-13, section 8). |

Files inside a generation:

| File | Content |
|---|---|
| `vault.db`, `vault.db-wal` | SQLCipher compiled from the source bundled with `rusqlite` (`bundled-sqlcipher`; ADR 0013 amendment, ADR 0045), Common Crypto provider (the build script selects it on Apple targets when no OpenSSL is configured; VERIFIED from source, 2026-12-09, ADR 0013 amendment), `SQLITE_TEMP_STORE=3` (the build must prove the value, because the build script also sets 2; ADR 0013 amendment), statically linked; whether the bundled version is 4.21.x is UNVERIFIED; `journal_mode=WAL`, `synchronous=FULL`, `fullfsync=ON`, `secure_delete=ON`, `foreign_keys=ON`, `cipher_memory_security=ON` unless F5/SP-3 shows unacceptable cost. At every open the core asserts a non-empty `PRAGMA cipher_version` and the expected `cipher_provider`, else enters `degraded` and never opens the database for agents (F5 RT-11, REL-07). Holds all entities and the open log segment. |
| `log-<n>.db` | Closed log segments, SQLCipher under K_db, read-only after closing. They are keyed to K_db, so they belong to the generation: an operation that rotates MK re-keys them into the new generation; one that does not (a migration) clones them with APFS `clonefile`, which uses no extra space. This deviates from REL-02's suggestion to keep segments outside the generation, for that reason. |
| `slot_d.bin` | `{epoch e, K_e, outer = Seal_unlockPub(ChaChaPoly_{K_e}(MK, aad = vault id ‖ e))}` (F1 6.1). |
| `floor.hint` | Plaintext copy of the core floor, for the pre-unlock message only. |
| `owner.hint` | Plaintext owner uid, used only before unlock for owner-socket admission, the app's non-owner exit rule, the socket ACLs and the postinstall's LaunchAgent rule; checked against the anchor after every unlock (4.1). |

Atomic writes inside a generation: slot files are written to a temporary name, flushed with `F_FULLFSYNC`, renamed, and the directory is fsynced. A move to SQLCipher 5.x after its final release is a `sqlcipher_export` into a new generation (F5 6.2, 5.7).

0.1 (ADR 0059 item 2): the key file that opens the vault replaces `slot_d.bin` inside the generation directory `g<n>/` (name `vault.key` and its 57 bytes, the vault id included: ADR 0008 amendment of 2026-12-22, Proposed). It is written and flushed with the rest of the generation before the `CURRENT` rename, so the single commit point of 5.3.1 stays single. The Time Machine exclusion of `data/` is set by the root install step and covers it. The install checks `fdesetup status` and refuses when FileVault is off; "opens on its own at boot" reads "opens on its own once macOS has unlocked the disk" (PRD OQ-116).

**Start-up rule.** The core is `uninitialized` only when `data/` has no `CURRENT` and no generation directory other than uncommitted ones; it deletes those and enters setup (F1 RT-4 holds: only the core account or root can remove `CURRENT`). If `CURRENT` names a generation that is missing or incomplete, the core enters `degraded` with "data missing" and offers restore; it never falls back to `uninitialized`. Generations are numbered upward and a new one always takes the next number, so at start the core deletes only generation directories numbered above the one `CURRENT` names (they are uncommitted). Lower-numbered generations are deleted only by the retention rule of 5.3.1 step 5, which runs after unlock because only then can the core read which one a pending migration still needs.

#### 5.3.1 Staged multi-step operations (SA-D11, REL-02)

Setup, restore, recovery-key re-issue, key rotation and schema migration create new keys or files in several steps, and some steps (paper secrets typed back, a backup verified) need the owner. A crash in the middle must never leave committed state that depends on a paper secret the owner never wrote down, and must never mix old and new files.

1. Before building, the core checkpoints the current database's WAL with `PRAGMA wal_checkpoint(TRUNCATE)` and builds the new database by `sqlcipher_export` into a new file, so no WAL is ever shared across generations.
2. Every new file (database, closed segments, slot files, hints) is built in a new directory `data/g<n+1>/`. Nothing in the committed generation changes.
3. Every verification of the operation runs against the new directory (typed-back secrets match, the new backup restores, `integrity_check`, row counts, canary read, log head).
4. **Commit** is one atomic rename of `CURRENT.tmp` to `CURRENT` naming `g<n+1>`, followed by a directory fsync. There is no other commit point and no multi-rename sequence: before the rename the old generation is in force in full, after it the new one is in force in full. **Durability order (ADR 0016 amendment of 2026-12-11, Proposed):** every new file in `g<n+1>/` (database and WAL, cloned or re-keyed segments, slot files, hints) is flushed with `F_FULLFSYNC`; then `g<n+1>/` is fsynced; then `data/` is fsynced so the entry for `g<n+1>` is durable; then `CURRENT.tmp` is written and flushed with `F_FULLFSYNC`, renamed to `CURRENT`, and `data/` is fsynced again. Any deletion of the old generation comes only after that last fsync. That this ordering holds on APFS across a real power cut is UNVERIFIED (R-63; the `SA/S-7` virtual machine hard stop does not exercise the host's disk cache).
5. **Old generation retention.** For operations done while unlocked (re-issue, rotation, migration) the core opens the new generation and verifies its anchors immediately after the commit. Re-issue then deletes the old generation at once, because its purpose is to retire old secrets. A migration keeps the pre-migration generation until the first post-migration snapshot has passed its pre-encryption self-check and been acknowledged by the backup courier (5.7). Restore and setup have no prior generation on this Mac (or the prior one is already unusable).
6. Consequences: a crash during setup leaves no `CURRENT`, so the core returns to `uninitialized` and setup starts again with new secrets; a crash during any other operation leaves the previous generation, keys and backups in force; old-epoch backup files are deleted only after the commit. A fault-injection spike (SA/S-7) kills the core at every step of every staged operation and asserts the vault opens with exactly the old or exactly the new key set, and that no write acknowledged before the commit is missing after it (step 7).
7. **Write hold (ADR 0016 amendment of 2026-12-11, Proposed).** For an operation run while unlocked (re-issue, rotation; a migration runs before `unlocked` is set, with agents refused as `vault_locked`, 5.7), from the checkpoint and export of step 1 to the rename of step 4 the core accepts no write to the committed generation, because the rename would discard it. Agent requests get `vault_busy` (4.12) and nothing is released (log-before-act needs a write); their refusal entries go to the bounded in-memory buffer of 5.5 and are appended after the window, with that buffer's stated limit. A guard-level raise is never held and never lost: the core enforces it in memory at once, cancels the operation, deletes the uncommitted generation, commits the raise and its log entry in the committed generation, and the Kexat window asks the owner to start the operation again. The Seal is never delayed (PD-82 (b), ADR 0048, ADR 0016 amendment of 2026-12-11): a seal applies at once, cancels the operation, deletes the uncommitted generation, and the operation is started again later; a restore with the recovery key is cancelled the same way. Stated and accepted limit: a window-driving agent, or a same-user process that reaches the menu bar item or holds the owner channel, can seal during each such operation and so deny it, and an owner restoring with the recovery key types it again each time (F1 RT-3). The lock on logout and `end_grants_and_sessions` (ADR 0048) are never held either: they cancel the operation, delete the uncommitted generation, then apply (a restart, crash or update ends the core, and step 6 applies). That a guard raise and `end_grants_and_sessions`, which need no Touch ID, let a window-driving agent cancel every re-issue stays PRD OQ-65, as do the form of the seal state and whether a completed restore or recovery clears it. Every other owner change is refused with a message to finish or cancel the operation first. Deadline: when the owner gives no input in the Kexat window for 15 minutes (starting value) during the hold, the core cancels the operation, deletes the uncommitted generation, ends the hold and logs the cancellation. A segment that reaches its close condition closes after the commit; backup courier acknowledgements and retention deletions are applied after it. Nothing is reported as done unless it is durable in the generation in force after the window. Stated cost: agents, Free included, are refused for the length of an owner-started re-issue or rotation, at most until the deadline; refusal entries beyond the buffer's bound are lost (5.5).

0.1 (ADR 0059 items 2, 19 and 26): recovery-key re-issue does not exist and there is no Seal or logout lock. The vault key file takes the place of the slot files and is written and flushed with the generation before the `CURRENT` rename. An import commits in one transaction.

#### 5.3.2 Per-unlock slot D rotation (SA-D10, REL-01)

Slot D's inner key rotates at every unlock (6.3 step 6). That rewrite touches two stores, `slot_d.bin` and the `slot_epoch` anchor, inside the current generation, so it is not a generation switch; it is a two-phase write:

1. In one database transaction with full fsync, set `pending_epoch = e+1`.
2. Write `slot_d.bin` for epoch e+1 to a temporary name, `F_FULLFSYNC`, rename, directory fsync.
3. In one transaction with full fsync, set `slot_epoch = e+1` and clear `pending_epoch`.

**Unlock rule.** A slot file is accepted if its epoch is `slot_epoch` or, when set, `pending_epoch`; anything lower than `slot_epoch` or higher than `pending_epoch` fails closed (rollback detection is kept). At that unlock the core completes or clears the pending state: if the file is at `pending_epoch` it runs step 3; if it is at `slot_epoch` it clears `pending_epoch`. A crash at any point therefore leaves a slot that opens.

The same two-phase pattern covers the re-wrap of slot D during a Secure Enclave key rotation (6.3 step 9): the core sends `keys_durable` to the app only after step 3, and the app deletes old keys only after `keys_durable`. Fault injection at each of the three points is part of F1/SP-9 and SA/S-7.

0.1 (ADR 0059 item 2): there is no slot D, no Secure Enclave key and no rotation at unlock; this subsection applies from 0.2.

### 5.4 Backup format

Changes to F5 6.6 are marked with their red-team item.

- **Snapshot file:** age v1 to the single `mlkem768x25519` recipient. Plaintext is a ustar archive with four members in fixed order: `manifest.json`, `manifest.hmac` (HMAC-SHA256 under K_auth, domain label `backup-manifest/v1`), `vault.sqlite` (plain SQLite export of `vault.db` made with `ATTACH ':memory:'`, `sqlcipher_export`, `sqlite3_serialize`; never a file path), `pad` (zero bytes to the next 1 MiB boundary of the archive, F5 RT-4 c).
- **Manifest:** format version, vault id, epoch, log count, log head hash, UTC time, schema version, SQLite and SQLCipher versions, SHA-256 of `vault.sqlite`, wrapped K_val (F5 RT-8), the exact file-name fields (F5 RT-5), the list of closed segments it depends on with their head hashes and ciphertext SHA-256 (F5 RT-1 c), writer core build (raises the core floor on restore), canary item id (F5 RT-10).
- **Segment file:** age to the same recipient; ustar of `segment.json`, `segment.hmac`, `segment.sqlite`, `pad`. Written once when a segment closes (monthly or at 64 MiB of entries), never rewritten. A missing or altered segment at restore produces a flagged log gap in the Kexat window, never a failed restore of values.
- **Change-delta file (DP-10, ADR 0015):** age to the same recipient; ustar of `delta.json` (vault id, epoch, first and last sequence, head hash at each end, the snapshot or delta it extends), `delta.hmac` (HMAC-SHA256 under K_auth, label `backup-delta/v1`), `delta.sqlite` (the item, version and place rows an agent changed, exactly as stored, so values stay sealed under K_val as in a snapshot, plus the log entries in that range), `pad` (zero bytes to the next 64 KiB boundary). Written within 60 seconds of an agent-caused change (DP-10). There are no separate hourly log-delta files: REL-06's log delta is removed (PD-53, ADR 0015 amendment). Restore applies the newest snapshot and then the change deltas that extend it in order; each delta's first entry must chain to the previous head, or the restore flags a log gap (never a failed restore of values).
- **Names:** snapshot `<vid8>-e<epoch>-<logcount>-<UTCtime>-<head8>-<tag>.age`, delta `<vid8>-e<epoch>-d<logcount>-<UTCtime>-<head8>-<tag>.age` with the same tag construction over the same fields plus the marker `d`, where `head8` is the first 8 hex characters of the log head and `tag` is the first 16 bytes (hex) of HMAC-SHA256(K_name, `backup-name/v1` ‖ vault id ‖ epoch ‖ log count ‖ time ‖ log head) (F5 RT-7). Segment `<vid8>-s<segid>-<tag>.age`. Supersession marker `<vid8>-e<old>-superseded-<tag>.marker` with a short authenticated body "epoch e superseded by e+1 at log count n", tagged under the retired K_name (F5 RT-3). Labels, tag inputs, the segment MAC, the added JSON fields and the exact marker body: ADR 0015 and ADR 0017, amendments of 2026-12-22, Proposed.
- **No compression** (F5 6.6).
- **Emergency decrypt without the product:** the published derivation script piped into `age -d -i - file.age`, never an identity file (F5 RT-15).

**Writing and cadence.** One statement of this cadence is in the ADR 0015 amendment of 2026-12-11; IMPLEMENTATION_PLAN DP-10 follows it.

| Trigger | Action |
|---|---|
| Owner change to items, versions, places or settings | Snapshot within 60 seconds, coalescing changes in the window |
| Agent-caused change | Change delta within 60 seconds, coalescing changes in the window; a full snapshot at most once a day (DP-10, ADR 0015, replacing the F5 RT-14 snapshot cap). Final cadence after F5/SP-3 |
| Log-only appends | No separate log file (PD-53). Log entries go out with the next snapshot, change delta or segment file, and at the latest with one snapshot a day on any day with appends, so each of the 30 daily copies carries that day's log. Stated limit: log entries written since the last backup file, up to about a day, can be lost with the Mac (this replaces the hourly bound of PD-37 b) |
| Segment close | One segment file, written once |
| Copy 2 mounted (volume id recorded at setup) | Write the newest snapshot, the change deltas that extend it and any segments it lacks; after an epoch change: write new, read back, verify hash, then delete old-epoch files (F5 RT-6) |

**Self-checks without the recovery key (REL-04).** The core cannot decrypt the backups it writes after setup (the recovery key is paper only), so it proves what it can before and around encryption:

1. **Pre-encryption check, every snapshot and change delta.** Before encrypting, the core opens the serialised `vault.sqlite` (or `delta.sqlite`) image in memory, runs `PRAGMA integrity_check` (`quick_check` if F5/SP-3 shows the time budget needs it), recomputes the manifest's SHA-256, compares row counts for items, versions and places with the live database (for a change delta: compares each carried row byte for byte with the same row in the live database, and the log range with the live log), and checks that the manifest's wrapped K_val bytes equal the stored wrapped K_val (the core cannot unwrap it without K_bk). Any mismatch: nothing is written and the Kexat window shows "backup failed".
2. **Pipeline self-test, at the first start of each core build and weekly.** The core builds a small synthetic snapshot from a throwaway database, encrypts it with the `age` crate (4.11) to a throwaway `mlkem768x25519` recipient it generates, decrypts it with the crate, and runs the same verification the restore path runs (HMAC first, then hashes, `integrity_check`, log head, canary). This proves the age encryption path, the ustar layout, padding and manifest code of this build. It does not prove the real recipient, which setup and every rotation prove for their epoch.
3. **Owner restore drill, optional.** An owner action `verify_backup` in the Kexat window, started only by the owner: after the quiet phase (6.2 step 4; ADR 0039 amendment of 2026-12-11, accepted by PRD PD-124; the override is logged at once), the owner types the recovery key, the core restores the newest snapshot and its deltas into a scratch generation, verifies it as a restore would, and deletes it. Kexat never reminds the owner to do this and never asks for the recovery key on its own (E-7, ADR 0010).

**Retention.** Current epoch: newest two snapshots plus the last snapshot of each of the previous 30 local calendar days. Ordering and "newest" use the authenticated log count and epoch from the names, never the wall clock; the wall clock only buckets snapshots into days (F5 RT-16, REL-16). Deltas are kept while they extend the newest snapshot and are deleted once a newer snapshot covers their range. Segments are kept for the life of the vault, so the chain is complete (REL-18); the setup screen states the expected cloud footprint (9.3), and the owner can remove old segments with the existing owner action `clear_log_archive`. Old-epoch files are deleted by rotation and re-issue, and on copy 2 at its next mount after the new backup verifies. Files that verify under no known name key are never touched.

**Deletion guards (REL-16).** Deleting files that a newer authenticated file supersedes by log count (intra-day snapshots older than the day's newest, deltas covered by a newer snapshot) needs no wall clock and is not capped. The clock-sensitive deletions, of daily keepers aged out of the 30-day window and of the previous epoch's keeper, are capped at 3 files per destination per day, and none happen when the wall clock is earlier than the newest snapshot's recorded time, or has advanced more than 24 hours beyond the continuous-clock time elapsed since the previous pass (a clock jump); and always keeps the newest snapshot of the previous epoch until the new epoch has been restore-tested.

**Backup courier.** The core writes the finished ciphertext to `tmp/`, passes a read-only descriptor to the app, and the app copies it to a temporary name in each destination, flushes and renames with a coordinated write (F5 6.6). The core trusts the app for availability only: it records acknowledgements and warns when copy 1 has not been acknowledged within 2 hours or, if the owner set up copy 2, when copy 2 is over 7 days old (PD-18). Copy 2 on an external drive is advised, not required (PD-53). There is no upload check: the setup screen and the Kexat window show a plain warning to make sure the chosen folder syncs off this Mac, and spike F5/SP-5 is retired (PD-53, ADR 0015 amendment). The recovery key is mandatory and backups are automatic, because the owner cannot copy a vault bound to this Mac's Secure Enclave by hand (PD-53). While the app is down, the app re-lists copy 1 hourly when it runs and reports acknowledged files that have gone missing (review SEC-06).

**Backup courier queue bound (REL-11).** `tmp/` holds at most one pending snapshot (a new snapshot replaces an older queued one), plus the change deltas and closed segments the newest snapshot depends on that are not yet acknowledged, with a cap of 256 MiB. At the cap, or while the last snapshot has been unacknowledged for more than 2 hours, the core produces no new backup files and shows one notice. Orphaned `tmp/` files are deleted at core start.

0.1 (ADR 0059 item 21; PRD OQ-128): the core keeps the full current retention set in a core-owned directory that agents cannot touch, and the copier rewrites from it any acknowledged copy that is missing or does not match. **Conflict that needs a ruling.** ADR 0059 item 21 says that every change is backed up within 60 seconds. The two stops above (ADR 0015) produce no new backup file at the cap, or after 2 hours without an acknowledgement, so while one of them holds a change is not backed up within 60 seconds. No record says which one holds in 0.1; it needs a maintainers' ruling (PRD OQ-165), and neither is chosen here. An acknowledgement still advances the high-water mark in `state/`, so while none arrives each new change delta still starts at the last acknowledged file. The staleness banner in every reply shows a copy 1 that is more than 24 hours old.

### 5.5 Audit log

- **Chain:** entry hash = SHA-256(`log-entry/v1` ‖ previous hash ‖ fixed length-prefixed encoding of the fields). Never contains a value. Agent text is length-capped and marked untrusted; control and bidi characters are escaped on display (F1 RT-7).
- **Fixed-length refusals (F5 RT-4, F5 ruling):** every outcome-dependent field of a refusal entry (item, version, place, reason code) is a fixed-width blob, zero-filled when empty, so a Never refusal and an empty-place refusal have identical row lengths, identical entry counts and identical effects on backup scheduling and the log count.
- **Aggregation (F5 RT-1 a, TM 11.2):** identical refusals (same reported program, request kind, target and reason) within 60 seconds become one entry with a count and first and last times. Approvals, changes and owner actions are never aggregated. Reading of FR-31 decided as PD-36.
- **Aggregation of successful uses (REL-05, SA-D13; FR-31 reading decided as PD-36):** identical successful uses in one session, of one secret, at one place, within one minute become one entry with a count and first and last times. An open window is held in a durable **pending-aggregate row outside the hash chain**: the first use creates it and each later use increments its count, and every create or increment is committed (group commit, below) before that use releases anything, so log-before-act holds per use. When the window closes, the core seals the row into the chain as one ordinary entry and deletes the pending row in the same transaction; at start, and on restore, it seals any pending rows a crash or a snapshot left behind. Chain entries are never rewritten, and deltas and segments only ever contain sealed entries. The saving is rows and bytes, not fsyncs. The refusal aggregates and the refusal-budget counter below use the same pending-row mechanism.
- **Vault-wide refusal-row budget (REL-12):** at most 50 distinct refusal rows a second vault-wide. Beyond it, refusals still answer correctly and increment one aggregate counter per (reported program, reason class) per 60-second window, with no target in the key; the log shows "N further refusals in this window, targets not itemised". The switch to counting depends only on the rate, never on the target, so a Never place and an empty place still have identical effects (PD-10, F5 RT-4); the identical-effect test covers the budget being hit.
- **Commit policy (F5 RT-1 b, REL-08):** all entries are group-committed on a dedicated writer queue. Entries that release a value or a signature are batched in a window of 2 ms bounded by 20 ms; the batch is written in one transaction and fsynced once, and each waiting request is released only after its own batch's fsync (log-before-act per request). Refusals and log-only entries use a 20 ms window. The core's actor never waits on an fsync synchronously; a request whose batch has not committed within 5 seconds gets `storage_error` and nothing is released.
- **Segments (F5 RT-1 c):** 5.4.
- **Locked period:** refusals while locked go to a bounded memory buffer (10,000 entries plus a dropped counter) and are appended at unlock; lost if the core restarts again before unlock (stated limit, F5 1.1 item 4). The buffer used while unlocked and the disk is full has the same bound (REL-13).
- **Checks:** each closed segment is verified once when it closes and its verified head is stored in the anchors (5.1); at unlock the core verifies, in the background, only the open segment plus the chain links between the anchored heads, so unlock cost does not grow with years of history (REL-18). It compares the chain head at each visible backup's log count with the `head8` in that backup's authenticated name, so no recovery key is needed (F5 RT-7). At restore the chain must reach the manifest head exactly.
- **What it proves and does not prove:** F5 6.4, unchanged. Not tamper-proof against root, the core account or a holder of the recovery key.
- **Growth controls:** TM 11.1 limits on agent writes; use-rate token buckets (4.4); success aggregation and the refusal-row budget (above); a size notice in the Kexat window when the log passes 256 MiB (TM 11.2); a second notice past 2 GiB of local log that offers `clear_log_archive`. No entry is ever deleted without that owner action.

0.1 (ADR 0059 items 19 and 22; PRD OQ-120): successful uses merge by (secret, place, kind, minute) across the vault; the session is not in the merge key (PRD OQ-138 asks whether to add the audit session id). A log byte cap per day collapses the rest into one counted row. `clear_log_archive` and the Kexat window's size notices do not exist.

### 5.6 Rollback detection

F5 6.5 with these changes:

- At every unlock the app lists copy 1 (and copy 2 if mounted); names are parsed in the helper and verified by the core (4.3 `names` job). **Only the name check gates the move to `unlocked`, with a hard bound of 3 seconds** (REL-15). If the listing is slow or the folder is offline, the core moves to `unlocked` with a "backup check pending" notice and finishes the check in the background.
- **Hostile files (review SEC-06).** The app opens destination files and every owner-chosen file (`restore_open`, `import_open`) with `O_NOFOLLOW | O_NONBLOCK`, requires a regular file by `fstat`, and refuses a destination file whose size differs from the recorded size. The core re-checks `fstat` on every descriptor it receives and reads at most the recorded size, under a timeout. A refused or timed-out file counts as a missing backup (warn, write a fresh snapshot); it never holds the move to `unlocked`.
- **Authenticated newer snapshot or delta** (valid tag, higher log count or epoch): agent requests stay refused as `vault_locked` until the owner, with Touch ID in the Kexat window, either restores it (recovery key needed) or accepts the older vault. Logged.
- **Authenticated supersession marker** for the live epoch: same two choices (F5 RT-3).
- **Anything unauthenticated** (a newer-looking name whose tag does not verify): listed as "unrecognised file", no state change, no prompt, never a recovery-key path (F5 ruling).
- **Name valid but content swapped:** in the background after unlock, the core hashes the newest three files per destination through descriptors from the app and compares with the ciphertext SHA-256 it recorded; a mismatch is treated as a missing backup: warn and write a fresh snapshot at once (F5 RT-5). Only files already materialised locally are hashed (the app checks the cloud download status first); a cloud-evicted file is "not checked", never a mismatch, and is never downloaded at unlock (REL-15). A mismatch found later warns; it never relocks.
- **New Mac:** rank candidates by parsed name, decrypt the top candidate, confirm its name equals its manifest fields, then use its K_name list to verify and re-rank the rest (F5 RT-13). The owner confirms date, log count and epoch (stated limit: a new Mac cannot know the newest backup).
- **This Mac, keys lost (6.16; ADR 0017 amendment of 2026-12-11, accepted by PRD PD-124):** the same ranking, plus the high-water mark in `state/` (5.3). The mark is the highest acknowledged (epoch, log count) pair, compared by epoch first and then log count, and only advances, except that the first acknowledged backup after a committed restore replaces it. When the chosen backup's authenticated pair is below the mark in that order (a lower epoch, or the same epoch and a lower log count), the app shows a plain warning that a newer backup existed, with the mark's date, log count and epoch, and continues only after an explicit owner confirmation, logged when the restore commits. An absent or unreadable mark is shown as "unknown", never as "nothing newer". Stated limits: root or the core account can change the mark; the mark warns and proves nothing.

0.1 (ADR 0059 items 2, 12 and 19): there is no app to list folders and no helper to parse names, `accept_older_vault` does not exist, and the core opens the vault without the owner. How this check works in 0.1 is open in PRD OQ-139 and OQ-169. Their recommendation: the core checks its own mark and backup directory at every start; after login the backup copier sends the listing of the backup folders and the core checks it; the core reads a marker body only after its tag matches; and `held` is left only by a restore with the root install tool.

### 5.7 Schema and format migration (SA-D12, REL-03, OPE-02)

Every format Kexat writes carries a version: database schema, backup manifest, delta and segment formats, the name format, the statement `format`, the helper protocol; and, by the amendments of 2026-12-22 (Proposed), the value record (ADR 0013), the log entry (ADR 0014), the K_val wrap (ADR 0016), the 0.1 key file (ADR 0008) and the TOTP seed record (ADR 0045). Migration rules:

1. **Forward-only.** A build migrates older formats to its own; it never writes an older format. Rolling back a bad release is done by shipping a higher build (6.17), never by a downgrade.
2. **When.** A schema migration runs after unlock, once the anchors of the old generation verify, and before `unlocked` is set. Agents get `vault_locked` meanwhile.
3. **Snapshot first.** Before the first migration step the core writes a snapshot of the old generation through the normal backup path (pre-encryption check included) and hands it to the backup courier. This snapshot is exempt from the backup courier queue bound (5.4) and replaces any queued snapshot. If it cannot be produced (disk full, an encryption error), the migration does not start and the core enters `degraded` with reason "cannot back up before upgrading"; the old generation and floor are untouched.
4. **Staged.** The migrated database is built in a new generation by `sqlcipher_export` plus the migration steps (5.3.1); closed segments are cloned. The core verifies `integrity_check`, row counts per entity, the canary item, the log head and the anchor MAC in the new generation, then commits with the `CURRENT` rename. The pre-migration generation is kept until the first post-migration snapshot passes its pre-encryption check and is acknowledged (5.3.1 step 5).
5. **Floor last.** The core floor is raised to the new build only after the commit (4.1). Until then the previous build can still open the old generation.
6. **Failure.** A failed verification deletes the new generation, keeps the old one in force, and puts the core in `degraded` with reason "migration failed", which names the previous build to reinstall (the floor has not been raised, so that build can still open the old generation). This is a distinct state from "database damaged".
7. **Crash loop.** The core records in `state/` (5.3) each time it begins processing an unlock (inner layer opened) and clears the record when it reaches `unlocked`. If it starts and finds that 3 unlock attempts within the last 10 minutes ended with the core exiting, it stays up in `degraded` with reason "this build cannot open your vault" and stops asking the app for Touch ID. If no migration has committed under this build, the Kexat window names the previous build to reinstall; if one has, the floor is already raised, so the window asks for a fixed build or offers restore. The counter resets on a successful unlock.
8. **Support window.** A build opens and restores every format released in the previous 12 months, which is longer than the 30-day backup retention plus the copy 2 staleness window. Older formats are refused with a message naming the last package that reads them. The keychain access-group chain uses the same 12-month window (6.3 step 9, OPE-03).
9. **Restore of an older format.** A restore builds the restored generation in its own format version and then runs steps 4 to 6 on it before the restore commits.
10. **Compatibility corpus, release gate.** One fixture vault and one backup set (snapshot, delta, segment, marker) per released format version are kept in the repository and restored and migrated in CI (T2) for every release. The same corpus proves the published emergency decrypt script.

---

0.1 (ADR 0059 item 21; PRD OQ-128, OQ-129): there is no app to copy files, so the copier is the `kexat` binary run as a LaunchAgent in the owner's session. Its plist is root-owned in `/Library/LaunchAgents`, so an agent cannot edit it. It handles ciphertext only. The rules of 5.4 otherwise hold, with the changes below. For the crash loop of rule 7, 3 starts in 10 minutes that fail before `unlocked` put the core in `degraded` (ADR 0059 M3); there is no Touch ID request and no Kexat window. The migration from 0.1 to 0.2 is a full master-key rotation in a staged generation (ADR 0059 M6).

- **Retention set kept by the core.** The core keeps the full current retention set in a core-owned directory that an agent cannot touch, and the copier rewrites any acknowledged copy that is missing or does not match the ciphertext SHA-256 the core records (5.1), so an agent deleting a copy costs only the time to copy it again.
- **High-water mark.** A change delta always starts at the high-water mark kept in `state/` (the newest acknowledged file). At start, if the committed log count is above the mark, a delta is written at once. Restore stops at the first gap in the chain and names the records whose latest changes are lost, as lost values.
- **Cadence.** Every change follows the agent cadence of the 5.4 table (a delta within 60 seconds, a full snapshot at most daily); an import makes one snapshot after its commit. Item 21 states this without exception, while the two stops of 5.4 (ADR 0015) would suspend it; which one holds in 0.1 needs a ruling (5.4, 0.1 note).
- **Staleness alarm.** Every `kexat` command-line and MCP reply carries a fixed staleness banner while copy 1 is older than 24 hours. The copier also posts a macOS notification; whether a non-bundled binary can post one is UNVERIFIED and SA/S-14 records it.
- **Stated limit.** Off-Mac copies can be deleted by any program running as the owner; only an unplugged drive survives that (PD-18). SA/S-14 gates the copier in a disposable guest and records the TCC prompts.

## 6. Key flows

Each flow is a numbered sequence. "Popup" means a PD-07 popup in the single queue (section 7.3). "Owner action" means a PD-06 action the owner starts in the Kexat window, confirmed by one Touch ID over a core-minted statement of that action's `kind`; the Seal, started from the menu bar item, and `end_grants_and_sessions` need no Touch ID because they only tighten (6.21).

### 6.1 Install (PD-24, C-6, DEP-10)

1. The owner downloads `Kexat-<build>.pkg` from the official page in a browser no agent drives and opens it.
2. The package is unsigned and the binaries in it are ad hoc signed (ADR 0043 amendment of 2026-12-08), and nothing is notarized, so macOS blocks the first launch. The install guide tells the owner to check the file against the published SHA-256 checksum and to use System Settings, Privacy and Security, Open Anyway once, and never to turn Gatekeeper off (PD-47, F3 RT-4).
3. The owner types the administrator password once.
4. Preinstall (root): `bootout` every Kexat LaunchDaemon and the LaunchAgent. Postinstall (root), idempotent: create or validate `_kexat`, `_kexat-parse` and the courier role account per the marker table (3.11, 3.14, F3 RT-7); create the install tree with the owners and modes in section 11; write the LaunchDaemon plists (core, helper, courier) and the LaunchAgent plist; once the website work ships, place the native messaging host and its Chrome manifest root-owned in the system-wide location (3.6, PD-78 (a)); re-chown `data/` and `run/` by the link rule of 3.11 (Proposed, ADR 0036 amendment of 2026-12-22); `bootstrap` every Kexat LaunchDaemon, only once the file and folder checks pass and `.accounts` holds every role of the release (Proposed, ADR 0036 amendment of 2026-12-22); start the LaunchAgent for the console user per the 3.11 rule.
5. The core starts. With no `CURRENT` and no committed generation it enters `uninitialized` (never because of a flag, F1 RT-4; start-up rule in 5.3). It binds the ssh-agent socket and serves nothing else but setup on `run/owner.sock`.
6. The app starts in the owner's session and opens the setup screen.

0.1 (ADR 0059 items 2, 13, 19, 20 and 21): the package creates two role accounts and installs no app and no helper; section 11 lists the files. The install refuses when FileVault is off. Setup is then the root step of 6.2, not a screen of the app.

### 6.2 First setup: five owner hand steps, plus a sixth only if automatic login is on and one more for owners who use website login

Hand steps are bold. Everything else is done by Kexat or the agent (FR-32, D-16). The change from PD-14 was accepted on 2026-12-07 (E-7, F3 6 item 3; PD-31, PD-32). Every hand step that shows or takes a paper secret or the Bitwarden passphrase runs in a **quiet phase** before the agent's part of setup begins (review SEC-03, ADR 0039; ordering change decided as PD-32 c).

1. **Hand step 1: download and open the signed `.pkg` (6.1 steps 1 and 2).**
2. **Hand step 2: type the administrator password in the macOS Installer** (replaces PD-14's "approve in System Settings"; one approval only if F3/S1 shows no Background Items toggle).
3. **Environment checks (T-090).** The app checks and reports, each with a plain explanation of what it weakens; none blocks setup except automatic login:
   - Automatic login. **Conditional hand step: if automatic login is on, the owner turns it off in System Settings** (F1 7.3 item 7). Touch ID is unavailable after a restart until a password login, so Kexat could never unlock (R2 F8).
   - Touch ID for `sudo`: the app reads `/etc/pam.d/sudo_local` (and `/etc/pam.d/sudo`) for `pam_tid.so` and warns that any agent could then obtain root with one touch. That these files are readable without privilege on stock macOS is UNVERIFIED (TM SP-25).
   - Broad privacy grants: an unprivileged app cannot read other apps' TCC grants, so this is guidance plus best-effort detection. The app shows which grants (Full Disk Access, Accessibility, Screen Recording, Input Monitoring) let an agent defeat which protections, and, where the agent host can be asked through public API or reports it itself, lists the grants it holds. Detection feasibility is UNVERIFIED (TM SP-25); no claim of detection is made.
   - The app tells the owner to finish setup before giving any agent host Screen Recording, Accessibility or Input Monitoring.
4. **Quiet phase starts (review SEC-03).** Before the first step that shows or takes the recovery key or the Bitwarden passphrase, the app lists running processes that match a compiled-in list of known agent hosts, terminals and automation apps, and asks the owner to quit them. It does not show any of those secrets until the list is empty or the owner chooses "continue anyway". The override is recorded by the core in memory with the staged generation and written as the first log entries when setup commits (step 9), because no log exists before then. Detection is best effort and the screen says so. The quiet phase covers steps 5 to 10, and the app keeps scanning for the whole phase: a new match hides the secret, clears the entry field and waits until the program is quit or the owner gives a fresh "continue anyway", recorded as the first one (ADR 0039 amendment of 2026-12-11, accepted by PRD PD-124). The same quiet phase runs in every later flow that shows or takes the recovery key: re-issue (6.15), restore on a new Mac (6.14), restore on this Mac (6.16) and `verify_backup` (5.4) (ADR 0039 amendment of 2026-12-11, accepted by PRD PD-124).
5. **Hand step 3: Touch ID enrolment.** The app creates the approval key and the unlock key in access group `k1` (`biometryCurrentSet`). One Touch ID proves the keys work. The app sends both public keys and the domain-state hash. The core, still `uninitialized` and only on `run/owner.sock`, records them and binds the owner uid now, not at first connection (F3 RT-10). The access group named here does not exist without a Team ID (PD-47); where the keys live and how they are confined is decided by spike F1/SP-14.
6. The core generates vault id, MK, K_e, RK and K_name; derives the backup identity seed, recipient, K_auth, K_bk; wraps K_val under K_bk and forgets K_bk; builds generation `g1` (5.3.1) with `slot_d.bin` (outer layer to the unlock public key), the database and its anchors; seals a canary item (F5 RT-10).
7. **Hand step 4: recovery.** The app displays RK only in the Kexat window (never clipboard or file; "Save as PDF" warning, PD-20). There is no device code (PD-45). The owner prints or writes it, keeps it away from the Mac, picks the backup folder (iCloud Drive or Dropbox), sees the plain warning to make sure that folder syncs off this Mac, and types RK back once; a second copy on an external drive is advised, not required (PD-53). The core checks the typed RK derives the stored recipient. The screen says, in these words or close: "If Touch ID stops working on this Mac, or your fingerprints change, Kexat stays locked until Touch ID works again or you restore from backup with this recovery key." (PD-45; wording is claim-free and gets SECURITY_ARCHITECTURE 11 sign-off).
8. The core writes backup 1 through the app; the app reads it back; the core decrypts it with the typed RK (the `age` crate, 4.11), verifies `manifest.hmac` first, the SQLite hash, `PRAGMA integrity_check`, the log head, and unwraps K_val with K_bk to decrypt the canary. Only then "restore verified" (FR-36, AC-31). RK and the identity are wiped from memory. If the restore check fails, setup stays unfinished (FS-07).
9. The core commits `g1` by writing `CURRENT` (5.3.1), writes the setup log entries (including any quiet-phase override), and moves to `unlocked`.
10. **Hand step 5: Bitwarden export** (PD-16). Kexat shows a seven-word passphrase; the owner makes the password-protected export in the Bitwarden desktop app, types the passphrase by hand, then picks the file and retypes the passphrase in the Kexat window. The app streams the file to the core, the core runs an `import` helper job (KDF bounds and rate limiting per F5 6.8), re-checks counts and sizes, assigns levels (cards, notes and identities at Never; everything else at Ask; RSA SSH keys owner-only, open as PRD OQ-61; passkey items unusable until the owner confirms their site with Touch ID, PD-79 (b); imported match rules and linked custom fields kept as inert owner-only text, PD-81; the fields per type follow ADR 0051, and how an imported item becomes an `api_key` secret with a host and header is open as PRD OQ-58), and commits one transaction with one log entry per item. A backup follows. The app shows the imported item count next to a prompt to compare it with the count Bitwarden shows, so a swapped file stands out, then moves the export file (already open, owner-chosen) to the Trash itself and reminds the owner to empty it (review SEC-03). The quiet phase ends; the owner may restart agent hosts.
11. The agent does its part: registers `bin/kexat` in each MCP client, prints `kexat env` for shells, and runs a connection test (D-16, F4 6.11). Owners who use website login load the Kexat extension into the agent's Chrome profile by hand, unpacked from the source tree with Developer mode on (PD-65 (b); the conditional extension-install hand step of PD-32 (d), read through the ADR 0039 amendment of 2026-12-11; recommended: after the secret-bearing hand steps). The install instructions name the root-owned bridge host and manifest the package placed (AC-69). Whether an agent can load an unpacked extension without a person is UNVERIFIED (F4/S5, SA/S-11).
12. **Setup finished** is shown in the Kexat window only after the agent's connection test reaches the core. The window lists every program that connected during setup, with its signing identity and path from the core's admission records, so the owner can spot one they did not expect (T-069, IND-09).
13. **First-session step: guided sorting (T-021, ADR 0039).** Before the Kexat window shows anything else, it opens a guided sorting step: imported items are grouped by site and kind, the owner chooses Free, Ask or Never per group or per item. Raising to Never needs no Touch ID; each lowering, of one item or of one listed group, is a `lower_guard_level` owner action with one Touch ID over a statement that names every item it changes. The owner can postpone it, and the window keeps it at the top until done. Remaining tasks follow: confirming imported places (imported passkeys' sites included, PD-79 (b)), replacing RSA SSH keys with fresh Ed25519 keys, other imports (PD-14). From then on the status page shows, per reported program, the number of approvals and denials per day (section 10), so a rise in popups is visible.

0.1 (ADR 0059): the hand steps become installing with the administrator password, writing down the recovery key and typing it back, picking the backup folder, and running the import; the import is a checklist in `kexat` for Bitwarden JSON, 1Password CSV and generic CSV exports, parsed in the `kexat` process the owner starts, never in the core or the courier, with nothing written until the owner chooses Import (PRD OQ-126 to OQ-128).

0.1 setup, recovery key and automatic login (ADR 0059 items 16 and 20; PRD OQ-116, OQ-128):

- No package script prints the recovery key, a key or a value, because installer output reaches `/var/log/install.log`. The core serves setup on `run/owner.sock` only to a peer with euid 0. The owner runs `/usr/bin/sudo "/Library/Application Support/Kexat/bin/kexat" setup` by absolute path, so a shell function or alias named `sudo` or `kexat` is skipped. sudo caches the credential per terminal, so every documented root step tells the owner to run `sudo -k` right after it.
- `kexat` shows the recovery key on the terminal's alternate screen (no claim is made about terminal scrollback or a multiplexer, the stated limit of SEC 11.3.2), only when stdin and stdout are a TTY, and clears it after the owner types it back. It warns when `$TMUX` or `$STY` is set. Stated limit: a shell an agent already altered, for example with a `script -k` logger in `~/.zshrc`, can capture the recovery key.
- Step 3, automatic login: the hand step stays in 0.1 with a new reason (ADR 0059 item 20): if automatic login is on, setup stops until the owner turns it off, because anyone who starts the Mac would then hold an owner session, and every program in it can use every secret. The install also checks FileVault (5.3). The backup copier (5.4) runs only while the owner is logged in.

### 6.3 Unlock after restart (PD-04, FR-40, AC-42)

1. The core starts `locked`. Every request gets `vault_locked`; refusals go to the locked-period buffer.
2. The owner logs in with the password. The LaunchAgent starts the app; the app connects to `run/owner.sock` (core account checked, 4.1) and sends `hello`.
3. The core admits the app (4.1 with the compiled-in floor) and sends `unlock_request{outer}` from `slot_d.bin`. **Sealed branch (PD-64, 6.21; required, since it only adds a guard, ADR 0048):** if the vault is sealed (the persisted seal state of 6.21 step 5, its form open with PRD OQ-65, recommended a marker), the core does not send `unlock_request` on `hello`; the app shows the sealed screen ("Sealed by the owner at <time>") with an Unseal action, and the core sends `unlock_request` only after the owner picks Unseal there, so no routine Touch ID prompt after login clears a seal.
4. The app decrypts `outer` with the unlock key: one Touch ID, fresh `LAContext`, reuse 0, empty fallback title. It returns `unlock_inner{inner}`. It never sees MK.
5. The core opens the inner layer with K_e (accepting a slot at `slot_epoch` or `pending_epoch`, 5.3.2), derives subkeys, opens the database of the current generation, asserts the SQLCipher runtime guard (failure: `degraded`, 7.1), verifies every trust anchor including the anchor MAC (5.1; fail closed), checks its own build against the core floor, pins the owner's `loginwindow` (3.1), and checks the domain-state hash (a mismatch means fingerprints changed: show "fingerprints changed: restore from backup", 6.16).
6. The core rotates slot D to `{e+1, K_{e+1}, new outer}` with the two-phase write of 5.3.2, then forgets K_e (F1 C2, SA-D10). If the write fails, it keeps serving, logs a security event and shows a Kexat window notice until a rotation succeeds (F1 4.4). Only the cut-off raises an alert (FR-19, AC-11).
7. If the database's schema is older than this build's, the core runs the migration of 5.7 now (snapshot first, staged generation, verified commit). Then it raises the core floor to its own build (4.1).
8. The core appends the locked-period buffer to the log, runs the name-only rollback check with its 3-second bound (5.6), verifies the open log segment in the background, and sets `unlocked` (or `held` if a rollback choice is pending). Content hashing of backup files continues in the background.
9. **Access-group chain rotation (OPE-03, ADR 0009 amendment).** Each release's app carries keychain entitlements for every access group released within the 12-month support window (5.7), not only the current and previous group. If the release raised the access-group version, the app finds the existing keys in whichever group of that chain holds them, creates new keys in the newest group `k<N>`, and the core enrols them with one statement of kind `rotate_device_keys` signed by the found approval key (one Touch ID). An owner who skipped several security releases therefore moves along the chain in one rotation, not by re-enrolment. The core re-wraps slot D to the new unlock key with the two-phase write (5.3.2), replaces the anchors, sends `keys_durable`, and only then does the app delete the old keys (F1 RT-1 b, REL-01). Keys in a group older than the window cannot be read by the new app: the owner restores from backup with the recovery key (6.16), and the update notice for any release that drops a group from the window says so. The skip-release case (k1 to k3) is added to F3/S7 and F1/SP-6 and to SA/S-9. Void for the first release while there is no Team ID access group (PD-47); what replaces the chain follows spike F1/SP-14 (ADR 0009 amendment).

0.1 (ADR 0059): the core unlocks by itself at boot and after every restart, crash and update, with the key that opens the vault held in a file inside the install root readable only by the vault role account, and there is no logout lock; the steps above return in 0.2 (PRD OQ-116).

### 6.4 Free use via `http_request` through the courier (FR-08, FR-22, FR-52, FR-53, PD-25, PD-59, PD-69, AC-02, AC-15, AC-17, AC-68)

1. The agent calls `find_secrets(place: "https://api.example.com")` and gets `{ref, name, level: Free}`.
2. The agent calls `http_request{method, url, headers, body, ref}`. The shim sends the envelope over `run/agent.sock`.
3. Core step 1: admission. Step 2: rate and capacity (egress caps of 8 per session and 32 vault-wide). Step 3: the session's `fields` helper splits the URL and headers; the core re-checks the form of the host and the path grammar, with no lookup of the vault, rebuilds the URL from parts and reads the host back (4.3).
4. Steps 4 to 7: unlocked and not sealed; handle visible; host equals the recorded exact host byte for byte (C-4), compared at steps 5 and 6, never at step 3 (PD-10); Free.
5. The core commits a "use" log entry with fsync (log before act).
6. If the courier cap's share for this session or the vault-wide cap is full, the request waits in order within its session; past the waiting limit it gets the busy reply (3.14, 4.12; cap, share and limit from SA/S-10, PD-85). After a seal no waiting request is handed out.
7. The core opens one job connection to the courier socket, checks `getpeereid` returns the courier account, and hands one `send` job (4.3.1): the checked request parts, the recorded host and port, the recorded header name and prefix, and the one value. launchd starts one fresh courier process for it (the resident-starter fallback of PD-85 stays held back by ruling, PD-92; PRD OQ-94 stays open).
8. The courier checks `getpeereid` returns the core account, compares the job's host with the recorded host (a second check), resolves it, applies the private-address check to every address returned, dials only a checked address and never resolves again, opens TLS with system trust and the recorded host as server name, injects the value into the one recorded header only, sends with `Accept-Encoding: identity`, follows no redirect, refuses a non-identity `Content-Encoding`, removes `Set-Cookie` and any upstream `Vault-*` header, scrubs, applies the caps and deadlines of 4.9.1, returns `{status, headers, body, scrubbed}`, wipes the value and exits.
9. The core decodes the courier's reply as hostile (4.3.1), removes `Set-Cookie` and any upstream `Vault-*` response header again, scrubs the remaining headers and the body again (4.9.4), truncates at `max_response_bytes`, and replies `{status, headers, body, scrubbed}` with any status code (PD-60).
10. If the vault seals or the core restarts while the job is in flight, the agent gets the reply-withheld code instead and the job is logged as sent with its outcome unknown (4.3.1, PD-82). A courier crash or a deadline gives `upstream_error` with the outcome unknown (section 8).

0.1 (ADR 0059 items 2, 3, 12, 24 and 27): the flow holds without the helper (4.9.1), the level check (every record is Free) and the Seal. A match by host alone on more than one record is refused with `ambiguous_secret`.

### 6.5 Ask approval (FR-10 to FR-15, FR-43, PD-02, PD-07, PD-23, AC-04 to AC-09, AC-41, AC-45)

1. A data-plane call on an Ask secret with no grant gets `approval_required` at once. The agent calls `request_access{ref, purpose: use, reason}`.
2. The core checks steps 1 to 6, then joins an open request for the same (session, ref, purpose) if one exists (C-3, F4 RT-7), or answers a re-read by `request_id`. Only a call that would open a new request is answered at once, not counted, with `owner_away` while the screen is locked or `touch_id_unavailable` when the app reports no biometric hardware (4.4 step 7, PD-29, PD-40). Otherwise it enqueues a new one (cap 3 per session) and replies `queued` or, within 50 seconds, `awaiting_owner` with `request_id`.
3. When the popup slot is free and approvals are not paused, the core mints the statement (format 1 CBOR, field table in the ADR 0011 amendment of 2026-12-11), stores the bytes under `request_id` as `pending`, and pushes `show`. The 5-minute clock starts at display (C-2), measured on `mach_continuous_time`.
4. The app renders the popup from the statement only: trusted fields first; the secret name marked agent-written if an agent created it; the requester "reported by macOS"; hosts in ASCII or punycode with any IDN form marked; agent text in a separate "written by the agent" area with control and bidi characters escaped and lengths capped (F1 RT-7). The popup names the session and everything it starts, because a grant covers the whole process tree (PD-84, ADR 0011 amendment of 2026-12-11). For a website login or passkey the website name is shown in the agent-written area with the fixed label meaning "claimed, not verified" (PD-65 (c)). For the first use of a record an agent created, the statement also shows its place as the `confirm_place` statement does, and the approval confirms that place (PD-83). The 4-character code appears in the popup and in the Touch ID reason.
5. The owner touches the sensor; the Touch ID sheet is the yes (F1 RT-11). The app signs the received bytes and returns `{request_id, signature}`.
6. The core verifies against its stored bytes and the pinned key, checks state and expiry, moves the request to `consumed`, creates an in-memory grant for (session, secret, use) lasting until the earlier of session end and 3,600 seconds on the continuous clock (PD-02), resets the cut-off count, and logs the approval.
7. The agent's next poll (or task) returns `granted` with `expires_at`. Its data-plane calls now pass step 7.
8. Anything other than a signed yes (deny, close, 5 minutes, app gone, Touch ID unavailable) ends the request with the matching code and increments the cut-off count (6.12).

0.1 (ADR 0059 item 3): this flow does not exist; there is no Ask level and no popup.

### 6.6 Agent-typed change (PD-08, FR-28, FR-30, FR-49, AC-24, AC-51, AC-52)

A typed value needs the owner's Touch ID even on Free (PD-08), and the statement must bind the exact value (`operation_digest`, ADR 0011 amendment of 2026-12-11). So the value travels with the request, and the approval writes it directly; there is no separate `change_typed` grant to reuse.

1. The agent calls `set_value{ref, value}` (MCP) or `kexat set-value <ref>` with the value on stdin. Steps 1 to 6 of the check order run; a Never secret answers `nothing_available`; TM 11.1 limits apply.
2. The core seals the value in memory under a new `request_id` and enqueues a popup (C-1: refused during a cut-off). A re-call from the same session for the same `ref` joins the open request (C-3); a different value replaces nothing and gets `vault_busy` until the open one ends. The reply is `queued` or `awaiting_owner`; the agent polls with `request_access{request_id}`.
3. The statement's kind is `agent_typed_change` and its `operation_digest` is HMAC-SHA256(K_opd, value), so logs and statements cannot be used to guess the value. The popup asks "did you ask this agent to replace the value of `<name>`?"
4. On a signed yes the core writes a new version (origin agent-typed, agent-exposed flag set), keeps every earlier version (PD-21), logs, and schedules a backup. The request's terminal result is `changed` with the new version number.
5. Any other outcome discards the in-memory value; nothing is written; the cut-off count increments.

A vault-generated value (`set_value{ref, generate}`) follows the guard level instead: no popup on Free; on Ask a `change_generated` grant from `request_access`, single use (PD-08, F4 6.4.2).

0.1 (ADR 0059 item 24; PRD OQ-119): there is no popup and no Touch ID, so steps 2 to 5 collapse to one write at the Free level. The call is `set_value{ref, value, expected_version}`; a mismatch on the expected version is refused with the fixed `version_conflict` code, and delete and restore take the same field. The new version is written at once and every earlier version is kept. Stated limit: an agent can replace a secret's value with its own; the host stays fixed, the account behind the key does not (T-055).

### 6.7 Signup with a generated password (ADR 0052, built last; FR-26, FR-56 to FR-59, PD-67, PD-68, PD-72, PD-73, PD-77, PD-83, EC-27, AC-22, AC-63 to AC-66)

1. The agent opens the signup page in its browser and calls the signup tool (name open) with the page, a display name, a username (required) and optionally the site's password rules (a length and whether symbols are needed).
2. Steps 1 to 4 of the check order run; step 2 charges the use-rate buckets and the agent write limits of TM 11.1 (ADR 0028). The helper parses the rules as data (4.3); rules that allow fewer than 15 characters or fewer than 80 bits of entropy for the requested length and alphabet are refused (PD-77 (a)).
3. The core looks for a matching record: same site and same username, compared after trimming and case-folding (PD-77 (b); recommended: Unicode NFC and then Unicode default case folding). A matching Free or Ask record refuses the signup with the fixed signup-match refusal (4.12); stated limit: this tells the agent that the username exists at that site (T-134, PRD OQ-89), since agents see names but not usernames; the match opens only Free and Ask payloads at the exact site, never a Never payload, with constant-shape work and replies. A matching Never record is treated exactly as if nothing exists (PD-73), so a Never record stays invisible.
4. The core generates the password (20 letters and digits by default, drawn uniformly from `getrandom`, ADR 0045) and, before any fill, commits in one transaction with its log entry first: a new item created by the agent, at Ask, or at Free when the owner has turned on the setting "accounts created by agents start as Free" (PD-68, PD-72), label set (PD-09); a version in the state "pending generated"; and the agent-proposed place in the state "pending owner confirmation". No Touch ID is needed: creating exposes no existing secret.
5. The core locates exactly one matching tab through the host (4.8.1) and sends the fill only when the top-level frame and the field's frame are both `https` and both on the exact host the agent named; otherwise it fills nothing. The extension fills the new-password fields; the agent submits. The reply carries the `ref`, the filled roles and the fixed pending message, never the value.
6. Email confirmation links, CAPTCHAs and phone codes are the agent's to handle or fail on (PD-65 (d)). If the page reloads or a step fails, the agent may have the pending value filled again into the same recorded origin until the owner confirms or removes the record, each re-fill under its own single-use request id, logged first and counted against the fill limits (PD-77 (b), AC-66).
7. The record appears in the owner's list of records agents created, apart from the owner's own (PD-73). "Pending" means not yet reviewed, not unusable (PD-83): at Ask its first use shows the Ask popup, whose approval also confirms its place; at Free it is usable on the site it was created for without owner confirmation, with the stated limit that an agent can create and use accounts on any site it chooses, a look-alike site included, the only secret exposed being the one it created there. The pending version becomes current only when the owner confirms; the agent's own report of a successful signup is not evidence (PD-67). Password change on an existing login by agents is later, on demand (PD-70).

### 6.8 SSH login (FR-23, PD-25, AC-18)

1. The agent runs `ssh host` with `SSH_AUTH_SOCK=…/run/ssh/agent.sock` (from `kexat env`).
2. The core accepts the connection (node ACL, `getpeereid` equals owner), spawns an `ssh` helper job for the connection, and walks the peer's ancestors to label the session.
3. `ssh` sends `session-bind@openssh.com`. The helper parses; the core verifies the bind signature over the session id with the host key bytes itself, records one bind, poisons the connection on a second bind, a forwarding bind or a failure.
4. `REQUEST_IDENTITIES`: the core lists only Ed25519 and ECDSA keys that are Free or Ask-with-grant and whose recorded host keys include the bound key. Never keys and owner-only RSA keys never appear.
5. `SIGN_REQUEST`: the helper parses the userauth data; the core re-checks session id, host-bound key, user name and key by byte comparison, applies rules 1 to 11, commits the log entry, signs with `ed25519-dalek` (ADR 0045) and returns the signature (at most 8 signs per connection).
6. Any failure: `SSH_AGENT_FAILURE`, reason visible through `kexat why`.

### 6.9 Website login fill (ADR 0052, built last; FR-20, FR-48, PD-17, PD-22, PD-63, PD-75, PD-84, AC-20, AC-21, AC-47)

The intended promise is the wide one of PD-75, claimed only as SECURITY_ARCHITECTURE 11 words it and not before SA/S-11 is published: Kexat's replies to the agent, its log entries and its errors never contain the password, so it is kept out of the AI model's context unless the agent reads it from the page or obtains it through the bridge; any program of the owner account can obtain a Free website login through the bridge, and an Ask one while any session's approval for it is live until a pin is shown to hold; an agent that controls the browser can read a filled password and may obtain the session that follows. Website login is theft-possible; nothing here is called blind (PD-25).

1. The agent navigates to the login page and calls `fill{mode: login, page_url}`.
2. Check order: visible login whose recorded website host equals the page host exactly (4.8.2; base-domain matching is open, OQ-85); level and grant (Ask needs a live grant from 6.5, whose popup marks the website name as claimed, not verified, PD-65 (c)); rate limits (4.5); Remote Login rule (4.8.2).
3. The core sends `locate` on the admitted host connections (for an Ask login, only on the channels pinned to the grant, recommended, 4.8.1); exactly one tab must match, else `ambiguous_page` or `no_matching_page`.
4. The core commits the log entry, then sends `fill` with username and password to the one host connection bound to this single-use request id; the extension re-checks the origin and fills. Kexat does not submit (PD-84, OQ-85).
5. Reply: filled roles, `second_step` and the label "agent can see this"; the item's current version gets the agent-exposed flag (PD-22, PD-84).
6. If the page then asks for a code, the reply carries the PD-17 text and `none_held`: authenticator code (TOTP) fill is later, on demand (PD-70), and Kexat never reads email or messages (FR-48).

### 6.10 Passkey sign-in (ADR 0052, built last; FR-21, PD-66, PD-79, PD-80, C-1, AC-46)

No passkey signing is built before an ADR adds its signing algorithm to the ADR 0045 set (4.8.3). Stated limit (PD-66): the vault cannot verify which website asks, and a passkey here is no stronger than a password.

1. The page calls `navigator.credentials.get`. The extension's wrapper passes the request through the host to the core as flat frames; if Kexat holds no passkey for the claimed relying party, or mediation is conditional, the request goes to the browser's own flow unchanged.
2. The core applies the WebAuthn client checks of 4.8.3 over the claimed values and the bridge's parent-process check (an added guard with no claim, PD-78 (b)). Never passkeys get the same reply as no passkey (PD-10); an imported passkey whose site the owner has not confirmed is unusable (PD-79 (b)).
3. Free: the core signs with no popup, setting the user-presence flag on the reading that the agent is the account's user (PD-90) and never asserting user verification (PD-79 (a)), after the owner has seen the Free warning (PD-65 (c), PD-80). Ask: a grant never serves a passkey signature (PD-91, closing PRD OQ-88); the core enqueues a popup for each signature (C-1: refused during a cut-off) showing the website name and relying party as claimed, not verified, so every Ask signature needs the owner's Touch ID, and user verification is asserted for it because Touch ID happened (PD-79 (a)). Every signature, Free included, is logged before it is returned (4.8.3).
4. On a signed yes the core builds `clientDataJSON` and the authenticator data, asserts user verification only because Touch ID happened for this signature, signs, logs before it returns the assertion, and grants for the session as 6.5 does. Any other outcome returns `NotAllowedError`.

Passkey creation by an agent is flow 6.22.

### 6.11 Hand-over via `kexat run` (FR-24, FR-25, PD-11, AC-19, EC-31)

1. The owner has switched on hand-over for this secret (owner action, Touch ID).
2. The agent runs `kexat run --env DB_PASSWORD=<ref> -- psql …`.
3. The CLI registers its process as a session root and requests a hand-over grant: Free with the switch on is granted at once; Ask needs a popup whose statement kind is `handover` and which says the program will receive the value.
4. The core commits the log entry, sets the agent-exposed flag on the current version, and returns the value to the CLI over the agent socket.
5. The CLI starts the child with the value only in its environment (or on its stdin with `--stdin`), wipes its copy, and waits; it exits with the child's status. The value goes to the program the agent started, not into the agent's replies. An agent that chooses the program can still read it (for example `kexat run --env K=<ref> -- printenv K`): a hand-over is a disclosure, which is why the item's agent-exposed flag is set at step 4. Whether other programs on the Mac can read a child's environment is UNVERIFIED (TM/SP-27), so `--stdin` is preferred. This is the wording of the claim in SECURITY_ARCHITECTURE 11.1, which wins over any other text (TM T-102, TM 15, IND-01, review SEC-04). MCP `reveal` and `kexat reveal` remain labelled last resorts.

0.1 (ADR 0059 items 3, 10 and 28; PRD OQ-122): step 1 does not exist and step 3 needs no grant and no popup. The mark of the record decides in their place: a visible record is handed over, a blind one is refused with `handover_not_enabled`, and a request over Remote Login is refused with `remote_session` (4.5.1). Steps 4 and 5 hold.

### 6.12 Cut-off and resume (PD-07, FR-18, FR-19, SEC-12, AC-12, EC-24, EC-29)

1. Every popup that ends without a yes increments the persisted count: deny, close, 5-minute timeout, Touch ID unavailable, app gone. A popup whose requester exits stays on screen marked "the requester has exited" until dismissed or expired; it still counts (F4 RT-11).
2. At 3, the core sets `approvals_paused`, withdraws queued requests with `approvals_paused`, and raises the one alert, which names the sessions that asked (with their reported programs, including exited ones).
3. Free continues. C-1 popups (agent-typed values, Ask passkey signatures and agent passkey creation with the starting-level setting off) are refused. The cut-off stops popups only: live Ask grants keep working until they end (PD-07, SEC 4.2). The alert points the owner to the two stops of ADR 0048 (accepted 2026-12-12 as amended, PD-93; `end_grants_and_sessions` stays proposed, the Seal is decided by PD-64): the Seal on the menu bar item, which stops all agent use, Free included, until the owner unseals with Touch ID (PD-64, 6.21), and `end_grants_and_sessions` on the owner channel (recommended in ADR 0048: the Kexat window only), which keeps Free working (OQ-49 closed by PD-64).
4. The owner resumes in the Kexat window: owner action `resume_popups`, one Touch ID. Count resets.

0.1 (ADR 0059 item 3): there are no popups, so there is no cut-off and `resume_popups` does not exist.

### 6.13 Backup (PD-18, FR-35, AC-32)

1. A trigger from 5.4 fires (snapshot or change delta). If `tmp/` is at its bound or the last snapshot is unacknowledged for over 2 hours, nothing is produced (5.4).
2. On a read connection the core exports to an in-memory database and **ends the read transaction before age starts**, so WAL checkpoints are never blocked during encryption (REL-08). It then serialises, runs the pre-encryption check (5.4), builds the manifest (including wrapped K_val and name fields), computes the HMAC, appends padding, and streams the ustar through the `age` crate's encryptor (4.11); the ciphertext goes to `tmp/`.
3. The core checks the age header (one stanza, right type), records SHA-256 and size, and sends `backup_write{fd, name}` to the app.
4. The app writes copy 1 (and copy 2 if mounted) by temporary name and rename, then acknowledges.
5. The core applies retention and sends delete instructions for files it recognises by tag. It warns per PD-18.
6. If the app is not running, backups queue and the Kexat window warns when it returns (F3 4.2).

0.1 (ADR 0059 item 21): the copier LaunchAgent does the work of the app in steps 3, 4 and 6 (5.4, 5.7). Three points are set by no record and need a ruling: the channel between the core and the copier for the finished file and the acknowledgement (4.2, 0.1 note); who deletes the files in copy 1 and copy 2 that step 5 retires; and where the PD-18 warning of step 5 is shown, beyond the staleness banner in every reply and the copier's macOS notification (item 21). Whether the stop in step 1 holds in 0.1 needs a ruling (PRD OQ-165; 5.4, 0.1 note).

### 6.14 Restore on a new Mac (PD-19, FR-37, FR-38, DEP-09, AC-33 to AC-35)

1. The owner removes the old Mac from their accounts and erases it with Find My (PD-19).
2. On the new Mac: install (6.1), auto-login check, Touch ID enrolment (new keys, owner uid bound).
3. The owner picks the backup folder in the app; the app lists names and fetches evicted iCloud files with a bounded wait (F5 6.6).
4. Candidates are ranked by parsed name (5.6). The quiet phase of 6.2 step 4 starts here and lasts through step 5; its override is held in memory and logged when the restore commits (ADR 0039 amendment of 2026-12-11, accepted by PRD PD-124). The owner types RK. The core decrypts the top candidate with the `age` crate (4.11; whether this decryption may run in the core is open, PRD OQ-53, IND-06), verifies the HMAC, the name-to-manifest match, the payload hash, `integrity_check`, the log chain to the manifest head, the schema, closed segments listed in the manifest and the change deltas that extend the snapshot (gaps flagged, not fatal). A snapshot in an older format inside the 12-month window is migrated as part of the restore (5.7 item 9). It shows date, log count and epoch; the owner confirms.
5. Rotation, built as a new generation (5.3.1): new MK, K_db (new SQLCipher file built from the snapshot plus its deltas), K_val (every payload resealed with its AAD), K_name (restored one retired), new RK shown and typed back, new recipient, K_auth and wrapped K_val, epoch raised, core floor raised to at least the writer build, log continued with a "restored from backup" entry.
6. New snapshot and segments written and test-restored with the new RK; supersession marker written; old-epoch files the app can reach are deleted only after the new backup passes; copy 2 marked stale until mounted.
7. The agent repeats its setup steps on the new Mac (TM v1 item on agent reconnection after recovery, settled; TM 17).

0.1 (ADR 0059 items 12, 16, 19 to 21; PD-110): the owner runs restore as the root step of 4.6 and types the recovery key there; there is no Touch ID enrolment and no app. For each file, the age header parse, the decryption and the capped framing read up to the `.hmac` member come first and run in the core on unauthenticated bytes (PRD OQ-53, OQ-131); the header parse and the framing read are capped and fuzzed. The core then verifies the `.hmac` member, and every other parse of the file waits for that check. Restore stops at the first gap in the chain and names the records whose latest changes are lost. Step 5 holds: the recovery key and K_auth rotate, and the new recovery key is shown once under the rules of setup.

### 6.15 Recovery key re-issue on a working Mac (PD-20, FR-33, FS-04)

1. The owner starts "re-issue recovery key" in the Kexat window: owner action `reissue_recovery_key`, one Touch ID.
2. Full rotation, as 6.14 step 5 but without a restore (F5 ruling, RT-2): new MK, K_db, K_val with reseal, K_name, RK, K_auth, recipient; slot D re-wrapped to the unlock public key (SA-D4); epoch raised.
3. Quiet phase as in 6.2 step 4, with the override logged at once (ADR 0039 amendment of 2026-12-11, accepted by PRD PD-124); the write hold of 5.3.1 step 7 applies until the commit. New RK displayed and typed back; new backup written and verified with it; supersession marker; reachable old-epoch files deleted; copy 2 marked stale and the owner asked to mount it (F5 RT-6). Re-issue may finish without copy 2 mounted (PD-37 e).
4. The owner is told that copies outside Kexat's reach stay readable with the old key (F5 7.1 item 4).

0.1 (ADR 0059 item 19): this flow does not exist; `reissue_recovery_key` is absent. Only a restore makes a new recovery key (PD-110).

### 6.16 Touch ID outage, fingerprint change and missing keys (PD-45, E-2, F1 RT-2, F1 RT-3)

Amended 2026-12-08 (PD-45, ADR 0010 option 3). There is no device code, no slot L, no break-glass and no 24-hour wait in the first release. The earlier text of this section (real-outage gate, 3-use limit, device-code re-issue, re-enrolment wait; review SEC-09, IND-04) is superseded and kept only in ADR 0010's history.

**Touch ID unavailable** (no sensor, keyboard unplugged or unpaired, lid closed with a non-Touch ID keyboard, lockout after 5 failed matches).

1. The Kexat window shows the LocalAuthentication reason Touch ID failed and tells the owner to re-pair or reconnect a Touch ID keyboard, or to wait for the lockout to clear (F1 6.6). An unplugged or unpaired Touch ID keyboard is this same state, treated as Touch ID temporarily unavailable (PD-05, PD-40, PD-45 d); there is no separate state.
2. After a start, the vault stays `locked` (Free included, PD-04) until a Touch ID unlock succeeds. Nothing in the Kexat window or in any agent reply offers a paper-secret path. The owner can restore from backup with RK (6.14) if Touch ID cannot be brought back.
3. While the vault is unlocked, Ask ends `touch_id_unavailable` as in 4.4 step 7 and 4.12.

**Fingerprints changed or Touch ID keys missing** (keys deleted, or invalidated by a fingerprint change under `biometryCurrentSet`).

1. The Kexat window shows "Touch ID keys missing" or "fingerprints changed"; Kexat never asks for a paper secret on its own (F1 4.4, F1/SP-8). The vault stays `locked`.
2. The only way to new Touch ID keys is a restore from backup with RK on this Mac (6.14 steps 3 to 6, with the Touch ID enrolment of step 2 creating the new keys), with the quiet phase of 6.14 step 4 and the high-water mark check of 5.6 ("This Mac, keys lost"; ADR 0017 and ADR 0039 amendments of 2026-12-11, accepted by PRD PD-124). Restore rotates every key and prints a new recovery key. There is no wait period and no local recovery-key slot (SA-D4 stands).
3. Stated costs, accepted (PD-45): any fingerprint change means a restore; the recovery key is typed on this Mac in that rare event (F1 RT-3 residual), reduced but not removed by the quiet phase.
4. Against T-099 (a thief with the Mac and the login password adds a finger): the invalidated keys cannot be replaced without RK, which the thief does not have, so the thief cannot re-enrol. A T-099 case stays in F1/SP-13.

0.1 (ADR 0059 items 2 and 3): 0.1 uses no Touch ID, so neither case arises. A generation whose vault key file is missing is incomplete, so the core enters `degraded` with the reason "data missing" and offers restore (start-up rule of 5.3). Proposed, not decided: the same for a key file that is present but that the core refuses (ADR 0008, amendment of 2026-12-22; PRD OQ-137).

### 6.17 Update (F3 ruling, PD-04, PD-26)

1. The core has the courier fetch the signed update manifest as a job with no secret (6.23, PD-71), verifies its signature over the raw bytes, has the helper parse it and pushes `notice{kind: update_available}` (3.11, ADR 0041 and its amendment of 2026-12-11). The app shows an informational notice: expected file name, size and SHA-256 checksum, and the instruction to check the downloaded file against the checksum before opening it (PD-47). Security releases are marked as such. The app opens the compiled-in download page. Proposed (ADR 0049, Proposed; unproven until F3/S15 passes): the owner then picks the downloaded file in the Kexat window, the core hashes its own copy against `file_sha256` and the app opens the Installer only on that verified copy (3.11).
2. The owner downloads in a browser and installs (6.1 steps 2 to 4). Postinstall restarts every Kexat LaunchDaemon and the owner's LaunchAgent. A courier job in flight when the core stops has its reply withheld and the courier exits (PD-82, 4.3.1).
3. The new core starts `locked` (PD-04). The owner unlocks (6.3), which runs any migration (5.7), raises the core floor to the new build only after that migration's verified commit, and, if the release requires it, moves the Secure Enclave keys along the access-group chain (6.3 step 9).
4. Running shims and the app at or above the peer floor and inside the protocol range keep working: their build stays in the pinned hash set (4.1), and each shim reconnects and registers a new session with no grant from before the update (3.5). Older ones get `client_outdated` and exit; MCP clients may not restart a server on their own (F3 RT-2), so the message tells the agent's user to restart the session.
5. Installing an older package: the older core reads the core floor after unlock, relocks with "install build N or later". It starts although `.accounts` holds a line for a role it does not have (Proposed, ADR 0036 amendment of 2026-12-22). Bad releases are rolled back by shipping a higher build.

0.1 (ADR 0059 items 2, 12, 19 and 23; PRD OQ-125): the owner installs through the root step `kexat update <file>`: the core hashes the streamed package against the signed manifest and writes it to a core-owned directory, and the owner opens only that copy. The new core opens the vault on its own, without the owner. Step 3 has no Secure Enclave key move and step 4 has no app and no pinned hash set (4.1, 0.1 note). SA/S-15 gates this path.

### 6.18 Owner logout (PD-04, FR-40)

1. The owner logs out. The owner's `loginwindow` exits; the console user changes.
2. The core's next poll (at most 2 seconds) or the console-user notification finds that the pinned session `loginwindow` (3.1 item 5) no longer exists; a second check confirms (SA-D1).
3. The core wipes MK and subkeys, ends grants, sessions and popups, closes helper jobs, sets `locked`. Agent processes that survive logout get `vault_locked`. What a logout does to a courier job in flight is open with PRD OQ-60; recommended: the core closes every job connection, so the courier wipes its value and exits, and the agent gets the reply-withheld code as after a seal (ADR 0050).
4. At the next login, unlock as 6.3.

0.1 (ADR 0059 item 2; PRD OQ-116): there is no logout lock; a logout does not lock the vault.

### 6.19 Uninstall (OPE-01, SA-D15)

The `.pkg` format has no native uninstall, and the install is root-owned on purpose (PD-26), so removal needs one administrator prompt, like install.

1. The owner chooses "Uninstall" in the Kexat window and picks a mode:
   - **Keep data:** remove the software; keep `data/`, `.accounts`, the role accounts and the Secure Enclave keys, so a later install finds the vault `locked` and unlocks it with Touch ID.
   - **Remove everything:** delete the vault on this Mac. Backups in copy 1 and copy 2 are not touched and stay readable with the recovery key; the screen says so in plain words.
2. **Remove everything is confirmed first.** It needs the vault `unlocked` and an owner action `uninstall_remove_all` with one Touch ID over a statement that names the vault id and says "delete the vault on this Mac". On the signed yes the core crypto-erases: it deletes both slot files of every generation (no wrap of MK remains), then the generations, `CURRENT`, `tmp/` and `state/`, and enters `uninitialized`. The Touch ID is a guard against mistakes and against an agent driving the window; it is not a defence against root or the admin password (E-5).
3. The app removes what lives in the owner account: the Secure Enclave keys (remove everything only) and the MCP client registrations it can find. It shows a checklist of what it could not remove (other MCP client configurations, and the unpacked Kexat extension, which the owner removes from Chrome by hand; ADR 0034 amendment of 2026-12-11).
4. The Kexat window shows the exact command and the expected signer, and the owner runs it in Terminal: `sudo "/Library/Application Support/Kexat/bin/kexat-uninstall" --keep-data` or `--remove-everything`. The tool accepts only those two flags and no path. If its install root, a folder outside it in which it deletes or a folder above them fails the folder checks that the ADR 0036 amendment of 2026-12-22 sets for the core ("How the core reads it"), or a component of those paths is a symbolic link, it deletes nothing in either mode, names the folder or link and exits with a non-zero status, and step 6 does not apply to that run; an administrator fixes the folder, installs the same release again and runs the tool again. It then deletes only through folder handles that it opened without following a link, follows no link inside the tree and enters no other file system (Proposed, same amendment). Otherwise it `bootout`s every Kexat LaunchDaemon (core, helper, courier) and the LaunchAgent, deletes their plists, `bin/` except the tool's own file, the app bundle, `run/`, `helper/`, the courier's socket directory, `.identity` (Proposed, ADR 0036 amendment of 2026-12-22), and, once the website work ships, the native messaging host and its system-wide Chrome manifest. With `--remove-everything` it also deletes `data/`, the role accounts that match `.accounts` (below) and, only after them, `.accounts` (the order is Proposed, ADR 0036 amendment of 2026-12-22), so that a run that was interrupted can be finished by running the tool again. In both modes it then runs `pkgutil --forget` and deletes its own file last; anything already gone counts as done (Proposed, same amendment). It finds the plists by the install root their program lies in, the native messaging manifest by the install root its host path lies in (one that it cannot read as such a file stays, and the tool prints its path), and the package identifier from the receipt that lists its own path, and it deletes each role account whose name, `GeneratedUID` and UID all match its line in a valid `.accounts` that passes the owner, mode, link and access control checks (Proposed, ADR 0036 amendment of 2026-12-22); what it does with one that does not match is open (PRD OQ-177). Until the maintainers accept that amendment, the step in force is ADR 0034 as accepted: the tool deletes their plists, `bin/`, the app bundle, `run/`, `helper/`, the courier's socket directory and, once the website work ships, the native messaging host and its system-wide Chrome manifest, and runs `pkgutil --forget`; with `--remove-everything` it also deletes `data/`, `.accounts` and the three role accounts; the folder refusal, the handle rule, the order and the account match above do not apply yet. Keep data keeps the courier role account with the others.
5. **Vault cannot be unlocked** (Touch ID keys lost, or `degraded`): remove everything cannot be confirmed with Touch ID. The owner uses `--keep-data`, then removes the data with the documented `sudo` command; an administrator can always do this (E-5). The tool refuses `--remove-everything` unless the core has completed step 2 or `data/` no longer holds a `CURRENT`.
6. After either mode no Kexat process or plist remains; after remove everything no account, keychain key or data remains either, and a clean install succeeds. The install, uninstall, install cycle in both modes is a T2 test (SA/S-8). The PRD requirement for this is FR-50 and its acceptance criterion is AC-60, decided as PD-41 (formerly OQ-43).

0.1 (ADR 0059 item 19; PRD OQ-125): there is no Kexat window and no Touch ID, so steps 1 to 3 do not run. Uninstall and remove-everything run only from the root uninstall tool, by absolute path with the administrator password (`/usr/bin/sudo "/Library/Application Support/Kexat/bin/kexat-uninstall"`), from `zsh -f`; no agent command reaches either mode. Remove everything deletes the key file with the generations and the vault. Backups in copy 1 and copy 2 are not touched and stay readable with the recovery key. There is no recovery key re-issue in 0.1: losing the paper recovery key makes the backups unopenable (stated limit).

### 6.20 Owner secret management (IND-02, review SEC-02, SA-D16)

The owner adds, edits, deletes and restores the secrets agents use in the Kexat window (FR-01, FR-03). Kexat is the agent vault only and does not replace the owner's password manager (PD-49; FR-02 is dropped until autofill returns). Every one of these is an owner action (`owner_action_begin{kind, params}`, 4.2) checked by the core; the kinds below extend the owner-action list in SECURITY_ARCHITECTURE 4.4. Where a Touch ID is needed, the statement carries a digest of the exact change, so one touch approves one named change. Every per-item kind ends all live grants on the affected secret (review SEC-10) except `add_item`, and every kind is logged; the vault-wide starting-level setting changes no existing item and ends no grant.

| Kind | Touch ID | Statement binds | Why (PD-06 rule) |
|---|---|---|---|
| `add_item` | No | n/a | New items start at Ask; nothing is widened. Value typed or vault-generated; a generated value has no agent-exposed flag. |
| `edit_item` | No | n/a | Name, username, notes and custom fields that do not change where or how agents use the secret. Changing them widens nothing. |
| `owner_set_value` | Yes | item id, new version number, `operation_digest` = HMAC-SHA256(K_opd, value), as for `agent_typed_change` | Stops an Accessibility agent from swapping a credential through the owner's editor (review SEC-02, T-055). Extends PD-06; accepted together with A-02 and A-03 (PD-33). A vault-generated value that no agent has received clears the "agent can see this" label (FR-49); an owner-typed value does not clear it. Every earlier version is kept (PD-21). Covers TOTP seeds and key material as well as passwords and API keys. |
| `set_place` | Yes | item id, old and new place (API host, website host list, SSH host and recorded host key); which statement position carries the new place in readable form is open (PRD OQ-64) | Changes where agents can send a secret, so it widens (PD-06). Includes narrowing edits, because the core cannot judge which edits are safe. |
| `set_injection` | Yes | item id, old and new header name and prefix; which statement position carries the new header and prefix in readable form is open (PRD OQ-64) | Changes what the upstream receives; checked against the injection allowlist (4.9.1, review SEC-07). |
| `restore_version` | Yes (follows `owner_set_value`: decided as PD-33, formerly OQ-34; ADR 0037) | item id, source version number, digest of the source version's sealed payload | Makes an earlier version current by appending a new version that copies its payload (versions stay append-only). The new version carries over the source version's agent-exposed flag, so the label stays true (FR-49, PD-09). Logged as a restore (AC-24, AC-25, FR-30). |
| Starting-level setting on ("accounts created by agents start as Free"; kind `set_agent_start_level`, SEC 4.4) | Yes; turning it off needs none | the new setting value | Gives agents more (PD-06, PD-72): everything an agent creates afterwards starts at Free: an API key an agent created is usable at once at the host the agent recorded, frozen at creation, with no owner approval (PD-88), and a passkey created through the bridge, an owner registration through the page included, needs no Touch ID and starts at Free (PD-89, PD-94). An agent can never turn this setting on, which stays an owner action with Touch ID on the owner socket only (a window-driving agent can stage it for the owner's touch, THREAT_MODEL T-011) (PD-87). The window shows the fixed warning texts recommended in ADR 0051 before the touch, among them the text PD-94 requires: a passkey the owner registers through the page also starts at Free with no Touch ID. Not a per-item change, so no grant ends. |
| `confirm_place` for a website host, passkey relying party or imported passkey site | Yes | item id and the place | Makes an imported or agent-supplied place usable (PD-79 (b), ADR 0037 amendment of 2026-12-11). |
| `delete_item` | Yes | item id and name | Removes undo (PD-06). The item becomes a tombstone at once: every version's payload is cleared as in `clear_versions`, places and grants end, agents see `nothing_available` as if it never existed (PD-10), and log references stay. The window says "deleted, cleared from this Mac", never "erased": backups made before the deletion keep it until retention ages them out, and copies outside Kexat's reach keep it longer (F5 RT-16, SECURITY_ARCHITECTURE 11). There is no undelete; restoring a deleted item means restoring a backup. |

Flow, for the Touch ID kinds:

1. The owner makes the change in the Kexat window; the app sends `owner_action_begin{kind, params}` with the full new state (for `owner_set_value`, the value travels sealed to the core exactly as an agent-typed value does, 6.6).
2. The core validates it (allowlists, sizes, place grammar), mints the statement with the change digest and replies with `show`. The owner action takes the popup slot ahead of queued agent requests; an agent popup on screen is re-queued, not ended (7.3, DP-2, ADR 0019).
3. On a signed yes the core applies the change in one transaction together with its log entry, updates the anchor MAC if a policy row changed (5.1), ends all live grants on the item, and schedules a snapshot (5.4). Any other outcome changes nothing. An owner action that ends without a yes does not count toward the cut-off, because the cut-off guards against agent-driven fatigue (DP-5, ADR 0019, confirming this document's reading of PD-07).

Values shown by `view_value` and the editor are in views marked not accessible to assistive technology (3.3).

The tightening kinds `seal` and `end_grants_and_sessions` need no Touch ID and are described in 6.21 (ADR 0048, ADR 0037 amendment of 2026-12-11).

0.1 (ADR 0059): there are no owner actions with Touch ID and no owner-only powers; an agent's create, change and delete take effect at once, every earlier version and every deleted record is kept and restorable with no command that erases history, and a record's host is fixed at save with no change command (PRD OQ-118, OQ-119, OQ-121).

### 6.21 Seal and unseal (PD-64, PD-82, FR-55, AC-62, AC-67; ADR 0048)

1. The owner clicks Seal on the app's menu bar item. It is reached from nowhere else: no hotkey, no command-line form, nothing on the agent socket, the ssh-agent socket, the fill socket, the CLI or the MCP server (INV-03, PD-64). The app sends `owner_action_begin{kind: seal}` on `run/owner.sock`. No Touch ID: it only tightens (PD-06).
2. The core applies it at once and never delays it (PD-82 (b)): it wipes the VMK and every subkey, ends every live grant and every session, withdraws every popup with reason `ended`, hands out no further courier job and no waiting request, cancels every fill, signup fill, re-fill and passkey signature that it has approved or generated but not yet delivered to the bridge host, closes every fill-socket connection, and writes one fixed-length log entry that records the owner connection's peer process id, so a seal loop stays visible (ADR 0048). Recommended order (open with OQ-65): stop hand-outs, grants and popups, cancel undelivered fills and passkey signatures and close the fill-socket connections first, commit the seal marker and the log entry, then wipe, within a fixed time bound, since a durable write after the wipe can be lost on restart; if the commit misses the bound the wipe goes ahead. A staged operation in progress is cancelled and its uncommitted generation deleted; it is started again later (5.3.1 step 7).
3. A courier job already in flight is not recalled: its connection stays open, so it finishes or hits its 55-second deadline, and the core discards its reply unread; the agent gets the reply-withheld code (4.12) and the job is logged as sent with its outcome unknown (PD-82 (a)). Stated limit: that job's value stays in the courier until the job ends, and a job handed over but not yet transmitted (name resolution, TLS handshake, launch) may still be sent after the seal; a fill or signature that the bridge host has already passed to Chrome or the page is not recalled; one the bridge host still holds is dropped, not delivered, when step 2 closes its fill-socket connection, or at a deadline of its own, whose value is set with SA/S-11 (ADR 0052 (h)).
4. Every agent request, Free included, now gets `vault_locked` (4.4 step 4).
5. The seal persists across a core restart and a reboot until the owner unseals (PD-64). Its form is open with PRD OQ-65; recommended: a marker committed under the generation rules of 5.3 before the seal is reported done and read at start-up, so the core starts sealed (the `locked` state of 7.1 with the seal marker set) and the unlock screen shows "Sealed by the owner at <time>"; a crash before the marker commits starts the core locked under PD-04, which is no weaker. Whether a completed restore or recovery clears the seal also stays with OQ-65.
6. **Unseal.** The owner picks Unseal on the sealed screen and unlocks with one Touch ID as in 6.3 (its sealed branch, step 3); the core never starts this unlock on its own (required, ADR 0048), and (recommended) the unlock clears the marker in the same commit. Ask secrets need new approvals afterwards.
7. **End all grants and sessions (`end_grants_and_sessions`, ADR 0048).** On the owner channel only (recommended in ADR 0048: from the Kexat window, not the menu bar item), no Touch ID: the core ends every grant and session, withdraws every open request with reason `ended` (whether a withdrawn popup counts toward the cut-off follows PD-07 and ADR 0019 unchanged), and closes every agent-socket connection; the vault stays unsealed and Free keeps working. Agents see `vault_unavailable` until their shims have re-registered.
8. Stated limit (T-011, T-079, T-132, T-133): a window-driving agent, or a same-user process that reaches the menu bar item or holds the owner connection, can seal or end grants without Touch ID: denial of service only, which the owner's Touch ID clears. No SEC 11 claim is made for either action.

0.1 (ADR 0059 items 2 and 19, M7): there is no Seal and no `end_grants_and_sessions`. The owner can stop Kexat with `/usr/bin/sudo /bin/launchctl disable system/<label>` and `/usr/bin/sudo /bin/launchctl bootout system/<label>`, then `/usr/bin/sudo -k`. This is an available action, not a claimed control.

### 6.22 Passkey creation by an agent (ADR 0052, built last; PD-74, PD-68, PD-72, PD-89, C-1)

1. On a site's registration page the page calls `navigator.credentials.create`; the extension's wrapper passes the request through the host to the core as flat frames. Passkey requests start in the page, not as a tool (PD-66).
2. The core applies the checks of 4.8.3 over the claimed values (recommended: the agent write limits of TM 11.1 count a creation, as they count a signup). With the owner's setting "accounts created by agents start as Free" off (the default), it then enqueues a C-1 popup (refused during a cut-off): one Touch ID at creation, through the approval statement with the website name marked as claimed, not verified (PD-74, ADR 0011 amendment of 2026-12-11). With the setting on, there is no popup and no Touch ID (PD-89, ADR 0052 (m) as amended 2026-12-12).
3. On a signed yes, or at once with the setting on, the core generates the key pair in the vault, stores the private key sealed (ADR 0051 rule 2) with the credential id, relying party id, user handle and algorithm, logs, and returns the registration response through the host (its exact form set with the passkey work). No passkey creation or signing is built before the signing-algorithm ADR (4.8.3).
4. The record is classed as created by an agent, as is every creation through the bridge: it starts at Ask with the owner's setting off and at Free with it on (PD-89, closing PRD OQ-93), so with the setting on a passkey the owner registers through the page also starts at Free with no Touch ID, a stated limit (PD-94); it appears in the owner's list of records agents created, and its first use follows PD-83 (4.5).

### 6.23 Update check through the courier (PD-71, ADR 0041 and its amendment of 2026-12-11, AC-38)

1. At start and then about once a day, the core opens one job connection to the courier, on the slot kept for the update check outside every session's share (3.14), and hands it an `update_check` job (4.3.1): the one fixed HTTPS address compiled into the core (recommended: named in the job, so the courier holds no destination of its own), the response cap of a few KiB and the deadline. The job carries no secret and no vault id, count or other vault data.
2. The courier applies its dial rules (system trust with the host name validated, the private-address check, the dial-time pin), sends with no cookies, no cache and no redirect followed (a 3xx is a failed fetch), and returns the raw bytes without interpreting them; then it exits.
3. The core decodes the reply as hostile, splits it at the fixed offset and verifies the Ed25519 signature with `ed25519-dalek` `verify_strict` over the raw manifest bytes; only verified bytes go to the helper's `manifest` job (4.3), and the core re-checks the fields by comparison and pushes the notice (6.17).
4. An altered manifest fails the signature check and is discarded; a withheld one meets the 45-day stale-manifest warning (3.11). The core opens no outbound connection for any of this (PD-59, PD-71; SA/S-10 checks it).

---

## 7. Concurrency and state machines

### 7.1 Vault lock states (core)

```mermaid
stateDiagram-v2
  [*] --> uninitialized: no CURRENT and no committed generation
  [*] --> locked: CURRENT names a complete generation
  [*] --> degraded: CURRENT names a missing generation, or crash loop
  uninitialized --> unlocked: setup commits (6.2)
  unlocking --> degraded: SQLCipher guard fails, migration fails, or crash loop
  degraded --> locked: owner restores, or a fixed build starts
  unlocked --> uninitialized: remove everything confirmed (6.19)
  locked --> unlocking: app connected, outer sent (when sealed, only after the owner picks Unseal, 6.3 step 3)
  unlocking --> locked: Touch ID failed or app gone
  unlocking --> held: anchors ok, rollback choice pending
  unlocking --> unlocked: anchors ok, no rollback
  unlocking --> locked: anchor mismatch or core below core floor (fail closed)
  held --> unlocked: owner restores or accepts older vault (Touch ID)
  unlocked --> locked: owner logout (SA-D1), seal (PD-64) or core exit
  held --> locked: owner logout, seal or core exit
```

| State | Agent requests | Owner channel | Notes |
|---|---|---|---|
| `uninitialized` | Refused (`vault_locked`) | Setup only | Entered only when there is no `CURRENT` and no committed generation (F1 RT-4, start-up rule in 5.3); uncommitted generation directories are deleted at start (5.3.1). |
| `degraded` | `vault_locked` | Status, reason, restore, log view where the database can still be read | The core stays up instead of refusing to start, so launchd does not respawn it in a loop (one exception, Proposed, ADR 0036 amendment of 2026-12-22: a failed check of the install identity, 3.1). Reasons: SQLCipher runtime guard failed, migration failed (names the build to reinstall), crash loop (5.7), data missing, database damaged. Never serves agents (SA-D14). |
| `locked` | `vault_locked`, Free included | Unlock (which also unseals), restore | VMK absent. Refusals buffered (5.5). Owner admission uses `owner.hint` until unlock. After a seal the vault stays here across core restarts and reboots until the owner unseals with Touch ID (PD-64); whether "sealed" is a persisted state of its own or a marker read at start-up is open (PRD OQ-65; recommended: a marker, so no new state is drawn here), and the unlock screen names the seal. "Sealed" in this document means this state with the persisted seal state set (recommended: the seal marker); while sealed, the core sends `unlock_request` only after the owner picks Unseal (6.3 step 3; required, ADR 0048). |
| `unlocking` | `vault_locked` | Awaiting `unlock_inner` | At most 60 seconds, then back to `locked`. |
| `held` | `vault_locked` | Rollback choice, log view | VMK present; nothing served to agents (5.6). |
| `unlocked` | Served per check order; `vault_busy` during the write hold of a staged operation (5.3.1 step 7) | Everything; during that write hold the only owner changes accepted are a guard-level raise, the Seal, the lock on logout and `end_grants_and_sessions` (ADR 0048), each of which cancels the operation; the Seal is never delayed (PD-82 (b)), while what a guard raise and `end_grants_and_sessions` do stays with PRD OQ-65; a restart, crash or update ends the core and step 6 applies | Normal. |

The core is a single process. Each socket connection is served by its own thread, plus a writer thread where the core pushes to it (ADR 0055); shared state (grants, queue, cut-off, statement store, session table) is owned by one actor (a single thread that owns the state and receives messages), so every transition is serialised. There is no async runtime: the core uses standard-library threads and blocking I/O, each listener has its own thread budget from the caps of 3.2 and 4.1, and every call's total deadline is measured on the one clock interface (ADR 0055). Database writes go through one writer connection on a dedicated writer thread with group commit (5.5); the actor never waits synchronously on an fsync, a helper reply or an upstream call, so one slow disk or one slow upstream cannot stall the cut-off, the logout poll or other requests (REL-07, REL-08). Reads use a pool of read connections under WAL. There is no idle auto-lock: the only ways to `locked` are a core start (after a restart, crash or update), owner logout (PD-52) and the Seal, the owner's one-click stop on the menu bar item (PD-64, ADR 0048, 6.21; OQ-49 closed by PD-64). The actor never waits on a courier either: courier I/O runs on the job connection's own thread with the job deadline (3.14).

**Liveness without self-kill (REL-07, SA-D14).** The actor updates a heartbeat every second. A thread that holds no locks serves `status_request` on `run/owner.sock` (4.2) from that heartbeat; if it is older than 15 seconds the app shows "Kexat not responding" with the reason class. The core does not kill itself: PD-04's lock on a restart is accepted for crashes, and a hang is not turned into one automatically. The owner restarts the core deliberately, by restarting the Mac or by running the command the Kexat window shows, `sudo launchctl kickstart -k system/<id>.kexatd` (one admin prompt); the core then starts `locked` and the owner unlocks with Touch ID (PD-04). Agents meanwhile get `vault_unavailable` from their own shim after the per-call deadline (4.1).

0.1 (ADR 0059 items 2, 3 and 19, M3): the core goes from `locked` through `unlocking` to `unlocked` on its own at every start. Touch ID, a Seal and a logout do not move the state, because 0.1 has no Touch ID, no Seal and no logout lock. Of the two ways out of `held` in 5.6, `accept_older_vault` does not exist and a restore is a root step; how 0.1 enters and leaves `held` is open in PRD OQ-139 and OQ-169 (0.1 note of 5.6). A restore as a root step, or a fixed build, leads out of `degraded`.

### 7.2 Request lifecycle (popup requests)

```mermaid
stateDiagram-v2
  [*] --> queued: request_access / set_value(typed) / Ask passkey or passkey creation with the setting off (ADR 0052)
  [*] --> owner_away: new Ask request, screen locked, no live grant (PD-29)
  [*] --> touch_id_unavailable: new Ask request, no biometric hardware (PD-40)
  queued --> awaiting_owner: popup shown, 5-minute clock starts (C-2)
  queued --> no_answer_unshown: 15 minutes never shown (not counted, C-2)
  queued --> approvals_paused: cut-off reached
  queued --> vault_locked: vault locks or is sealed
  awaiting_owner --> granted: signed yes verified
  awaiting_owner --> denied: owner said no
  awaiting_owner --> no_answer: 5 minutes, or app gone
  awaiting_owner --> touch_id_unavailable: LocalAuthentication unavailable
  awaiting_owner --> vault_locked: vault locks or is sealed
  awaiting_owner --> queued: owner action pre-empts (not counted, DP-2)
  granted --> [*]
  denied --> [*]
  no_answer --> [*]
  touch_id_unavailable --> [*]
  owner_away --> [*]
```

- **Join rule:** a call from the same session for the same (`ref`, `purpose`), or the same `request_id`, joins the open request (C-3, F4 RT-7). A `request_id` from another session gets `nothing_available`.
- **Counting:** `denied`, `no_answer` and `touch_id_unavailable` after display count toward the cut-off; `no_answer_unshown`, `vault_locked`, `approvals_paused`, `owner_away` (PD-29) and the immediate `touch_id_unavailable` with no biometric hardware (PD-40) do not. Only a signed yes resets the count (PD-07).
- **Requester exit:** a popup already on screen stays visible, marked, and still counts (F4 RT-11). The grant, if given, is not created because the session is gone. A request still `queued` (never shown) when its session ends is dropped at once, logged and not counted: it was never a popup, and PD-07 counts only popups (REL-14 a).
- **Terminal re-read:** a terminal result can be re-read with the same `request_id` for 5 minutes (a live grant for its lifetime) without a new popup; after that `nothing_available` (F4 6.4.3).
- **Grant lifecycle:** created at signature verification; ends at the earliest of session end, 3,600 seconds on `mach_continuous_time`, vault lock, the Seal or `end_grants_and_sessions` (ADR 0048), or any change to that secret's policy or value: guard level, hand-over switch, place, injected header or prefix, fill hosts or match mode, recorded host keys, an owner value change, a version restore or deletion; and every owner item action except `add_item` (6.20) (`grant_seconds`, ADR 0011 amendment of 2026-12-11; PD-02, AC-41, review SEC-10). A login grant whose pinned browser processes have all exited can no longer fill (recommended channel pinning, 4.8.1).

### 7.3 Popup queue

- **One slot vault-wide** (PD-07). Owner actions started in the Kexat window use the same slot and pre-empt the queue (DP-2, ADR 0019). If an agent popup is on screen, it is taken down and re-queued at the front of its session's queue, not ended: the pre-emption is not an outcome, is not counted and is logged. It is shown again when the owner action ends, and its 5-minute clock restarts at that display (C-2). While re-queued it does not age toward the 15-minute unshown expiry; if its requester exits meanwhile, it is dropped, logged and not counted, as for any request that is not on screen (7.2). The owner cannot withdraw an agent popup without answering it: there is no withdraw control, and an explicit "No" counts toward the cut-off as PD-07 says (DP-2).
- **Order:** round-robin across sessions, FIFO within a session, so one session cannot starve others (T-085).
- **Caps:** 3 open requests per session; 64 queued vault-wide. Beyond: `vault_busy`, not counted.
- **Pause:** while `approvals_paused`, nothing is shown; queued requests end as `approvals_paused`.
- **App absent:** nothing is shown; queued requests age toward the 15-minute unshown expiry; a request on screen when the app disappears ends as `no_answer` (counts, F1 RT-10).
- **Touch ID absent entirely (PD-40, amending PD-05):** when the app reports no biometric hardware at all, an Ask request is refused at once with `touch_id_unavailable`: no popup, not counted (4.4 step 7). When Touch ID exists but is temporarily unavailable, PD-05 applies as written: the popup is shown, ends with `touch_id_unavailable` and counts.
- **Activation delay and queue count (T-020):** every newly shown popup carries `waiting_count`, and the app starts the Touch ID evaluation only after the 1.5-second non-activation delay (3.3). The delay is part of display; the 5-minute clock (C-2) still starts at display.
- **Screen locked (REL-14 b, PD-29):** an approval survives a screen lock and still ends at session end or after one hour (7.2 grant lifecycle). An Ask request made while the app reports `screen_locked` (`environment_report`, 4.2), from a session with no live grant for that secret, that would open a new request, is refused at once with `owner_away`: no popup, not counted (4.4 step 7). A request made before the lock keeps its popup and counting. The agent may ask again after the owner unlocks. Never and unknown secrets keep `nothing_available` (PD-10). This amends PD-07's counting for this case, EC-06 and AC-09.

0.1 (ADR 0059 item 3): there is no popup queue and no request lifecycle (7.2).

### 7.4 Helper pool and sessions

- Session table keyed by root (pid, start time); swept every 10 seconds and on each request; a session ends when its root exits.
- Helper jobs are owned by their session or stream; ending either closes the helper's socket, which ends the process.
- Caps per 3.2. The core never blocks its actor on a helper: helper I/O runs on the connection's queue with per-job timeouts.

### 7.5 Courier jobs, the Seal and staged operations

- **Ownership.** Each courier job belongs to one request and one session; the core opens one job connection per job (3.14), runs it on its own thread with the job deadline, and never blocks the actor on it. The vault-wide courier cap and each session's share are held by the actor; within a session waiting requests are served in order, across sessions no session takes more than its share (PD-85). Stated limit: an agent that opens several sessions gets a share for each (PD-03). Required (ADR 0050 (b)): a request joins the wait only after its log entry is committed; recommended: a waiting request counts toward the egress caps of 4.9.1.
- **Session end (recommended, not decided).** A request still waiting for a courier slot when its session ends is dropped and logged; a job already handed out is not recalled, and its reply is discarded and logged as sent with its outcome unknown.
- **Seal (PD-64, PD-82).** The seal is a message to the actor like any other and is served at once, never queued behind a staged operation, a courier job or a write hold. After it, no waiting request is handed out, the jobs in flight run to their end or deadline with their replies discarded unread, and the agents get the reply-withheld code. A staged operation interrupted by a seal is cancelled and its uncommitted generation deleted (5.3.1 step 7); the owner starts it again later.
- **Core restart.** The core holds no courier state across a restart: every job connection ends with the old process, each courier wipes its value and exits (PD-82 (a)), and the reply-withheld code reaches the agent in the way the shim design sets (ADR 0007 amendment of 2026-12-11).
- **Policy and value changes while a request waits or a job is in flight** (a guard change, a raise to Never, a place change, a logout) are not settled: PRD OQ-60, with its recommendation to end that secret's open requests without counting them and to re-check the policy after the log commit. For 0.1, PRD PD-118 settles a value change and a deletion of a record: that record's open requests not yet handed to the courier end, with refusals that do not count toward the cut-off, and the execute step re-checks after the log commit; a job already handed to the courier stays open in OQ-60.
- **Fill channels.** Each host connection is served by its own reader thread and a writer thread for the fills pushed to it (ADR 0055); a fill is delivered to one connection only, bound to one single-use request id (4.8.1). A host that disconnects mid-fill ends that fill with `browser_not_connected`; the request id is consumed.

---

## 8. Failure and recovery

| Failure | Detection | Behaviour | Recovery | Requirement |
|---|---|---|---|---|
| Core crashes or is killed (only root can kill it) | launchd | Restart in `locked`; grants, popups and sessions gone; locked-period buffer starts empty; each shim reconnects and registers a new session with no grant (3.5) | Owner unlocks with Touch ID | PD-04, FS-14 |
| Core trap from agent input | Must not happen: non-trapping input rules, fuzzing with a zero crash budget (F2 RT-2) | If it happens anyway: as above, plus a crash report with no secret (`RLIMIT_CORE` zero) | Fix and raise the peer floor if a client was involved | PD-04, T-007 |
| Helper crashes, hangs or lies | Socket close, per-job timeout, re-check failure | That request or connection is refused; nothing else affected | Automatic | F4 RT-12, F2 RT-2 |
| App killed or crashed | Socket disconnect | Popup on screen ends `no_answer`; unlock and backups wait; Free continues; core logs and shows "app was stopped" | launchd relaunches (`KeepAlive`) | F1 RT-10, FS-14 |
| Shim or CLI exits | Socket disconnect | Nothing in the core; sessions follow their root process | Agent restarts the tool | AG-01 |
| age encryption or decryption fails | Crate error, header check | Backup not written, warning; restore refused with reason | Retry on next trigger | PD-18 |
| Disk filling | `statvfs` every minute | At 2 GiB free: Kexat window notice; backup production paused except the newest snapshot. At 500 MiB: optional writes stop (change deltas, aggregate rows beyond the minimum) and the menu bar item shows a badge (REL-13) | Owner frees space | T-084, FS-05 |
| Disk full | Write error on log or database (`ENOSPC`) | The core releases the 64 MiB `reserve` file so log-before-act entries for owner actions and slot rotation still commit; uses that release a value or signature are refused (`storage_error`); refusals still answered (buffered in memory, bounded at 10,000 entries plus a dropped counter); a slot rotation failure keeps the old slot and shows a Kexat window notice (IND-11) | Owner frees space; core recreates the reserve and retries; Free resumes within one minute of space returning (F5/SP-3 pass criterion) | INV-05, T-084, FS-05 |
| Clock changed | Wall clock jumps | Expiry and grants use `mach_continuous_time`; log ordering uses sequence numbers; retention and display use the wall clock (stated) | None needed | PD-02, T-019 |
| Sleep | Continuous clock keeps counting | A grant older than one hour is expired on wake; popups expire on schedule | None | PD-02, AC-41 |
| Owner logout | SA-D1 predicate | Lock | Touch ID at next login | PD-04 |
| Fast user switching or screen lock | Owner `loginwindow` still present | No lock; Free continues and live approvals continue. While the screen is locked, an Ask request from a session with no live approval for that secret ends at once with `owner_away`, not counted (PD-29) | None | D-07, FR-09, PD-29 |
| Corrupted database | SQLCipher page HMAC failure, `integrity_check`, runtime guard, or a failed pre-encryption check (5.4) | Core enters `degraded` with "database damaged"; never serves from a damaged file | Restore from backup (6.14 steps 3 to 6 on this Mac) | FS-06, FS-17 |
| SQLCipher runtime guard fails at open | Empty `cipher_version` or wrong provider | `degraded` with that reason; the core stays up instead of refusing to start, so launchd does not respawn it in a loop (REL-07) | Install a correct build | F5 RT-11 |
| Database deleted by an owner process | Must not be possible (0700, core account); if it happens (root) | `CURRENT` names a missing generation, so `uninitialized` is never entered; `degraded` with "data missing" | Restore from backup | FS-17, PD-26 |
| Slot rotation write fails | Write error | Old slot kept, security event logged, Kexat window notice until a rotation succeeds | Automatic retry | F1 4.4 |
| Power loss or kill during per-unlock slot rotation | Slot epoch equals `pending_epoch` or `slot_epoch` at next unlock | Accepted; the core completes or clears the pending state (5.3.2). A slot outside {`slot_epoch`, `pending_epoch`} fails closed as rollback | None needed; a real mismatch falls to a restore from backup (6.16) | REL-01 |
| Core crash during setup, restore, re-issue, rotation or migration | A generation directory numbered above the one `CURRENT` names | Deleted at start; setup returns to `uninitialized`; every other operation leaves the previous generation, keys and backups in force in full | Owner repeats the operation | 5.3.1, REL-02 |
| Migration fails verification | Verification in the new generation (5.7) | New generation deleted; old generation stays in force; `degraded` with "migration failed" naming the build to reinstall; core floor not raised | Install the previous build or a fixed one | REL-03, OPE-02 |
| Crash loop during unlock | 3 unlock attempts in 10 minutes that ended with the core exiting (`state/`) | `degraded` with "this build cannot open your vault"; no further Touch ID requests | Install the previous or a fixed build, or restore | REL-03 |
| Core hung (actor stalled) | Heartbeat older than 15 seconds, seen by the lock-free status thread | App shows "Kexat not responding"; agents get `vault_unavailable` from their shim after the per-call deadline; no automatic restart (REL-07) | Owner restarts the Mac or runs the `launchctl kickstart` command shown; then unlocks with Touch ID | REL-07 |
| Core unreachable (socket failure) | Shim, CLI or app call fails or misses its deadline | Shim and CLI return `vault_unavailable`; the shim reconnects with backoff and registers a new session if the core restarted (3.5); app reconnects with backoff (3.3) and shows "not responding" | As above | REL-07 |
| Install identity check fails (Proposed, ADR 0036 amendment of 2026-12-22) | The core exits at start; one fixed reason code in the system log | launchd starts it at most once every 10 seconds; no socket is created and the vault is not opened; clients report `vault_unavailable` | Repair as the ADR 0036 amendment states; a restart does not help | SA-D14 |
| Backup pipeline regression (a later build writes snapshots that would not restore) | Pre-encryption check per snapshot; pipeline self-test at first start of each build and weekly (5.4) | No backup written; "backup failed" notice | Fix and ship; owner may run the optional restore drill | REL-04, FS-06 |
| Backup courier blocked (app down, destination full) | No acknowledgement | `tmp/` holds at most the newest snapshot and its dependencies, capped at 256 MiB; production stops at the cap | App returns or the owner frees the destination | REL-11 |
| Cloud-evicted or hostile files in a destination at unlock | Name-only check bounded at 3 s; `fstat` and size checks on descriptors | Unlock is never held; background hashing skips evicted files; refused files count as missing backups | Warn and write a fresh snapshot | REL-15, review SEC-06 |
| Wall clock jumps | Retention pass sees the clock behind the newest snapshot or far ahead of the continuous clock | Retention deletes nothing that day; at most 3 deletions per destination per day otherwise | None needed | REL-16 |
| `owner.hint` disagrees with the anchor | Check after unlock | Relock (fail closed); Kexat window notice | Owner unlocks again after the hint is rewritten from the anchor | 4.1 |
| Keychain keys deleted or invalidated | App reports missing keys or a changed domain-state hash | "Touch ID keys missing" or "fingerprints changed"; never asks for a paper secret by itself | Restore from backup with the recovery key (6.16); no wait, no device code (PD-45) | T-081, T-099, F1/SP-8 |
| Touch ID unavailable | LocalAuthentication error in the app | After restart: locked, Free included, until Touch ID works or the owner restores (6.16). An unplugged or unpaired Touch ID keyboard is this same state (PD-45 d). While unlocked: Ask ends `touch_id_unavailable` after a popup, counted; when the app reports no biometric hardware at all, Ask ends `touch_id_unavailable` at once, without a popup and not counted (PD-40) | Re-pair or reconnect keyboard; restore from backup if Touch ID cannot return | PD-05, PD-40, PD-45, EC-20, E-2 |
| Access-group skip on update | App finds keys in an older group of the chain | Chain rotation in one Touch ID (6.3 step 9) | None needed inside the 12-month window; a restore from backup outside it | OPE-03 |
| Missing or stale backups | Backup courier acknowledgements, name and hash checks at unlock | Warnings per PD-18; immediate new snapshot when newer backups are missing or content-swapped | Owner checks destination; mounts copy 2 | FS-05, T-062 |
| Newer authenticated backup than the live database | Name tag and log count | `held`: agents get `vault_locked` until the owner chooses | Restore or accept (Touch ID) | T-025 |
| Cloud folder full or signed out | Backup courier write error | Warning "copy 1 cannot be written" | Owner action outside Kexat | FS-05 |
| Old peers after an update | Protocol range or floor | `client_outdated`; peers at or above the floor keep working | Restart the agent session | F3 RT-2 |
| Core older than the core floor | Check after unlock | Relock with "install build N or later" | Install a current package | F3 6 item 8 |
| Migration Assistant copies `data/` | Slot D bound to the old Secure Enclave | Cannot unlock; falls into restore | Restore from backup | F3/S2 |
| Role-account clash on install | Name, `GeneratedUID` or UID differs from the marker (name and UID Proposed, ADR 0036 amendment of 2026-12-22) | Install fails with a clear message | Owner resolves the clash | F3 RT-7 |
| Courier crashes, hangs or sends a malformed reply | Job connection closed, job deadline, core decoder error | That job ends; the agent gets `upstream_error` with a reason (recommended); the log entry already committed states the upstream outcome is unknown; nothing else is affected and Kexat never locks | Automatic: the next request gets a fresh courier | PD-69, ADR 0050 |
| Courier ignores its deadline or its closed connection | Core closes the job connection at the deadline (recommended) | The core discards anything sent later; recommended: the courier wipes and exits by itself, backed by the launch mechanism's limit (UNVERIFIED until SA/S-10) | Recorded by SA/S-10 | PD-69, PD-82 |
| Courier cap reached | No free slot in the session's share or the vault-wide cap | The request waits in order within its session; past the waiting limit it gets the busy reply, logged and not counted (4.12) | Agent retries | PD-69, PD-85, AC-68 |
| launchd delays or refuses courier starts | Job connection not accepted in time | Recommended: the request waits and then gets the busy reply, and repeated cases are shown in the Kexat window | The resident-starter fallback of PD-85 stays held back by ruling (PD-92); if SA/S-10 shows per-request launch is too slow, the work stops and is raised to maintainers through PRD section 21 (OQ-94 stays open) | PD-85, PD-92 |
| Recorded host resolves to a private, loopback, link-local or metadata address, or changes to one between check and dial | Courier's private-address check | Refused unless the owner recorded the host as private; the courier never dials an unchecked address | None needed | 4.9.3 step 1, ADR 0050 |
| Seal or core restart while a courier job is in flight | Seal message, or the job connection ends | The job is not recalled; the reply is withheld and the agent gets the reply-withheld code; the job is logged as sent with its outcome unknown; the courier wipes its value and exits when its job or connection ends | Agent checks the outcome before resending | PD-82, AC-67 |
| Seal during a staged re-issue, rotation or restore | Seal message during the write hold | The Seal applies at once; the operation is cancelled and its uncommitted generation deleted (stated, accepted denial of service by a window-driving agent) | Owner unseals and starts the operation again | PD-82 (b), 5.3.1 step 7 |
| Update manifest withheld or altered | Courier error, or signature check failure | No notice; an altered manifest is discarded; the stale-manifest warning shows after 45 days | Automatic retry about daily | PD-71, ADR 0041 |
| Native messaging host absent, exited or Chrome closed | No admitted host connection, or port closed | Fill and passkey requests get `browser_not_connected`; nothing else is affected | The agent reopens Chrome | ADR 0052 |
| Hostile or malformed frames from the host, or a fill result with no matching request id | Core decoder, request-id check | That message is refused with a typed error; no fill is delivered without its single-use request id; never a core trap | None needed; frames join the hostile-input corpus (SA/S-11) | ADR 0052 (h), ADR 0005 |
| Host connection fails admission or the parent-process check | Peer admission (4.1), PD-78 (b) | Connection refused; recommended: the Kexat window shows a notice | None needed | PD-78 |
| User-level native messaging manifest added beside the root-owned one | Not detected by Kexat (which manifest Chrome prefers is UNVERIFIED until SA/S-11) | Covered by the stated limit of PD-75 | Recorded by SA/S-11 | PD-78 (a), T-046 |

0.1 (ADR 0059 items 2, 3, 12, 13 and 22): there is no app, Kexat window, helper, Touch ID, popup, Seal or logout lock, so the failures, notices and recovery steps above that name them do not apply. The free-disk floor refuses new writes before `ENOSPC`, and the `reserve` file is kept for restore only (item 22). Except for the backup warning, which is the staleness banner in every reply and the copier's macOS notification (item 21), no record sets where 0.1 shows the owner the notices that the window shows in 0.2 (PRD OQ-149).

---

## 9. Performance and resource budgets

A-17 forbids invented product targets for vault and log size, so these are engineering budgets with their reasoning; each is confirmed or replaced by the spike named.

### 9.1 Latency

| Path | Budget (vault overhead, excluding upstream and Touch ID time) | Reasoning | Measured in |
|---|---|---|---|
| Free `http_request`, core part | p50 under 25 ms, p95 under 60 ms | Unix socket round trip under 1 ms (UNVERIFIED); session `fields` helper already running (first call in a session adds one spawn, under 20 ms p95 per F2/S-3); lookup and policy under 2 ms; one `F_FULLFSYNC` log commit about 17 ms (UNVERIFIED forum figure, F5 10.1); scrubbing of the courier's reply linear in body size | F5/SP-3, F2/S-3, F4/S2 |
| Free `http_request`, courier part | No budget set here | One fresh courier process and one fresh TLS handshake per request, with no connection reuse (PD-69): tens of milliseconds by the maintainers' estimate, UNVERIFIED; plus any wait for a courier slot (3.14) | SA/S-10 (start latency and added latency at p50 and p95) |
| Free `http_request` on the fallback engine | Restated from SA/S-3 | Under ADR 0050 the fallback shape runs in the courier (4.9.3); the earlier 90 ms p95 figure assumed a helper spawn from the core | SA/S-3 (re-scoped to the courier) |
| SSH sign | p95 under 60 ms per login | One helper per connection (spawn under 20 ms) plus bind verification and one sign under 2 ms plus log commit | F2/S-1, F4/S4 |
| `find_secrets` | p95 under 30 ms, and timing indistinguishable across Never, empty and pending cases | No log fsync on refusals (group commit); identical code path | F4/S7 |
| Unlock after Touch ID | under 1 s | One ECIES decrypt in the Secure Enclave, one AEAD open, database open, two-phase slot rewrite (three fsyncs, 5.3.2); name-only backup check bounded at 3 s; open-segment verification and backup hashing run in the background | F1/SP-6, F5/SP-3 |
| Popup display after enqueue (slot free) | under 300 ms | One socket push and a SwiftUI window | F1/SP-12 |
| Log commit group window | 2 ms (bounded by 20 ms) for release entries; 20 ms for refusals and log-only entries | Group commit of release entries removes linear queueing behind one fsync per use (REL-08) while keeping log-before-act per request; bounds refusal flood cost (F5 RT-1) | F5/SP-3 |

These budgets are for an uncontended disk. Under contention (8 and 32 concurrent Free requests while a sustained write load runs on the same volume) the `F_FULLFSYNC` time is UNVERIFIED and may be far above 17 ms; F5/SP-3 measures p50, p95 and p99 in that case and the budgets are restated from the result (REL-08).

### 9.2 Memory

| Process | Budget | Reasoning |
|---|---|---|
| Core, steady state | under 80 MiB resident | SQLCipher page cache capped at 16 MiB; session table and grants are small |
| Core, egress path at its caps | under 100 MiB on top of steady state | 32 in-flight requests (4.9.1) times the courier's decoded 1 MiB response, scrubber window and 1 MiB request body; the caps make this a ceiling, not an estimate (REL-09) |
| Courier, per process | No budget set here | One job's caps (1 MiB request body, 1 MiB response, scrubber window) plus the TLS and HTTP stack chosen at M0; measured by SA/S-10. The number of courier processes is bounded by the courier cap (3.14) |
| Core, during a snapshot | under 80 MiB plus 3 times the database size | `ATTACH ':memory:'` export plus `sqlite3_serialize` plus the ustar stream (F5 RT-1 point 3); the open-segment design keeps the database small |
| Helper, request or SSH job | under 32 MiB | Fixed frame caps |
| Helper, import job | under the declared Argon2id memory plus 64 MiB, at most 1,088 MiB; refused if it cannot be reserved | F5 6.8 bounds |
| App | under 100 MiB | SwiftUI menu bar app |

### 9.3 Database and backup size

Assumptions (to be replaced by F5/SP-3 measurements): 2,000 items; average 3 versions each; 1.5 KiB sealed payload per version; **500-byte log entries** (a fixed-width place field holds up to a 253-byte host name, plus two 32-byte hashes, the reason and the program label; the earlier 200-byte figure was too low, REL-18); honest heavy use of 5,000 logged uses a day; hostile refusal floods aggregated and budgeted per 5.5; uses bounded by the token buckets of 4.4. The backup cadence parameters of F5 (60-second coalescing, segments closing monthly or at 64 MiB) are unchanged except for two changes: agent-caused changes are captured in change deltas within 60 seconds with full snapshots at most daily, which replaces the F5 RT-14 snapshot cap (DP-10, ADR 0015); and there are no separate hourly log-delta files, so a day with log appends and no change is carried by one daily snapshot (PD-53, 5.4).

| Quantity | Estimate | Reasoning |
|---|---|---|
| Live database excluding the log | about 15 MiB | 6,000 versions times 1.5 KiB plus metadata and indexes |
| Log growth, honest heavy use | about 2.5 MB a day, about 75 MB a month | 5,000 entries times 500 bytes |
| Log growth, worst case under the token buckets | about 216 MB a day | 5 uses a second vault-wide for a whole day, none aggregable (4.4) |
| Open segment | grows to 64 MiB in about 26 days at honest heavy use | then closes |
| Snapshot file | about 15 to 80 MiB, average near 47 MiB, padded to 1 MiB | Live database plus the open segment |
| Change delta file | one file padded to 64 KiB per agent-caused change window | Rows an agent changed plus the log range since the previous backup file |
| Closed segment file | 64 MiB about every 26 days, about 0.9 GiB a year | Kept for the life of the vault (5.4) |
| Copy 1 footprint | 32 retained snapshots at about 47 MiB average, about 1.5 GiB (at most about 2.5 GiB), plus closed segments growing about 0.9 GiB a year | Retention 5.4 |

**Upload volume per cadence (REL-06).** Replaces the earlier "under 2 GiB a month", which was wrong by one to two orders of magnitude.

| Case | Files per day | Upload per day | Per month |
|---|---|---|---|
| Log-only day (agents use secrets, nothing changes) | 1 snapshot | about 47 MiB | about 1.4 GiB |
| Owner edits on 3 separate occasions in a day | 3 snapshots | about 140 MiB | about 4 GiB if every day |
| Agent-caused changes at the TM 11.1 L-2 limit (200 agent writes a day), DP-10 cadence | 1 snapshot, up to 200 change deltas | about 60 MiB (47 MiB snapshot, 200 deltas of 64 KiB), up to about 110 MiB with 80 MiB snapshots and 64 KiB values | about 2 GiB, up to about 3 GiB |
| Worst-case use rate under the token buckets | 1 snapshot, plus about 3 closed segments carrying about 216 MB of entries | about 0.4 GiB | about 12 GiB |

Without log-delta files, a day of use with no change costs one daily snapshot instead of 24 small deltas; that is the cost of the simpler format (PD-53). Under the earlier F5 RT-14 cap, agent-caused changes at the cap all day produced up to 144 snapshots a day, about 200 GiB a month; DP-10 (ADR 0015) replaces that cap with change deltas and at most one agent-caused snapshot a day, so the worst case is the use-rate ceiling, about 12 GiB a month. Whether that, the free iCloud tier, and versions kept by cloud providers (UNVERIFIED) are acceptable was decided as PD-37 (d): the free 5 GB iCloud tier may not be enough for agent-heavy owners, and one runaway or hostile agent at the use-rate ceiling can exhaust it. The TM 11.1 agent write limits bound version growth at about 32 MiB of agent-originated values. F5/SP-3 runs the honest and hostile loads (F5 RT-1 e) and replaces every row with measurements.

---

## 10. Observability

- **Audit log** (5.5) is the product's record of what happened. The owner reads it in the Kexat window (HA-04). Never contains values.
- **Operational log:** Apple unified logging with private fields only. The Swift app uses `Logger` with private interpolation; the Rust core, helper, courier and native messaging host log through the platform crate (3.13) and never format a secret-bearing value; `print`, `NSLog`, `println!`, `eprintln!` and `dbg!` are banned in the core, helper, courier, host and app (F2 RT-11). Subsystem `<id>`, categories per component. Under the ADR 0036 amendment of 2026-12-22, once the maintainers accept it, `<id>` serves the core and the app only; the helper, the courier, `kexat`, `kexat-uninstall` and the native messaging host, which do not read `<id>`, and the core's reason code for a failed install identity check use one fixed subsystem name, the same in every identity (Proposed, ADR 0036 amendment of 2026-12-22). Contains states, codes, durations, counts; never values, names of Never secrets, usernames, notes, tokens, statement nonces, the recovery key.
- **Kexat window status page:** lock state (including `degraded` and its reason, and whether the vault was sealed and when); courier failures, deadline ends, busy replies and withheld replies (counts); last update check through the courier and its result; connected browser bridge hosts and their parent program as read; Touch ID status and reason; app restarts; core heartbeat ("not responding"); helper failures by job type (counts); last backup per destination with acknowledgement; last pipeline self-test; rollback and log-check results; floors and protocol ranges; access-group version; agent write counters against TM 11.1 limits; use-rate bucket levels; log size; free disk space; Remote Login setting.
- **Approval habituation counts (T-021, ADR 0039):** per reported program, per day, the number of approvals given, denials, popups that ended without an answer, and requests refused while paused, for the last 30 days, with the day's totals in the menu bar menu. Counts come from the log; no new data is collected.
- **Agent-visible diagnostics:** `session` tool and `kexat why` show the session's own recent refusals with codes (F4 6.4.2); they reveal nothing beyond what the agent already saw.
- **Diagnostics export (OPE-07, PD-41: opt-in, local, sent by hand, no telemetry).** Started only by the owner from the Kexat window or as `kexat doctor` in a terminal; written by the app or the CLI to a folder the owner picks; the owner reviews it and sends it by hand if they want support. Nothing is ever sent by the product (NFR-03). It works without the core, because the cases that need support most are the ones where the core is down:
  1. **Install facts, read without the core:** package receipt (`pkgutil --pkg-info`), owners, modes and `codesign --verify` results of every installed file, plist presence, role-account presence and marker state, `launchctl print` results where readable without privilege (UNVERIFIED), build numbers, macOS version, and the Background Items state where readable.
  2. **Core events, if the core answers:** the redacted operational event ring served by `status_request` even while `locked` or `degraded` (4.2): the last 1,000 events as codes, durations and counts.
  3. **Crash reports:** core and helper `.ips` files from `/Library/Logs/DiagnosticReports` that the owner account can read. Panic messages in the core and helper never interpolate values, names, places or agent text, because a panic message can reach a crash report or a log.
  4. **Never included:** the database, log entries' agent text, values, item names of Never secrets, usernames, notes, tokens, statement nonces, the recovery key. A release-gate test seeds known secret strings, produces an export, and fails if any appears.

  Builds keep their dSYMs archived by build UUID so a report the owner sends can be symbolicated. The PRD requirement for diagnostics is FR-51, decided as PD-41 (formerly OQ-43).
- **Crash reports:** `RLIMIT_CORE` zero for core, helper and courier; macOS crash reports contain stack traces only. Panics in the core are treated as security bugs (F2 9, ADR 0005).

0.1 (ADR 0059 item 13): there is no Kexat window. No record sets where 0.1 shows the owner what this section shows there (PRD OQ-149), except the backup warning: the staleness banner in every reply and the copier's macOS notification (item 21).

---

## 11. Deployment topology and file layout

Single Mac, three role accounts (core, helper, courier), owner session. Paths under `/Library/Application Support/Kexat/` are kept under 104 bytes for socket paths (F4 6.1).

| Path | Owner and mode | Content |
|---|---|---|
| `/Library/Application Support/Kexat/` | root:wheel 0755 | Install root |
| `…/bin/kexatd` | root:wheel 0755 | Core daemon |
| `…/bin/kexat-parse` | root:wheel 0755 | Parser helper |
| `…/bin/kexat` | root:wheel 0755 | MCP shim and CLI |
| `…/bin/` courier binary (name set at M0) | root:wheel 0755 | Courier (3.14) |
| `…/bin/` native messaging host binary (name set with the fill work) | root:wheel 0755 | Browser bridge host (3.6), once the website work ships |
| `…/bin/kexat-uninstall` | root:wheel 0755 | Uninstall tool (6.19), run by the owner with `sudo` |
| `…/Kexat.app` | root:wheel, not writable by admin | Owner app (SA-D6) |
| `…/data/` | core account 0700 | `CURRENT`, the committed generation `g<n>/` (database, closed segments, slot files, `floor.hint`, `owner.hint`), `tmp/`, `state/`, `reserve` (5.3) |
| `…/run/` | core account 0755 | Socket directory |
| `…/run/owner.sock`, `…/run/agent.sock` | core account 0600 plus ACL for the owner uid | Owner and agent sockets (4.1) |
| `…/run/ssh/agent.sock` | core account 0600 plus ACL for the owner uid | ssh-agent socket |
| `…/run/gateway.sock` | same | Day two |
| Fill socket (recommended `…/run/fill.sock`) | core account 0600 plus ACL for the owner uid | Native messaging host's socket (4.1), once the website work ships |
| `…/helper/` | root:wheel 0755 | |
| `…/helper/parse.sock` | core account 0600 (launchd `SockPathOwner`, `SockPathMode`) | Helper socket |
| Courier socket (path set at M0, beside the helper's) | core account 0600 (launchd `SockPathOwner`, `SockPathMode`; the resident starter of PD-85 stays held back by ruling, PD-92, PRD OQ-94) | Courier job socket (3.14, 4.3.1) |
| `…/.accounts` | root:wheel 0644 | `GeneratedUID` marker for the three role accounts; once the maintainers accept the ADR 0036 amendment of 2026-12-22, also with the account name and UID of each, read at start by the core, for every role and its own UID check, by the helper, the courier, `kexat` and, once the website work ships, the native messaging host, each for the UID of the core account, and by the postinstall and `kexat-uninstall` (Proposed, ADR 0036 amendment of 2026-12-22) |
| `…/.identity` (Proposed, ADR 0036 amendment of 2026-12-22) | root:wheel 0644 | The reverse-DNS prefix of this install, read by the core at start |
| `/Library/LaunchDaemons/<id>.kexatd.plist` | root:wheel 0644 | Core job |
| `/Library/LaunchDaemons/<id>.parse.plist` | root:wheel 0644 | Helper socket job |
| Courier LaunchDaemon plist under `/Library/LaunchDaemons/` (name set at M0) | root:wheel 0644 | Courier job (3.14) |
| `/Library/Google/Chrome/NativeMessagingHosts/` Kexat manifest (name set with the fill work) | root, system-wide | Native messaging manifest naming the host and the extension id (PD-78 (a)), once the website work ships |
| `/Library/LaunchAgents/<id>.app.plist` | root:wheel 0644 | App job |
| `~/Library/Keychains/` (data protection keychain) | owner | Secure Enclave key references; confinement per F1/SP-14, no Team ID access group (PD-47) |
| Copy 1 folder, copy 2 volume | owner | Ciphertext snapshots, segments, markers |
| Kexat extension source tree, loaded unpacked into the agent's Chrome profile | owner | Not installed by the package; writable by programs of the owner account (PD-65 (b), stated limit) |

Every binary: ad hoc signature (no Developer ID, PD-47), hardened runtime, secure timestamp where ad hoc signing allows it (UNVERIFIED), no `get-task-allow`, no DYLD or library-validation exceptions, same `CFBundleVersion` per release, arm64 only. The package is not notarized and carries a published SHA-256 checksum. Supported: Apple silicon with Touch ID (built in or Magic Keyboard with Touch ID), macOS 15 or later (E-1, decided as PD-30). Test matrix macOS 15, 26 and 27.

0.1 (ADR 0059 items 2, 12, 13, 16, 17, 19 to 21 and 23; PRD OQ-116, OQ-124, OQ-125, OQ-128): there are two role accounts, the vault (`_kexat`) and the courier (`_kexat-courier`), and the owner session. The table below replaces the one above for 0.1. The platform floor in 0.1 is Apple silicon with macOS 15 or later: 0.1 does not use Touch ID, so a Mac without working Touch ID can run it, and the Touch ID part of the floor applies from 0.2 (ADR 0059 Consequences; ADR 0031 amendment of 2026-12-21). "Not set" means that no record gives the value.

| Path | Owner | Group | Mode | Written by | What for |
|---|---|---|---|---|---|
| `/Library/Application Support/Kexat/` | root | wheel | 0755 | Package | Install root |
| `…/bin/kexatd` | root | wheel | 0755 | Package | Core daemon |
| `…/bin/kexat` | root | wheel | 0755 | Package | Command line and MCP server; run by the owner through `sudo` for the root steps (ADR 0059 item 19); run as the backup copier by the LaunchAgent below |
| `…/bin/` courier binary (name set at M0) | root | wheel | 0755 | Package | Courier (3.14) |
| `…/bin/kexat-uninstall` | root | wheel | 0755 | Package | Uninstall tool (6.19), run by the owner through `sudo` |
| `…/.accounts` | root | wheel | 0644 | Package (postinstall) | `GeneratedUID` marker for the two role accounts (3.11), with the account name and UID of each (Proposed, ADR 0036 amendment of 2026-12-22) |
| `…/.identity` (Proposed, ADR 0036 amendment of 2026-12-22) | root | wheel | 0644 | Package | The reverse-DNS prefix of this install, read by the core at start |
| `/Library/LaunchDaemons/<id>.kexatd.plist` | root | wheel | 0644 | Package | Core job |
| Courier LaunchDaemon plist under `/Library/LaunchDaemons/` (name set at M0) | root | wheel | 0644 | Package | Courier job (3.14) |
| Copier LaunchAgent plist under `/Library/LaunchAgents/` | root | not set | not set; not writable by the owner account | Package | Starts `bin/kexat` as the backup copier in the owner's session (5.4); the only LaunchAgent the package installs |
| `…/data/` | `_kexat` | not set | 0700 | Package (postinstall) creates it, core writes in it | Vault state (5.3); the root install step excludes it from Time Machine |
| `…/data/CURRENT` | `_kexat` | not set | not set | Core | Names the committed generation (5.3) |
| `…/data/g<n>/` | `_kexat` | not set | not set | Core | The committed generation: database, closed log segments, `floor.hint`, `owner.hint` and the vault key file of the next row |
| Vault key file in `…/data/g<n>/` | `_kexat` | not set | 0600 | Core | Opens the vault without the owner; takes the place of `slot_d.bin` (5.3) |
| `…/data/tmp/` | `_kexat` | not set | not set | Core | Finished backup ciphertext, never plaintext (5.3) |
| `…/data/state/` | `_kexat` | not set | not set | Core | State files: crash-loop counter, last `degraded` reason, backup high-water mark (5.3) |
| `…/data/reserve` | `_kexat` | not set | not set | Core | Reserve file, kept for restore only (ADR 0059 item 22) |
| Backup retention directory | `_kexat` | not set | not set; agents cannot touch it | Core | The full current retention set, ciphertext only (5.4) |
| Update directory, outside the generation directories | `_kexat` | not set | 0755 | Core | The copy of the update package that the core checked against the signed manifest; the owner opens only this copy (ADR 0059 item 23, ADR 0049) |
| `…/run/` | `_kexat` | not set | 0755 | Package (postinstall) creates it, core writes in it | Socket directory |
| `…/run/owner.sock` | `_kexat` | not set | 0600 | Core | Root steps only, served only to a peer with euid 0 (ADR 0059 items 16, 19, 20 and 23) |
| `…/run/agent.sock` | `_kexat` | not set | 0600 plus ACL for the owner uid | Core | Agent socket (4.1) |
| Courier socket (path set at M0) | `_kexat` | not set | 0600 (`SockPathOwner`, `SockPathMode`) | launchd | Courier job socket (3.14, 4.3.1) |
| Copy 1 folder, copy 2 volume | owner | not set | not set | Copier | Ciphertext snapshots, change deltas, segments, markers |

The backup place and the write-limit values are set only by the root install step, and the values it sets are stored root-owned (ADR 0059 item 19).

Absent in 0.1: `Kexat.app`, its LaunchAgent and the Secure Enclave key references; `bin/kexat-parse`, `helper/`, `helper/parse.sock`, the helper's plist and its role account; the native messaging host, its Chrome manifest, the extension and the fill socket; `run/ssh/agent.sock` and `run/gateway.sock`; and `slot_d.bin`.

---

## 12. Extensibility and future

| Future | What the design already does | What must not be blocked (keep true) |
|---|---|---|
| Teams and multiple users (NFR-06, HA-09) | Vault id in every key derivation and AAD; owner uid is enrolled data, not a constant; envelope reserves `principal`; statement `format` versioned | One database per vault id, shared nothing; LaunchAgent's single-owner exit rule becomes a uid-to-vault mapping; statement gains a principal field in a new `format` (F1 9). Never assume one uid in the core's data model. |
| Cloud agents (D-09, NFR-05) | Transport-agnostic envelope; check order independent of face | A remote face must authenticate its own principal and set `principal`; it must never be a TCP listener reachable by local pages; approvals still need the owner's Touch ID at the Mac. |
| Phone (PD-01, DEP-04) | Backups readable with stock tools from the recovery key; published format document | Never tie the vault format to SQLCipher or Apple-only APIs inside the backup; keep the format document and test vectors current. |
| Linux and Windows (PD-27, PD-50) | Policy, storage, SSH rules, TOTP and WebAuthn logic are pure Rust crates; the cryptography set runs on Linux (ADR 0045); formats specified with vectors (F2 7.2) | Keep platform code (socket peer checks, Secure Enclave, launchd, sandbox, the courier's launch and sandbox, the bridge's parent-process check) in the platform crate and the Swift app; no platform types in the format, the helper protocol or the courier job protocol. The courier's TLS and HTTP client sits behind one seam linked into the courier only. |
| Owner fill of their own logins (PD-13) | Fill path built for agents (ADR 0052) | When added, start it only from the Kexat window and reuse the agent fill path. Autofill returning reopens FR-02 (PD-49). |
| Other browsers, a Chrome Web Store listing, password change by agents, authenticator code (TOTP) fill (PD-70) | Chrome extension, host and fill rules in 3.6, 3.7 and 4.8 (ADR 0052) | Add each on demand by amendment or its own ADR; the extension stays plain JavaScript (DP-11), and the host's channel stays a core socket under ADR 0044. |
| A stronger website login design (ADR 0052 option 5: a browser in a separate account, a virtual machine or a remote host) | Fill bound to single-use request ids; nothing in the core assumes the browser shares the agent's account | Write it as a new ADR when it becomes workable on one Mac. |
| Databases and other non-web connections (PD-60, PD-70, PD-76, ADR 0053) | Design only; a database password is a labelled hand-over (6.11) | One type at a time, each through its own ADR with fresh research, which decides which component performs the login; never by widening the courier's job without that ADR. |
| Signing schemes beyond SSH and passkeys (PD-70) | Kind 1 pathway pattern (the core signs, the agent carries the proof) | Each as its own ADR and record type (ADR 0051 amendment). |
| Path or method scope for an API key place (PD-70) | Exact host and port only (C-4) | Add the field by amendment of ADR 0051. |
| Gateway (day two), TCP, CONNECT proxy | Unix-socket gateway contract written; egress through the courier | Keep the egress path face-agnostic; the gateway sends through the courier (ADR 0021 amendment of 2026-12-11); TCP only with F3 RT conditions and an owner opt-in. |
| Post-quantum and format changes | age recipient type replaceable; 30-day retention cycles old files out | Keep one recipient per file; never mix PQ and classical recipients in one file (F2 RT-9). |
| Hardware-bound SSH keys | Not built | A separate key class that always needs Touch ID (R6 R-10). |
| Apple allows daemon use of the data protection keychain | Not assumed | Moving keys into the core must be possible without changing the statement format (F1 9). |

---

## 13. Requirement traceability

Component abbreviations: **Core** (3.1), **Helper** (3.2), **App** (3.3), **LA** (3.4 LaunchAgent), **CLI** (3.5 shim and CLI), **NMH** (3.6 native messaging host), **Ext** (3.7 Chrome extension), **SSH** (3.8), **GW** (3.9), **Age** (3.10 age encryption in the core), **Pkg** (3.11 installer and update), **Cour** (3.14 courier). Flows are section 6 numbers. "Docs" means the requirement is met by documentation or process, not by a component. "Later" marks a row whose item is later, on demand (PD-70). Website login, signup and passkeys are in the first release, built last (ADR 0052).

### 13.1 Product decisions (PD)

| PRD ID | Components | Sections and flows |
|---|---|---|
| PD-01 | Docs | 12 (phone later); the desktop-replacement part is superseded by PD-49 |
| PD-02 | Core | 6.5, 7.2 grant lifecycle |
| PD-03 | Core, CLI | 5.1 Session, 7.4 |
| PD-04 | Core, App, LA | 3.1, 6.3, 6.18, 7.1 |
| PD-05 | App, Core | 6.16, 7.3, 4.12 |
| PD-06 | App, Core | 6.12, 6.15, 6.16, 6.19, 6.20, statement kinds (SECURITY_ARCHITECTURE 4) |
| PD-07 | Core, App | 6.12, 7.2, 7.3 |
| PD-08 | Core, Ext, App | 6.6, 6.7, 6.20 (`owner_set_value`), 4.4 step 5 and 4.5 (as relaxed by PD-83) |
| PD-09 | Core | 5.1 Item version, 6.6, 6.9, 6.11 |
| PD-10 | Core, Helper | 4.4, 5.5 fixed-length refusals |
| PD-11 | CLI, Core, App | 6.11 |
| PD-12 | Helper, Core | 6.2 step 10, 4.7 (RSA owner-only) |
| PD-13 | App, Core | 4.2 `display_secret`, 12 |
| PD-14 | App, Pkg | 6.2 |
| PD-15 | Docs, Core | 4.7, 6.2 steps 11 to 13 |
| PD-16 | App, Helper | 6.2 step 10 |
| PD-17 | Core | 6.9 step 6 |
| PD-18 | Core, App, Age | 5.4 (snapshots, deltas, self-checks), 6.13, 9.3 |
| PD-19 | Core, App, Age | 6.14 |
| PD-20 | Core, App | 5.2, 6.15 |
| PD-21 | Core | 5.1, 6.6, 6.7, 6.20 (`restore_version`, `delete_item` tombstone) |
| PD-22 | Ext, NMH, Core | 4.8, 6.9, 6.10 (read through PD-65 to PD-67 and PD-84) |
| PD-23 | App, Core | 6.5, 4.1 |
| PD-24 | Pkg | 6.1 |
| PD-25 | Core, SSH | 4.9, 6.4, 6.8 |
| PD-26 | Pkg, Core | 3.1, 11 |
| PD-27 | Pkg | 11 |
| PD-28 | Docs | SECURITY_ARCHITECTURE 8 (licence and CLA gates) |
| PD-29 | Core, App | 4.4 step 7, 4.12 `owner_away`, 7.2, 7.3, 8 |
| PD-40 | Core, App | 4.2 `hello`, 4.4 step 7, 4.12 `touch_id_unavailable`, 7.2, 7.3, 8 |
| PD-48 | Docs | 12 (website-fill part reversed by PD-63; ADR 0046 superseded in part by ADR 0052, accepted 2026-12-12 by PD-93) |
| PD-49 | App, Core | 1.1, 6.20 |
| PD-50 | Core, Helper, CLI, App | 1.2, 3, 3.13, 4.1, 4.2 (ADR 0044) |
| PD-51 | Core | 5.2 library coverage (ADR 0045) |
| PD-52 | Core | 1.1, 3.1, 7.1 |
| PD-53 | Core, App | 5.4, 6.2 step 7, 6.13, 9.3 (ADR 0015 amendment) |
| PD-54 | Docs | 3.13 (ADR 0036 amendment) |
| PD-55 | Docs | 14 (ADR 0032 amendment) |
| PD-56 | Docs | Conventions |
| PD-59, PD-71 | Core, Cour | 1.1, 2, 3.1, 3.14, 4.3.1, 4.9, 6.4, 6.23 |
| PD-60 | Core, Cour, SSH, Ext, NMH | 1.1, 3.14, 4.9, 6.4, 6.8, 6.9 |
| PD-61 | Docs | SECURITY_ARCHITECTURE 11 (claim wording) |
| PD-62, PD-81 | Core, Helper | 5.1 (ADR 0051) |
| PD-63, PD-75 | Ext, NMH, Core | 1.1, 3.6, 3.7, 4.8, 6.9 |
| PD-64 | App, Core | 3.3, 4.2, 4.4 step 4, 5.3.1 step 7, 6.21, 7.1, 7.5 |
| PD-65 | Ext, NMH, App, Core | 3.3, 3.7, 4.8, 6.2 step 11, 6.9, 6.10 |
| PD-66, PD-74, PD-79 | Ext, NMH, Core | 4.8.3, 6.10, 6.22 |
| PD-67, PD-73, PD-77 | Core, Helper, Ext, App | 4.5, 4.8.2, 5.1, 6.7 |
| PD-68, PD-72 | Core, App | 3.3, 4.5, 5.1, 6.20 |
| PD-69, PD-85 | Cour, Core | 3.14, 4.4 step 9, 6.4, 7.5, 8 |
| PD-70 | Docs | 4.8.2, 12 (later, on demand) |
| PD-76 | Docs | 6.11, 12 (ADR 0053) |
| PD-78 | Pkg, NMH, Core | 3.6, 4.1, 4.8.1, 6.1, 11 |
| PD-80 | Core, NMH | 3.6, 4.8.3 |
| PD-82 | Core, Cour | 4.3.1, 4.12, 5.3.1 step 7, 6.21, 7.5, 8 |
| PD-83 | Core | 4.4 step 5, 4.5, 5.1, 6.7 |
| PD-84 | Ext, Core | 4.5, 4.8.2, 6.9 |

### 13.2 Functional requirements

| PRD IDs | Components | Sections and flows |
|---|---|---|
| FR-01, FR-03 | Core, App | 5.1, 6.2 step 10, 6.20 (owner add and edit); FR-02 is dropped (PD-49) |
| FR-04, FR-05, FR-06 | Core | 4.4, 5.1 |
| FR-07, FR-44 | Core, Helper | 4.4, 6.4 |
| FR-45 | Helper, Core | 6.2 step 10 |
| FR-49 | Core | 5.1, 6.6, 6.9, 6.11, 6.20 (label clears on an owner-generated value; carried over on restore) |
| FR-08, FR-09 | Core | 6.4, 7.1, 6.18 |
| FR-10, FR-11, FR-12, FR-13, FR-14, FR-15 | Core, App | 6.5, 7.2 |
| FR-41, FR-43 | App, Core | 6.5, 7.3, 6.16 |
| FR-16, FR-17 | Core | 4.4, 4.12 |
| FR-18, FR-19 | Core, App | 6.12 |
| FR-20 | Ext, NMH, Core | 4.8, 6.9 |
| FR-21 | Ext, NMH, Core, App | 4.8.3, 6.10, 6.22 |
| FR-22 | Core, Helper, CLI, Cour, GW | 4.9, 6.4 |
| FR-23 | SSH, Helper, Core | 4.7, 6.8 |
| FR-24, FR-25 | CLI, Core, App | 6.11 |
| FR-26 | Core, Helper, Ext | 4.5, 6.7 |
| FR-48 | Core | 6.9 step 6 |
| FR-27, FR-28, FR-29 | Core, CLI | 4.5, 6.6, 6.7 |
| FR-30 | Core, App | 5.1, 6.6, 6.20 (`restore_version`) |
| FR-31 | Core | 5.5 (aggregation and refusal budget; reading decided as PD-36) |
| FR-32 | App, Pkg, CLI | 6.2 |
| FR-33 | App, Core | 6.2 step 7, 6.15 |
| FR-34 | App, Helper | 6.2 step 10 |
| FR-35 | Core, App, Age | 5.4, 6.13 |
| FR-36 | Core, App, Age | 6.2 step 8 |
| FR-37, FR-38 | Core, App, Age | 6.14 |
| FR-39 | Core | 5.2 |
| FR-47 | Docs, Core | 6.2 steps 11 to 13 |
| FR-40 | Core, App | 6.3, 6.18, 7.1 |
| FR-42 | App, Core | 6.12, 6.15, 6.16 |
| FR-46 | App, Core | 4.2 |
| FR-52 | Core, Cour | 3.1, 3.14, 6.4, 6.23 |
| FR-53 | Cour, Core | 3.14, 7.5 |
| FR-54 | Core, Cour | 4.3.1, 4.12, 6.21 |
| FR-55 | App, Core | 3.3, 4.2, 6.21, 7.1 |
| FR-56, FR-57 | Core, App | 4.5, 5.1, 6.7, 6.20 |
| FR-58, FR-59 | Core, Helper, Ext, NMH | 4.5, 4.8.2, 6.7 |

### 13.3 Non-functional, agent and human administration requirements

| PRD IDs | Components | Sections and flows |
|---|---|---|
| NFR-01 | CLI, App | 6.2 steps 11 to 13 |
| NFR-02 | All | 1.2 |
| NFR-03 | All | 10 (no telemetry; diagnostics export sent by hand), 6.13 (no vendor backup) |
| NFR-04, NFR-09 | Docs | SECURITY_ARCHITECTURE 8 |
| NFR-05 | Core | 4.5 envelope, 12 |
| NFR-06 | Core | 5.2, 12 |
| NFR-08 | Docs | SECURITY_ARCHITECTURE 11 |
| NFR-10 | Core, Cour | 4.9 (F2/S-6 and SA/S-10 against the courier) |
| AG-01, AG-02 | CLI | 3.5, 4.5 |
| AG-03, AG-04, AG-05 | Core | 3.1, 4.4 |
| AG-06 | App, Core | 6.5 step 4 |
| AG-07 | Core | 5.1 Session (reported) |
| AG-08, AG-13 | Core | 4.12 |
| AG-09 | Core, CLI | 4.4, 6.11 |
| AG-10 | Core | 4.1, 4.4 |
| AG-11 | CLI | 6.2 steps 11 to 13 |
| AG-12 | Core, Helper | 6.4 step 1 |
| HA-01, HA-02 | App, Core | 6.2 step 13 (guided sorting), 6.20, 5.1 |
| HA-03 | App | 6.5 |
| HA-04 | App, Core | 5.5, 10 (status page, approval counts) |
| HA-05 | App, Core | 5.1, 6.20 |
| HA-06 | App | 6.12 |
| HA-07 | App | 6.2 step 13 |
| HA-08 | App, Core, Age | 6.14 |
| HA-09 | Core | 12 |
| HA-10 | App, Core | 6.12, 6.15, 6.16 |
| HA-11 | App | 4.2 |
| HA-12 | App | 6.11 step 1 |
| HA-13 | App, Core | 6.12 step 4 |

### 13.4 Security expectations, deployment and integration

| PRD IDs | Components | Sections and flows |
|---|---|---|
| SEC-01 | Core, Pkg | 3.1, 11 |
| SEC-02 | Core, Cour, SSH | 3.14, 4.9, 6.4, 6.8 |
| SEC-03 | Core, Ext | 4.9.1, 4.8.2 |
| SEC-04 | App, Core | 6.5 |
| SEC-05 | Core | 4.4 |
| SEC-06 | Core | 6.4 |
| SEC-07 | Core, CLI | 6.11 |
| SEC-08 | Ext, Core | 6.9 |
| SEC-09 | Core, App | 4.8.3, 6.10 |
| SEC-10 | Core | 5.1, 6.6 |
| SEC-11 | Core | 5.5 |
| SEC-12 | Core | 6.12 |
| SEC-13, SEC-14 | Core, Age | 5.2, 6.14, 6.15 |
| SEC-15 | All | 10 |
| SEC-16 | App, Core | 6.2 step 7 |
| SEC-17 | Core | 6.9 step 6 (TOTP fill later, PD-70) |
| SEC-18 | Docs | 6.2 steps 11 to 13 |
| SEC-19 | CLI, App | 6.2 steps 3, 4 and 12 (environment checks, quiet phase, connected-program summary) |
| SEC-20 | App, Core | 6.5 |
| SEC-21 | Core | 4.9 |
| DEP-01, DEP-02 | Pkg | 11 |
| DEP-03 | All | 10 |
| DEP-04 | Docs | 12 |
| DEP-05 | App | 11, 6.2 |
| DEP-06 | App | 6.2 |
| DEP-07 | Core, App | 6.13 |
| DEP-08 | Docs | SECURITY_ARCHITECTURE 8 |
| DEP-09 | App, Core | 6.14 |
| DEP-10 | Pkg | 6.1 |
| DEP-11 | Pkg, Core | 3.1, 11 |
| INT-01 | CLI | 4.5, 4.6 |
| INT-02 | Ext, NMH | 3.6, 3.7, 4.8 (Chrome first, PD-65) |
| INT-03 | App, Helper | 6.2 step 10 |
| INT-04, INT-05 | Core, Cour, GW | 3.14, 4.9, 4.10 |
| INT-06 | SSH | 4.7 |
| INT-07 | CLI | 6.11 |
| INT-08 | App | 6.5 |
| INT-09 | App, Age | 5.4 |
| INT-10 | App | 6.2 step 7 |
| INT-11 | App | 5.2 |
| INT-12 | Pkg | 6.1 |

### 13.5 Edge cases and failure scenarios

| PRD IDs | Components | Sections and flows |
|---|---|---|
| EC-01, EC-08 | Core | 7.2, 7.3 |
| EC-02, EC-03, EC-04 | Core | 4.4, 4.8.2 |
| EC-05 | App, Core | 6.7 step 5 (owner confirms place), 6.20 (`set_place`) |
| EC-06 | Core | 7.3, 4.4 step 7 (`owner_away`, PD-29) |
| EC-07 | Core | 7.2 join rule |
| EC-09 | Core | 7.2 |
| EC-10 | App | 6.5 step 4 |
| EC-11 | Core | 7.2 grant lifecycle |
| EC-12 | Core, App | 5.1 agent write counters, 6.20 (`delete_item`, owner removes) |
| EC-13 | Core | 6.6 |
| EC-14 | Core | 6.6 |
| EC-15 | Core | 5.1 |
| EC-16 | Ext | 4.8 |
| EC-17 | Core, App | 6.10 |
| EC-18, EC-19 | Helper, Core | 6.2 step 10 |
| EC-20 | App, Core | 6.16, 8 |
| EC-21 | Core | 6.3 |
| EC-22 | App | 6.2 step 7 |
| EC-23 | Docs | 6.2 steps 11 to 13 |
| EC-24 | App, Core | 6.12 |
| EC-25 | Helper, Core | 6.2 step 10 |
| EC-26 | Core | 6.9 step 6 |
| EC-27 | Core, Ext | 6.7 |
| EC-28 | Docs | 12 |
| EC-29 | Core | 6.12 |
| EC-30 | App, Core | 7.3 |
| EC-31 | Core | 6.11 |
| EC-32 | Core | 4.4, 4.5 |
| FS-01, FS-02 | App, Core, Age | 6.14 |
| FS-03 | Docs | 5.2 |
| FS-04 | App, Core | 6.15 |
| FS-05, FS-06 | Core, App | 5.4 (self-checks, backup courier bound), 8 |
| FS-07 | App, Core | 6.2 step 8 |
| FS-08, FS-09 | Age, Core | 5.2, 5.4 |
| FS-10 | Core | 4.4, 4.9 |
| FS-11 | Core | 6.12 |
| FS-12 | Core | 4.1, 4.4 |
| FS-13 | Core | 5.1, 5.5 |
| FS-14 | Core, LA, CLI | 7.1 (`degraded`, liveness), 8, 4.12 `vault_unavailable` |
| FS-15 | Core | 7.2 grant lifecycle |
| FS-16 | Docs | SECURITY_ARCHITECTURE 11 |
| FS-17 | Core | 5.3 (generations), 5.7, 8 |
| FS-18 | Core | 6.6 |

### 13.6 Acceptance criteria

| PRD IDs | Components | Sections and flows |
|---|---|---|
| AC-01 | Core, App | 5.1, 6.20 (`add_item`) |
| AC-02, AC-03 | Core | 6.4, 7.1 |
| AC-04, AC-05, AC-06, AC-07 | App, Core | 6.5 |
| AC-08, AC-09 | Core | 7.2 |
| AC-10 | Core | 4.4 |
| AC-11, AC-12 | Core, App | 6.12 |
| AC-13, AC-14 | Core | 4.4 |
| AC-39, AC-41 | Core | 7.2 grant lifecycle |
| AC-40 | Core | 5.1 Session |
| AC-42 | Core | 6.3, 7.1 |
| AC-43 | App, Core | 6.16 (real-outage gate, use limit) |
| AC-44 | App | 4.2 |
| AC-45 | Core | 7.3 |
| AC-15, AC-16, AC-17 | Core, Cour | 6.4, 4.9, 3.14 |
| AC-18 | SSH | 6.8 |
| AC-19 | CLI, Core | 6.11 |
| AC-20, AC-21 | Ext, NMH, Core | 6.9 |
| AC-22 | Core, Ext | 6.7 |
| AC-46 | Core, App, NMH | 4.8.3, 6.10 |
| AC-47 | Core | 6.9 step 6 |
| AC-48 | Core | 6.4 step 1 |
| AC-23, AC-24, AC-25, AC-26 | Core, App | 5.1, 5.5, 6.20 (`restore_version` and its log entry) |
| AC-49 | Helper, Core | 6.2 step 10 |
| AC-50 | Core | 4.4 |
| AC-51, AC-52 | Core | 6.6 |
| AC-53 | App | 4.2 |
| AC-27, AC-28 | App, CLI | 6.2 |
| AC-29 | App | 6.2 step 7 |
| AC-30 | Helper, Core | 6.2 step 10 |
| AC-31, AC-32 | Core, App | 6.2 step 8, 6.13 |
| AC-33, AC-34, AC-35 | Core, App, Age | 6.14 |
| AC-54 | Core | 5.2 |
| AC-55 | Pkg | 6.1 |
| AC-56 | Pkg | 11 |
| AC-57 | Docs | 4.9 (tests run against the courier) |
| AC-58 | Docs | SECURITY_ARCHITECTURE 8 |
| AC-59 | Docs | 6.2 steps 11 to 13 |
| AC-36, AC-37 | CLI, Core | 4.5 |
| AC-38 | All | 10, 3.1 (the core opens no outbound connection, the update check included), 3.14, 6.23 |
| AC-62 | App, Core | 6.21 |
| AC-63 | Core | 4.5, 6.7 |
| AC-64, AC-65 | Core, Helper | 4.5, 6.7 |
| AC-66 | Core, Ext, NMH | 4.8.2, 6.7 step 6 |
| AC-67 | Core, Cour | 4.3.1, 6.21, 8 |
| AC-68 | Cour, Core | 3.14, 6.4, 7.5 |
| AC-69 | Pkg, NMH | 3.6, 6.1, 6.2 step 11, 11 |
| AC-70 | CLI, Core | 6.11 (PD-76) |

---

## 14. Decisions and proposed ADRs

ADRs are in `docs/adr/NNNN-slug.md` (index: [docs/adr/README.md](../adr/README.md)). Status values: **accepted** (final unless a spike fails), **proposed** (decided in this document, awaiting acceptance), **pending** (proceeding on the stated recommendation while a PRD section 21 question is open), **superseded** (replaced by a later ADR). Where this table and an ADR file differ, the ADR file's own Status section wins.

| No. | Title (file slug) | Status | Source |
|---|---|---|---|
| 0001 | Core as a root-installed LaunchDaemon under a namespaced role account (`core-launchdaemon-role-account`) | accepted | F3 ruling, C-6, F3 RT-7 |
| 0002 | Single release train: signed notarized .pkg, everything root-owned, app outside /Applications (`single-pkg-release-train`) | accepted (app location proposed, SA-D6); amended (DP-3, PD-47); amended 2026-12-11 (the courier and the browser bridge in the package) | F3 ruling, C-6, F3 RT-8 |
| 0003 | Swift everywhere, no third-party build-time code, dependency allowlist (`swift-everywhere`) | superseded by 0044 (PD-50); earlier amendments: DP-3 Sparkle removed, DP-11 extension toolchain, DP-12 swift-crypto test-only | F2 ruling |
| 0004 | Sandboxed parser helper under its own role account, launchd socket-activated, one process per job (`parser-helper-role-account`) | accepted (launch shape proposed, SA-D2, SA-D9); amended (DP-1 parsing scope and `restore` job, DP-3 `manifest` job, DP-9 packet-filter fallback); amended 2026-12-11 (code-signature evaluation in the IND-06 scope); amended 2026-12-11 (TLS and HTTP parsing leave the core for the courier, ADR 0050, accepted with it on 2026-12-12, pending SA/S-10); amended 2026-12-11, accepted with ADR 0050 and ADR 0052 on 2026-12-12 (the update check and website login inputs: no TLS client in the core, signup rules parsed in the helper, extension messages never parsed in the core); amended 2026-12-13, proposed with ADR 0057 and accepted only with it (the `http_resp` job removed); amended 2026-12-09 (PD-48, PD-50, PD-56); amended 2026-12-12 (ADR 0050 and ADR 0052 accepted); amended 2026-12-22, proposed with ADR 0057 and accepted only with it (the provider and the cut rule); superseded by ADR 0059 for 0.1 only (accepted 2026-12-21), returns in 0.2 | F2 ruling, F3 ruling |
| 0005 | Non-trapping input handling in the core (`core-non-trapping-input`) | accepted | F2 RT-2 |
| 0006 | XPC transport: three Mach services, one requirement per listener, privileged client pinning (`xpc-listeners`) | superseded by 0044 (PD-50) | F3, F4 RT-10 |
| 0007 | Peer admission by build floor plus wire-protocol version (`peer-floor-protocol-version`) | accepted (shape proposed, SA-D5); amended 2026-12-11, proposed (pinned hash set for N-1 peers, shim reconnect, one live owner connection, pre-admission bound; pending OQ-63); amended 2026-12-11 (the fill listener returns: the native messaging host is an admitted peer on its own socket; the courier is never admitted on a core listener); amended 2026-12-22, proposed with ADR 0060 (the hello of 0.1: version, build, client kind and label, answered with build and the fields of the fixed lines, the state of the core among them) | F3 ruling, F4 ruling |
| 0008 | VMK custody: nested wrap with per-unlock inner key rotation (`vmk-nested-wrap-c2`) | accepted; amended (PD-46: internal review); amended 2026-12-11 (what the M0 outer-seal decision must record about verification by the core); amended 2026-12-22, proposed (byte layout of the 0.1 key file) | F1 ruling |
| 0009 | Secure Enclave keys: `biometryCurrentSet`, data protection keychain access group, group versioning (`secure-enclave-keys`) | accepted (F1 ruling fixed `biometryCurrentSet`; every finger change needs a restore from backup (PD-45), recorded as information, IND-10; accepted 2026-12-07, PD-31); chain rotation proposed (OPE-03, 6.3 step 9); amended 2026-12-11 (trade-off rationale after PD-45) | F1 ruling, F1 RT-1, RT-2, OPE-03 |
| 0010 | Device-local unlock code for break-glass and re-enrolment (later, PD-45); recovery key opens backups only (`device-code-and-recovery-key`) | accepted (2026-12-07, PD-31; E-2, E-7); slot R removal acknowledged (FND-04); amended (review SEC-09, IND-04, 2026-12-07 answers); amended 2026-12-08 (PD-45): option 3, no break-glass, no slot L, so no cryptography review item for slot L in the first release | F1 ruling, F5 ruling |
| 0011 | Signed approval statement: canonical CBOR, core-minted, single use, popup text rules (`approval-statement`) | accepted; amended (PD-46: internal review); amended 2026-12-11 (field table of statement format 1 restored from panel F1; gap pending OQ-64); amended 2026-12-11 (website names and passkeys in the popup: the claimed website name in the fixed template, the Ask popup names the session and everything it starts, first use of an agent-created record confirms its place); amended 2026-12-12 (PD-89, PD-91: the Touch ID at an agent's passkey creation applies only with the starting-level setting off; every Ask passkey signature needs Touch ID); amended 2026-12-13 (the CBOR encoding question answered by ADR 0056: no CBOR library) | F1 6.4, F1 RT-7, RT-11 |
| 0012 | Logout lock by owner loginwindow presence; root session watcher as fallback (`logout-lock-signal`) | proposed; fallback accepted as fallback only (FND-01, PD-35 e); amended (review SEC-08, 2026-12-07 answers) | F3 ruling (RT-1), SA-D1 |
| 0013 | Storage: SQLCipher 4.21.x plus per-value ChaCha20-Poly1305 seal (`storage-sqlcipher-value-seal`) | accepted; libraries per ADR 0045 (5.2); amended 2026-12-22, proposed (byte layout of the value seal); amended 2026-12-22, proposed (recommends XChaCha20-Poly1305 with a random 24-byte nonce for the value seal, the inner slot D wrap and the K_val wrap, pending PRD OQ-109) | F5 ruling |
| 0014 | Audit log: hash chain, fixed-length refusals, aggregation, group commit, immutable segments (`audit-log`) | accepted (aggregation reading accepted, PD-36); amended (2026-12-07 answers); amended 2026-12-22, proposed (byte layout of the log entry hash; four reason codes, two of them for ADR 0060) | F5 ruling, TM 11.2 |
| 0015 | Backup: age v1 hybrid recipient via pinned reference binary, app as courier, names bound to manifests (`backup-age-courier`) | accepted; amended (design review; DP-10 change deltas, DP-1 restore parsing; 2026-12-07 answers, PD-37; PD-46 internal review); amended 2026-12-09 (PD-53: no hourly log-delta files, no upload check and F5/SP-5 retired, copy 2 advised, recovery key mandatory); encryption through the `age` crate per ADR 0045; amended 2026-12-11 (one statement of the cadence; where restore decryption runs raised as PRD OQ-53); amended 2026-12-11, proposed (F5/SP-6 re-scoped for the `age` crate stays a Gate); amended 2026-12-22, proposed (byte layouts of the backup MACs and name tags) | F5 ruling, SA-D7 (superseded) |
| 0016 | Key hierarchy and HKDF label registry; re-issue is a full rotation (`key-hierarchy`) | accepted; amended (2026-12-07 answers, PD-37 e; PD-46 internal review); amended 2026-12-11, proposed (write hold during a staged operation, durability order at the commit, pending OQ-65; canonical encoding of MAC, AAD and HKDF info inputs); amended 2026-12-11 (the Seal in the write hold: the Seal is never delayed, PD-82); amended 2026-12-13, proposed (one encoding rule for every hash, HMAC, HKDF salt and info, AEAD associated-data and HPKE info input; replaces the proposed canonical-encoding amendment of 2026-12-11 on acceptance; raises PRD OQ-109); amended 2026-12-22, proposed (seven labels, the 0.1 key schedule and the layouts of the K_val wrap, policy digest and anchor MAC) | F5 ruling, F5 RT-2, RT-8 |
| 0017 | Rollback detection with authenticated supersession markers; unauthenticated signals never block (`rollback-detection`) | accepted; amended 2026-12-11, accepted 2026-12-23 by PD-124 (high-water mark for a restore on this Mac); amended 2026-12-22, proposed (byte layout of the supersession marker) | F5 ruling, F5 RT-3, RT-5 |
| 0018 | Agent surface: one vault binary as MCP shim and CLI, hand-written MCP for both eras (`agent-surface-mcp-cli`) | accepted; amended 2026-12-11 (website login tools and courier codes) | F4 ruling, F2 6.1 |
| 0019 | Request lifecycle: request ids, auto-join, per-session caps, tasks and polling, cut-off counting (`request-lifecycle`) | accepted; amended (DP-2 owner pre-emption re-queues, DP-5 owner actions not counted; 2026-12-07 answers: PD-29 `owner_away`, PD-40 immediate `touch_id_unavailable` with no Touch ID hardware); amended 2026-12-11 (grant-end list aligned with SEC 4.2; requests in flight raised as PRD OQ-60); amended 2026-12-11 (passkey popups and requests in flight: Ask passkey signatures and agent passkey creation are C-1 popups; a courier reply in flight at a seal or a core restart is withheld, PD-82); amended 2026-12-12 (PD-89, PD-91: the Touch ID at an agent's passkey creation applies only with the starting-level setting off; every Ask passkey signature needs Touch ID) | F4 ruling, C-2, C-3, F4 RT-11 |
| 0020 | Blind HTTP egress: requests built from parts, URLSession primary, Network.framework fallback with helper-decoded framing (`blind-http-egress`) | accepted (fallback shape proposed, SA-D3); amendment 2026-12-09 Proposed: TLS and HTTP stack of the Rust core, F2/S-6 re-scoped, decided at M0; amended 2026-12-11 (response-header removal list restored from panel F4); amended 2026-12-11, proposed (scrubbing at every base64 alignment and in hex); amended 2026-12-11, accepted with ADR 0050 on 2026-12-12 (egress moves to the courier of ADR 0050, pending SA/S-10 and the re-scoped F2/S-6 and SA/S-3; guards unchanged); amended 2026-12-11, accepted with ADR 0050 on 2026-12-12 (the courier after the third round: the courier also performs the update check, so the HTTP and TLS client is the courier's only; a reply in flight at a seal or a core restart is withheld); amended 2026-12-12 (PD-88: with the PD-68 setting on, the destination of a record an agent created is the host it recorded, frozen at creation, a labelled exception to courier rule (1); every other guard unchanged); amended 2026-12-13, proposed with ADR 0057 and accepted only with it (the courier's client is the one ADR 0057 names; HTTP/1.1 only; guards unchanged); amended 2026-12-22, proposed (the methods an agent may use; the header names; the exact forms the scrubber searches for, PRD OQ-154) | F2 ruling, F4 RT-1, RT-15, RT-16 |
| 0021 | Gateway on a Unix socket only, day two (`gateway-unix-socket-day-two`) | accepted; amended 2026-12-11 (egress through the courier) | F3 ruling, F4 ruling |
| 0022 | SSH agent served by the core: one socket, bind-required signing, RSA owner-only (`ssh-agent`) | accepted (RSA narrowing accepted, PD-39); amended (2026-12-07 answers) | F4, F2 ruling |
| 0023 | Browser fill and passkeys: MV3 extension over native messaging, exact-host default, WebAuthn client checks (`browser-fill-passkeys`) | superseded by 0046 (PD-48); design kept for the roadmap; earlier: accepted 2026-12-07 (PD-34), amended (review SEC-01, PD-46 wording condition); amended 2026-12-11 (pointer to ADR 0052, accepted 2026-12-12; this ADR stays superseded) | F4 ruling, F4 RT-2, RT-4, RT-8 |
| 0024 | Hand-over by child-process injection; model-context return is a labelled last resort (`handover-child-injection`) | accepted; amended (claim wording follows SECURITY_ARCHITECTURE 11.1; 2026-12-07 answers, PD-35 c); amended 2026-12-11 (hand-over exceptions and databases: Free website logins and passkeys are an explicit exception to PD-11, PD-80; database passwords stay a labelled hand-over, PD-76) | F4 ruling, F4 RT-5 |
| 0025 | Update channel: Sparkle informational only, stripped, compiled-in URL, admin-prompt anti-phishing (`update-channel`) | superseded by 0041 (DP-3) | F3 ruling, F3 RT-4, RT-5, RT-9 |
| 0026 | Extension distribution through the Chrome Web Store with verified uploads and reproducible builds (`extension-distribution`) | superseded by 0046 (PD-48; OQ-36 closed as moot); earlier: pending (E-8), amended (DP-11 plain JavaScript, no npm, no bundler); amended 2026-12-11 (pointer to ADR 0052: unpacked from the source tree, no store listing) | F4 ruling, F4 RT-9 |
| 0027 | Release supply chain: offline signing keys, attestations, reproducible builds (`release-supply-chain`) | accepted; amended (DP-3 manifest key, no cask; PD-46 review element); amended 2026-12-11 (what the two CI builds show; custody wording); amended 2026-12-11, accepted with ADR 0052 on 2026-12-12 (the bridge host joins the reproducible-build and signing pipeline; no store upload key); amended 2026-12-13 (PD-98: root-level spikes run only in a disposable guest; custody unchanged); amended 2026-12-23, proposed (PD-121: the update-manifest key in a protected GitHub Actions release environment, signing in CI, one spare encrypted copy in the owner's password manager) | F1 RT-6, RT-8, R6 R-8 |
| 0028 | Agent write limits and log growth controls (`agent-write-limits`) | accepted with provisional constants (DP-6; numbers from TM 11.1, final after F5/SP-3); PD-21 reading accepted (PD-38, numbers provisional until F5/SP-3); amended (DP-10, 2026-12-07 answers); amended 2026-12-11 (fill limits and signup) | TM 11, F5 RT-1 |
| 0029 | Session identity: reported attribution, session root rule (`session-identity`) | accepted; amended 2026-12-22, proposed with ADR 0060 (the session label travels in the hello) | F4 6.6, F4 RT-13 |
| 0030 | Remote Login sessions: Free hand-over and fill off by default (`non-console-sessions`) | accepted (2026-12-07, PD-35 d); amended (2026-12-07 answers); amended 2026-12-11 (default rests on an unproven audit session id read); amended 2026-12-11 (website fill returns) | F4 RT-18 |
| 0031 | Platform floor: Apple silicon with Touch ID, macOS 15 or later; post-quantum backups without raising the floor (`platform-floor`) | accepted (2026-12-07, PD-30; E-1); amended (2026-12-07 answers) | E-1, F2 7.3, F5 ruling |
| 0032 | Licence: AGPL-3.0 plus CLA, pending lawyer check (`licence-agpl-cla`) | accepted; amended (DP-3); amended 2026-12-09 (PD-55: no lawyer review, OQ-30 dropped; DCO sign-off for now; which CLA text to adopt, if any, is open as OQ-46); amended 2026-12-23, proposed (PD-122: a CLA before the first outside contribution merges; the DCO sign-off stays) | PD-28, PD-55, PD-122 |
| 0033 | No custom cryptography and external cryptography review as a release gate (`no-custom-crypto-review-gate`) | accepted (no-custom-cryptography rule stands); external review gate superseded by ADR 0042 (PD-46); internal review pending (F5/SP-11) | Project rule, F1 RT-8, F1 ruling, F5 ruling |
| 0034 | Uninstall and decommission: root-owned uninstall tool with keep-data and remove-everything modes (`uninstall-and-decommission`) | accepted; PRD acceptance criterion accepted (PD-41; FR-50, AC-60); amended (2026-12-07 answers); pending the T2 install, uninstall and reinstall test (SA/S-8); amended 2026-12-11 (courier and browser bridge); amended 2026-12-22, proposed (install identity: refusal on an unsafe or linked folder, `.identity` and matched role accounts) | OPE-01, SA-D15, 6.19 |
| 0035 | Forward-only staged migration and a 12-month format support window (`forward-only-migration-format-window`) | accepted; pending SA/S-7 and the compatibility corpus | REL-02, REL-03, OPE-02, OPE-03, SA-D11, SA-D12, 5.3.1, 5.7 |
| 0036 | DeviceKeys test seam, separate test identity and three test tiers (`devicekeys-test-seam-test-tiers`) | accepted; amended (PD-46: tier hosts); amended 2026-12-09 (PD-54: tiers, coverage floors, test-first list, fuzzing and scans); amended 2026-12-11 (courier and browser in the test tiers); amended 2026-12-13, accepted with ADR 0047 (commands set at M1); amended 2026-12-13 (PD-99: spike identity separate from the product and test identities); amended 2026-12-22, proposed (one core binary for every identity, read from root-owned install state) | OPE-04, SA-D17, 3.13 |
| 0037 | Owner secret management: owner-action kinds and Touch ID bound to the change digest (`owner-actions-touch-id-binding`) | accepted; `owner_set_value` Touch ID accepted (PD-33; extends PD-06; A-02, A-03); amended (2026-12-07 answers); pending F1/SP-12 window-driving cases; amended 2026-12-11 (the Seal, the starting-level setting and website places); amended 2026-12-12 (PD-87 to PD-89: the interim exceptions to the starting-level setting no longer hold) | IND-02, review SEC-02, review SEC-10, SA-D16, 6.20 |
| 0038 | Log volume controls: use-rate token buckets, counted entries and hourly log-delta files (`log-volume-controls-aggregation`) | accepted; success aggregation accepted (PD-36); delta reading of PD-18 accepted (PD-37), hourly log-delta files then removed by PD-53 (ADR 0015 amendment); numbers are provisional constants pending F5/SP-3 (DP-6); amended (DP-10, 2026-12-07 answers) | REL-05, REL-06, REL-08, REL-12, SA-D13 |
| 0039 | Quiet setup: secret-bearing hand steps first, with known agent programs quit (`quiet-setup-ordering`) | accepted; PD-14 change accepted (PD-32); amended (2026-12-07 answers); amended 2026-12-11, accepted 2026-12-23 by PD-124 (quiet phase for every flow that shows or takes the recovery key); amended 2026-12-11 (the extension-install hand step) | review SEC-03, T-090, 6.2 |
| 0040 | Ask website fills pinned to the browser channel present at approval time (`fill-channel-pinning`) | superseded by 0046 (PD-48); design kept for the roadmap; earlier: accepted, public wording PD-34 c and DP-8, amended (PD-46); amended 2026-12-11 (pointer to ADR 0052: channel pinning re-decided there) | review SEC-01, SA-D18, 4.8.1 |
| 0041 | Update notices from a core-fetched, Ed25519-signed manifest; no Sparkle (`update-notice-signed-manifest`) | accepted (DP-3); supersedes 0025; amended 2026-12-11 (core-verified update copy proposed in ADR 0049; manifest key custody and lifecycle wording); amended 2026-12-11 (the update check in the courier, PD-71: the core makes no outbound connection); amended 2026-12-23, proposed (PD-121: one compiled-in key with no successor, expiry or revocation; a bound on how far a manifest runs ahead; custody per ADR 0027) | DP-3, IND-08, FND-08, DP-1, F3 RT-4, RT-5, RT-9 |
| 0042 | Zero-budget verification and review: one Mac, free CI, no paid external review in the first release (`zero-budget-verification-and-review`) | accepted 2026-12-08 (PD-46); supersedes the external review gate of ADR 0033; amended 2026-12-11, accepted 2026-12-23 by PD-124 (blocking finding defined, reviewer independence, composition specs with a second implementation); amended 2026-12-13, accepted with ADR 0047 (commands set at M1; repository public before M1, PD-96); amended 2026-12-13 (PD-98, PD-99: spikes with no backup, in a disposable guest or the Standard test account); amended 2026-12-22 (PD-112: the CTO session signs off a cryptography review record that lists no open blocking finding); amended 2026-12-22 (PD-113, sign-off of cryptography the CTO session wrote: the maintainers also sign off the record when the CTO session wrote any part of the change) | PD-46, PD-42, PD-43, PD-112, PD-113 |
| 0043 | No paid Apple Developer account in the first release: unnotarized distribution and free-signing gate spikes (`no-paid-apple-account-first-release`) | accepted 2026-12-08 (PD-47); pending spikes F1/SP-14 and F1/SP-16 (F1/SP-15 replaced by F1/SP-16, ADR 0044); amends PD-24; amended 2026-12-11 (F1/SP-14 cases); amended 2026-12-11 (integrity at use, ADR 0049 proposed); amended 2026-12-11 (the courier and the browser bridge without a Team ID) | PD-47, PD-24, PD-23 |
| 0044 | Rust core and Swift app over a local socket | accepted 2026-12-09 (PD-50); supersedes 0003 and 0006; holds the Rust dependency rule; pending gate spike F1/SP-16; amended 2026-12-11 (F1/SP-16 descriptor cases); amended 2026-12-11 (dependency inventory revisit condition); amended 2026-12-11, accepted with ADR 0050 on 2026-12-12 (a fourth Rust process, the courier, and a new boundary, ADR 0050; dependency rule unchanged); amended 2026-12-11, accepted with ADR 0050 and ADR 0052 on 2026-12-12 (the core without network and the browser bridge host); amended 2026-12-13, accepted with ADR 0055 on 2026-12-13 (the async runtime item answered: no runtime); amended 2026-12-13, accepted with ADR 0056 on 2026-12-13 (the CBOR item answered: no library; JSON stays open); amended 2026-12-13, proposed with ADR 0057 and accepted only with it (the HTTP and TLS client item answered by ADR 0057; no second Kexat `unsafe` or FFI site, one `_exit` call joins the one reviewed crate); amended 2026-12-22, proposed with ADR 0057 (the build controls of the TLS provider); amended 2026-12-22, proposed with ADR 0060 (the socket frame format item answered for 0.1) | PD-50 |
| 0045 | Rust cryptography library set | accepted 2026-12-09 (PD-51); replaces CryptoKit in the core; open checks and coverage gaps in 5.2; amended 2026-12-11 (passkey signing and the courier: the passkey signing algorithm needs its own allowlist ADR before use); amended 2026-12-13, proposed with ADR 0057 and accepted only with it (a proposed scope reading, not a clerical one: the rejection of `aws-lc-rs` and `ring` applies to the core, the helper and the CLI; the courier's TLS cryptography is admitted by ADR 0057); amended 2026-12-22, proposed (TOTP for 0.1: `hmac` and `sha1` for HOTP inside TOTP, in the core only; ADR 0059 item 11; byte layout of the TOTP seed record); amended 2026-12-22, proposed (corrections to the TOTP amendment: the hash crates' own `zeroize` features and a stack wipe, the seed-length deviations from the RFCs, no division on the truncated value, the full transitive crate list; no allowlist change) | PD-51 |
| 0046 | Browser extension out of the first release | superseded in part by 0052 (accepted 2026-12-12, PD-93): website login fill, signup fill and passkeys return in the first release; the rest stands; accepted 2026-12-09 (PD-48); supersedes 0023, 0026 and 0040, whose designs are kept for the roadmap; amended 2026-12-11 (imported passkeys, agent-created passkeys and the fill rules that return, accepted with ADR 0052); amended 2026-12-12 (PD-89, PD-91: with the starting-level setting on, an agent creates a passkey with no Touch ID; every Ask passkey signature needs Touch ID) | PD-48, PD-63, PD-65 to PD-67 |
| 0047 | Engineering process and project harness: review panel, merge gates and harness paths (`engineering-process-and-harness`) | accepted 2026-12-13 (PD-57, PD-96, PD-97); amends ADR 0036 and ADR 0042; amended 2026-12-13, accepted with ADR 0054 on 2026-12-13 (item 9 points to ADR 0054); amended 2026-12-20, accepted with ADR 0058 (PD-102: Keel review rounds replace the round procedure, panel, skeptic and round-record format of items 3 to 5 and, of item 2, the panel's re-derivation of the class and the always-on gate-weakening lens for code that carries a guard; Keel's branch rule replaces that of item 8; `pr-check / check` is required beside the aggregator check of item 1; the class derivation from the paths with the mismatch blocker stays); amended 2026-12-14, accepted 2026-12-20 (PD-103: spike code and spike reports live together under `experiments/`, which the approval list of item 6 covers in full; `spikes/` and `docs/spikes/` in earlier records now mean `experiments/`); amended 2026-12-20 (merges by the CTO session, PD-104: the CTO session merges a pull request that meets the bar and starts the review and cryptography sessions; maintainer approval only in the cases that amendment lists); amended 2026-12-21 (Keel round rules, PD-105: review rounds follow Keel's own round rules; the ruling to merge follows a round that Keel ends `stopped`); amended 2026-12-22 (engineering records approved by the CTO session, PD-112: the CTO session decides an ADR, a PD row or a PRD section 21 ruling that is an engineering matter, and signs off a cryptography record that lists no open blocking finding; maintainer approval stays for the cases that amendment lists); amended 2026-12-22 (Keel review rules, PD-114: which seats a round runs, what counts as a finding, what blocks, what needs a fix or a test and what is posted follow Keel's own review rules at the pinned commit); amended 2026-12-22 (PD-113, sign-off of cryptography the CTO session wrote: the maintainers also sign off the record when the CTO session wrote any part of the change); amended 2026-12-22 (procedural rulings by the CTO session, PD-113: the CTO session rules on splitting an ADR pull request over Keel's diff limit and gives the word for a further Keel round) | PD-57, PD-96, PD-97, PD-102, PD-103, PD-104, PD-105, PD-112, PD-113, PD-114 |
| 0048 | Owner containment actions: the Seal (formerly "lock now"), and end all grants and sessions (`owner-containment-actions`) | accepted 2026-12-12 as amended (PD-93); proposed 2026-12-11 (PD-64, PD-82; `end_grants_and_sessions` stays proposed, PD-64 does not name it); amended 2026-12-11 (the Seal: OQ-49 answered by PD-64, menu bar item only, no hotkey or command-line form, no Touch ID to seal, Touch ID to unseal, sealed across a restart and a reboot); amended 2026-12-11 (courier replies and staged operations: a reply in flight is withheld, the Seal is never delayed, PD-82); no spike gates it; the form of the persisted seal state and whether a restore clears it stay with OQ-65 | Design review 2026-12-11 (agent-authz-3) |
| 0049 | Core-verified update copy: the installed core checks the update package against the signed manifest before the Installer opens it (`core-verified-update-copy`) | proposed 2026-12-11; pending spike F3/S15 (and OQ-66 if only its Gatekeeper criterion fails); amends the reading of ADR 0041 and 3.11 for updates; amended 2026-12-11 (which process fetches: the courier fetches the signed manifest) | Design review 2026-12-11 (platform-4, ops-plan-1) |
| 0050 | Vault and courier split: the core never contacts outside servers (`vault-and-courier-split`) | accepted 2026-12-12 (PD-93); proposed 2026-12-11 (PD-59 to PD-61, PD-69, PD-71, PD-82, PD-85); amended 2026-12-12 (PD-88: with the PD-68 setting on, the host an agent recorded for a record it created, frozen at creation, is the destination, a labelled exception to courier rule (1); PD-92: the resident-starter fallback stays held back, OQ-94 stays open); pending spikes SA/S-10, and F2/S-6 and SA/S-3 as re-scoped to the courier; the courier also performs the update check (PD-71, closing OQ-67); amends 0004, 0020, 0041 and 0044; amended 2026-12-13, proposed with ADR 0057 and accepted only with it (the 4.9.3 shape is the courier's engine, the `http_resp` job does not survive, "system trust" defined, trust-evaluation network fetches turned off); amended 2026-12-22, proposed with ADR 0057 (trust-evaluation updates and the cut rule); amended 2026-12-22, proposed with ADR 0060 (the frame, fields and caps of the courier job and its reply for 0.1) | Maintainers' direction of 2026-12-11 |
| 0051 | Vault record structure: records are data only and each secret is bound to its place of use (`vault-record-structure`) | accepted 2026-12-12 (PD-93); proposed 2026-12-11 (PD-62, PD-67, PD-68, PD-72, PD-73, PD-74, PD-77, PD-79 to PD-81, PD-83); amended 2026-12-12 (PD-87, PD-88, PD-89); pending SA/S-11 for the website login and passkey rows only; the one home of the record structure (5.1); still open: OQ-58, OQ-61, OQ-84 (generated value on an existing record), OQ-86 (a second record for a covered place), the encoding of the injected value and the passkey signing algorithm | Maintainers' direction of 2026-12-11 |
| 0052 | Website login in the first release through a browser extension (`website-login-browser-extension`) | accepted 2026-12-12 (PD-93); proposed 2026-12-11 (PD-63, PD-65 to PD-67, PD-73 to PD-75, PD-77 to PD-80, PD-84); amended 2026-12-12 (PD-89: passkey creation with the setting on needs no Touch ID and starts at Free; PD-90: a Free passkey sets user presence, never user verification; PD-91: every Ask passkey signature needs Touch ID, no grant serves one); Chrome first, unpacked from the source tree; signup and passkeys included; supersedes 0046 in part; 0023, 0026 and 0040 stay superseded; pending spikes SA/S-11 and F1/SP-16, and F4/S5, F3/S10, TM/SP-10 and F4/S8 as re-scoped; base-domain opt-in and submit after fill open as OQ-85; no passkey signing before its algorithm ADR; built after 0022 and 0050 | Maintainers' direction of 2026-12-11 |
| 0053 | Database and other non-web connections: design-only, after the first release (`database-connections-design-only`) | accepted 2026-12-12 as design only (PD-93); proposed 2026-12-11 (PD-60, PD-70, PD-76); design only; no spike gates it; a database password is a labelled hand-over until a database pathway exists (PD-76) | Maintainers' direction of 2026-12-11 |
| 0054 | CI toolchain and tool set (`ci-toolchain-and-tool-set`) | accepted 2026-12-13 (PD-101); proposed 2026-12-13; pinned stable toolchain for every build and release artifact, a pinned nightly for branch coverage and fuzzing only, `cargo-llvm-cov`, `cargo-fuzz` with a bounded `libfuzzer-sys` build-time exception inside `fuzz/`, `cargo-deny`, `cargo-vet`, tools installed from hash-checked release binaries; first-party `actions/*` actions only; no third-party action or secret scanner; pending QA/S-2 and TM/SP-23; the 24-hour fuzz host stays with OQ-57 and macOS 27 T2 with OQ-97; amends ADR 0047 item 9; amended 2026-12-20, accepted with ADR 0058 (PD-102: for the Keel check job only, the pinned Keel reusable workflow, `actions/setup-python`, the image programs `git` and `gh` for that job, and the `ubuntu-latest` label); amendment of 2026-12-20, Keel v0.2.0 (accepted 2026-12-21: the Keel reusable workflow at commit `6420b50182222fd728dd08bf806211a75d10b565`); amendment of 2026-12-21, Keel pin follows /keel:upgrade (PD-107: the pin is the commit the `/keel:upgrade` pull request sets, with no amendment naming it; the allowed-actions setting admits the one pattern `quiet-node/keel/.github/workflows/pr-check.yml@*`) | ADR 0047 item 9, PD-107 |
| 0055 | Concurrency model of the Rust core: standard threads and blocking I/O, no async runtime (`core-concurrency-without-async-runtime`) | accepted 2026-12-13 (PD-101); proposed 2026-12-13; no async runtime and no runtime crate; one accept thread per socket that only accepts, counts and hands off; admission off the accept thread on threads bounded per socket, with how a thread stuck in the signature evaluation is counted decided by F1/SP-16; one thread per admitted connection within a per-listener budget from the caps of 3.2 and 4.1, never shared; the actor never writes to a socket, and each connection the core pushes to has a writer with a bounded queue and a deadline-bounded write; the Seal is never queued behind agent work or a full inbox (an owner lane served first recommended); total deadlines on the clock interface, socket timeouts only as wake-ups; one defined wake mechanism for blocked reads (`shutdown` recommended); a panic ends the process (abort, set at M1 under ADR 0044); the SQLCipher key wipe at a Seal and the bounds on non-socket waits owed to the storage work; the courier covered only for concurrency; amends ADR 0044 | ADR 0044 (open at M0) |
| 0056 | Approval statement CBOR: a hand-written encoder in the core and decoder in the app, no CBOR library (`statement-cbor-without-library`) | accepted 2026-12-13 (PD-101); proposed 2026-12-13; no CBOR crate; `kexat-statement` encodes the ADR 0011 statement in RFC 8949 4.2.1 deterministic form with 5 item kinds and decodes nothing; the Swift `AppStatement` decoder accepts only the canonical encoding; shared vectors and fuzzing; `cbor4ii` encoder-only as the fallback; the statement-level part and the item-level layer wait for OQ-64 (PD-101: Decision item 5 not confirmed); the DF-07 oracle and passkey CBOR maps are decided elsewhere; JSON not covered; amends ADR 0044; amended 2026-12-22, proposed with ADR 0060 (the socket frame of 0.1 is not CBOR) | ADR 0044 (open at M0), ADR 0011 |
| 0057 | Courier HTTP and TLS client: a hand-written HTTP/1.1 exchange over rustls, with Apple trust evaluation and its network fetches turned off (`courier-http-tls-client`) | proposed 2026-12-13; no HTTP client crate: the courier's own HTTP/1.1 writer and strict response decoder (the 4.9.3 shape) over `rustls` 0.23, TLS 1.3 and 1.2 only, ALPN `http/1.1` only, no proxy; trust by Apple's evaluation with intermediate and revocation fetching off, through a small Kexat verifier on `security-framework`; cryptography provider for maintainers to choose (`aws-lc-rs` first, `ring` second, courier only; rule 5 reading in OQ-111); the cut rule of the response scrub (a fixed tail dropped at the 1 MiB cap) in OQ-112; pending F2/S-6 (first criterion: during a job, no connection to and no name lookup of any host other than the recorded one by the courier or a system service acting for it, else OQ-110), SA/S-3 as a co-gate, SA/S-10, F2/S-2, F2/S-5 and F2/S-1; amends 0004, 0020, 0044, 0045 and 0050 | ADR 0044 (open at M0), ADR 0050 |
| 0058 | Adopt Keel for tickets, branches, commit and pull request titles, the pull request check and review rounds (`adopt-keel`) | accepted 2026-12-20 (PD-102); proposed 2026-12-20; Keel v0.1.0 pinned at commit `5d5dde27355c46c27100e84824ca8e6a03a27d4b`; `/keel:ticket` tickets, branches `<type>/<n>-<slug>`, Conventional Commits titles, one owner ticket per pull request, the required check `pr-check / check` on `pull_request_target` with a read-only token and no pull request code run, and `/keel:review` rounds; the ADR 0042 record, classification, maintainer approval, the one-concern rule, the `required` check, commit signing and the merge rule unchanged; Sonnet seats revisited at M1 entry; amends ADR 0047 and ADR 0054; amended 2026-12-20 (merges by the CTO session, PD-104: the CTO session makes the confirmations before a merge; OQ-113 and OQ-114 open); amendment of 2026-12-20, Keel v0.2.0 (accepted 2026-12-21: Keel v0.2.0 at commit `6420b50182222fd728dd08bf806211a75d10b565`, at most 4 review rounds kept, `SessionStart` hooks recorded); amended 2026-12-21 (Keel round rules, PD-105: review rounds follow Keel's own round rules at the pinned commit, with no limit of 4; the owner's word for a further round is the maintainers'); amended 2026-12-21 (Keel pin follows /keel:upgrade, PD-107: the pin is the release commit the `/keel:upgrade` pull request sets, with no amendment naming it); amended 2026-12-22 (Keel review rules, PD-114: which seats a round runs and which defects must be fixed before a round is clean are set by Keel's own review rules at the pinned commit); amended 2026-12-22 (word for a further round, PD-113: that word is the CTO session's) | PD-102, PD-104, PD-105, PD-107, PD-113, PD-114 |
| 0059 | Agent-first 0.1 scope: an agents' own password manager with no Mac app, one guard level and automatic unlock (`agent-first-v01-scope`) | accepted 2026-12-21; a 0.1 release with no Mac app, no Touch ID and no Secure Enclave, one guard level (Free), automatic unlock with the vault key held by the vault role account, agents own records in one shared space with history kept, blind courier use kept, destination fixed at save, the parser helper cut, terminal import; the root install step as the one owner discriminator (setup, restore, uninstall, backup place and write-limit values), the key file in `g<n>/`, the backup copier LaunchAgent with a high-water mark, delete that keeps payloads with `expected_version`, method and body cap in the core decoder, path and header checks in the courier writer; the Touch ID design moves to 0.2; no spike pass criterion changes; PRD OQ-115 to OQ-132 ruled; amends 0001, 0002, 0004, 0007, 0008, 0009, 0010, 0011, 0012, 0015, 0016, 0018, 0019, 0022, 0024, 0028, 0029, 0031, 0034, 0037, 0039, 0043, 0044, 0048, 0049, 0050, 0051 and 0052 by dated amendments that state the change | PRD OQ-115 to OQ-132 |
| 0060 | Wire format for release 0.1: one flat frame, the hello, and the courier job and reply (`wire-format-v01`) | proposed 2026-12-22; a 16-byte frame header and flat tagged fields on every socket, a cap for each message kind, one decoder order with typed errors, protocol version 1 only, the hello with build, client kind and label answered with build and the fields of the fixed lines, the state of the core among them, and the fields, caps and checkers of the courier job and its reply; no new dependency and no new claim; amends 0007, 0014, 0029, 0044, 0050 and 0056 by dated amendments | ADR 0044 and ADR 0050 open items; ADR 0059 items 12 and 27 |

ADR 0047 (engineering process and project harness, PD-57, PD-96, PD-97) was accepted on 2026-12-13; it sets the review process, the merge gates, the harness paths and the going-public order before M1. ADR 0058 (PD-102), accepted on 2026-12-20, adopts Keel for tickets, branches, titles, the pull request check and review rounds, and amends the review rounds of ADR 0047 and the tool table of ADR 0054.

Crash-safe storage commits (REL-01, REL-02; SA-D10, SA-D11) have no ADR of their own: they are recorded as amendments to ADR 0008 (two-phase slot rotation) and ADR 0016 (generation directories), with the migration use in ADR 0035. Core liveness (REL-07, SA-D14) was recorded as an amendment to ADR 0006, which ADR 0044 supersedes; the rule stands for the socket transport (4.1, 7.1).

Amendments dated 2026-12-07 record the design-review changes in existing ADRs: ADR 0006 (core liveness, REL-07), ADR 0007 (floor after verified migration commit, protocol range policy; REL-03, OPE-02, OPE-11), ADR 0008 (two-phase slot rotation, REL-01), ADR 0009 (status, access-group chain; IND-10, OPE-03), ADR 0010 (break-glass real-outage gate, use limit and 24-hour re-enrolment wait; review SEC-09, IND-04; all superseded for the first release by the PD-45 amendment, option 3), ADR 0011 (non-activation delay, T-020), ADR 0012 (fallback acceptance and pinned `loginwindow`; FND-01, review SEC-08), ADR 0014 (counted uses, refusal-row budget, anchored segment heads; REL-05, REL-12, REL-18), ADR 0015 (self-checks, deltas, courier bound, retention guards, hostile destination files; REL-04, REL-06, REL-11, REL-15, REL-16, review SEC-06), ADR 0016 (generation directories and the label `anchor-mac/v1`; REL-02, review SEC-05, IND-13), ADR 0020 (egress limits, header allowlist and identity-only encoding; REL-09, review SEC-07, SEC-11), ADR 0023 (Ask fill channel pinning, review SEC-01), ADR 0024 (hand-over claim wording, T-102) and ADR 0028.

Amendments dated 2026-12-07 record the rulings on the blueprint decision points (IMPLEMENTATION_PLAN 7.3): ADR 0002 (DP-3), ADR 0003 (DP-3, DP-11, DP-12), ADR 0004 (DP-1, DP-3, DP-9), ADR 0015 (DP-10, DP-1), ADR 0019 (DP-2, DP-5), ADR 0025 (superseded by ADR 0041, DP-3), ADR 0026 (DP-11), ADR 0027 (DP-3, no cask), ADR 0028 (DP-6, DP-10), ADR 0032 (DP-3), ADR 0038 (DP-6, DP-10) and ADR 0040 (DP-8). ADR 0041 is new (DP-3).

PD-46 (2026-12-08, zero budget) is recorded in ADR 0042 (new) and in dated amendments to ADR 0008, ADR 0010, ADR 0011, ADR 0015, ADR 0016, ADR 0023, ADR 0027, ADR 0033, ADR 0036 and ADR 0040: no paid external cryptography or security review, internal review instead, and no dedicated test Mac.

PD-47 (2026-12-08, no paid Apple Developer account) is recorded in ADR 0043 (new) and in dated amendments to ADR 0001, ADR 0002, ADR 0006, ADR 0007, ADR 0008, ADR 0009, ADR 0015, ADR 0025, ADR 0027, ADR 0032, ADR 0035, ADR 0036 and ADR 0041: no Developer ID, notarization or Team ID in the first release; key confinement and peer admission without a Team ID are gated by spikes F1/SP-14 and F1/SP-16 (which replaces F1/SP-15, ADR 0044).

Amendments dated 2026-12-07 record the answers accepted as PRD PD-29 to PD-43: ADR 0009 (PD-31), ADR 0010 (PD-31, now accepted), ADR 0012 (PD-35 e, still proposed), ADR 0014 (PD-36, PD-37), ADR 0015 (PD-31, PD-37), ADR 0016 (PD-37 e), ADR 0019 (PD-29 `owner_away`, PD-40), ADR 0022 (PD-39), ADR 0023 (PD-34), ADR 0024 (PD-35), ADR 0028 (PD-38), ADR 0030 (PD-35 d, now accepted), ADR 0031 (PD-30, now accepted), ADR 0034 (PD-41), ADR 0037 (PD-33), ADR 0038 (PD-36, PD-37), ADR 0039 (PD-32) and ADR 0040 (PD-34 c). ADR 0026 stayed pending (PRD OQ-36) until PD-48 closed OQ-36 as moot and ADR 0046 superseded it.

PD-48 to PD-56 (2026-12-09) are recorded in ADR 0044 (PD-50), ADR 0045 (PD-51) and ADR 0046 (PD-48), all new, and in dated amendments to ADR 0015 (PD-53), ADR 0032 (PD-55) and ADR 0036 (PD-54); the ADR 0020 amendment on the TLS and HTTP stack of the Rust core is Proposed. Where an earlier ADR names XPC, CryptoKit, Swift-only code or the browser extension, ADR 0044, ADR 0045 and ADR 0046 govern.

PD-59 to PD-62 and PD-69 (2026-12-11) are recorded in ADR 0050 (PD-59, PD-60, PD-61, and PD-69 on the courier runtime) and ADR 0051 (PD-62, and PD-68 on the starting level of agent-created records), both proposed on 2026-12-11 and accepted on 2026-12-12 (PD-93), and in dated amendments to ADR 0004, ADR 0020 and ADR 0044. This document is read through them and has been rewritten to match: the core runs every check and opens no outbound connection, and the courier sends every agent web request (3.1, 3.14, 4.3.1, 4.9, 6.4); the record structure has its one home in ADR 0051 (5.1).

PD-63 to PD-68 and PD-70 (2026-12-11) are recorded in ADR 0052 (PD-63, PD-65 to PD-67; website login fill, signup and passkeys in the first release through a Chrome extension and a native messaging host, built last, theft-possible), ADR 0051 (PD-68) and ADR 0048 (PD-64, the Seal), all proposed on 2026-12-11 and accepted on 2026-12-12 (PD-93; ADR 0048 as amended, with `end_grants_and_sessions` still proposed), and in dated amendments to ADR 0002, ADR 0007, ADR 0011, ADR 0018, ADR 0019, ADR 0023, ADR 0026, ADR 0028, ADR 0030, ADR 0034, ADR 0036, ADR 0037, ADR 0039, ADR 0040, ADR 0043, ADR 0044, ADR 0045 and ADR 0046; PD-70 (later items, on demand) is recorded in the Consequences and Revisit conditions of ADR 0050, ADR 0051 and ADR 0052; ADR 0053 records the design-only reasoning for databases and other connection types under PD-60. Sections 3.6, 3.7, 4.8, 6.7, 6.9, 6.10, 6.21 and 6.22 are written to match; the host, its socket, its peer checks and channel pinning are re-decided under ADR 0043 and ADR 0044 (ADR 0052 (h) to (j)).

PD-71 to PD-85 (2026-12-11, the third round: the maintainers' decisions PD-71 to PD-76 and the technical lead's rulings PD-77 to PD-85, which maintainers may revisit) are recorded in amendments to ADR 0048 (PD-82: the reply withheld and the Seal never delayed), ADR 0041 and ADR 0050 (PD-71: the update check in the courier; PD-85: courier fairness and launch), ADR 0051 (PD-72, PD-73, PD-74, PD-79 to PD-81, PD-83), ADR 0052 (PD-73 to PD-75, PD-77 to PD-80, PD-84) and ADR 0053 (PD-76), and in the bodies of ADRs 0050 to 0053. They close OQ-49 (PD-64), OQ-67 (PD-71), OQ-70, OQ-75 to OQ-83, OQ-48 and OQ-51 (PD-84) and parts of OQ-60, OQ-62, OQ-65 and OQ-74; what remains is open in PRD section 21 as OQ-60 (policy and value changes while a request waits, and logout), OQ-65 (a guard raise and `end_grants_and_sessions` during a staged operation, the form of the seal state, whether a restore clears it), OQ-84 (a vault-generated value on an existing record and `confirm_change`), OQ-85 (base-domain opt-in and submit after fill) OQ-86 (a second record an agent creates for a place already covered), OQ-87 (re-fill of a pending signup value), OQ-89 (username probing through the signup refusal), OQ-90 (signup on a change-password form) and OQ-94 (the account of the courier's resident starter); OQ-88, OQ-91, OQ-92 and OQ-93, opened in the same round, are closed by PD-88 to PD-91 (next paragraph). ADR 0053 changes no section of this document beyond the pointers in 6.11 and 12.

PD-87 to PD-93 (2026-12-12: the maintainers' decisions PD-87 to PD-89, PD-91 and PD-93 and the technical lead's rulings PD-90 and PD-92, which maintainers may revisit) are recorded in amendments of 2026-12-12 to ADR 0048, ADR 0050 (PD-88: with the PD-68 setting on, the host an agent recorded for a record it created, frozen at creation, is the destination, a labelled exception to courier rule (1) of PD-59; PD-92: the resident-starter fallback stays held back), ADR 0051 (PD-87, PD-88, PD-89), ADR 0052 (PD-89: passkey creation with the setting on needs no Touch ID and starts at Free; PD-90: a Free passkey sets the user-presence flag, and the user-verified flag is set only when Touch ID happened; PD-91: every Ask passkey signature needs Touch ID and no grant serves one); PD-93 also sets the Status of ADR 0053 to accepted as design only. PD-87 states the principle: what an agent made is the agent's; for anything the owner made, or that needs the owner, the owner sets the guard level; records the owner made keep their level, Never stays invisible (PD-10), the Seal and the log are the owner's, an agent can never turn on the starting-level setting, which stays an owner action with Touch ID on the owner socket only (a window-driving agent can stage it for the owner's touch, THREAT_MODEL T-011) and never lowers a guard level, and there is no global "skip all approvals" switch. PD-93 accepts ADRs 0048 (as amended), 0050, 0051, 0052 and 0053 with their pending spike conditions, and ADR 0052 supersedes ADR 0046 in part. They close OQ-88 (PD-91), OQ-91 (PD-88), OQ-92 (PD-90) and OQ-93 (PD-89); OQ-94 stays open with the PD-92 ruling, and OQ-95 (owner passkey registrations through the bridge with the setting on) and OQ-96 (the SA/S-11 item (12) user-presence criterion beside PD-90) are opened. Sections 1.3 (SA-D18), 3.14, 4.4, 4.5, 4.8, 5.1, 6.4, 6.10, 6.12, 6.20, 6.22, 8, 11, 14 and Appendix C are written to match.

PD-94 and PD-95 (2026-12-13: the maintainers' decision PD-94 and the technical lead's ruling PD-95, which maintainers may revisit) are recorded in amendments of 2026-12-13 to ADR 0051 (PD-94) and ADR 0052 (PD-94, PD-95). PD-94 accepts as a stated limit that, with the starting-level setting on, a passkey the owner registers through the bridge also starts at Free with no Touch ID; the owner can raise the level of any record at any time, and the owner window and the documentation warn of it when the setting is turned on. PD-95 confirms that the SA/S-11 item (12) criterion of zero user-presence flags set without Touch ID applies to Ask passkeys, that the flag on a Free passkey is expected and how sites treat it is an observation, and that user verification asserted without Touch ID is a hard fail for every passkey. They close OQ-95 (PD-94) and OQ-96 (PD-95). Sections 4.8, 6.20, 6.22, 14 and Appendix C are written to match.

PD-98 and PD-99 (2026-12-13, the maintainers' decisions) are recorded in amendments of 2026-12-13 to ADR 0042 (PD-98, PD-99), ADR 0036 (PD-99) and ADR 0027 (PD-98). No backup is required before a spike; a spike row that needs root or other state outside the test account's home runs only in a disposable local macOS guest, only rows that need Touch ID or the Secure Enclave and no root run in the test account, which is a Standard account, and a row that needs both waits for a ruling (PRD OQ-106). Spikes use the spike identity with the prefix `invalid.kexat.spike`. The product and test identities of 3.13 are unchanged. They close OQ-101 and OQ-102 and part of OQ-98 to OQ-100.

---

## Appendix A. Red-team items and where they are resolved

The `F1` to `F5` `RT-n` ids cited across the documents name items in the decision panel records, which are no longer in the tree: they are kept in git history at commit `928a9b3^`, under `docs/architecture/decisions/` (one file per panel, F1 to F5). The table below maps each id to the section that resolves it; the accepted content is in the ADRs of section 14.

`SEC` refers to [../security/SECURITY_ARCHITECTURE.md](../security/SECURITY_ARCHITECTURE.md).

| Fork | Item and resolution |
|---|---|
| F1 | RT-1: 6.3 step 9 (access-group versioning), SEC 3 and 11 (conditional ratings), SA/S-6 (unlock-key rotation per unlock). RT-2: 5.2 (`biometryCurrentSet`). RT-3: 6.16, 5.2 (device code, removed for the first release by PD-45; the residual stands). RT-4: 5.1 trust anchors, 6.3 step 5, 7.1. RT-5: SEC 8 (no development certificates on vault Macs), SEC 12 (F1/SP-1 case added). RT-6: SEC 8, SEC 11. RT-7: 6.5 step 4. RT-8: SEC 5.7 (review gate). RT-9: SEC 11 wording. RT-10: 3.3, 8. RT-11: 3.3, 6.5 step 5. RT-12: SEC 12 (F1/SP-4 and SP-9 cases). |
| F2 | RT-1: 3.2. RT-2: 4.3, 4.3.1, 8, SEC 7. RT-3: 4.9.2, 4.9.3 (in the courier, ADR 0050). RT-4: 4.9.1, 4.3. RT-5: 3.2, 3.14, SA/S-2, SA/S-10. RT-6: 4.7, 6.2 step 10. RT-7: 3.2 caps, 3.8. RT-8: 4.3 `import`. RT-9: 3.10, 4.11, SEC 12. RT-10: SEC 12 (fuzz where). RT-11: 10, SEC 6. RT-12: SEC 8. RT-13: 5.2, Appendix B. |
| F3 | RT-1: 3.1, 6.18. RT-2: 4.1. RT-3: 3.2. RT-4: 3.11, 6.17. RT-5: 3.11. RT-6: 3.8, 4.1. RT-7: 3.11, 6.1. RT-8: 3.3. RT-9: 3.11. RT-10: 3.3, 3.8, 6.2 step 5, SEC 12 (`SecCodeCreateWithXPCMessage` on macOS 15). |
| F4 | RT-1: 4.9.2. RT-2: 4.8.1, 4.8.3, 3.6 (re-decided in ADR 0052; PD-75, PD-78). RT-3: 4.5, 4.8.1. RT-4: 4.8.3. RT-5: 4.6, 6.11. RT-6: 4.5, 6.7. RT-7: 4.5, 7.2. RT-8: 4.8.2 (exact host only until OQ-85). RT-9: 3.7, SEC 8. RT-10: 3.9, 4.1. RT-11: 6.12, 7.2. RT-12: 3.2. RT-13: 5.1 Session. RT-14: 4.5, 4.6. RT-15: 4.9.1 (no connection reuse, PD-69). RT-16: 4.3, 4.9.1. RT-17: 4.5. RT-18: 4.8.2. RT-19: 4.9.4, 7.3, 4.7. |
| F5 | RT-1: 5.4, 5.5, 9.3. RT-2: 5.2, 6.15. RT-3: 5.6. RT-4: 5.5, 5.4 padding. RT-5: 5.4, 5.6. RT-6: 5.4, 6.15. RT-7: 5.4, 5.5. RT-8: 5.2. RT-9: 3.10, 4.11. RT-10: 6.2 step 8. RT-11: 5.3. RT-12: 5.3, SEC 11. RT-13: 5.6. RT-14: 5.4. RT-15: 5.4. RT-16: 5.1, 5.4. |

## Appendix B. Cross-fork inconsistencies resolved

| Topic | Conflict | Resolution |
|---|---|---|
| Version rule | F3: exact build; F1 and F4: floor | One rule on all listeners: code identity plus peer floor plus protocol range (4.1, SA-D5). Separate core floor for the database. |
| Gateway transport | F4: Unix socket and loopback TCP; F3: Unix socket only | Unix socket only, day two; no TCP listener (3.9, 4.10). |
| Parser helper | F3 deferred it; F2 made it mandatory under `_vault` | Mandatory, under its own role account, launchd socket-activated (3.2). |
| Sockets | F2: owner-side SSH bridge; F3 and F4: core-served; path names differ | Core-served, no bridge; `run/ssh/agent.sock`, `run/gateway.sock`; node ACL for the owner (3.8). Threat model components E-09 (SSH bridge) and E-12 (backup helper) are superseded. |
| Mach service names | F3 `<id>.agent`; F4 `request` | `<id>.owner`, `<id>.agent`, `<id>.fill` at first; superseded by ADR 0044: core sockets `run/owner.sock` and `run/agent.sock`, no Mach services (4.1). |
| Backup courier and parsing | F2: helper parses the age header and the core decrypts in Swift; F3 and F5: app couriers opaque bytes, reference age binary | App couriers ciphertext by descriptor; the reference age binary encrypts and decrypts as a core child; the core checks the header after encryption and the HMAC after decryption; the helper parses only file names (3.10, 4.11, 5.4). ADR 0045 then replaced the child with the `age` crate in the core, the reference binary becoming a test cross-check. |
| age implementation | F2 S-7: age in Swift; F5: Go reference binary | First the Go reference binary as a core child (F5 ruling); now the Rust `age` crate in the core, cross-checked in tests against the pinned Go reference binary (ADR 0045). |
| Bitwarden import location | F5: decrypt in core memory; F2 ruling: helper | Whole import job in the helper; the core re-checks and assigns levels (4.3). |
| RSA SSH keys | F4 accepted imported RSA for signing; F2 ruling: owner-only | Owner-only; Ed25519 replacement offered (4.7). |
| Touch ID flags | F1: `biometryAny`; F2 L-6 and ruling: `biometryCurrentSet` | `biometryCurrentSet` (5.2). |
| Break-glass | F1: recovery key; ruling: device-local code | None in the first release (PD-45, 6.16). |
| Slot R | F1 keeps it; F5 ruling says re-issue reseals it | No local slot R (SA-D4). |
| Logout signal | F3: audit session; F3 RT-1: closed to non-root | Owner `loginwindow` presence (SA-D1). |
| F2 1.1 text "app holds the unwrapped vault key" | Contradicts C2 | Under C2 the VMK never exists in the owner session (6.3). |
| `change_typed` grant | F4: grant first, value later; F1: statement binds the value digest | The value travels with the request (6.6). |
| Owner uid enrolment | F3: first connection; F3 RT-10 | Bound at Touch ID enrolment (6.2 step 5). |

## Appendix C. New spikes introduced here

All are describe-only; their schedule and the criteria in force are kept in IMPLEMENTATION_PLAN section 2.

| ID | Spike | Pass criteria |
|---|---|---|
| SA/S-1 | Logout predicate | On macOS 15, 26 and 27: a non-root daemon reads another user's `loginwindow` executable path; logout locks within 5 seconds; fast user switching, screen lock, app kill and `launchctl bootout` of the app do not; an owner process running a copy or the real `loginwindow` binary, including one created with `POSIX_SPAWN_START_SUSPENDED`, cannot keep the pinned-process predicate true after logout (review SEC-08); the pid and start time of another user's process are readable without root. If any fails, take the 3.1 fallback. |
| SA/S-2 | Helper launch and isolation (extends F2/S-3) | `inetdCompatibility` with `Wait` false starts one process per connection under the helper account on all three macOS versions; the `Wait` true accept-and-spawn fallback works; only the core account can connect; `getpeereid` checks hold both ways; after sandbox entry the helper cannot open files, create sockets, reach the network (if the sandbox cannot deny network, the DP-9 packet-filter rule for the helper uid is installed and shown to block it), look up Mach services, signal the core or spawn; the Rust helper's parsers and the crates of its jobs work inside the sandbox; spawn to first answer under 20 ms at p95; sustained 20 spawns a second for 60 seconds and a 100-connection burst work in both launch shapes without launchd throttling (REL-10). |
| SA/S-3 | Fallback egress engine (only if F2/S-6 fails), re-scoped to the courier (ADR 0050) | In the courier, not the core: dial-time address pinning with hostname validation; chunked and length-delimited bodies decoded outside the process that holds the VMK (by the courier, or by an `http_resp` helper job if that shape survives); smuggling corpus refused; the overhead is measured and the 9.1 row restated from it. IMPLEMENTATION_PLAN section 2 holds the re-scoped criteria. |
| SA/S-4 | Slot L derivation | Removed from the first release (PD-45): slot L does not exist, so there is nothing to test and nothing for the internal cryptography review. Returns with a new ADR if break-glass is added later. |
| SA/S-5 | App outside `/Applications` | From the root-owned install root: the LaunchAgent starts the app; the Secure Enclave keys work under the confinement that spike F1/SP-14 establishes (PD-47); iCloud Drive and Dropbox folders are writable through the app (TCC prompts recorded); notifications and the menu bar item work; the app shows an update notice pushed by the core (the Sparkle check is dropped by DP-3). |
| SA/S-6 | Unlock-key rotation per unlock (F1 RT-1 c) | Whether one evaluated `LAContext` authorises both the decrypt of `outer` and an approval-key signature over a fresh unlock public key with one touch. If yes, rotate the unlock key at every unlock. |
| SA/S-7 | Crash-safe commits (REL-01, REL-02, REL-03) | Fault injection kills the core at every step of setup, restore, recovery-key re-issue, migration and the three phases of per-unlock slot rotation, and hard-stops the macOS virtual machine at the slot rename (a real power cut on a Mac needs a switchable outlet and a spare Mac and is deferred to the roadmap or a later tester); after each, the vault opens with exactly the old or exactly the new key set, no WAL is shared across generations, and a crash-looping migration reaches `degraded` without a fourth Touch ID request. Writes attempted between the export and the `CURRENT` rename of a re-issue or rotation (5.3.1 step 7, ADR 0016 amendment of 2026-12-11, Proposed): no write acknowledged before the commit is missing after it, a guard-level raise made in the window is in force after a crash at any step, a seal, a logout lock or `end_grants_and_sessions` in the window cancels the operation and then applies (the Seal never delayed, PD-82), and an operation left past the hold deadline is cancelled with the hold released. |
| SA/S-8 | Install, uninstall and reinstall (OPE-01, OPE-06) | On a T2 virtual machine: install, setup, uninstall in each mode, install again; postinstall killed after each step and re-run converges; every row of the role-account marker table behaves as stated, an upgrade from a release with fewer roles and a stop between two accounts included (Proposed, ADR 0036 amendment of 2026-12-22); after remove everything no process, plist, account, keychain key or data remains. |
| SA/S-9 | Access-group skip release (OPE-03) | An app carrying entitlements for k1 to k3 finds keys in k1, rotates to k3 with one Touch ID, and deletes k1 keys only after `keys_durable`; an app whose window no longer includes the owner's group routes to a restore from backup with a clear message. Whether a provisioning profile can list every group in the window is part of the test. Void for the first release while there is no Team ID access group (PD-47): its replacement follows F1/SP-14 (ADR 0009 amendment). |
| SA/S-10 | Courier isolation, launch, fairness and the core without network (Gate, ADR 0050) | On a spike identity, with one fresh courier process per request: the courier reads no vault file and opens no file beyond its own and, once before sandbox entry, `.accounts` and the folders on its path (Proposed, ADR 0036 amendment of 2026-12-22); no core socket accepts a connection from it; no job is accepted from a non-core peer and the core sends no byte to a squatted socket; a connection to a host other than the job's host is refused, with the refusing layer recorded; a recorded host whose answer is private, or turns private between check and dial, gets no connection to an unchecked or private address; the core makes zero outbound connections, the update check included, which goes through the courier as a job with no secret (PD-71); after a seal mid-job no further job is handed out, the in-flight job ends by its deadline and its reply is withheld (PD-82); the courier wipes its value and exits when its job connection ends, including after a core crash, and the value is not found in its memory or process list afterwards (PD-82); a courier that ignores its closed connection is recorded with what ends it and when. It outputs, for maintainers to accept: the courier start latency and the added request latency at p50 and p95, whether launchd delays short-lived per-connection jobs, the sandbox allowances for name resolution and system trust, the courier cap value, the per-session share and the waiting limit (PRD FR-53, AC-68), and the waits and busy replies of other sessions in a starvation case where one session holds its whole share (PD-85). Launch: the helper pattern of 3.2 first; the resident starter of PD-85 is the only named fallback and stays held back by ruling (PD-92): no starter shape is chosen and it is not used; if SA/S-10 shows per-request launch is too slow, the work stops and is raised to maintainers through PRD section 21 (PRD OQ-94 stays open; the `Wait` true shape is not an option). No fallback is pre-approved for an isolation failure. IMPLEMENTATION_PLAN section 2 holds the criteria in force. |
| SA/S-11 | Website login, bridge and passkey facts (Gate, ADR 0052) | Hard criterion: no value, in any form 4.9.4 lists, in Kexat's replies to the agent, its log entries or its errors. Recorded, not assumed, per Chrome build, macOS version and channel: what a controller of the agent browser can read after a fill (page scripts, a second extension, the DevTools protocol, screen capture, keyboard and accessibility observation, profile files) and in how many attempts; whether an owner process that starts the genuine host by hand, or writes its own user-level manifest, obtains a fill; whether another extension can claim Kexat's extension id; the "Load unpacked" path in branded Chrome, persistence across restarts and Chrome's warnings; which manifest Chrome prefers when a user-level one exists beside the root-owned system-wide one (PD-78 (a)); whether the bridge's parent-process check can be read and checked reliably (PD-78 (b)); the WebAuthn user presence and user verification flag semantics, so that user verification is asserted only when Touch ID happened (PD-79 (a)), and, as a thing to observe under item (12), its user-presence criterion applied to passkeys that are not Free, following from PD-90 and confirmed by PD-95, how relying parties treat a Free passkey signature with user presence set and user verification not set (PD-90). Admission and input criteria: no connection admitted on the fill socket from a process that is not the genuine host binary; every hostile host frame refused with a typed error, no core crash, and no fill delivered without its single-use agent request id; the frames join the hostile-input corpus. IMPLEMENTATION_PLAN section 2 holds the criteria in force. |
| F1/SP-15 | Peer admission and hardened runtime without a Team ID (XPC) | Replaced by F1/SP-16 (ADR 0044). The id is not reused. |
| F1/SP-16 | Socket peer admission by audit token; gate for the app-core channel (ADR 0044) | On macOS 15, 26 and 27: the core reads the peer's audit token from each accepted connection on `run/owner.sock` and `run/agent.sock` (for example with `LOCAL_PEERTOKEN`) and validates the peer's code signature against the pinned code identity without a Team ID; it admits only the genuine Kexat app (and the helper where it connects) and the genuine `kexat` binary; it refuses another process of the same user, a re-signed or modified copy of a genuine binary, a connection whose process id was reused by another program, a descriptor passed or inherited from a genuine peer, and a connection opened by another process and then used by a genuine binary (R1 F-14); on the owner socket a message written by a non-genuine process on an admitted connection is refused, and the cost of the re-validation (4.1) is measured; a retained N-1 peer whose hash is in the pinned set is admitted after an update, and a build removed from the set, a copied build-N-2 binary and an N-1 app on the owner socket are refused (ADR 0007 amendment of 2026-12-11, Proposed); the pre-admission caps and deadline hold without blocking a genuine peer, also under a flood of 16 slow-signature or silent connectors, and the cost of one admission check is measured; the audit session id the core reads when a Remote Login process gets a console-session process to connect for it is recorded (ADR 0030 amendment of 2026-12-11). If it fails, the app-core channel work stops, a new ADR is written (ADR 0044) and the question goes to PRD section 21; there is no silent fallback. |

For the 0.1 release, SA/S-16 to SA/S-31 are further rows of the spike list (ADR 0059, amendments of 2026-12-22 and 2026-12-23, Proposed, pending PRD OQ-146; SA/S-31 pending PRD OQ-163): for 0.1, SA/S-24 takes the place of SA/S-7, which then gates 0.2 only.

F1/SP-14 (key confinement without a Team ID) and F1/SP-16 (socket peer admission, replacing F1/SP-15) are gate spikes of ADR 0043 and ADR 0044, scheduled in IMPLEMENTATION_PLAN section 2. They keep their F1 prefix and are not SA spikes. If either fails, dependent work stops and the question goes to PRD section 21 (paying for an Apple Developer account, or a stated weaker guard); a failed F1/SP-16 also needs a new ADR for the app-core channel (ADR 0044); there is no silent fallback.

## Appendix D. Design review findings and where they are closed

This appendix records where each design review finding is closed. Open concerns are tracked in [RISK_REGISTER.md](RISK_REGISTER.md). Status: **closed** means the design in this document now meets the finding; **closed here, other document** means the system-design part is closed here and the remaining text belongs to another document; **not closed** gives the reason. Security review findings are written "review SEC-nn" (conventions).

### D.1 Findings with accepted rulings

| Finding | Status | Where |
|---|---|---|
| review SEC-01 (Ask fill channel pinning) | back in the first release with ADR 0052, re-decided there (recommended pin; the parent-process check of PD-78 (b) as an added guard with no claim); closed here, other document (claim wording in SECURITY_ARCHITECTURE 11, PD-75) | SA-D18, 4.8.1, 6.5 step 6, 7.2 |
| review SEC-02 (owner edits need Touch ID bound to the change digest) | closed here, other document (SECURITY_ARCHITECTURE 4.4 kind list, TM 12.1 row); `owner_set_value` decided as PD-33 | SA-D16, 6.20, 3.3 hardening |
| review SEC-03 (quiet setup ordering, logged override) | closed here, other document (T-067 re-rating in TM); ordering decided as PD-32 | 6.2 steps 3, 4, 10 and 11 |
| review SEC-09 (break-glass only in a real outage, at most 3 uses) | out of first release (PD-45: no break-glass) | 6.16 |
| IND-02 (owner add, edit, delete as tombstone, restore version) | closed here, other document (SECURITY_ARCHITECTURE 4.4; PRD A-02, A-03 confirmation) | 6.20, 5.1, section 13 rows FR-30, HA-05, EC-05, EC-12, AC-01, AC-24, AC-25 |
| IND-04 (24-hour re-enrolment wait, banner, log) | out of first release (PD-45: no wait; new keys only from a restore) | 6.16 |
| REL-01 (two-phase slot rotation, pending epoch) | closed | SA-D10, 5.3.2, 6.3 steps 5, 6 and 9, 8 |
| REL-02 (generation directories, atomic `CURRENT`) | closed (closed segments stay inside the generation because they are keyed to K_db; reason in 5.3) | SA-D11, 5.3, 5.3.1, 7.1, 8, 11 |
| REL-03 and OPE-02 (forward-only staged migration, snapshot first, floor after verified promotion, 12-month window) | closed | SA-D12, 5.7, 4.1 floors, 6.3 step 7, 6.17 step 3, 8 |
| REL-04 (pre-encryption check, pipeline self-test, optional owner drill) | closed | 5.4 self-checks, 6.13 step 2, 8 |
| REL-05 (use-rate token buckets, success aggregation) | closed; aggregation decided as PD-36 (FR-31) | 4.4, 5.5 |
| REL-06 (hourly log-delta files, snapshot on item, place or setting change) | closed, then the hourly log-delta files removed by PD-53 (ADR 0015 amendment); worst case accepted as a stated limit (PD-37 d) | 5.4, 9.3 |
| REL-07 (per-call deadlines, `vault_unavailable`, "not responding", no self-kill, owner-started restart) | closed | SA-D14, 3.1, 3.3, 3.5, 4.1, 4.12, 7.1, 8 |
| OPE-01 (uninstall flow, two modes, Touch ID for remove everything) | closed here, other document (PRD acceptance criterion AC-60, decided as PD-41) | SA-D15, 6.19, 3.11, 11 |
| OPE-03 (entitlements for every group in the window, chain rotation) | closed | 6.3 step 9, 5.7 item 8, 8 |
| OPE-04 (DeviceKeys seam, test identity, three tiers; architecture side) | closed here, other document (testing strategy owns the per-criterion split) | SA-D17, 3.3, 3.13 |
| OPE-07 (opt-in local diagnostics export, no telemetry) | closed here, other document (PRD requirement FR-51, decided as PD-41) | 10, 4.2 `status_request` |
| T-020 (non-activation delay, queue count) | closed here, other document (TM status) | 3.3, 4.2 `show`, 7.3 |
| T-021 (guided sorting first, daily counts per program) | closed here, other document (TM status) | 6.2 step 13, 10 |
| T-090 (setup checks for sudo Touch ID, automatic login, broad grants) | closed here; detection feasibility UNVERIFIED (TM SP-25) | 6.2 step 3 |
| FND-09 (superseded F4 parts marked) | closed; the merged contracts of 4.5, 4.6 and 4.12 supersede F4 6.4.2, 6.9 and 6.10 | 4.5, 4.6, 4.12 |

### D.2 Medium and low findings fixed here because they were cheap and clearly right

| Finding | Where |
|---|---|
| REL-08 (group commit of release entries, writer queue, export ends its read transaction before age) | 4.4 step 8, 5.5, 6.13 step 2, 7.1, 9.1 |
| REL-09 (egress concurrency, body cap, total and idle deadlines, connection reuse) | 4.5, 4.9.1, 9.2; connection reuse removed by PD-69 (one fresh courier per request), and the courier cap added (3.14) |
| REL-10 (reserved helper quota, SSH helper idle release, connection caps, descriptor limit, spawn-rate test) | 3.2, SA/S-2 |
| REL-11 (backup courier queue bound) | 5.4, 6.13 step 1, 8 |
| REL-12 (vault-wide refusal-row budget; the same FR-31 reading, decided as PD-36) | 5.5 |
| REL-13 (low-water marks, reserve file, bounded unlocked refusal buffer) | 5.3, 5.5, 8 |
| REL-14 part a (drop never-shown requests when their session ends) | 7.2 |
| REL-15 (name-only unlock gate with a 3-second bound, background hashing of materialised files) | 5.6, 6.3 step 8 |
| REL-16 (retention ordered by log count, deletion guards) | 5.4 |
| REL-18 (500-byte entries, anchored segment heads, segments kept for life) | 5.1, 5.4, 5.5, 9.3 |
| review SEC-04 and IND-01, SA part (6.11 step 5 wording) | 6.11 step 5 |
| review SEC-05 (anchor MAC under K_anchor) | 5.1, 5.2 |
| review SEC-06 (hostile files in destinations) | 5.4 backup courier, 5.6 |
| review SEC-07 (injected header allowlist and prefix rule) | 4.5, 4.9.1, 6.20 |
| review SEC-08 (pinned `loginwindow`) | 3.1, 6.3 step 5, SA/S-1 |
| review SEC-10 (any policy or value change ends grants) | 4.4 step 7, 7.2, 6.20 |
| review SEC-11 (identity-only encoding on the primary engine) | 4.9.2, 4.12 (now in the courier, ADR 0050) |
| Helper uid checked before any byte is sent (security review, areas that hold up) | 3.2 |
| OPE-06 (preinstall, idempotent postinstall, marker table, no console user) | 3.11, 6.1 step 4, SA/S-8 |
| OPE-08 (extension protocol range, pinned extension ID; ADR 0052, extension id for an unpacked extension UNVERIFIED until SA/S-11) | 4.8.1 |
| OPE-11 (current and previous protocol version per listener, mixed-version matrix) | 4.1 |
| OPE-12, SA part (pure-logic crates buildable without an Apple team) | 3.13 item 5 |
| OPE-13, SA part (ADRs 0032 and 0033 listed; ADRs for uninstall, migration, test seam) | 14 |
| IND-05 items 1 to 4 (counts, delay, setup summary, sudo check) | 6.2 steps 3 and 12, 3.3, 10 |
| IND-09 (setup finished after the agent's connection test; the unpacked extension loaded by hand for owners who use website login, ADR 0052) | 6.2 steps 11 and 12 |
| IND-10, SA part (ADR 0009 status) | 14 |
| IND-11 (alerts wording) | 8 |
| IND-13, SA part (vault id in every derivation from MK) | 5.1 |
| IND-14 (`vault_locked` no longer mentions break-glass) | 4.12 |
| IND-16 (ADRs 0032 and 0033 in section 14) | 14 |

### D.3 Findings not closed here, with reasons

| Finding | Reason |
|---|---|
| REL-14 part b (immediate non-counted refusal while the screen is locked) | Closed by PD-29 (2026-12-07, formerly OQ-29): `owner_away` in 4.4 step 7, 4.12, 7.2 and 7.3, ADR 0019 amendment. It amends EC-06 and AC-09 in the PRD. |
| REL-17 (local verified database copy) | Closed by DP-4 (IMPLEMENTATION_PLAN 7.3): no extra local verified copy; generation directories plus backups suffice. |
| REL-19 (logout poll interval) | Waits for the SA/S-1 result; the 5-second pass criterion stays the arbiter. |
| IND-06 (where agent bytes are parsed) | Closed by DP-1 (ADR 0004): scope restated in 3.2; `restore` and `manifest` helper jobs added (4.3). Reopened for the Rust core (ADR 0004 amendment of 2026-12-09); the code-signature evaluation of peer admission (4.1) joined the open scope on 2026-12-11. |
| IND-07 (owner actions pre-empting agent popups) | Closed by DP-2 (ADR 0019): no owner withdraw; an owner action pre-empts the queue and an on-screen agent popup is re-queued, not ended (7.2, 7.3). |
| IND-08 (replace Sparkle with the signed manifest) | Closed by DP-3 (ADR 0041): Sparkle dropped; signed manifest fetched by the courier for the core as a job with no secret and verified by the core (PD-71; SA-D8 superseded, 3.11, 6.23, ADR 0041). |
| IND-15 (Remote Login rule) | Decided as PD-35 d (ADR 0030). |
| IND-01, IND-03, IND-12, IND-13 and review SEC-04, non-SA parts | SECURITY_ARCHITECTURE 11 and 2, PRD section 21, ADR 0010 and ADR 0024 text belong to their owners. |
| OPE-05 (reproducible build mapping) | Release pipeline specification (SECURITY_ARCHITECTURE 8, ADR 0027, blueprint). |
| OPE-09 (release runbook, key and account single points of failure) | Blueprint and risk register. |
| OPE-10 (platform canary suite, runtime self-tests of OS assumptions) | Testing strategy; runtime self-tests need a list of assumptions per spike result. |
| OPE-13, PRD part (AC-27 wording, AC-38 allowlist) | PRD change set. |
