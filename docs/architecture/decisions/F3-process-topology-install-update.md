# F3: Process topology, install, role account and update channel

**Decision owner:** Principal Software Architect. **Date:** 2026-12-06. **Status:** proposed, design phase only. Nothing here has been built or run. Every claim that rests on a real-Mac test is listed as a spike in section 8.

**Inputs:** PRD section 0 (PD-01 to PD-28) and DISCOVERY.md (D-01 to D-18) as founder decisions; CTO worklog C-1 to C-6 and E-1 to E-4 (E-1 taken as the working assumption); research files R1 to R6, where section 8 of each file overrides earlier text.

**Placeholders:** `<Vault>` is the product name (OQ-13 open). `<TEAMID>` is the Apple Developer Team ID. `<id>` is a reverse-DNS prefix such as `<TEAMID>.vault`.

## 0. Decision in one page

1. **One release train, one signed and notarized `.pkg`, everything root-owned.** The package installs the core daemon, the agent-facing binary (MCP shim and CLI, one binary), the native messaging host and the owner app. All of them carry the same build number and are replaced together.
2. **Core daemon:** a legacy LaunchDaemon plist in `/Library/LaunchDaemons`, `UserName` and `GroupName` set to the role account `_vault`. Binary at `/Library/Application Support/<Vault>/bin/`, never inside `/Applications`.
3. **Role account:** created by the package's postinstall script running as root. It is idempotent on reinstall and picks a free UID in 450 to 499. No `SMAppService`.
4. **Owner app:** runs as the owner in the login session. It is started by a root-owned global LaunchAgent with `KeepAlive`. It holds the Touch ID keys (R2), shows every popup, and is the only courier for files in the owner's home: backups, restore reads and the Bitwarden export.
5. **Transport:** XPC for every signed vault client. The core vends three Mach services (owner, agent, fill), each with one code-signing requirement. Clients connect with `.privileged` and pin the core's identity. The core also requires `euid` to equal the enrolled owner uid. Unix sockets exist only where a protocol forces them: the ssh-agent socket, and the HTTP gateway if one ships. Both are served by the core from a directory it owns, and the only identity checked on them is the peer uid (`getpeereid`).
6. **Update channel:** Sparkle 2.10.1 or later (2.11 once stable) in the owner app, used **only for informational updates** from a signed feed. Sparkle never installs anything, so its privileged installer never runs. Every update is a new `.pkg` that the owner downloads in a browser and installs with the macOS Installer: one admin authentication, then one Touch ID unlock (PD-04).
7. **Version floor:** every peer must carry exactly the core's build number, checked from its code signature and never from what it says about itself. The core also keeps a monotonic floor in its own files and refuses to unlock when its own build is lower than the floor.
8. **Platform:** macOS 15 or later, Apple silicon only (E-1 accepted). Builds are arm64 only.
9. **Logout lock (PD-04):** the core drops the master key when the owner's login session ends. It never locks merely because the app's connection dropped, since an agent can kill the app. The logout signal is unproven (spike S14).
10. **Rejected:** `SMAppService` in-bundle daemon; Sparkle installing the `.pkg` itself; a split train where Sparkle updates an owner-writable app; a root auto-updater; a loopback TCP gateway on day one; per-session SSH sockets on day one; a user-side socket bridge; root-owned system native messaging manifests.

## 1. Problem and requirements

The vault core must run where an agent running as the owner cannot read, change or delete its files (PD-26, DEP-11, SEC-01, AC-56). Touch ID and the Secure Enclave keys exist only in the owner's login session (R1 section 8.2 A1, R2 section 2.2, R6 F-03). The backup folders exist only in the owner's home (PD-18, R5 section 5 risk 1). So the product is split across two macOS accounts. Every component has to be placed on one side of that line, launched by something, connected by a channel with a known identity check, and updated without opening a privilege escalation.

| Requirement | Source | What it forces on the topology |
|---|---|---|
| Core under its own system account; agents cannot read, change or delete vault files | PD-26, DEP-11, AC-56, SEC-01 | LaunchDaemon with `UserName`, because `UserName` works only in the system domain (R1 F-01). Root-owned binary and plist. |
| One administrator approval at install | PD-26, PD-14 step 2, FR-32 | The account, the daemon and the files must be installed in one privileged step. |
| Install from a signed, notarized download in a browser no agent drives; no pipe-to-shell | PD-24, DEP-10, AC-55, C-6 | Signed, notarized `.pkg` (C-6). No Homebrew cask or script install path. |
| Locked at every start until a fresh Touch ID | PD-04, FR-40, AC-42 | The core starts locked. The owner app performs the unlock, because the core cannot use Touch ID (R2 section 2.2). Every update restart costs one unlock. |
| Approval is a Secure Enclave signature, usable only by the genuine app, checked by the core | PD-23, SEC-20, AC-14 | The app holds the key in a Team ID keychain access group (R2 section 4.6). The core checks the peer's code identity and verifies signatures. |
| Free works with the screen locked; Ask waits for the owner | D-07, FR-09, FR-15 | The core runs independently of the GUI session state. Ask needs a running app. |
| Any agent that can call a tool can use the vault | D-08, AG-01, AG-02, INT-01 | MCP stdio shim plus CLI (R3 section 4.1). A transport that works outside agent sandboxes. |
| Blind API keys in one login header; SSH login signing only | D-17, PD-25, FR-22, FR-23, INT-04 to INT-06 | Egress engine and ssh-agent protocol live in the core. The SSH socket is reachable by the owner uid. |
| Website fill through a browser extension, Chromium family | P-04, PD-22, FR-20, INT-02, E-4 | Native messaging host as the owner uid, launched by the browser. |
| Backup to the owner's iCloud Drive or Dropbox plus an external drive; checks it leaves the Mac; restore-verified at setup | D-11, PD-18, FR-35, FR-36, P-08 | A component in the owner's session must write and read those files. |
| Bitwarden export typed and handed over only in the vault's own window | PD-16, FR-34 | The owner app reads the export file and passes it to the core. |
| No vendor server holds secrets | NFR-03, AC-38 | The update feed may carry metadata only. |
| Agent identity is a label, never a boundary | PD-03, AG-07, SEC-11 | No safety property may depend on which process connects (R1 S6). |
| Nothing blocks multiple users later | NFR-06 | The owner uid must be enrolled data, not a constant. |
| Hardware and OS floor | E-1, PD-05, PD-27 | Apple silicon with Touch ID, macOS 15 or later. |

## 2. Options

The options below differ in how the core is installed and updated. Transport, sockets and native messaging are sub-decisions that apply to every option. They are covered in section 2.6.

### 2.1 Option A: single root-owned train, Sparkle informational only (recommended)

- **Install:** a signed, notarized `.pkg`, downloaded by the owner in a browser and opened. The macOS Installer asks once for administrator credentials. The postinstall script, running as root, then:
  - creates or validates `_vault` (role account and group, hidden, shell `/usr/bin/false`, home `/var/empty`, no password, UID 450 to 499);
  - lays down `/Library/Application Support/<Vault>/bin` (root:wheel 0755), `.../data` (`_vault` 0700) and `.../run` (`_vault` 0755);
  - writes `/Library/LaunchDaemons/<id>.vaultd.plist` and `/Library/LaunchAgents/<id>.app.plist` (root:wheel 0644);
  - bootstraps the daemon into the system domain.
- **Core:** `MachServices` with three names (`<id>.owner`, `<id>.agent`, `<id>.fill`), `KeepAlive`, a `SpawnConstraint` that pins the Team ID and signing identifier, and `AssociatedBundleIdentifiers` naming the app so System Settings shows the product name.
- **Owner app:** `/Applications/<Vault>.app`, root-owned from the package. It is launched in each Aqua session by the global LaunchAgent with `KeepAlive`, and exits at once if its uid is not the enrolled owner.
- **Agent binary (MCP shim and CLI) and native messaging host:** in `/Library/Application Support/<Vault>/bin`. The agent registers the shim's absolute path in each MCP client during setup (D-16).
- **Updates:** Sparkle in the app checks an EdDSA-signed appcast and shows only informational items (`<sparkle:informationalUpdate>`). Each item links to the official download page. The owner downloads the new `.pkg` in a browser no agent drives, and Installer replaces everything. The postinstall script boots the daemon out and back in. The core starts locked, and the owner unlocks with Touch ID.

### 2.2 Option B: split train, Sparkle updates an owner-writable app

- The install is the same as A, except that postinstall hands `/Applications/<Vault>.app` to the owner (`chown`), so that Sparkle's normal bundle update runs without admin rights and without its privileged installer.
- The core, the shim, the CLI and the native messaging host stay root-owned and are updated by `.pkg` as in A.
- App and core then have independent build numbers. The core records the highest app build that has ever connected and refuses any lower one.

### 2.3 Option C: single train, Sparkle installs the `.pkg`

- The install is the same as A. Appcast items carry `sparkle:installationType="package"`. Sparkle downloads, verifies the EdDSA signature and installs, asking for an administrator password. Sparkle's docs say package installs "always require user authorization" (sparkle-project.org/documentation/package-updates), and Sparkle 2 handles authorization "by submitting an isolated privileged installer process to launchd" (sparkle-project.org/documentation/security-and-reliability).

### 2.4 Option D: `SMAppService` in-bundle daemon (R1 option II)

- The owner drags `<Vault>.app` into `/Applications`. The app registers a bundled LaunchDaemon with `UserName=_vault`. The owner approves it in System Settings. Sparkle updates the whole bundle.
- A separate root step still has to create `_vault`, because `SMAppService` does not create accounts (R1 F-03, R6 F-05).

### 2.5 Option E: root auto-updater

- The install is the same as A, plus a second root LaunchDaemon. It accepts a path from the app, verifies the new build's signature and version, and copies it into place. Updates happen without an Installer prompt.

### 2.6 Sub-decisions common to every option

| Topic | Choice | Alternatives considered |
|---|---|---|
| Transport for vault binaries | XPC, three Mach services in the system domain, one requirement per listener, `.privileged` on the client side, client pins the core's requirement, `euid` must equal the enrolled owner uid (R1 section 8.3 items 2 to 4) | Unix socket with `LOCAL_PEERTOKEN` (R3 section 4.1): rejected, see below |
| ssh-agent endpoint | One stable socket served by the core at `/Library/Application Support/<Vault>/run/ssh/agent.sock`, in a `_vault`-owned directory the owner cannot write. Peer check is `getpeereid` uid equal to the owner. | Per-session sockets (R4 section 3.4 A); user-side bridge forwarding to XPC (R1 section 4.2 item 3); launchd `Sockets` |
| HTTP gateway (if the agent-surface panel ships one) | Served by the core on a Unix socket in the same `run` directory, uid check only. Day-one blind API use goes through MCP `http_request` and the CLI over XPC (R3 C1). | Loopback TCP (R3 option a): rejected for day one |
| Native messaging manifests | User-level manifest written by the owner app for each supported browser, pointing to the root-owned host. No system-level manifest. | Root-owned system manifest (R4 recommendation 3, corrected in R4 section 8); managed policy `NativeMessagingUserLevelHosts=false` |
| Cross-account files (backup, restore read, Bitwarden export) | The core encrypts; the owner app only moves opaque bytes | Core writes to the cloud folder directly; a separate same-user backup helper |
| Parsing agent-supplied input (requests, ssh-agent wire format, HTTP, Bitwarden export) | Deferred: parsed inside the core on day one, with size caps, fuzzing and the Argon2id parameter bounds and attempt rate limit of R5 R10 and C9 | A sandboxed parser helper with no file access (R1 section 8.2 and 8.3 item 9) |

**Why XPC and not a Unix socket for vault clients.** R3 section 4.1 puts the shim and CLI on a Unix socket and relies on `LOCAL_PEERTOKEN` to "defeat PID reuse" (R3 F22). R1 section 8 rows 24 and A8 show from XNU source that `LOCAL_PEERTOKEN` resolves the socket's `last_pid` at query time. It names whichever process last did I/O on the socket, and after that process exits a reused pid can return an unrelated token. XPC requirements are checked by the system on every message (R1 F-12) and give the core a per-message guarantee that the sender is a hardened vault binary. This overrides R3 section 4.1 on transport. R3's interface set (shim, CLI, data-plane-only egress) stands.

**Why no user-side socket bridge.** R1 recommended one to collect richer attribution. R1's own verification shows the core can already read the parent pid and start time across uids through `kern.proc.pid` and `PROC_PIDT_SHORTBSDINFO` (R1 F-10 correction). The bridge would add a process in the owner's account with no security gain: any owner process can run its own socket, and a bridge's signature proves only the bridge. PD-03 makes attribution a label, so the core's own pid-based walk is enough. It is shown as "reported" (R1 A5).

**Why one stable SSH socket and no per-session sockets on day one.** A per-session socket is useful only if `SSH_AUTH_SOCK` is set in the agent's environment before the agent starts, which needs a launcher such as `vault run -- claude`. The MCP shim cannot do this, because it is a child of the agent. The only gain is better labels for honest agents, which PD-03 already says are not a boundary. The core can label a stable-socket peer by `LOCAL_PEERPID` plus an ancestry walk, which is racy but only under hostile conditions, and labels are allowed to be wrong then. This disagrees with R4 section 4 item 2. The disagreement is deliberate: it removes a launcher component that no requirement needs. Revisit condition: section 9.

**Why the privilege-separated parser is deferred, not adopted.** R1 recommends running the parsing of agent input in a sandboxed helper so that a parser bug cannot read vault files. It is sound defence in depth, but no PRD requirement asks for it, and it adds a second core-side process, a second XPC protocol and a sandbox profile to maintain. The threat model (CTO step C) decides whether parser compromise is in scope. Until then the parsers in the core are capped and fuzzed (R4 section 4 item 1, R5 C9). Revisit condition: section 9.

**Why no loopback TCP gateway on day one.** A core in the `_vault` account cannot stop an owner-uid process from binding the gateway's port first when the core restarts, and PD-04 makes restarts routine. That is R3 C3, port squatting. TCP also gives no peer uid, so other local accounts and browser pages (DNS rebinding, CSRF) are in reach (R1 section 3.3, R3 section 3 option a). A Unix socket in a `_vault`-owned directory cannot be squatted or unlinked by the owner and gives a reliable uid. The cost is SDK coverage, because few SDKs take a Unix-socket base URL. MCP `http_request` and the CLI meet FR-22 without any listener. Whether the gateway ships on day one at all belongs to the agent-surface panel. F3 fixes only where it lives if it does.

## 3. Comparison

| Criterion | A: single train, informational Sparkle | B: split train | C: Sparkle installs `.pkg` | D: `SMAppService` in-bundle | E: root auto-updater |
|---|---|---|---|---|---|
| Security | Best. Every vault binary is root-owned outside `/Applications`, except the app, which is root-owned inside `/Applications` and verified by signature. No Sparkle installer code runs. No root component other than the core and Apple's Installer. | Good. The app is owner-writable, so its integrity rests on code signing plus the version floor (R2 C2). App Management is a consent control (R1 F-04). | Weak. Sparkle's privileged installer runs as root next to an agent on the console account. That is exactly the configuration of GHSA-3x7w and GHSA-4v99 (both High, fixed in 2.9.6) and GHSA-gcjm (`.pkg` replay downgrade, fixed only in 2.11) (R6 F-12 correction). | Weak. Core binary and plist sit inside an admin-writable bundle. Launch constraints add nothing there (R1 F-06 correction). Same-team confused deputy and plist tamper (R1 A2, A3). | Medium. A root process takes a path from the owner's account: a TOCTOU and symlink bug class, the same class as GHSA-4v99. |
| Correctness | Peers and core always share one build, so the protocol and the signed-statement format cannot drift. | App and core drift. Needs protocol versioning and compatibility tests in both directions. | As A. | As B (app and daemon in one bundle, but re-registration behaviour is unproven, R1 F-05). | As A. |
| Reliability | Depends on Apple Installer and launchd. Update restarts are explicit. | Two update paths can each fail on their own. | Depends on Sparkle's package path plus Installer. | Forum-reported stuck or old daemons after update (R1 S7, UNVERIFIED). | Our own updater code becomes a failure point. |
| Performance | Not a differentiator. Updates are rare. | Same. | Same. | Same. | Same. |
| Operational and maintenance cost | Lowest: one artifact, one version, one test matrix. Release requires notarized `.pkg` plus a signed appcast. | Two artifacts and a compatibility matrix. | Same as A, plus tracking Sparkle installer advisories forever. | Lowest at install, high in failure analysis. Still needs a root step for the account. | Highest: a security-critical root service we own. |
| Complexity | Low. | Medium. | Low to medium. | Medium. | High. |
| Owner friction | Every update needs a browser download, an admin password and a Touch ID unlock. | UI-only updates are silent. Core updates are as in A. | Admin password per update, no browser trip. | One approval at install. Updates are silent. | Silent updates. |
| PD fit | Meets PD-24, PD-26 and C-6. PD-14 step 2 wording needs a fix (section 7). | Same as A. | Same. Weakens PD-24's reasoning: the agent-reachable app downloads the payload. | Conflicts with C-6. Two admin steps (account plus Settings) per R1 S1. | Same as A. |
| Reversibility | High. B can be adopted later without moving any file except the app. | High. | High. | Low: moving the daemon out of the bundle later is a migration. | Medium. |

## 4. Failure modes and edge cases

### 4.1 Per component, under Option A: what an agent running as the owner can do

| Component | Account and launcher | XPC service and requirement | May do | Kill | Spoof | Replace | Inject |
|---|---|---|---|---|---|---|---|
| Core daemon | `_vault`, launchd system domain, `KeepAlive` | Vends `<id>.owner`, `<id>.agent`, `<id>.fill`. Clients pin `anchor apple generic` plus Team ID plus identifier `<id>.vaultd`. | Holds the vault database, the policy, the log and the master key in memory after unlock. Verifies approval signatures. Runs the egress engine and ssh-agent. Serves the sockets. Never prompts. | No: a non-root process can signal only same-uid targets (R1 F-07). The Login Items toggle in System Settings may disable it (R1 A9; whether that needs admin is UNVERIFIED). Denial of service only. | No: system-domain names can be registered only by root jobs, and clients use `.privileged` and pin the core's signature (R1 F-13). | No: binary, directory and plist are root:wheel and not under the admin-writable `/Applications` (local `ls -ld`: `/Applications` is `root admin drwxrwxr-x`, `/Library/Application Support` is `root admin drwxr-xr-x`, checked 2026-12-06). Root or the admin password defeats this (R1 S4). | No: `task_for_pid` needs the same uid or root (R1 F-08). Hardened Runtime without exception entitlements (R1 F-09). |
| Owner app | Owner uid, global LaunchAgent (`LimitLoadToSessionType` Aqua, `KeepAlive`) | Client of `<id>.owner`. The listener requires Team ID, identifier `<id>.app` and exact build. Holds the core's connection open; the core pushes popups, unlock requests and backup blobs back over it, because a system-domain daemon cannot easily look up a user-domain service. | Touch ID prompts, Secure Enclave signing and unlock (R2 section 4.1). Renders popups only from the core's statement bytes (R2 C4). Writes and reads backup files. Reads the Bitwarden export. Writes native messaging manifests. Sparkle informational checks. | Yes: same uid. launchd relaunches it, but while it is down no popup can show, no unlock can happen and backups stall. A request never shown expires after 15 minutes as "no answer" and does not count toward the cut-off (C-2). `launchctl bootout` of the LaunchAgent by the owner: UNVERIFIED (spike S13). | It can draw look-alike windows. It cannot produce a signature with the approval key, which sits in a Team ID access group (R2 section 4.6). Recovery-key phishing is a stated risk (R2 C3). | Replacing the bundle needs write access to `/Applications`, which the admin group has, so an admin owner's agent can rename and plant a bundle. A foreign or modified bundle fails the core's requirement and the keychain access group, so this is denial of service. An older genuine build fails the exact-build check. | Hardened Runtime, no `get-task-allow`, no DYLD or library-validation exceptions (R1 F-08, F-09). The app takes no action from launch arguments, URL schemes, Apple Events or services (R1 A7). Screen control through Accessibility or Override stays possible (R1 S5, PD-23 caveat). |
| MCP shim and CLI (one binary) | Owner uid, started by the agent (stdio child) or a shell | Client of `<id>.agent`. Requirement: Team ID, identifier `<id>.cli`, exact build. | Relays agent requests. Holds no secrets except a value handed over under PD-11. Never writes to caller-chosen paths, never unpacks archives, never updates anything (R1 section 8.3 item 5). | Yes. It is the agent's own tool, so this hurts only the agent. | The agent can run the genuine binary with any input. This is the designed path; the code-signing check proves "a vault binary", not "an honest agent" (R1 S6). | It can shadow `vault` on `PATH`. A foreign binary cannot pass the requirement. | Hardened; an agent gains nothing it could not ask for directly. |
| Native messaging host | Owner uid, launched by the browser per the user-level manifest | Client of `<id>.fill`. Requirement: Team ID, identifier `<id>.nmhost`, exact build. | Relays fill, TOTP and passkey requests and results for outstanding request nonces only. | Yes, which breaks fill. | Yes: it can write a user-level manifest to its own host, which Chromium reads first (R4 B1 correction), or run the genuine host with any origin argument (R4 B3). | Same as spoof. | Same as spoof. The channel is agent-reachable by design: everything behind it is gated by guard level and Touch ID, and website logins carry the label (PD-22). |
| ssh-agent socket | Served by the core in a `_vault`-owned `run/ssh` directory (0755) | None. Peer check is `getpeereid` uid equal to the owner uid (R1 F-14). | ssh-agent protocol with the bind and sign rules of R4 section 4 item 1. | Not applicable. | It cannot create or unlink entries in that directory. It can point another process's `SSH_AUTH_SOCK` at its own relay, which gains nothing because signing still requires a bind to a recorded host key (R4 S2). | No. | Not applicable. |
| HTTP gateway (if shipped) | Same as the ssh socket, at `run/http.sock` | None. Peer uid check. | Data plane only (R3 section 4.1). | Not applicable. | It cannot squat the path. | No. | Not applicable. |
| Sparkle (inside the app) | Owner uid | Not applicable | Reads the signed appcast, shows informational items. Never launches its installer. | Yes, which stops update notices. | A forged or redirected feed fails `SURequireSignedFeed`. It can show the owner a fake "update" window, which is social engineering; the Installer then shows the package signer. | Not applicable. | Not applicable. |

### 4.2 Option A failure modes

- **The admin owner is the weak spot.** The admin group can rename entries in `/Applications` and can type an admin password into any prompt an agent raises. A Touch ID sudo (`pam_tid`) touch grants root (R1 A10, R2 R8). Root defeats every row above. Mitigation is documentation: optionally run as a standard user with a separate admin account, never enable Touch ID for sudo during agent work, and only type the admin password into the macOS Installer for a package whose signer is `<TEAMID>`.
- **App absent at popup time** (killed, crashed, owner logged out). Ask cannot be approved and the vault cannot be unlocked after a restart. Covered by C-2 and FS-14. Backups queue, and the app warns when it returns (PD-18).
- **Full Disk Access or Override reaches `_vault` files.** If T-01 shows a non-root process with Full Disk Access can read `_vault` 0600 files, PD-26's "cannot read" fails for agent hosts that hold that grant (R1 S3). The F1 key-custody decision must then make the restart lock cryptographic (R2 C1, R5 C1). Spike S3.
- **Logout must lock the vault (PD-04, FR-40), but the core outlives logout.** The core is a LaunchDaemon, so it keeps running, with the master key in memory, after the owner logs out. It must therefore detect the end of the owner's login session and drop the key. The obvious signal, the owner XPC connection dropping, is also what an agent killing the app produces. If that signal locked the vault, any same-uid agent could lock it at will and stop Free secrets too.
  - **Decision:** the core locks on the end of the owner's audit session, never on a dropped app connection. The core records the `asid` of the enrolled app's connection and watches for that session to end.
  - A dropped app connection only suspends popups, unlock and backups until the app reconnects.
  - Fast user switching to another account is not a logout and does not lock.
  - Whether a `_vault` daemon can observe another user's audit session ending reliably, and through which API (audit session notifications, or the end of the owner's launchd `gui/<uid>` domain), is UNVERIFIED (spike S14).
  - **Fallback if S14 fails:** lock on app disconnect, and state plainly that an agent can then lock the vault at will (stopping Free too) by killing the app. That is a denial of service which needs the founder's acceptance.
- **Old peers still running after an update.** After the package installs build N+1, shims that are children of live agent sessions, the native messaging host and the app process may still be build N. The exact-build check refuses them with a distinct "vault updated, restart" error, not "reinstall". The refused peer exits:
  - MCP clients should restart a server that exits unexpectedly (R3 V2);
  - the browser relaunches the host on the next `connectNative`;
  - postinstall restarts the owner's LaunchAgent, so the app comes back as N+1.
- **Update interrupted.** Installer fails midway. Some binaries are old, some new. The exact-build check makes the core refuse mismatched peers with "reinstall" instead of running a mixed set. Re-running the package repairs it.
- **Downgrade.** An agent supplies an older genuine `.pkg`, or the owner installs one by mistake. Installer allows it, but the older core sees `floor > own build` and refuses to unlock, with a message to install build `floor` or later. Fail closed. A bad release is rolled back by shipping the old code as a higher build.
- **New Mac or Migration Assistant.** `/Library/Application Support/<Vault>/data` and the role account may be copied. The device slot is wrapped to the old Mac's Secure Enclave, so the copied vault cannot unlock and falls into the recovery path (PD-19). The floor travels in the backup manifest (R5 R6), so a restore needs a core build at least as new as the writer.
- **Role account UID clash.** A UID in 450 to 499 is already used by another product. Postinstall picks the next free UID, or fails the install with a clear message if none is free.
- **Background Task Management (BTM).** A legacy plist may surface as a Login Items entry the owner can switch off. Disabling it is denial of service; whether it needs admin is UNVERIFIED. If a macOS release starts requiring explicit approval for legacy daemons, PD-26's one approval becomes two. Spike S1.
- **Quarantine.** macOS 27 launchd refuses plists that carry the quarantine attribute (R1 A6). Package payloads are not expected to carry it (UNVERIFIED, spike S1).
- **Other local accounts.** Another user on the same Mac can look up the system-domain services and run the genuine CLI. The `euid` check refuses them (R1 A4). On the sockets, the `getpeereid` check refuses them.
- **Sandboxed agents.** Claude Code's sandbox (off by default) blocks Mach lookups and Unix sockets unless configured. MCP servers run outside it (R3 F3, F13). Codex is UNVERIFIED (R3 T6). The MCP shim is the reliable path. The CLI under a sandbox needs the owner's sandbox setting, and the product must say so, never edit it (R3 section 4.5).
- **Owner uid enrolment.** The owner uid is bound at first enrolment, when the core is `uninitialized` and the genuine app connects (R2 section 4.6). It is never taken from the installer, because the installing admin may not be the owner. Multiple owners later (NFR-06) means this becomes a per-user mapping.

### 4.3 Failure modes that reject the other options

- **B:** the app is owner-writable, so an agent can swap in the previous genuine app build until the next core package raises a floor that the core can track only by "highest app build seen". App and core protocols drift, so every app release must be tested against every supported core build. App Management protection is a consent prompt (R1 F-04), and same-team binaries can write the bundle by default (R1 A2).
- **C:** a console-user process can race Sparkle's root installer, which is the documented class of two 2026 High advisories. The `.pkg` replay downgrade is fixed only in 2.11, which is still beta (R6 F-12 correction). A floor in the core stops a downgrade from being used, but not a root installer LPE, which happens before the core is involved.
- **D:** the core binary and its plist (`UserName`, `BundleProgram`, `SpawnConstraint`) live inside a bundle the admin group can modify. If BTM does not re-check the plist, changing `UserName` to `root` would turn an App Management bypass into root code execution (R1 A3). It also contradicts C-6.
- **E:** a root service that accepts paths from the owner's account is the bug class Sparkle had to fix twice. It exists only to save an Installer prompt.

## 5. Evidence

Labels follow the research files. VERIFIED means read from a primary source. UNVERIFIED means a lead.

| Fact | Source | Label |
|---|---|---|
| `UserName` applies only in the privileged system domain | R1 F-01, row 1 (`man launchd.plist`) | VERIFIED |
| `SMAppService` approves launch only; it does not create accounts | R1 F-02, F-03, row 2; R6 F-05, V-6 | VERIFIED (absence) |
| Role accounts need a `_` prefix and a UID in 450 to 499 | Local `sysadminctl` usage text on macOS 27.0.1, read 2026-12-06: "Role accounts require name starting with _ and UID in 450-499 range." | VERIFIED |
| Best non-interactive creation command for postinstall (`sysadminctl -addUser ... -roleAccount` versus `dscl`) | Same usage text lists `-roleAccount` with an interactive or admin-credential clause; behaviour under Installer is untested | UNVERIFIED (S1) |
| Non-root cannot signal or take the task port of another uid | R1 F-07, F-08, rows 7 to 9 (XNU source) | VERIFIED |
| XPC code-signing requirements are checked per message; NSXPC errors if set twice | R1 F-12, rows 17 to 20 | VERIFIED |
| `.privileged` connects to the system bootstrap | R1 F-13, row 23 | VERIFIED |
| `LOCAL_PEERTOKEN` and `LOCAL_PEERPID` are `last_pid` at query time; `getpeereid` is connect-time and reliable for uid | R1 F-14, rows 24, 25, A8 | VERIFIED |
| Parent pid and start time are readable across uids | R1 F-10 correction, row 13 | VERIFIED |
| `SpawnConstraint` is the launchd key; useless inside a writable bundle | R1 F-06 correction, row 6 | VERIFIED (whether launchd honours it for a legacy plist: UNVERIFIED, S5) |
| A daemon cannot use the data protection keychain, Touch ID or biometric keys | R1 row 37; R2 section 2.2; R6 V-2, V-3 | VERIFIED |
| Approval key in a Team ID access group under a Developer ID profile | R2 sections 2.2 and 4.6; R6 V-5 | VERIFIED on paper; behaviour UNVERIFIED (R2 T2, T7) |
| Older genuine build downgrade must be blocked by a core-side floor | R2 C2; R6 R-6 correction | Design inference from VERIFIED facts |
| Cloud folders are per-user; a cross-account write is unproven; a same-user helper is the likely answer | R5 section 5 risk 1, section 8.4 | UNVERIFIED (S8) |
| Backup container with authenticated manifest, sequence number and immutable file names | R5 R6, C5 | Proposed by R5, needs crypto review (F5 panel) |
| Chromium reads the user-level native messaging manifest first; only managed `NativeMessagingUserLevelHosts=false` disables it | R4 B1 correction, row 14 | VERIFIED (Chromium source) |
| Sparkle advisories: GHSA-3x7w and GHSA-4v99 (High, system-domain installer, fixed 2.9.6), GHSA-gcjm (`.pkg` replay downgrade, fixed 2.11); latest stable 2.10.1 | R6 F-12 correction, V-12; GHSA-3x7w re-read 2026-12-06 (affected "<= 2.9.5", patched 2.9.6, attacker swaps a path in "the user's own cache tree") | VERIFIED |
| Sparkle 2 supports `<sparkle:informationalUpdate>`; critical updates cannot be skipped | https://sparkle-project.org/documentation/publishing/ (read 2026-12-06) | VERIFIED |
| Sparkle package installs always require authorization; Sparkle submits "an isolated privileged installer process to launchd" | https://sparkle-project.org/documentation/package-updates/ and /security-and-reliability/ (read 2026-12-06) | VERIFIED |
| `SURequireSignedFeed` needs `SUVerifyUpdateBeforeExtraction`; `SURequireFeedBundleIdentifier` from 2.11 | R6 V-10 | VERIFIED |
| Whether `SURequireSignedFeed` covers informational-only items with no enclosure | Not stated on the pages read | UNVERIFIED (S6) |
| Exact BTM behaviour for a package-installed legacy daemon (notification only, toggle, admin needed to disable) | Secondary only: Kandji and Eclectic Light articles via search, 2026-12-06 | UNVERIFIED (S1, S12) |
| `/Applications` is group-writable by admin; `/Library/Application Support` and `/Library/LaunchDaemons` are not | Local `ls -ld`, 2026-12-06 | VERIFIED on this Mac |
| macOS 15, 26 and 27 received the 9 Nov 2026 security fixes; macOS 27 is Apple silicon only | R1 section 4.2 item 6 correction, row 36 (support.apple.com/en-us/100100) | VERIFIED |
| Magic Keyboard with Touch ID needs Apple silicon | R2 R5 addition (support.apple.com/en-gb/102356) | VERIFIED |
| A curl download carries no quarantine, so Gatekeeper usually does not assess it | R6 F-14 correction | VERIFIED (DTS, 2020; S6 rechecks) |
| MCP stdio servers are children of the agent and run outside Claude Code's sandbox | R3 F3, V10 | VERIFIED |
| Code requirement `info[CFBundleVersion] = "N"` works for a command-line tool with an embedded `__info_plist` | Not checked | UNVERIFIED (S4; fallback is a `SecCodeCopySigningInformation` check at accept time) |

## 6. Recommendation

**Adopt Option A**, with the sub-decisions in section 2.6. Concretely:

1. **Package contents and layout.**

   | Item | Path | Owner and mode |
   |---|---|---|
   | Owner app | `/Applications/<Vault>.app` | root:wheel |
   | Core, agent binary (`vault`, shim and CLI), native messaging host | `/Library/Application Support/<Vault>/bin/` | root:wheel 0755 |
   | Data | `/Library/Application Support/<Vault>/data/` | `_vault` 0700 |
   | Sockets | `/Library/Application Support/<Vault>/run/` | `_vault` 0755 |
   | Daemon plist | `/Library/LaunchDaemons/<id>.vaultd.plist` | root:wheel 0644 |
   | App LaunchAgent plist | `/Library/LaunchAgents/<id>.app.plist` | root:wheel 0644 |

   Every binary is signed with Developer ID, uses Hardened Runtime, has a secure timestamp, has no `get-task-allow`, and has no DYLD or library-validation exceptions. Every binary embeds the same `CFBundleVersion` build number. The package is notarized and stapled.

2. **Role account by postinstall, not `SMAppService`.**
   - Postinstall runs as root.
   - If `_vault` exists with the expected shape, it is kept. Otherwise postinstall creates `_vault` (user and group) with a free UID in 450 to 499, hidden, no shell, home `/var/empty`, and no password.
   - It then sets the directory ownership, writes both plists, and runs `launchctl bootout` then `bootstrap` on the daemon.
   - Re-running the package is safe.
   - The owner uid is enrolled by the core from the first genuine app connection, never by the installer.

3. **"One admin approval" (PD-26).** This is achievable on paper, as the single Installer authorization for the package. Background Items notifications are expected to be informational only (UNVERIFIED, spike S1). The founder's wording "approve the vault core's separate system account in System Settings" (PD-14 step 2) does not describe what happens under C-6. The step is actually "type an administrator password in the macOS Installer". The count stays one only if spike S1 shows that BTM needs no extra toggle. This is a wording issue for the founder, not a change of decision.

4. **Core.**
   - LaunchDaemon as `_vault`, `KeepAlive`, three Mach services, `SpawnConstraint` pinning Team ID and identifier.
   - Exactly one code-signing requirement per listener (R1 section 8.3 item 2):
     - `<id>.owner` accepts only the app;
     - `<id>.agent` accepts only the `vault` binary;
     - `<id>.fill` accepts only the native messaging host.
   - Each requirement includes the Team ID, the identifier and the exact build. If the requirement language cannot express the build for command-line tools, the build is checked at accept time from `SecCodeCreateWithXPCMessage` plus `SecCodeCopySigningInformation`.
   - The peer class comes from the listener, never from a pid.
   - `euid` must equal the enrolled owner uid, and `asid` is logged.
   - The core serves the ssh-agent socket and, if shipped, the gateway socket from `run/`, with a `getpeereid` check.

5. **Owner app.**
   - Launched by the global LaunchAgent (Aqua sessions only, `KeepAlive`). It exits if its uid is not the enrolled owner.
   - Opens and holds the `<id>.owner` connection and exports an object for the core's pushes.
   - Owns all Touch ID and Secure Enclave work (R2 section 4.1).
   - Is the only process that touches owner-home files:
     - writes the core's ciphertext backups as immutable files to the chosen cloud folder and the external drive (R5 R6, R7);
     - reads them back for the P-08 restore check and for recovery;
     - reads the Bitwarden export file and passes its bytes, plus the passphrase typed into its own window, to the core, which decrypts in its own memory (R5 R10).
   - Writes user-level native messaging manifests for each supported browser at launch and repairs them if changed.
   - Holds no security state in owner-writable files (R2 C4).

6. **Agent-facing binaries.** One `vault` binary is both the MCP stdio shim and the CLI (R3 section 4.1). It is registered by absolute path. The native messaging host is a separate small binary. Neither keeps secrets beyond a PD-11 hand-over in flight.

7. **Update channel.**
   - Sparkle 2.10.1 minimum, moving to 2.11 when stable.
   - Settings: `SUPublicEDKey`, `SURequireSignedFeed`, `SUVerifyUpdateBeforeExtraction`, and `SURequireFeedBundleIdentifier` once on 2.11.
   - HTTPS appcast. EdDSA key offline, never on CI or on a laptop that runs agents (R6 R-6, R-8).
   - Every appcast item is `<sparkle:informationalUpdate>`, and security releases are also `criticalUpdate`. Sparkle opens the official download page. It never downloads or installs a payload.
   - The owner installs the new `.pkg` with Installer: one admin authentication, then one Touch ID unlock after the core restarts.
   - Feed downgrade attacks do not apply, because Sparkle installs nothing.

8. **Monotonic floor.**
   - On start, the core reads `floor` from `data/`.
   - If its own build is below `floor`, it stays locked with an "install build `floor` or later" refusal. Otherwise it sets `floor` to its own build before serving.
   - Peers must match the core's build exactly.
   - Backups carry the writer build. A restore raises `floor` to at least that build.
   - A bad release is reverted by shipping a higher build, never by reinstalling an older one.

9. **Platform.** macOS 15 minimum, arm64 only. Nothing in this design needs an API newer than macOS 15. NSXPC requirements date from macOS 13 and `xpc_listener_set_peer_code_signing_requirement` from 14.4 (R1 row 18). Optional macOS 26 APIs, such as the `xpc_*_peer_requirement` family and the Secure Enclave ML-DSA types, must not be required. The test matrix is macOS 15, 26 and 27 on Apple silicon.

**Reasons for rejecting each alternative.**

- **B (split train):** saves an admin prompt for UI-only releases. In exchange it makes the approval surface owner-writable, creates version skew in the XPC protocol and in the signed-statement format, and doubles the test matrix. The prompt saving does not justify it for a security product whose releases are infrequent. It is the documented fallback if update friction proves real (section 9).
- **C (Sparkle installs the package):** runs Sparkle's privileged installer as root while an agent runs as the console user. That is the exact precondition of two 2026 High advisories and one unfixed-in-stable downgrade advisory.
- **D (`SMAppService` in-bundle daemon):** puts root-run code and its launchd plist inside an admin-writable bundle (R1 A2, A3, C-3 in R6), still needs a root step to create the account, and contradicts C-6.
- **E (root auto-updater):** adds a root component with no requirement behind it, in a known bug class.
- **Unix socket transport for vault binaries (R3):** peer token is racy by source.
- **User-side bridge (R1):** adds a component with no security gain.
- **Per-session SSH sockets (R4):** need a launcher for advisory labels only.
- **Loopback TCP gateway:** port squatting, no peer uid, browser surface.
- **Sandboxed parser helper now:** deferred until the threat model puts parser compromise in scope. Caps and fuzzing apply meanwhile.
- **Locking on a dropped app connection:** would let any agent lock the vault, and stop Free, by killing the app. Used only as the fallback if S14 fails.
- **System-level native messaging manifest:** the user-level manifest wins. The managed policy alternative adds an owner step beyond PD-14's five and disables other products' hosts (R4 section 8 C-1).

## 7. Consequences and accepted compromises

- **Every update costs the owner a browser download, an admin password and a Touch ID unlock**, and agents see "vault locked" until the unlock (PD-04). Patch latency depends on the owner. Critical-update flags make the notice unskippable, but nothing forces installation. PD-26's "one administrator approval" holds for install only; each update needs another one. This is inherent to any root-owned core without a root auto-updater.
- **The approval surface lives in the owner's account** (R2 R1). It can be killed, which denies Ask, unlock and backups. It can be driven by a screen-controlling agent (PD-23 caveat). It can be imitated by look-alike windows. It cannot be made to sign without a finger on the genuine prompt.
- **Backups depend on the app running.** Their integrity rests on the core's encryption and manifest (R5 R6), not on the app. Agents can delete reachable copies, which is already stated in PD-18. "Checks it really leaves the Mac" is the app reading file-system state that an agent can influence; the core takes the app's report on trust. That promise stays conditional until spike S8 (R5 C10).
- **The native messaging channel is agent-reachable.** A user-level manifest swap or the genuine host run by hand lets an agent sit between the extension and the core. Everything behind the channel is gated by guard level and Touch ID. Values filled into pages are readable anyway (PD-22). No manifest-based control is claimed. The Ego Lite manifest path and support are UNVERIFIED (E-4, R4 T1 and T2).
- **Admin owners weaken the boundary.** The admin group can rename the app in `/Applications` (denial of service) and can grant root with a password or a `pam_tid` touch. Documentation recommends a standard-user owner with a separate admin account, as an option and not a requirement.
- **Attribution is advisory.** Peer labels come from pid-based walks that a hostile agent can steer (R1 A5). They are shown as "reported".
- **Day-one blind API use is MCP `http_request` and the CLI only.** SDK code that needs a base URL is not covered until a gateway ships.
- **Community builds** without the official Team ID and Developer ID profile cannot meet PD-23 (R2 R7, R6 S-2). Each fork needs its own team, which changes the requirement strings and the keychain access group.
- **Intel Macs and Macs on macOS 14 or earlier are unsupported** (E-1).
- **Logout locking depends on an unproven signal** (S14). If it fails, either an agent can lock the vault at will by killing the app, or logout does not lock. Either way it goes to the founder.

## 8. Spikes that must pass before build

Each spike is run on a clean Apple silicon Mac, on macOS 15 and on 27, with an admin owner and a standard-user owner where it matters.

| ID | Spike | Pass criteria |
|---|---|---|
| S1 | Install count and account creation (R1 T-02, T-14, T-16) | From a browser-downloaded, notarized package: exactly one administrator authentication and zero System Settings toggles; `_vault` exists with UID 450 to 499, hidden from the login window; after reboot the daemon runs as `_vault` and the app runs in the owner session; the plist is loaded (no quarantine refusal); reinstalling over itself is clean; record every notification and Login Items entry. |
| S2 | Role account lifecycle (R1 T-14) | The account and daemon survive a minor macOS update and a major upgrade (macOS 15 to 26 or 27); after Migration Assistant to a second Mac, the copied vault fails closed into the recovery path and never unlocks with the old device slot. |
| S3 | Other-account file access (R1 T-01) | A non-root owner process with Full Disk Access, and separately with System & App Protection Override, cannot list, read, rename or delete anything under `data/`. If it can, stop and send to F1 key custody. |
| S4 | XPC requirement matrix (R1 T-06, T-19) | Refused: unsigned, ad hoc, other team, genuine binary under `DYLD_INSERT_LIBRARIES`, re-signed with `get-task-allow`, genuine older build, genuine binary on the wrong listener, connection from a second local account, and a non-`.privileged` client that finds a look-alike user-domain service. Accepted: genuine same-build peers. Also confirm whether `info[CFBundleVersion]` in a requirement works for a command-line tool with an embedded Info.plist. |
| S5 | Tamper resistance (R1 T-04, T-13, T-17) | As the admin owner without sudo: renaming or replacing `/Applications/<Vault>.app` leads only to refusals by the core and to Secure Enclave key access failing; nothing under `/Library/Application Support/<Vault>/bin` or `/Library/LaunchDaemons` can be modified; `SpawnConstraint` stops a re-signed foreign binary placed at the core's path by root (proves the constraint is honoured). |
| S6 | Sparkle informational mode (R6 T-5 replaced) | With 2.10.1: an informational item shows and opens the official URL; an unsigned or altered appcast is rejected under `SURequireSignedFeed`; no Sparkle installer or Autoupdate process starts and no launchd job is submitted at any point; a critical item cannot be skipped; the informational check works when the app bundle is root-owned and not writable by the owner. |
| S7 | Update and floor | Installing build N+1 over N with the daemon running: the old core exits, the new core starts locked, the app reconnects and unlock works; the floor becomes N+1; still-running build-N shims, native messaging host and app get "vault updated, restart", exit, and come back as N+1 (MCP client restart, browser relaunch, LaunchAgent restart by postinstall); then installing build N: the core stays locked with the "install N+1 or later" refusal; a mixed installed set (only the app replaced) is refused with "reinstall". |
| S8 | Backup courier (R5 test 1) | The app writes, reads back and restore-verifies a backup in iCloud Drive and in Dropbox; record every TCC prompt; the core under `_vault` cannot write either folder (confirms the courier is required); upload status detection is recorded honestly. |
| S9 | Sockets | An owner process connects to `run/ssh/agent.sock`; a second local account is refused by the uid check; the owner cannot unlink, rename or pre-create any path in `run/`; `/usr/bin/ssh` with `IdentityAgent` set to the socket completes a bound login (R4 T3 covers protocol details). |
| S10 | Native messaging (R4 T1, T2, T5) | Chrome, Brave and Edge launch the host from the app-written user-level manifest; a swapped manifest and a hand-run host are documented as reaching the core only for gated requests; Ego Lite result recorded (E-4). |
| S11 | Sandboxed agents (R1 T-09, R3 T6) | The MCP shim reaches `<id>.agent` from Claude Code (sandbox on and off) and Codex with defaults; record which settings the CLI needs. |
| S12 | Background Items control (R1 A9) | Record whether switching off the daemon in Login Items needs admin authentication, and what the core and app show afterwards. |
| S14 | Logout lock signal (PD-04) | With the vault unlocked: owner logout locks the core within 5 seconds and drops the master key; killing the app, `launchctl bootout` of the app, and fast user switching to another account do not lock; after re-login the vault needs a fresh Touch ID. Record the API that observed the owner's audit session ending. If no reliable signal exists, escalate the fallback in section 4.2. |
| S13 | App resilience | Killing the app relaunches it within 5 seconds; record whether the owner can `launchctl bootout` or `disable` the global LaunchAgent without admin; Ask requests while the app is down expire per C-2. |

## 9. Revisit conditions

- **macOS 15 leaves Apple's security-update list** (support.apple.com/en-us/100100). Raise the floor to macOS 26. No date is asserted here.
- **S1 fails the one-approval count**, or Apple deprecates or gates legacy LaunchDaemon plists. Reconsider `SMAppService` with the daemon's binary and plist outside any writable bundle, if Apple ever allows that, and escalate the PD-26 wording.
- **S3 fails** (Full Disk Access reads `_vault` files). The F1 key-custody decision must make the restart lock cryptographic. F3 topology is unchanged.
- **Update friction proves real**: owners lag on critical releases, measured by refusal telemetry the owner opts into, or reported. Move to Option B and accept version skew, or reopen Option E with an external security review.
- **Sparkle 2.11 is stable.** Raise the minimum and add `SURequireFeedBundleIdentifier`. Any new Sparkle advisory affecting feed parsing or informational updates triggers review.
- **The agent-surface panel or R3 T1 shows real need for SDK base-URL coverage.** Reopen the loopback TCP gateway with R3's C3 and C4 mitigations, or a Unix-socket shim per SDK.
- **A real need for per-session attribution appears**, such as owners asking for per-agent popups that the ancestry walk labels wrongly in practice. Add per-session SSH sockets and a launcher.
- **Multiple users (NFR-06, FUT-04).** The enrolled owner uid becomes a mapping from uid to vault, and the LaunchAgent's single-owner exit rule changes.
- **The threat model puts parser compromise in scope**, or a parser bug is found in the core. Adopt the sandboxed parser helper (R1 section 8.3 item 9).
- **S14 finds no reliable logout signal.** Escalate: either PD-04's logout clause or an agent-triggerable lock that also stops Free.
- **Ego Lite fails S10.** The fill path for the founder's browser falls back per E-4.

## 10 Red-team review (2026-12-06)

**Reviewer:** independent red-team reviewer for F3. **Method:** read sections 0 to 9 against PRD section 0, DISCOVERY, CTO_WORKLOG, R1, R2 and R6 section 8, and the sibling decisions F1, F2 and F4. Key claims were re-checked with fresh fetches on 2026-12-07 (UTC rollover during the review): XNU `bsd/security/audit/audit_session.c` from `raw.githubusercontent.com/apple-oss-distributions/xnu/main`, the macOS 27.0 SDK headers on this Mac (read only), sparkle-project.org documentation, and web searches. Nothing was built, installed or run. Sections 1 to 9 are unchanged. Severity scale: critical (secret disclosure or full compromise without root or owner error), high, medium, low.

**Bottom line.** Option A (single root-owned train, `_vault` LaunchDaemon, XPC with per-listener requirements, package install) survives every line of attack against the topology itself. No critical finding: nothing found reaches a secret without root or the owner typing an admin password into the wrong prompt. Four high findings require changes before build: the logout-lock signal F3 names is closed to a non-root daemon, the exact-build peer check contradicts F1 and F4 and breaks running agents on every update, the parser-helper deferral contradicts F2 and F3's own reasoning, and routine admin prompts need a concrete anti-phishing design.

### 10.1 Summary of challenges

| ID | Challenge | Severity | Verdict |
|---|---|---|---|
| RT-1 | Logout lock: the audit-session signal named in 4.2 needs root; S14's primary path is likely closed | high | must change |
| RT-2 | Exact-build peer check contradicts F1 and F4, and its recovery path (MCP clients restart) is not what Claude Code does | high | must change |
| RT-3 | Deferring the sandboxed parser helper contradicts F2 and leaves an agent-triggerable lock that F3 itself rejects elsewhere | high | must change |
| RT-4 | Every update trains the owner to type an admin password; an agent can open a look-alike `.pkg` without driving the screen | high | must add mitigation |
| RT-5 | Sparkle claims: installer code still ships and is agent-runnable; feed link is attacker-steerable; critical plus informational is unverified; a no-Sparkle option was not weighed | medium | must change (claims) and must add mitigation |
| RT-6 | Cross-decision conflicts: SSH bridge (F2) versus core-served socket (F3, F4); day-one TCP listener (F4) versus none (F3) | medium | must change (reconcile) |
| RT-7 | Role account name `_vault` is generic and "kept if expected shape" cannot tell whose account it is | medium | must add mitigation |
| RT-8 | Owner app in admin-writable `/Applications` is the one rename-and-plant point; a root-owned LaunchAgent will launch whatever sits there | medium | must add mitigation |
| RT-9 | Signed-feed freeze: a replayed old appcast silently hides a critical notice | low | must add mitigation |
| RT-10 | Socket node permissions, KeepAlive respawn loop for non-owner sessions, reinstall after migration re-chown, enrolment race | low | must add mitigation |
| RT-11 | Adversary classes the recommendation survives: root, thief, Full Disk Access malware, supply chain, other local accounts, performance | n/a | recommendation survives |

### 10.2 High

**RT-1. The logout-lock signal named in section 4.2 is not available to a `_vault` daemon (high, must change).**

- **Claim attacked.** Section 4.2 decides that "the core locks on the end of the owner's audit session" and lists "audit session notifications" as a candidate API for S14.
- **Evidence.** XNU `bsd/security/audit/audit_session.c` (main, fetched 2026-12-07): the ioctl `AUDITSDEV_SET_ALLSESSIONS` (lines 1848 to 1859) calls `audit_sdev_get_aia`, which calls `suser` (lines 1668 to 1683) and fails for non-root. Without that flag, the session device only queues events whose `asid` equals the opener's own (lines 1580 to 1585). `audit_session_port` documents "EPERM: Only the superuser can reference sessions other than the process's own" (line 1289). Apple's own securityd uses `au_sdev_open(AU_SDEVF_ALLSESSIONS)` for this job and runs as root (opensource.apple.com `securityd/src/auditevents.cpp`, older build, via search). The core runs as `_vault`, not root, so it cannot watch the owner's audit session end this way.
- **What is left (all UNVERIFIED).** (a) `SCDynamicStoreCopyConsoleUser` is public (SDK `SCDynamicStoreCopySpecific.h` line 89), but its header says it "does not provide any details about console sessions that have fast user switched out", so it cannot tell logout from fast user switching on its own. (b) The `SessionInfo` array under `State:/Users/ConsoleUser` lists every GUI session, but that key name is not in any public SDK header (grep of the macOS 27.0 SDK, 2026-12-07), so it is undocumented. (c) Polling for the owner uid's `loginwindow` process via `kern.proc` sysctls, which R1 row 13 shows are readable across uids; a heuristic. (d) A tiny root LaunchDaemon that opens `/dev/auditsessions` with all-sessions set, accepts no input from any user process, and tells the core only "asid N ended" over a pinned XPC channel. This is new root code, which F3 otherwise avoids, but its input surface is the kernel only.
- **Required change.** Rewrite S14 to test (a) to (d) in that order, drop "audit session notifications" as an option for a non-root core, and record now which fallback is pre-approved if all fail. Flag to the founder that PD-04's logout clause may be achievable only through either an agent-triggerable lock or a small new root component.
- **Partial defence of F3.** The DoS weight of the "lock on app disconnect" fallback is smaller than section 4.2 implies. Agents can already deny Ask by design (three ignored popups trigger the PD-07 cut-off), and, while RT-3 is open, can lock the vault by crashing the core. The fallback adds "an agent can stop Free for other agents", which is real but not new in kind.

**RT-2. Exact-build peer check (high, must change).**

- **Claim attacked.** Sections 0 item 7, 4.2 and 6 item 8: "every peer must carry exactly the core's build number". Old shims "exit" and "MCP clients should restart a server that exits unexpectedly (R3 V2)".
- **Evidence, contradiction.** F1 section 6.5 sets a floor that "only ever rises" and rises only when a security fix ships; F4 line 174 requires "version not below the floor (R2 C2)"; F4 S3 tests "old signed build below floor". F3 is the only decision that requires equality. The builders will get two incompatible rules.
- **Evidence, reliability.** R3 V2 is a protocol SHOULD, not client behaviour. Web search on 2026-12-07 found repeated Claude Code issue reports that stdio MCP servers are not reconnected automatically after they exit, and that `/mcp` reconnect or a session restart is the workaround (claudeissues.com mirrors of Claude Code issues 43177 "MCP stdio servers never auto-reconnect after disconnect", 43847 and 82746; secondary sources, and the official MCP docs at code.claude.com say nothing about crash recovery). So under F3 every update silently removes the vault's tools from every running agent session until a human intervenes in each one. For an agent-first product (D-01) that is a regression on the primary user.
- **Security value of equality is small.** The shim and CLI are not principals (PD-03, R1 S6): any agent can already drive the current genuine binary with any input. An older genuine shim can do nothing the core does not allow. Equality buys protection only against old builds with known bugs, which the floor already covers.
- **Required change.** Adopt F1 and F4's rule on all three listeners: peer build at or above the floor, plus a wire-protocol version field the core checks against a supported range. Keep "same build" as the packaging rule, not the admission rule. The owner app may keep a stricter rule (postinstall restarts it), but say so explicitly. S7 must test that a still-running build-N shim keeps working after N+1 installs when N is above the floor.

**RT-3. Deferring the sandboxed parser helper (high, must change).**

- **Claim attacked.** Section 2.6 and section 6 "Rejected" list: the helper is "deferred until the threat model puts parser compromise in scope".
- **Evidence.** F2 line 38: "Under PD-04 a trap in the core is not just a crash: it locks the vault until the owner returns. So a single reachable parser bug is a denial of service against every agent. This is the main reason the parser helper is required". F2 makes the helper mandatory and puts it under `_vault`, spawned by the core. F3 section 4.2 rejects lock-on-disconnect precisely because "any same-user agent could lock it at will and stop Free secrets too". Leaving every hostile parser (ssh-agent wire format, HTTP requests, Bitwarden export, backup files) inside the one process that holds the VMK keeps exactly that agent-triggerable lock, plus the confidentiality risk the helper exists for. F1's T-AG adversary sends these bytes by definition, so "parser compromise in scope" is already decided by the threat model F1 uses.
- **Required change.** Make the F2 helper part of the F3 topology: a `_vault` child spawned per job by the core, sandboxed with zero rlimits, shipped in the same `bin/` directory and the same package, covered by the same `SpawnConstraint` and floor. Remove it from the deferred list and from section 9.

**RT-4. Routine admin prompts are a root-phishing channel (high, must add mitigation).**

- **Attack.** Every update requires the owner to type an admin password (section 7). An agent running as the owner, with no screen control, runs `open ~/Downloads/<Vault>-<next>.pkg` on a package it fetched, notarized under the attacker's own Developer ID, timed right after the genuine informational notice. The macOS Installer shows a normal authorization dialog; the signer is visible only if the owner clicks the lock icon. One typed password gives the attacker's postinstall root, which defeats every row of 4.1 and makes PD-26 moot. PD-24's "browser no agent drives" protects the download, not which package gets opened.
- **Why this is F3-specific.** Options D and E have no per-update prompt; F3 picks A partly on security and then makes the admin prompt a habit. F3 itself names the admin owner as "the weak spot" (4.2) and answers with documentation only.
- **Verdict.** A still wins (D conflicts with C-6 and puts the core plist in a writable bundle; E as written takes paths from the owner's account). But documentation alone is not enough.
- **Required mitigations.** (1) The genuine app, when it shows an update, states the exact expected file name, size and signer Team ID, and tells the owner to type the admin password only after opening the Installer's lock icon and seeing `<TEAMID>`. (2) Release cadence: batch non-security changes so admin prompts are rare. (3) Never raise any other admin prompt from the product, so "the vault asks for an admin password" only ever means the Installer. (4) Add to section 9: if update friction or this risk is measured as real, reopen Option E only in a form that takes no path or argument from any user process (fixed URL, signed manifest, Team ID and floor checks), with an external review. (5) Founder item: PD-26's "one administrator approval" becomes "one per install and one per update".

### 10.3 Medium

**RT-5. Sparkle claims and the untested no-Sparkle alternative (medium).**

- **Installer code still ships.** sparkle-project.org/documentation/sandboxing (fetched 2026-12-07) lists `Autoupdate` and `Updater.app` inside `Sparkle.framework` and does not say they can be removed; only the XPC services are described as removable for non-sandboxed apps. These are team-signed, agent-runnable binaries that exist to install updates, which conflicts with R1 8.3 item 5 and F4's rule that no agent-runnable vault binary "runs an updater". Package installs ask for authorization, so this is not root without the owner, but it is a more convincing prompt for RT-4. "Sparkle never installs anything" (0 item 6) is a configuration claim, not an absence claim.
- **Feed link is attacker-steerable.** The publishing page (fetched 2026-12-07) shows informational items carry a `<link>` and an enclosure URL from the feed; nothing on the page says `SURequireSignedFeed` covers informational items (S6 already lists this). A compromised EdDSA key or feed host can send the owner to an attacker's download page. Mitigation: the app opens a download URL compiled into the app and ignores every URL in the feed.
- **Unverified evidence row.** Section 5 marks "critical updates cannot be skipped" as VERIFIED, and section 6 item 7 makes security releases both informational and critical. The publishing page does not say how the two interact. Downgrade that row to UNVERIFIED and add the combination to S6.
- **Alternative not weighed.** Drop Sparkle. The core already has network egress and no Secure Enclave key; it can fetch a small manifest from a fixed URL, verify an Ed25519 signature with CryptoKit `Curve25519.Signing` (a standard primitive, not custom cryptography), compare the build number and the manifest date, and push "build X available" to the app as a statement. This removes the XML feed parser and the updater binaries from the process that holds the approval key and renders popups (R2 C4), and keeps F2 S-5 at two third-party code bases. Cost: a few dozen lines we own.
- **Verdict.** Must correct the claims in 0, 5 and 6, and must add the hard-coded URL. Choose between "Sparkle with `Autoupdate`, `Updater.app` and `XPCServices` stripped, proven by S6" and "no Sparkle"; this reviewer prefers no Sparkle.

**RT-6. Conflicts with sibling decisions (medium, must reconcile).**

- F2 line 17 and line 178 place an "ssh-agent bridge (owner)" process in the owner's account. F3 2.6 and F4 line 178 have the core serve `run/ssh` directly with `getpeereid`, and F3 rejects a user-side bridge. F2 must drop the bridge or F3 must justify it; F3's reasoning is the stronger (the bridge proves only itself).
- F4 line 261 ships both a Unix-socket gateway and `127.0.0.1:<random port>`; F4 line 87 counts "one TCP listener". F3 rejects loopback TCP on day one and says the gateway lives on a Unix socket. F3 defers "whether" to F4 but claims "where"; F4 answers "both". The CTO must pick one rule.
- Path naming differs (`run/ssh/agent.sock` in F3, `run/ssh-agent.sock` in F4). Trivial, but fix before build.

**RT-7. Generic role account name (medium, must add mitigation).**

- **Attack.** Postinstall keeps `_vault` if it "exists with the expected shape". Any other product, or an earlier admin action, may already own an account called `_vault`. Shape (hidden, no shell, no password, UID range) does not prove ownership. If our daemon shares a uid with another product's processes, those processes can read, change or delete `data/`, and PD-26 fails silently.
- **Required change.** Use a namespaced name (for example `_<vendor>vault`) and record the account's `GeneratedUID` in a root-owned marker at first creation. On reinstall, keep the account only if its `GeneratedUID` matches the marker; otherwise fail the install with a clear message. Also re-chown `data/` and `run/` to the current account on every install, which covers a Migration Assistant copy whose numeric uid belongs to something else on the new Mac.

**RT-8. The owner app is the one plant point (medium, must add mitigation).**

- **Attack.** Section 4.1 already notes that an admin owner's agent can rename `/Applications/<Vault>.app` (the directory is group-writable by admin). F3 treats this as DoS. It is also a look-alike vector with system help: the root-owned global LaunchAgent will then launch, with `KeepAlive`, whatever bundle sits at that path in every login, and System Settings shows the product name for it via `AssociatedBundleIdentifiers`. That makes recovery-key phishing (R2 C3) and admin-password phishing (RT-4) more convincing. Whether App Management protection blocks the rename is UNVERIFIED (S5).
- **Required change.** Install the app inside the root-owned tree (for example `/Library/Application Support/<Vault>/<Vault>.app`) and put only a Finder alias or nothing in `/Applications`; the LaunchAgent starts it anyway. This makes section 3's "every vault binary is root-owned outside `/Applications`" true without exception. If keeping `/Applications` for discoverability, have the LaunchAgent run a root-owned launcher in `bin/` that verifies the bundle's designated requirement before `exec`, and add the rename case to S5.

### 10.4 Low

**RT-9. Feed freeze (low, must add mitigation).** A signed appcast has no expiry, so an attacker who controls the network path or the host can keep serving an old signed feed and the owner never learns of a critical release. Feed downgrade "does not apply" (6 item 7) is true for installs, not for notices. Mitigation: the manifest carries a publish date; the checker warns when the newest manifest is older than a fixed number of days, and never accepts a manifest older than the last one seen.

**RT-10. Small topology gaps (low, must add mitigation).**

- **Socket node mode.** The owner is neither `_vault` nor in its group, so connecting needs write permission on the socket node: the node must be 0666 or carry an ACL granting only the owner uid. Prefer the ACL, so other local accounts fail at connect, not only at `getpeereid`. State it in section 6 item 4.
- **KeepAlive in other users' sessions.** The global LaunchAgent loads in every Aqua session. The app exits when its uid is not the owner, and `KeepAlive` restarts it every throttle interval forever. Use `KeepAlive` with `SuccessfulExit` false and exit 0 on the non-owner path.
- **Enrolment race.** "First genuine app connection" binds the owner uid. If the package is installed while another account is on the console, or a second account is logged in, the wrong uid can enrol. Bind the uid only when PD-14 step 3 (Touch ID enrolment in the vault window) completes, not on first connection.
- **`SecCodeCreateWithXPCMessage` floor.** It is in the public macOS 27.0 SDK `SecCode.h` (line 210) with no availability annotation; Apple's JSON metadata says macOS 10.0, which looks like placeholder data. First macOS version stays UNVERIFIED; S4 must confirm it on macOS 15.

### 10.5 Lines of attack the recommendation survives

| Adversary or concern | Attack tried | Result |
|---|---|---|
| Agent as the owner (non-admin owner) | Kill, spoof, replace, inject each component (section 4.1) | Survives. Uid boundary (R1 F-07, F-08), root-owned binaries, `.privileged` lookup and per-listener requirements hold. Remaining effects are DoS, already stated. |
| Agent as the owner (admin owner) | Rename the app, raise admin prompts, `pam_tid` sudo | Survives only with RT-4 and RT-8 mitigations; root by password is out of scope by design and stated in 4.2. |
| Malware with Full Disk Access or Override | Read `_vault` files | Survives pending S3: F1 makes the restart lock cryptographic (outer layer needs the Secure Enclave and a finger), so file reads give ciphertext and a rotated inner key. Rename or delete of `data/` would be DoS and data loss recoverable from backup; S3 already tests it. |
| Root | Read core memory, read the inner key file, roll back `data/` and the floor | Out of scope, stated in 4.1 and 4.2. Survives as a stated limit. |
| Thief, powered off | Offline disk read, Migration Assistant | Survives via F1 (device slot bound to the old Secure Enclave) and PD-19. |
| Thief, powered on, screen locked, vault unlocked | Unlock the screen with a known login password, then use Free secrets from a shell | Works by design (D-07: Free runs without the owner). Known limit, not an F3 defect; Ask, hand-over and owner actions still need Touch ID. Worth stating once in user documentation. |
| Other local account | Connect to Mach services or sockets | Survives: `euid` check on XPC, `getpeereid` on sockets (RT-10 adds an ACL). |
| Supply chain | Compromised release pipeline or Developer ID | Postinstall runs as root, so a bad signed release gives root on every Mac that installs it. True of every option, including D (root-launched daemon) and E. Existing R6 controls (offline keys, attestations) apply; RT-5's hard-coded URL removes the feed-key redirect path. |
| Performance | XPC per request, ancestry walk, per-job helper spawn (RT-3) | Survives. Per-request costs are sub-millisecond to tens of milliseconds (F2 S-3 sets a 20 ms spawn target); updates are rare. |
| Transport choice | Unix socket plus `LOCAL_PEERTOKEN` instead of XPC | F3's rejection holds on R1 rows 24 and A8 (XNU source). |
| Option B (split train) | Is it better? | No. With RT-2's floor rule, B's only gain is silent UI-only updates, which still leaves an owner-writable approval app. A survives. |
| Option D (`SMAppService`) | Is it better? | No: conflicts with C-6, core plist in a writable bundle (R1 A2, A3), still needs a root step for the account. A survives. |

### 10.6 Founder-level items raised by this review

- PD-04's logout clause depends on RT-1: either an agent-triggerable lock that also stops Free, or a small root watcher, or dropping the logout clause.
- PD-26's "one administrator approval" holds for install only; every update needs another (RT-4). PD-14 step 2 wording must also change (already raised in section 6 item 3).
- Standard-user owners, which section 7 recommends, must type a separate admin account's name and password at every update.

### 10.7 Final verdict

**Option A survives as the topology, conditional on four required changes:** replace the logout signal plan (RT-1), switch peer admission to floor plus protocol version (RT-2), adopt F2's sandboxed parser helper in the F3 topology (RT-3), and add concrete anti-phishing controls for the per-update admin prompt (RT-4); correct the Sparkle claims and reconcile with F2 and F4 before build (RT-5, RT-6).
