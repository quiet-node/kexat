# R1: macOS process isolation, IPC and client identity

**Note (2026-12-09):** the product is named Kexat (PD-56); "the vault" in this record means the product unless it names the vault file or database. The role account written `_vault` here is now `_kexat`. Later decisions changed the IPC conclusion: the core is written in Rust and the Swift app talks to it over a local Unix socket with peer checks, with no XPC and no FFI between them (PD-50, ADR 0044, which supersedes the XPC listeners of ADR 0006). Peer admission over the socket reads the peer audit token and checks the code signature; spike F1/SP-16 gates it and replaces F1/SP-15. The XPC findings below are kept as the research record. The native messaging host findings are out of the first release (PD-48, ADR 0046).

**Owner:** research specialist, macOS isolation and IPC. **Date checked for every source:** 2026-12-06. **Status:** design-phase research, no code written, nothing installed, no experiments run. Only reading (web fetches, local man pages and SDK headers).

## 0. How to read the evidence labels

- **VERIFIED** means I read the raw primary text myself: Apple documentation JSON served by developer.apple.com, Apple's open-source XNU kernel code, local man pages and SDK headers, a WWDC transcript, Apple release notes, an Apple support page.
- **UNVERIFIED** means anything else: web-search summaries, summaries produced by the fetch tool, forum threads I could not open (Apple's developer forums sit behind a bot check and I did not try to get around it), third-party blogs, and any fact from memory. UNVERIFIED items are leads, not facts.
- The local Mac reports `ProductVersion 27.0.1` in `sw_vers`. Local man pages and headers are from that machine. The Apple release notes show macOS 27.3 is in beta as of 2026-12-06.
- XNU source was read from the `main` branch of https://github.com/apple-oss-distributions/xnu. `main` may not match the kernel shipping in any given macOS 27 build. Line numbers below refer to my 2026-12-06 copies and can drift.
- Confidence is high, medium or low for how sure I am the claim is true on a real, current Mac. A VERIFIED source can still carry medium confidence when the code is only half of the story (for example, a kernel check that a closed-source module can tighten further).

## 1. Questions

- Q1. How do we run the Kexat core under its own macOS account, and what exactly does the owner or an administrator have to approve (PD-26, PD-14 step 2)?
- Q2. How do updates work for that core, and what breaks during an update?
- Q3. Which IPC mechanism gives a reliable peer identity between same-user clients (CLI, MCP shim, native-messaging host, GUI app) and a core in another account: XPC or Unix domain sockets?
- Q4. What can a hostile process running as the owner's user do to the clients, the GUI app and the core? (attach and inject, tamper with files, drive the GUI, read files, spoof names, replace binaries)
- Q5. How can the core recognize an "agent session" (PD-03)? Which signals are reliable and which are not?
- Q6. Verdict: what can a same-user client prove to the core, what can the core trust, and what can it not?
- Q7. What does this imply for installation, minimum macOS version and the decisions already made?

## 2. Findings

### 2.1 Daemon, account and approval

**F-01. launchd `UserName` works only for jobs in the privileged system domain, so a separate account means a LaunchDaemon.**
- Evidence: local `man launchd.plist` (macOS 27.0.1): "UserName ... only applicable for services that are loaded into the privileged system domain"; "for agents, the UserName key is ignored". Checked 2026-12-06.
- Confidence: high. VERIFIED.

**F-02. A daemon registered with `SMAppService` does not start until an admin approves it in System Settings. Approval is re-checked implicitly: revoking it returns the job to `requiresApproval`.**
- Evidence: Apple `SMAppService.register()` doc: "the system won't bootstrap the LaunchDaemon until an admin approves the LaunchDaemon in System Preferences. The system bootstraps LaunchDaemons registered with this method and approved by an admin on each subsequent boot." `requiresApproval` doc: also returned "if the user revokes consent". https://developer.apple.com/documentation/servicemanagement/smappservice/register() and .../status-swift.enum/requiresapproval (read through developer.apple.com/tutorials/data JSON), 2026-12-06.
- Evidence: "Updating helper executables" doc: "Launch daemons require authentication by the user because the user is authorizing a system level-process. If the user authorizes the LaunchDaemon, the system approves all the other helper executables present in the app bundle." https://developer.apple.com/documentation/servicemanagement/updating-helper-executables-from-earlier-versions-of-macos, 2026-12-06.
- Evidence: WWDC22 session 10096 transcript: "If your app requires a daemon with elevated permissions, it will require admin approval to enable." https://developer.apple.com/videos/play/wwdc2022/10096/, 2026-12-06.
- Confidence: high. VERIFIED.

**F-03. Nothing I read says SMAppService creates the account named in `UserName`.** The Apple pages describe launch approval only. Creating a local account needs root. The practical routes are a signed installer package whose postinstall script creates the account, or a root-run helper that creates it. A forum answer attributed to Apple DTS reportedly recommends `sysadminctl -roleAccount` with an underscore name and says role-account support is "not particularly strong". I could not open that thread.
- Evidence: absence in the Apple pages above (VERIFIED absence); role-account advice from a search summary of https://developer.apple.com/forums/thread/856568 and /850021 (UNVERIFIED); UID 200 to 400 convention from a third-party page (UNVERIFIED); local `man pkgbuild` confirms packages can carry `preinstall` and `postinstall` scripts (VERIFIED), that they run as root is from memory (UNVERIFIED).
- Confidence: medium that no Apple-documented one-prompt path exists. UNVERIFIED as to the best creation method.
- Consequence: PD-14 step 2 ("approve the Kexat core's separate system account in System Settings") describes an approval that, as far as the documentation shows, only approves launching. See section 5, risk S1.

**F-04. Apps signed by the same team can update each other. Other teams' attempts to modify a notarized app are blocked unless the user allows them in System Settings.**
- Evidence: WWDC22 10096 transcript: "Apps validly signed by the same developer account or team will continue to be able to update each other"; modification by others is blocked and "notify the user that an app wants to manage other apps ... people to System Settings, where they can allow an app to update and modify other apps." 2026-12-06.
- Meaning: the protection of an in-bundle daemon binary in `/Applications` is a user-consent control (App Management), not a Unix permission. Whether a command run from Terminal triggers it, and what happens once the owner has granted Terminal that permission, is untested (see T-04).
- Confidence: high for the quoted behavior. VERIFIED. Scope of enforcement for shell-run tools: UNVERIFIED.

**F-05. `unregister()` terminates a running daemon; `register()` on an already-registered service returns an error.**
- Evidence: Apple `unregister()` and `register()` docs, 2026-12-06. VERIFIED. High.
- Reported update problems (old process keeps running after `register` alone; `unregister` then `register` may need a delay; `kSMErrorInvalidSignature` and "Operation not permitted" after update) come only from search-engine summaries of forum threads 768592, 804561, 795022. UNVERIFIED. Low.
- A blog (theevilbit) reports no new prompt when an approved daemon is unregistered and registered again, on macOS 13 era. UNVERIFIED. Low.

**F-06. Launch constraints let the OS refuse to run a binary unless it matches facts such as team identifier, signing identifier, code-directory hash, validation category, and launch type. launchd tests constraints given in a launchd property list before it starts a daemon.**
- Evidence: Apple "Defining launch environment and library constraints": at `execve` or `posix_spawn` the OS checks the executable's own constraint, the parent's constraint and the responsible process's constraint; `launch-type` value 3 means Launch Services started an app (macOS 14.0 and later); `team-identifier`, `signing-identifier`, `cdhash`, `validation-category` facts exist. https://developer.apple.com/documentation/security/defining-launch-environment-and-library-constraints, 2026-12-06. VERIFIED. High for the text.
- Not established: the plist key name, and whether an SMAppService bundle daemon honors it. My local `launchd.plist` man page does not mention constraints. UNVERIFIED (T-13).
- [corrected in verification] The plist key is `SpawnConstraint`: Apple "Applying launch environment and library constraints" says launchd uses spawn constraints "you define in launchd property list files" and to put them in "the SpawnConstraint key" (https://developer.apple.com/documentation/security/applying-launch-environment-and-library-constraints, checked 2026-12-06). Whether an SMAppService bundle plist honors it is still UNVERIFIED. Two limits the original text missed: a self constraint embedded in the core's own signature does nothing against binary replacement, because a replaced binary simply lacks it; and under option II the plist holding the spawn constraint sits in `Vault.app/Contents/Library/LaunchDaemons/`, inside the same admin-writable bundle as the binary, so it is exactly as tamperable. Launch constraints only add protection under option I (root-owned plist and binary).
- Not established: whether launchd or Background Task Management re-verifies the daemon's code signature at each launch. The prior research also left this open. The theevilbit blog says the BTM database stores a signing requirement string but does not say who enforces it. UNVERIFIED (T-04).

### 2.2 Kernel facts that bound what a same-user process can do

**F-07. A non-root process can signal only processes whose uid matches its own real or saved uid.** So the owner's account cannot kill or stop a core that runs as a different uid. It can kill the GUI, CLI and shim (same uid), which gives denial of service only.
- Evidence: XNU `bsd/kern/kern_sig.c` `cansignal_nomac`, lines about 301 to 366 (root passes, otherwise ruid/uid vs ruid/svuid comparisons). A MAC hook (`mac_proc_check_signal`) runs first and can only restrict further. https://raw.githubusercontent.com/apple-oss-distributions/xnu/main/bsd/kern/kern_sig.c, 2026-12-06. VERIFIED. High.

**F-08. `task_for_pid` is denied by POSIX rules unless the caller is root or the target has the same real, effective and saved uid; AMFI and taskgated then apply on top.** So a same-user process cannot take the task port of a core running as another uid. Against same-uid targets (GUI, CLI) the protection comes from code signing, not from uid.
- Evidence: XNU `bsd/kern/kern_proc.c` `task_for_pid_posix_check` (comment block and body about lines 5585 to 5660) and `task_for_pid` calling `mac_proc_check_get_task` (about line 5780). https://raw.githubusercontent.com/apple-oss-distributions/xnu/main/bsd/kern/kern_proc.c, 2026-12-06. VERIFIED. High.
- Evidence: Apple debugger-entitlement doc: a debugger "can't get the task ports of processes that don't have the Get task allow entitlement, and that are therefore protected by System Integrity Protection"; for a non-root user the debugger entitlement triggers an admin credentials dialog and a 10 hour session. https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.security.cs.debugger, 2026-12-06. VERIFIED. High.
- Rule that follows: release builds of every vault binary must not carry `get-task-allow`, `allow-dyld-environment-variables` or `disable-library-validation`.

**F-09. Hardened Runtime and library validation block DYLD injection and foreign library loading unless the matching exception entitlements are present.**
- Evidence: Apple docs for `com.apple.security.cs.allow-dyld-environment-variables` ("dynamic linker environment variables ... can be used to inject code into your app's process") and `disable-library-validation` (libraries must be Apple-signed or same Team ID by default), and the Hardened Runtime page. https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.security.cs.allow-dyld-environment-variables and .../disable-library-validation and https://developer.apple.com/documentation/security/hardened-runtime, 2026-12-06. VERIFIED. High.

**F-10. What the core, running as a non-root account, can learn about a peer in another account.**
- `csops` status, cdhash, identity, team id, signature blob and entitlement blob operations are explicitly "not restricted to root"; the audit-token variant returns `ESRCH` unless pid and pid version both match. Evidence: XNU `csops_internal` in `bsd/kern/kern_proc.c`, about lines 3539 to 3590. A MAC hook (`mac_proc_check_get_cs_info`) can still restrict. VERIFIED. High that the kernel allows it; medium that nothing in a sandboxed daemon profile blocks it (T-07).
- `proc_pidinfo` for `PROC_PIDT_SHORTBSDINFO`, `PROC_PIDUNIQIDENTIFIERINFO`, `PROC_PIDPATHINFO`, `PROC_PIDCOALITIONINFO` and `PROC_PIDPLATFORMINFO` skips the same-user check; every other flavor, including `PROC_PIDTBSDINFO` (which carries the start time), requires the same uid or a special privilege. Evidence: XNU `bsd/kern/proc_info.c` about lines 2195 to 2215 and `proc_security_policy` about line 3161. VERIFIED. High.
- `sysctl KERN_PROCARGS2` (argv and environment) returns `EINVAL` when caller uid differs from target uid and the caller is not superuser. Evidence: XNU `bsd/kern/kern_sysctl.c` `sysctl_procargsx` about lines 1445 to 1455. VERIFIED. High.
- `PROC_PIDUNIQIDENTIFIERINFO` returns a 64-bit unique id, the parent's unique id, the pid version and the "original parent's pid version, doesn't change if reparented". It appears in the private header `bsd/sys/proc_info_private.h`, not in the public SDK on this Mac. So it is usable only as SPI. Evidence: https://raw.githubusercontent.com/apple-oss-distributions/xnu/main/bsd/sys/proc_info_private.h and local SDK header grep, 2026-12-06. VERIFIED. High that it is SPI.
- Consequence: a core under its own account gets path, name, signing identity, unique ids and parent unique ids of any client, but not the client's argv, environment or start time. Anything richer has to be collected by a same-user signed component.
- [corrected in verification] Start time and parent pid ARE readable across uids. `sysctl` `KERN_PROC_PID` (`kern.proc.pid.<pid>`) is served by `sysctl_prochandle` and `sysdoproc_callback`, which filter by uid only for the `KERN_PROC_UID` and `KERN_PROC_RUID` selectors and have no MAC hook in that path; `fill_user64_externproc` copies `p_starttime` (XNU `bsd/kern/kern_sysctl.c` about lines 810 to 842 and 1196 to 1199, main, checked 2026-12-06). This is how `ps` shows start times of other users' processes. `PROC_PIDT_SHORTBSDINFO` (public, cross-uid) also carries the parent pid. So a public, pid-based ancestor walk with start times exists from the `_kexat` core; only the pid-reuse-safe walk by unique id needs SPI. Second correction: `csops` and `csops_audittoken` have no public prototype in the macOS 27.0 SDK (only a syscall number in `sys/syscall.h`), so they are SPI too; the public route to a peer's signing identity is `SecCodeCopyGuestWithAttributes` (with `kSecGuestAttributePid` or `kSecGuestAttributeAudit`) or `SecCodeCreateWithXPCMessage`, then `SecCodeCopySigningInformation`. argv and environment stay unreadable across uids.

**F-11. An `exec` always changes the process's pid version.** So `(pid, pidversion)` from an audit token identifies one process image; a bare pid does not.
- Evidence: XNU `bsd/kern/kern_exec.c` about lines 7096 to 7105 (new version drawn from a global counter, loop until it differs from the previous one). Public header `bsm/libbsm.h` documents `audit_token_to_pidversion`. VERIFIED. High.
- A 2026 advisory (CVE-2026-24071, Native Instruments Native Access privileged helper) describes an XPC helper that validated the client's signature using its PID, exploitable by PID reuse. Read through a fetch-tool summary of https://www.incibe.es/index.php/en/incibe-cert/early-warning/vulnerabilities/cve-2026-24071. UNVERIFIED. Medium. Pid reuse as a bug class is also described in Samuel Groß's WarCon 2018 slides (not opened). UNVERIFIED.

### 2.3 XPC versus Unix sockets

**F-12. XPC (and `NSXPC*`) can enforce a code-signing requirement on the peer, checked on every message. Failure invalidates the connection.**
- Evidence: `NSXPCConnection.setCodeSigningRequirement(_:)` and `NSXPCListener.setConnectionCodeSigningRequirement(_:)`, both introduced in macOS 13.0: "If new messages don't match the requirement, the connection becomes invalidated"; call before `resume`; malformed requirement is a fatal error in Swift. https://developer.apple.com/documentation/foundation/nsxpcconnection/setcodesigningrequirement(_:) and .../nsxpclistener/setconnectioncodesigningrequirement(_:), 2026-12-06. VERIFIED. High.
- Evidence: C API `xpc_connection_set_peer_requirement` and `xpc_listener_set_peer_requirement`: "All messages received on this connection will be checked"; listener requests that do not match "are dropped"; "Peer sessions created from the listener do not inherit the requirement" (an implementation trap: set the requirement on each accepted connection too). These and `xpc_peer_requirement_create_team_identity`, `..._create_lwcr` (lightweight code requirement) are marked as introduced in macOS 26.0. https://developer.apple.com/documentation/xpc/xpc_listener_set_peer_requirement, 2026-12-06. VERIFIED. High.
- The older C function `xpc_connection_set_peer_code_signing_requirement` (reported as macOS 12) returned an error from the documentation endpoint I used, so its availability is UNVERIFIED.
- [corrected in verification] Now CONFIRMED from the macOS 27.0 SDK header `xpc/connection.h`: `xpc_connection_set_peer_code_signing_requirement` is `__API_AVAILABLE(macos(12.0))`, checks "All messages received on this connection", and drops non-matching listener requests. `xpc/listener.h` adds `xpc_listener_set_peer_code_signing_requirement` at `API_AVAILABLE(macos(14.4))`. Implementation trap the original text got backwards: the NSXPC header says it is "an XPC error to call it more than once", and the C header says calling more than one of the `xpc_connection_set_peer_*_requirement` family on one connection is "a programming error". "Peer sessions created from the listener do not inherit the requirement" is stated only for the macOS 26 `xpc_listener_set_peer_requirement` (session API). So "set on the listener and again on each accepted connection" can fault under NSXPC; see 4.2 item 2 for the fix.
- `SecCodeCreateWithXPCMessage` exists in the Security framework docs, but the availability the JSON reported ("10.0") looks wrong and the abstract was empty. Do not rely on it until read by hand. UNVERIFIED.
- [corrected in verification] It is declared in the public macOS 27.0 SDK header `Security/SecCode.h` (macOS only, inside `#if TARGET_OS_OSX`) and "Creates a SecCode reference to the process that sent the provided XPC message, using the associated audit token". The header carries no version annotation, so the first macOS version is still UNVERIFIED.

**F-13. A client can reach a system-domain Mach service by connecting with the `.privileged` option, and the same API lets the client verify the service's code signature.**
- Evidence: `NSXPCConnection.Options.privileged` ("connecting to a service in the privileged Mach bootstrap (for example, a daemon with a launchd.plist in /Library/LaunchDaemons)"), `init(machServiceName:options:)`, and the example in `setCodeSigningRequirement` where "a client can ensure that the XPC service on the other end ... has a specific entitlement". https://developer.apple.com/documentation/foundation/nsxpcconnection/options/privileged and .../init(machservicename:options:), 2026-12-06. VERIFIED. High.
- Inference (medium): a client that connects without `.privileged` looks the name up in the user's own bootstrap namespace, where a same-user process could register a look-alike service. Always connect privileged and require the core's signature on the client side.

**F-14. For Unix domain sockets, `getpeereid` and `LOCAL_PEERCRED` are connect-time and reliable for uid and gid only. `LOCAL_PEERPID` and `LOCAL_PEERTOKEN` are not connect-time: they report the last process that used the peer socket.**
- Evidence (getpeereid): local `man getpeereid`: credentials are "those of its peer at the time it called connect(2) ... This mechanism is reliable". VERIFIED. High. It gives uid and gid, nothing about code.
- Evidence (token): XNU `bsd/kern/uipc_usrreq.c`, `case LOCAL_PEERTOKEN` about lines 900 to 935: it reads `peerso->last_pid`, calls `proc_find(peerpid)`, then returns the task's current audit token. `bsd/kern/uipc_socket.c` `so_update_last_owner_locked` (line about 400) updates `last_pid` on `sosend`, `soreceive`, `soconnect`, `solisten`, `sobind`. So the "peer" is whichever process most recently did I/O on that socket end, found by pid at query time. A file descriptor inherited by a child or passed with `SCM_RIGHTS` changes the answer. `LOCAL_PEERPID` and `LOCAL_PEEREPID` use the same `last_pid` (or the delegated `e_pid`). https://raw.githubusercontent.com/apple-oss-distributions/xnu/main/bsd/kern/uipc_usrreq.c and .../uipc_socket.c, 2026-12-06. VERIFIED. High that this is what `main` does; medium that it is what the shipping kernel does.
- `LOCAL_PEERTOKEN` is declared in the local SDK `sys/un.h` (value 0x006). VERIFIED.
- Contradiction to flag: search-engine summaries of Apple forum threads (850777 and others) and a project note say the Unix-socket peer identity is "fixed when the peer connects". That holds for uid and gid, not for the pid or token according to the source above. Treat the forum claim as UNVERIFIED and likely wrong for pid and token. Test it (T-05).
- Confidence: high that `getpeereid` is reliable for uid; medium-high that pid and token are racy.

**F-15. launchd can create the Unix socket itself with a chosen owner, group and mode, or a securely generated path.**
- Evidence: local `man launchd.plist`: `Sockets`, `SockPathName`, `SockPathOwner`, `SockPathGroup`, `SockPathMode`, `SecureSocketWithKey`, and `launch_activate_socket(3)`. VERIFIED. High. Useful for an ssh-agent-protocol socket served by a system daemon.

**F-16. Prior art: 1Password verifies the CLI and the desktop app on macOS by code signature over XPC and says apps with accessibility permission "may be able to bypass the authorization prompt" and that administrator rights can reach accounts if the app is unlocked. Its Claude integration states that same-user or admin code execution "can interfere with these protections".**
- Evidence: https://www.1password.dev/cli/app-integration-security/ and https://support.1password.com/1password-claude-security/, read through fetch-tool summaries, 2026-12-06. UNVERIFIED. Medium. It matches the prior doc's quotes.

### 2.4 What a hostile same-user process can do

**F-17. Terminal-run children inherit the terminal's TCC grants through the "responsible process"; a spawn attribute can disclaim responsibility.**
- Evidence: a Qt engineering blog read through a fetch-tool summary (https://www.qt.io/blog/the-curious-case-of-the-responsible-process) and search summaries of Apple DTS posts. UNVERIFIED. Medium.
- Corroborating primary text: the launch-constraints doc says the OS checks "the responsible process's executable" against a constraint, so the OS does track a responsible process (VERIFIED). The function names `responsibility_get_pid_responsible_for_pid` and `responsibility_spawnattrs_setdisclaim` are private (task statement; the Qt blog names the second without saying so). The Endpoint Security message has a public `responsible_token` field (local SDK `EndpointSecurity/ESMessage.h`, line about 274; VERIFIED), but the Endpoint Security entitlement "must request from Apple" (https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.developer.endpoint-security.client, VERIFIED).

**F-18. macOS 27.3 (beta as of 2026-12-06) splits the old Accessibility-style control into "Accessibility" (assistive technology) and "System & App Protection Override", adds a per-app "ask first" option and a menu bar indicator when one app controls another. Existing grants stay in effect.**
- Evidence: Apple macOS 27.3 beta 3 release notes: "A split of Device Control and Data Access into two settings: (1) System & App Protection Override, and (2) Accessibility ... The option for users to configure apps to ask every time ... A transparency indicator when a requesting app is controlling another app ... All app permissions previously granted by users will remain in effect." https://developer.apple.com/documentation/macos-release-notes/macos-27_3-release-notes, 2026-12-06. VERIFIED. High for the text; beta, so details may change.
- Evidence: Apple support page 149699: a Full Disk Access app "can access all of the files on your Mac, including ... data from other user accounts"; an Override app "can fully control your Mac and apps ... see every window ... and capture every keystroke". https://support.apple.com/en-us/149699, 2026-12-06. VERIFIED. High for the text.
- The page does not say whether Full Disk Access defeats Unix 0700 or 0600 permissions on another account's files for a non-root process. This is the first hands-on test (T-01).
- [corrected in verification] The 27.3 transparency indicator is tied to System & App Protection Override only ("when a requesting app is controlling another app using System & App Protection Override"), not to the new Accessibility setting. The same notes and support page 149699 say Override can be scoped to "specific apps" for it to control; the owner should be told to grant agent hosts Override for specific apps that exclude the Kexat app, rather than "bypass system protections". The notes also say Apple will offer entitlements so known Accessibility and Full Disk Access apps keep their old behavior.
- Meaning for this product: an agent that is itself a computer-use app, or runs under a terminal that holds the grant, can drive the Kexat window. It cannot produce a fingerprint (PD-23 rests on the Secure Enclave) but it can do everything around the prompt: open the window, click, read what is shown, time requests.

**F-19. macOS 27 adds default-deny for access to other developer teams' app containers and app group containers, and XProtect may block access to "app data that is commonly targeted".**
- Evidence: macOS 27 release notes: "Accessing files in other developer teams' app data containers and app group containers no longer prompts the user for authorization; such accesses are denied by default and can be managed by the user in Privacy & Security settings." https://developer.apple.com/documentation/macos-release-notes/macos-27-release-notes, 2026-12-06. VERIFIED. High.
- Use: store anything the GUI app keeps in its container, not in a home folder dotfile. It does not stop the owner from granting access.

**F-20. Other same-user abilities, by source quality.**
- Native messaging: user-level host manifests live in the owner's home (`~/Library/Application Support/Google/Chrome/NativeMessagingHosts/` and Chromium equivalents), so any same-user process can add or replace one; the host gets the caller's origin as its first argument and the docs describe no other caller verification. https://developer.chrome.com/docs/extensions/develop/concepts/native-messaging, fetch-tool summary, 2026-12-06. UNVERIFIED. Medium.
- Electron fuses `RunAsNode`, `EnableNodeCliInspectArguments` and `EnableNodeOptionsEnvironmentVariable` default to enabled. https://www.electronjs.org/docs/latest/tutorial/fuses, fetch-tool summary, 2026-12-06. UNVERIFIED. Medium. A GUI built on an unfused Electron runtime can be steered by environment variables or an inspector even when signed.
- Node: `--disable-sigusr1` exists, which implies SIGUSR1 starts a debugging session in a Node process by default. https://nodejs.org/api/cli.html, fetch-tool summary, 2026-12-06. UNVERIFIED. Medium. If an agent host is a Node process, any same-user process may be able to inject code into it, which makes "session" bindings to that host meaningless against a hostile process.
- Claude Code's sandbox is off by default, uses Seatbelt, blocks network except through a proxy, and has `allowUnixSockets` and `allowMachLookup` settings; local MCP servers run outside the sandbox. https://code.claude.com/docs/en/sandboxing, fetch-tool summary, 2026-12-06. UNVERIFIED. Medium. Codex's default `workspace-write` sandbox keeps network off and allows no Unix sockets unless configured (search summary of developers.openai.com/codex/agent-approvals-security). UNVERIFIED. Low. A Kexat CLI run from a sandboxed agent shell may fail to reach any socket or Mach service.
- [corrected in verification] Codex doc read raw (https://developers.openai.com/codex/agent-approvals-security.md, 2026-12-06): network off by default in `workspace-write` is CONFIRMED. The "no Unix sockets unless configured" statement (`unix_sockets` unset means none allowed) belongs to the optional `network_proxy` table, which is itself off by default; it is not a statement about the base sandbox. Whether the base Codex sandbox on macOS blocks Unix sockets or Mach lookups remains UNVERIFIED (T-09).
- Argument 0 and process names are chosen by the caller of `execve`; name checks identify nothing. This is general POSIX knowledge, from memory. UNVERIFIED. High.

### 2.5 Agent session recognition (PD-03)

**F-21. What is reliable, what is not.**
- Reliable per message over XPC (given F-12): the peer's uid, its audit token (pid plus pid version), and a code-signing requirement result. VERIFIED by the doc sentences above.
- [corrected in verification] The core cannot read the audit token through public API. The macOS 27.0 SDK exposes on an XPC connection only `xpc_connection_get_pid`, `_get_euid`, `_get_egid` and `_get_asid` (NSXPC: `processIdentifier`, `effectiveUserIdentifier`, `auditSessionIdentifier`); `auditToken` and `xpc_dictionary_get_audit_token` are absent from the public headers (zero hits). Apple's own header warns the pid "can go stale after the connection is established" because "OS X recycles PIDs". What is reliable per message is the requirement check (done by the system on the audit token internally) and `SecCodeCreateWithXPCMessage`, which resolves the sender by its audit token. euid, egid and asid are connection-time values. Any pid the core uses for attribution is racy (see CVE-2026-24071 in F-11).
- Reliable from a non-root core (F-10): executable path, signing identity and team id of the peer, unique id, parent unique id, pid version.
- Reliable only for honest process trees: parent and ancestor chains. An orphan's parent becomes launchd (the private header comment "doesn't change if reparented" implies reparenting exists; the behavior itself is standard Unix, from memory, UNVERIFIED). `open`, LaunchServices, `launchctl`, `nohup` and double fork all leave the tree. A native-messaging host's parent is the browser, not the agent.
- Not reliable: names, argv, working directory, environment, "who started this", terminal versus app launch, and the responsible process (private API for the user-space answer; Endpoint Security needs an Apple-granted entitlement).
- The agent root process (for example the Claude Code or Codex process) is identifiable only if it has a distinct, stable signing identity. A script run by `node` or `python` shows the interpreter's identity. Whether Claude Code and Codex binaries are signed on macOS was not checked. UNVERIFIED.
- Confidence: high on the split; the unsigned or interpreter case is medium.

## 3. Options compared

### 3.1 Privilege model for the core

| Option | Pros | Cons | Security | Reliability | Performance | Operational cost |
|---|---|---|---|---|---|---|
| A. Root LaunchDaemon, no account | Simple. Can read all peer info (argv, start time). | A core bug is full root. Parses agent-controlled input. | Isolation from the owner's non-root processes equals B. Blast radius much worse. | Fewest moving parts. | Same. | Lowest. |
| B. Dedicated role account (`_kexat`) via LaunchDaemon `UserName` | Least privilege. Unix permissions, signals and `task_for_pid` all block the owner's processes (F-07, F-08). | Account creation needs root and is not covered by SMAppService (F-03). Cannot read peer argv or start time (F-10). Role-account support described as weak (UNVERIFIED). | Best. | Needs persistence tests (upgrade, restore). | Same. | Medium: installer logic, uninstall, recovery on a new Mac (PD-19). |
| C. Root daemon that creates the account, then re-executes as that account before checking in | One SMAppService approval. | Whether XPC or launchd check-in works after a privilege drop is an open DTS question in thread 856568 (UNVERIFIED). Root code stays in the install path. | Good if it works. | Unproven. | Same. | High. |
| D. Per-user LaunchAgent (same uid) | No admin step. | Same uid as agents: no Unix isolation, `task_for_pid` rules gone (F-08). Fails PD-26. | Poor. | Easy. | Same. | Low. |

### 3.2 How the account and core files get installed

| Option | Pros | Cons | Admin prompts | Notes |
|---|---|---|---|---|
| I. Signed, notarized `.pkg`: postinstall creates `_kexat`, installs the core under a root-owned folder, writes a legacy plist in `/Library/LaunchDaemons` | Core binary is root-owned, not in an admin-writable bundle, so replacing it needs root. | Not what PD-24 describes ("downloads the signed app"). Legacy plists get Background Items treatment (UNVERIFIED). Updates need the installer or a root updater. | At least 1 (installer). Possibly a second approval in Login Items (unknown, T-02). | Closest to long-standing practice. |
| II. App with SMAppService daemon (`UserName=_kexat`), account created by a separate root step | Matches PD-24 and Apple's new model. Updates ride on the app. | Core binary sits inside `/Applications/Vault.app`, protected by App Management consent rather than Unix permissions (F-04). Still needs a root step for the account. | At least 2 (approval in Settings plus whatever creates the account), unless option C works. | Needs T-02, T-03, T-04. |

### 3.3 Transport and peer verification

| Option | Pros | Cons | Security | Reliability | Performance | Cost |
|---|---|---|---|---|---|---|
| XPC Mach service in the system domain, requirements on both sides (macOS 13+) | Per-message check of code identity by the system (F-12). Client can verify the core (F-13). Apple's own DTS guidance reportedly prefers it (UNVERIFIED). | Callers must be Mach-capable processes; a sandboxed agent may be refused a Mach lookup (F-20). No ssh-agent protocol. | Best available identity. | Good. Launch on demand. | Low overhead. | Medium. |
| Unix socket plus `getpeereid` | Works for any language, any client, ssh-agent protocol. | Uid only. Token and pid are racy by source (F-14). Sandbox may block it. | Uid only is reliable. | Good. | Low. | Low. |
| Unix socket plus `LOCAL_PEERTOKEN` and manual `SecCode` check | Gives code identity over a socket. | Racy: last user of the socket, not the connector (F-14). Forum assurance contradicted by source. | Weaker than XPC. | Race-prone. | Low. | High to do right. |
| Localhost TCP | Easiest for tooling. | No peer identity. Any local process (and browser page via DNS rebinding) can connect. | Poor. | Good. | Low. | Low. |

### 3.4 Session attribution (PD-03)

| Option | Pros | Cons | Reliability against an honest agent | Against a hostile agent |
|---|---|---|---|---|
| Ancestor walk by unique id from the peer (core side) | No agent cooperation. Pid-reuse safe with unique ids. | Needs SPI flavors (F-10). [corrected in verification] A public pid-based walk with start times exists (`kern.proc.pid`, `PROC_PIDT_SHORTBSDINFO`) but starts from the racy XPC pid and races on pid reuse. Breaks on `open`, reparenting, native-messaging hosts. | Good for MCP shims and CLI started by the agent. | None. Hostile code can leave the tree or stay inside it at will. |
| Session id declared by the agent host and bound to keys, as 1Password does | Works for agents that cooperate. | Only as honest as the agent. | Good. | None. |
| A user-side signed collector (shim or bridge) gathers argv, start time, ancestors and forwards them as advisory claims | Same uid, so it can read more (F-10). Core trusts the collector's code identity, not the data's truth. | More code. | Best label quality. | None, but cannot be forged by a process that only talks to the core. |
| Endpoint Security `responsible_token` | Closest to "who started this". | Apple-granted entitlement, system extension, extra consent. | Good. | Still cannot say who is driving. |

## 4. Recommendation

### 4.1 Verdict on client identity

- **What the core can trust, per message:** the kernel-attested uid; the audit token (pid and pid version) [corrected in verification: the audit token is used by the system for the requirement check and by `SecCodeCreateWithXPCMessage`, but is not readable through public API; the readable pid is racy, see F-21]; and, through the XPC requirement, that the sender is an unmodified, hardened, Kexat-team binary of a named signing identifier running as uid N. Combined with F-08 and F-09, an unsigned program and a modified copy of a vault binary cannot speak the protocol.
- **What the core cannot trust:** the arguments, environment, files and standard input given to that binary; who launched it; why; and any session claim. Any process of the owner can run the genuine signed CLI with any input. So a signed CLI proves "this is the real CLI", not "the owner's agent is behind it".
- **Consequence:** code signing is a filter that keeps non-vault programs off the protocol and keeps the GUI's approval path separate from the agent-facing path. It is not a barrier against an agent that runs the genuine CLI. Sessions are labels. This agrees with PD-03 and goes further: no per-session counter, approval scope or limit may be treated as a security boundary. The limits that hold against a hostile same-user agent are the ones that do not depend on identifying it: the Secure Enclave signature over Kexat's own request text (PD-23), the Kexat-wide cut-off (PD-07), owner-recorded places of use (PD-08, PD-25) and Never secrets (PD-10).

### 4.2 Architecture

1. **Core as a LaunchDaemon under a role account** (option B), with the account and core installed in a way that leaves the core binary root-owned (option I) if the maintainers accept a `.pkg`. If the maintainers keep the app-only install (PD-24), use option II and treat the bundle as protected only by consent (see S2). Do not ship option A or D. Option C only if T-02 shows it works.
2. **One XPC Mach service in the system domain.** Core: set the listener requirement and set it again on each accepted connection (F-12 trap). Clients: connect with `.privileged` and require the core's team and identifier. Split peer classes by signing identifier: GUI (the only class allowed to submit approval signatures and owner actions), CLI and MCP shim (requests only), native-messaging host (requests and fill results for outstanding request nonces only). The core never lets an agent-facing class perform an owner action, whatever the message says.
   - [corrected in verification] Do not set the requirement twice on one connection: NSXPC calls it an XPC error and the C API a programming error (F-12). Instead advertise one Mach service name per peer class in the daemon plist's `MachServices` dictionary (it takes several names, per `man launchd.plist`), and set exactly one requirement on each listener: GUI listener requires the GUI's identifier, request listener requires CLI or shim, fill listener requires the native-messaging host. The peer class then comes from which listener accepted the connection, never from a pid. If the C `xpc_listener` and session API is used instead, set the requirement on each peer session with `xpc_session_set_peer_code_signing_requirement` (macOS 14.4) or `xpc_session_set_peer_requirement` (macOS 26), both in SDK `xpc/session.h`, because the macOS 26 listener header says sessions do not inherit it.
   - [added in verification] On every connection also check `euid` equals the owner uid recorded at install. The service sits in the system bootstrap, so any other local account (fast user switching, a second admin, a guest) can look it up and run the genuine signed CLI. Record `asid` (audit session id, connection-time) for the log; a connection from an SSH login session has a different asid from the console session.
3. **ssh-agent protocol and other socket-only tools:** a small signed user-side bridge serves the Unix socket and forwards over XPC, so the core still sees a verified XPC peer. The bridge reads the socket peer's uid (reliable) and gathers advisory claims (pid, path, ancestors) itself because it shares the uid (F-10). Alternative if a bridge is rejected: launchd-created socket owned by the owner's uid and mode 0600 (F-15), peer checked by `getpeereid` only.
4. **Session attribution:** advisory only. Use an MCP-shim-declared session id plus the shim's own ancestor walk (unique id based, SPI) to name the agent program and start time in the popup. If the agent root cannot be found, label the request "unknown program" and treat it as its own session. Never infer safety from it.
5. **Hardening of vault binaries:** Hardened Runtime; no `get-task-allow`, no DYLD environment entitlement, no library-validation exception in release; launch constraints on the core (self: team id and signing identifier) and the GUI (launch type 3) if T-13 confirms launchd and LaunchServices honor them. Native GUI (Swift and AppKit); no Electron runtime unless the fuses in F-20 are off and ASAR integrity is on. Native-messaging host and CLI are tiny and keep no secrets.
   - [corrected in verification] Launch constraints protect the core only under option I. Under option II both the binary and the plist carrying `SpawnConstraint` live inside the admin-writable bundle (F-06), so a process able to replace one can replace both.
   - [added in verification] Same-team bundle writes: Apple's `NSUpdateSecurityPolicy` doc says macOS lets apps sharing the Team ID modify the bundle by default (https://developer.apple.com/documentation/bundleresources/information-property-list/nsupdatesecuritypolicy, 2026-12-06). Every vault binary an agent can run (CLI, shim, native-messaging host) is therefore a potential confused deputy that bypasses App Management. Rule: no agent-runnable vault binary ever writes to a caller-chosen path, extracts archives, or runs an updater. Whether `NSUpdateSecurityPolicy` `AllowProcesses` can narrow the same-team default to the updater only is UNVERIFIED.
   - [added in verification] The GUI performs no action from launch arguments, URL schemes, Apple Events or services; these are same-user injection channels into the one class allowed to submit approvals.
6. **Minimum OS:** macOS 13 for SMAppService daemons and NSXPC requirements; macOS 14 if launch-type constraints are used; the `xpc_*_peer_requirement` family (macOS 26) is optional. This is a maintainer decision (below).
   - [corrected in verification] macOS 13 and 14 no longer receive security updates: Apple's security releases page lists the 9 Nov 2026 fixes for macOS 27.2.1, Tahoe 26.7.3 and Sequoia 15.8.3 only (https://support.apple.com/en-us/100100, checked 2026-12-06). A secrets vault should not support an OS without security fixes, so the floor should be macOS 15, which already has everything needed (SMAppService, NSXPC requirements, launch type 3, `xpc_listener_set_peer_code_signing_requirement` from 14.4). The same page lists macOS 27 for Apple silicon Macs only; Intel Macs top out at an older release, so the floor decides whether Intel Macs are supported.
7. **Updates:** treat a core restart as the normal result of an update (consistent with PD-04: Kexat is locked after every start). Ship updates so the core is unregistered and registered, or killed and restarted by the new app version, and test the approval, signature and process-state outcome (T-03). Agents see "vault locked" during and after.

### 4.3 Rejected alternatives and why

- **Unix socket as the main transport:** the only reliable peer facts are uid and gid; pid and token are racy by source (F-14).
- **Localhost TCP:** no peer identity at all.
- **Per-user LaunchAgent core:** same uid as the agents; fails PD-26 and F-08.
- **Root daemon without an account:** same isolation from the owner, larger blast radius.
- **Endpoint Security for session attribution:** an Apple-granted entitlement, a system extension and an extra consent step, and it still cannot say who is driving. Revisit only if session labels become a product need.
- **Trusting forum folklore that socket peer identity is fixed at connect:** contradicted by the source in F-14.
- **Treating the responsible process as input:** private user-space API; spawn attribute can disclaim it (UNVERIFIED).

## 5. Systemic risks (could invalidate the architecture)

- **S1. The one-admin-step premise.** SMAppService approves launching; it does not create `_kexat`. Creating the account, the install location and the approval may cost two admin authentications, or force a `.pkg`. PD-14 step 2 and PD-26 as worded are unproven. An owner typing an admin password during an agent-driven setup is also the fake-dialog pattern the prior research flagged.
- **S2. In-bundle core and admin rights.** The owner is normally an admin, the app bundle is admin-writable, and its protection is a consent prompt (F-04). If the owner grants a terminal or agent host "App Management" or an override permission, a hostile process may replace the core binary. Whether launchd or BTM then refuses to launch a binary that no longer matches the team (F-06) is unknown. If it does not, option I (root-owned core) is required.
- **S3. Full Disk Access may reach other accounts' files.** Apple's page says a Full Disk Access app can reach "data from other user accounts" (F-18). If that includes the core's 0600 state, the separate account protects nothing against agent hosts that hold Full Disk Access. This is the first test.
- **S4. Root is out of reach of the whole design.** A process that gets the owner's password (phishing, sudo with Touch ID, a habitual prompt) can edit the core's files, the launchd plist and the BTM database. Not defensible; must be stated plainly in user documentation.
- **S5. GUI control.** Terminals, agent hosts and computer-use agents hold Accessibility or, from 27.3, Override. They can drive the Kexat window, read its text, and time requests next to an expected Touch ID prompt. The Enclave signature (PD-23) covers the fingerprint only; the popup text integrity and the "which window is real" question stay open. 27.3 "ask first" and the indicator help only if the owner picks them; existing grants carry over (F-18).
- **S6. Client identity is not principal identity.** Any hostile same-user process can run the genuine signed CLI. Sessions are labels. Any requirement, test or marketing line that implies Kexat knows which agent or person is behind a request is false.
- **S7. Update and restart behavior of an SMAppService daemon is unproven.** Forum reports of stuck old processes, needing a delay, or signature errors (F-05, UNVERIFIED) would mean agents see a locked vault after updates (PD-04) or a stuck old core.
- **S8. Sandboxed agents.** If Claude Code's sandbox (off by default) or Codex's default sandbox (UNVERIFIED) blocks Mach lookups and sockets, the agent cannot reach the CLI path. MCP over stdio (server process outside the sandbox for Claude Code) is the likely working route; Codex is unverified.
- **S9. Browser path.** The user-level native-messaging manifest folder is writable by the owner's account (F-20), and an agent that drives the browser through its debugging protocol may be able to call the extension. The host's signature then proves the host, not the caller. Fill results must be bound to outstanding request nonces; nothing the host says may widen what a request is allowed to do. (The browser specialist owns the details.)
- **S10. OS drift.** Permission model changes in macOS 27.3 (beta), 27's container protections, the macOS 26 XPC peer-requirement APIs. The design must not depend on the exact behavior of any one of them. A kernel `main` branch is not the shipping kernel.
- **S11. Role accounts are lightly supported.** DTS reportedly calls the concept "pretty much deprecated" (UNVERIFIED). Account survival across major upgrades, Migration Assistant, Time Machine restore, and the recovery flow on a new Mac (PD-19) must be proven.

## 6. Open items needing a hands-on test on a real Mac

Describe-only. None of these has been run.

- **T-01. Full Disk Access and other-account files.** Create a role account with a 0700 folder and a 0600 file. From a terminal with Full Disk Access, and separately with 27.3 "System & App Protection Override" if available, try to list, read, rename and delete them as a non-root owner process. Expect denial; any success ends option B's value against hosts with those grants.
- **T-02. Approval and account-creation flow.** On a clean Mac with an admin user and a standard-user variant: register a bundle LaunchDaemon with `UserName` set to a nonexistent account, to an account created by a pkg postinstall, and to one created by a root bootstrap daemon. Count every password or Touch ID prompt, every Settings toggle, and the final `SMAppService.status`. Check what appears for a legacy plist installed by a pkg. Test option C (privilege drop then XPC check-in).
- **T-03. Update path.** Replace the app with a newer signed version via the app itself and via the installer. After each, record daemon status, whether the old process survives, whether re-approval is asked, the behavior of `unregister` then `register` with and without a delay, and `kSMErrorInvalidSignature` cases. Include replacing the app while the daemon is running and across a reboot.
- **T-04. Bundle tamper.** As the owner, from Terminal with default permissions and again after granting Terminal App Management, overwrite the core binary inside `/Applications/Vault.app`. Reboot and see whether launchd starts it, whether BTM or launchd checks the signature, and whether a launch constraint (team id) stops it. Repeat for a root-owned core installed under `/Library`.
- **T-05. Socket peer token race.** Server accepts, calls `getsockopt(LOCAL_PEERTOKEN)` and `LOCAL_PEERCRED`. Client A connects, then passes the descriptor by `SCM_RIGHTS` (and separately by `fork` and `exec`) to signed client B, which sends one byte. Record what the server reports before and after each step.
- **T-06. XPC requirement matrix.** Against the core's requirement, try: unsigned binary; ad-hoc signed; another team; the genuine CLI copied to another path; the genuine CLI under `DYLD_INSERT_LIBRARIES`; a re-signed copy with `get-task-allow`; the genuine CLI under `lldb`; a user-domain process registering the same service name while the client forgets `.privileged`. Also try passing an accepted connection to another process.
- **T-07. What the core sees.** From `_kexat`, for a client started by Terminal, by `open`, by `launchctl`, by `nohup` and double fork, and by an MCP stdio shim under a Node host: call `proc_pidpath`, the `csops` identity and team id operations with the audit token, `PROC_PIDT_SHORTBSDINFO`, the private unique-id flavor, `sysctl kern.proc.pid` for start time, and note the coalition and any responsible-process hint. Record which attribution survives each launch method and whether disclaiming responsibility changes anything.
- **T-08. GUI driving.** With Accessibility granted to a terminal (pre-27.3 behavior) and with 27.3 Override in "ask first", check whether synthetic clicks activate the popup's buttons, whether text can be read from the window, whether `sharingType` and secure input stop screenshots and keystroke capture, and whether the owner is told.
- **T-09. Agent sandboxes.** Run the Kexat CLI and MCP shim from Claude Code with sandbox on and off, and from Codex with default settings, and record whether the Mach lookup and any Unix socket succeed, and which settings fix it.
- **T-10. Native-messaging precedence and hijack.** In Chrome and Ego Lite, determine whether the user-level or the `/Library` manifest wins; place a wrapper host at the user level that logs the genuine host's stdin and stdout; check that the caller origin argument is the only caller information the host gets.
- **T-11. Hostile attach.** As the owner, try `lldb` attach, `task_for_pid`, `ptrace`, and `DYLD_INSERT_LIBRARIES` against the hardened GUI and CLI built without `get-task-allow`; then repeat with a debugger entitlement and note the admin dialog and 10-hour window.
- **T-12. SIGUSR1 on Node hosts.** Send SIGUSR1 to a running Node-based agent host as a different process of the same user and check whether an inspector opens on localhost.
- **T-13. Launch constraints.** [corrected in verification: the key is `SpawnConstraint`, see F-06] Find the launchd plist key for launch constraints, test whether an SMAppService bundle daemon honors it, and test a GUI constraint with `launch-type` 3 against direct `exec` from a shell and against `open -a`.
- **T-14. Role account lifecycle.** UID choice and conflicts, hidden from the login window, survival of macOS major upgrades, Migration Assistant and Time Machine restores, FileVault and fast user switching, and the PD-19 new-Mac recovery path.
- **T-15. Locked screen and other sessions.** While the screen is locked and while another user is logged in via fast user switching, confirm the daemon runs and the owner's CLI reaches it (D-07 Free secrets while locked).

## 7. Sources

All checked 2026-12-06. Tag shows how I read it.

**Apple documentation (read as raw JSON from developer.apple.com/tutorials/data, VERIFIED):**
- https://developer.apple.com/documentation/servicemanagement/smappservice (and /register(), /unregister(), /status-swift.enum/requiresapproval)
- https://developer.apple.com/documentation/servicemanagement/updating-helper-executables-from-earlier-versions-of-macos
- https://developer.apple.com/documentation/foundation/nsxpcconnection/setcodesigningrequirement(_:)
- https://developer.apple.com/documentation/foundation/nsxpclistener/setconnectioncodesigningrequirement(_:)
- https://developer.apple.com/documentation/foundation/nsxpcconnection/options/privileged
- https://developer.apple.com/documentation/foundation/nsxpcconnection/init(machservicename:options:)
- https://developer.apple.com/documentation/xpc/xpc_connection_set_peer_requirement
- https://developer.apple.com/documentation/xpc/xpc_listener_set_peer_requirement
- https://developer.apple.com/documentation/xpc/xpc_peer_requirement_create_team_identity
- https://developer.apple.com/documentation/xpc/xpc_peer_requirement_create_lwcr
- https://developer.apple.com/documentation/security/defining-launch-environment-and-library-constraints
- https://developer.apple.com/documentation/security/hardened-runtime
- https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.security.cs.debugger
- https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.security.cs.allow-dyld-environment-variables
- https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.security.cs.disable-library-validation
- https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.developer.endpoint-security.client
- https://developer.apple.com/documentation/security/seccodecopyguestwithattributes(_:_:_:_:) and /seccodecheckvalidity(_:_:_:) (read, not relied on)
- https://developer.apple.com/documentation/macos-release-notes/macos-27-release-notes and /macos-27_3-release-notes (beta)

**Apple other (VERIFIED):**
- https://developer.apple.com/videos/play/wwdc2022/10096/ (WWDC22 "What's new in privacy", transcript)
- https://support.apple.com/en-us/149699 (Full Disk Access and System & App Protection Override)
- Local on the dev Mac (macOS 27.0.1): `man launchd.plist`, `man getpeereid`, `man 4 unix`, `man taskgated`, `man pkgbuild`; SDK headers `sys/un.h`, `sys/proc_info.h`, `libproc.h`, `bsm/libbsm.h`, `EndpointSecurity/ESMessage.h`

**XNU source, branch main (VERIFIED, may differ from shipping kernel):**
- https://github.com/apple-oss-distributions/xnu: `bsd/kern/kern_sig.c`, `bsd/kern/kern_proc.c`, `bsd/kern/kern_exec.c`, `bsd/kern/kern_sysctl.c`, `bsd/kern/proc_info.c`, `bsd/kern/uipc_usrreq.c`, `bsd/kern/uipc_socket.c`, `bsd/sys/proc_info_private.h`

**Read only through summaries or search (UNVERIFIED leads):**
- https://developer.apple.com/forums/thread/850777, /842442, /853041, /845644, /857679, /74498, /856568, /850021, /768592, /804561, /795022, /783539 (Apple developer forums: not opened, behind a bot check)
- https://theevilbit.github.io/posts/smappservice
- https://www.qt.io/blog/the-curious-case-of-the-responsible-process
- https://www.incibe.es/index.php/en/incibe-cert/early-warning/vulnerabilities/cve-2026-24071
- https://saelo.github.io/presentations/warcon18_dont_trust_the_pid.pdf and https://objective-see.org/blog/blog_0x41.html (named by search; not opened)
- https://developer.chrome.com/docs/extensions/develop/concepts/native-messaging
- https://code.claude.com/docs/en/sandboxing
- https://developers.openai.com/codex/agent-approvals-security.md
- https://www.electronjs.org/docs/latest/tutorial/fuses
- https://nodejs.org/api/cli.html
- https://www.1password.dev/cli/app-integration-security/ and https://support.1password.com/1password-claude-security/
- https://lapcatsoftware.com/articles/2026/12/2.html (macOS 27.3 permission UI, secondary)

**Earlier project documents used as context:** `docs/product/PRD.md` section 0 (PD-01 to PD-28), earlier project research on OQ-01 and OQ-04.

## 8 Independent verification (2026-12-06)

**Reviewer:** independent fact-checker and red-team reviewer. **Method:** every claim below was re-read from a fresh primary source on 2026-12-06: Apple documentation JSON from `developer.apple.com/tutorials/data`, the macOS 27.0 SDK headers on this Mac (`/Library/Developer/CommandLineTools/SDKs/MacOSX27.0.sdk`), local man pages, XNU `main` from `raw.githubusercontent.com/apple-oss-distributions/xnu`, the NVD API, and raw project docs for Electron, Node, Chrome, Claude Code, Codex and 1Password. Nothing was run on the machine beyond reading. Inline fixes in sections 2 to 6 are marked "[corrected in verification]" or "[added in verification]".

**Verdict:** the core of R1 holds. Role-account LaunchDaemon plus XPC with code-signing requirements is the right direction, and the main security conclusions (uid boundary from F-07 and F-08, racy socket peer tokens in F-14, "client identity is not principal identity" in S6) are confirmed from source. Three statements were wrong and one implementation instruction was harmful: the audit token is not readable through public API (F-21, 4.1), start time is readable across uids (F-10), the launch-constraint key is known and launch constraints do not help under option II (F-06), and "set the requirement again on each accepted connection" is an error under NSXPC (F-12, 4.2 item 2). R1 also missed one systemic constraint (a daemon cannot use the Secure Enclave or Touch ID) and several attacks listed in 8.2.

### 8.1 Checked claims

| # | Claim (R1 ref) | Verdict | Primary source checked 2026-12-06 | Note |
|---|---|---|---|---|
| 1 | `UserName` only applies in the privileged system domain; ignored for agents (F-01) | CONFIRMED | local `man launchd.plist` (macOS 27.0.1), `UserName` entry and `InitGroups` entry | Both quoted sentences exist. |
| 2 | SMAppService daemon waits for admin approval; `requiresApproval` also on revoke; "Launch daemons require authentication by the user" (F-02) | CONFIRMED | developer.apple.com/documentation/servicemanagement/smappservice/register(), .../status-swift.enum/requiresapproval, .../updating-helper-executables-from-earlier-versions-of-macos | Approval is for launching only; nothing about account creation (F-03 stands). |
| 3 | `unregister()` terminates a running daemon; `register()` on a registered service errors (F-05) | CONFIRMED | .../smappservice/unregister(), .../register() | |
| 4 | Same-team apps can update each other; others blocked with App Management prompt (F-04) | CONFIRMED | developer.apple.com/videos/play/wwdc2022/10096/ transcript | New: `NSUpdateSecurityPolicy` (developer.apple.com/documentation/bundleresources/information-property-list/nsupdatesecuritypolicy) confirms the same-Team-ID default, which makes agent-runnable vault binaries confused deputies (8.2 A2). |
| 5 | Launch constraint facts; `launch-type` 3 set by Launch Services from macOS 14.0 (F-06) | CONFIRMED | developer.apple.com/documentation/security/defining-launch-environment-and-library-constraints | |
| 6 | launchd plist key for constraints unknown (F-06, T-13) | CORRECTED | developer.apple.com/documentation/security/applying-launch-environment-and-library-constraints | Key is `SpawnConstraint`. Under option II the plist is inside the tamperable bundle. |
| 7 | Non-root can signal only same ruid/svuid targets (F-07) | CONFIRMED | XNU `bsd/kern/kern_sig.c` `cansignal_nomac` lines 301 to 366 | Extra rule: same-session SIGCONT allowed; irrelevant across accounts. |
| 8 | `task_for_pid` POSIX check: root, or target ruid, euid, svuid equal caller (F-08) | CONFIRMED | XNU `bsd/kern/kern_proc.c` `task_for_pid_posix_check` lines 5602 to 5652 | |
| 9 | Debugger entitlement: no task port for processes without get-task-allow; admin dialog and 10-hour session (F-08) | CONFIRMED | developer.apple.com/documentation/bundleresources/entitlements/com.apple.security.cs.debugger | |
| 10 | `csops` identity, team id, cdhash etc. not restricted to root; audit-token variant checks pid and pid version (F-10) | CONFIRMED (kernel) / CORRECTED (usability) | XNU `kern_proc.c` lines 3562 to 3599; SDK grep | No public `csops` prototype in the 27.0 SDK: it is SPI. Public route: `SecCodeCopyGuestWithAttributes` or `SecCodeCreateWithXPCMessage`. |
| 11 | `proc_pidinfo` flavors that skip the same-user check (F-10) | CONFIRMED | XNU `bsd/kern/proc_info.c` lines 2196 to 2207 and `proc_security_policy` 3161 to 3200 | MAC hook runs first. |
| 12 | `KERN_PROCARGS2` refused across uids for non-root (F-10) | CONFIRMED | XNU `kern_sysctl.c` lines 1449 to 1453 | |
| 13 | Core cannot read a client's start time (F-10, 3.4) | CORRECTED | XNU `kern_sysctl.c` `sysdoproc_callback` 810 to 842, `fill_user64_externproc` 1196 to 1199 | `kern.proc.pid.<pid>` returns `p_starttime` and parent pid across uids. PD-03 popup data is reachable from the core, but pid-based. |
| 14 | `PROC_PIDUNIQIDENTIFIERINFO` is SPI (F-10) | CONFIRMED | SDK `sys/proc_info.h` grep (only `PROC_PIDT_SHORTBSDINFO` public) | |
| 15 | exec always changes pid version (F-11) | CONFIRMED | XNU `kern_exec.c` lines 7099 to 7104 | |
| 16 | CVE-2026-24071: XPC helper checked signature by pid (F-11) | CONFIRMED | NVD API `services.nvd.nist.gov/rest/json/cves/2.0?cveId=CVE-2026-24071` (published 2026-02-02) | Text names `_xpc_connection_get_pid` and PID reuse. |
| 17 | NSXPC `setCodeSigningRequirement` and `setConnectionCodeSigningRequirement`, macOS 13.0, invalidate on mismatch (F-12) | CONFIRMED | SDK `Foundation.framework/Headers/NSXPCConnection.h` lines 153 to 155, 212 to 214 | Header: "it is an XPC error to call it more than once". |
| 18 | `xpc_connection_set_peer_code_signing_requirement` availability (F-12) | CORRECTED (was UNVERIFIED) | SDK `xpc/connection.h` | macOS 12.0. Also `xpc_listener_set_peer_code_signing_requirement` macOS 14.4 (not in R1). |
| 19 | `xpc_*_set_peer_requirement` family macOS 26; "Peer sessions ... do not inherit" (F-12) | CONFIRMED | SDK `xpc/listener.h`, `xpc/connection.h`, `xpc/peer_requirement.h` | The non-inherit sentence applies only to the macOS 26 listener and session API. |
| 20 | Set requirement on listener and again on each accepted connection (4.2 item 2) | CORRECTED | same headers | Inferred from headers: a second set on one connection is an error, so a second set on an accepted NSXPC connection likely faults if the listener requirement already applied one. Whether the listener requirement sets one on each accepted connection is not stated. Use one Mach service per peer class either way. For the C session API, `xpc_session_set_peer_code_signing_requirement` (macOS 14.4) and `xpc_session_set_peer_requirement` (macOS 26) exist in `xpc/session.h`. |
| 20a | `PROC_PIDT_SHORTBSDINFO` carries parent pid; `LOCAL_PEERTOKEN` value 0x006 (F-10, F-14) | CONFIRMED | SDK `sys/proc_info.h` line 87 `pbsi_ppid`; SDK `sys/un.h` line 93 | |
| 20b | Hardened Runtime blocks DYLD environment injection and foreign libraries unless exception entitlements are present (F-09) | CONFIRMED | developer.apple.com/documentation/bundleresources/entitlements/com.apple.security.cs.allow-dyld-environment-variables and .../com.apple.security.cs.disable-library-validation | Library validation allows only Apple-signed or same-Team-ID code; Gatekeeper runs extra checks when it is disabled. |
| 21 | Core can read the peer's audit token per message (F-21, 4.1) | CORRECTED | SDK `xpc/*.h` and `NSXPCConnection.h`: zero hits for `audit_token`/`auditToken` | Public: pid (racy per Apple's own header), euid, egid, asid. |
| 22 | `SecCodeCreateWithXPCMessage` availability unclear (F-12) | CORRECTED (partly) | SDK `Security/SecCode.h` lines 193 to 211 | Public, macOS only, resolves by audit token. First OS version still UNVERIFIED. |
| 23 | `NSXPCConnection.Options.privileged` for system-domain daemons (F-13) | CONFIRMED | developer.apple.com/documentation/foundation/nsxpcconnection/options/privileged | |
| 24 | `LOCAL_PEERTOKEN`, `LOCAL_PEERPID` use the socket's `last_pid`, updated on I/O (F-14) | CONFIRMED | XNU `uipc_usrreq.c` lines 851 to 935; `uipc_socket.c` `so_update_last_owner_locked` 400 to 423 | Worse than stated: `LOCAL_PEERTOKEN` calls `proc_find(last_pid)` at query time, so after the peer exits a reused pid yields an unrelated process's token. |
| 25 | `getpeereid` connect-time and reliable (F-14) | CONFIRMED | local `man getpeereid` | |
| 26 | launchd `Sockets` keys `SockPathOwner`, `SockPathMode`, `SecureSocketWithKey` (F-15) | CONFIRMED | local `man launchd.plist` lines 612 to 629 | |
| 27 | 1Password uses XPC and code-signature checks; accessibility apps may bypass the prompt (F-16) | CONFIRMED | raw HTML of https://www.1password.dev/cli/app-integration-security/ | On macOS the XPC server is the "1Password Browser Helper", relaying between CLI and app. The Unix-socket plus set-gid text on that page is the Linux design. |
| 28 | macOS 27.3 beta splits Override and Accessibility, ask-every-time, indicator, grants kept (F-18) | CONFIRMED with correction | developer.apple.com/documentation/macos-release-notes/macos-27_3-release-notes | Indicator applies to Override only. Override can be scoped to specific apps. |
| 29 | Support 149699: Full Disk Access reaches "data from other user accounts"; Override can "capture every keystroke" (F-18) | CONFIRMED | https://support.apple.com/en-us/149699 | Whether this beats Unix permissions for a non-root process: UNVERIFIED (T-01). |
| 30 | macOS 27 default-deny for other teams' containers; XProtect restriction (F-19) | CONFIRMED | developer.apple.com/documentation/macos-release-notes/macos-27-release-notes (161835690, 178668601) | Same notes: "launchd no longer supports loading launchd property list files with the quarantine extended attribute" (166415497); see 8.2 A6. |
| 31 | Native-messaging user manifest paths; caller origin is first argument (F-20) | CONFIRMED | raw HTML of https://developer.chrome.com/docs/extensions/develop/concepts/native-messaging | No other caller identity is described. |
| 32 | Electron fuses `runAsNode`, `nodeOptions`, `nodeCliInspect` default Enabled (F-20) | CONFIRMED | https://raw.githubusercontent.com/electron/electron/main/docs/tutorial/fuses.md | ASAR integrity and `onlyLoadAppFromAsar` default Disabled. |
| 33 | Node `--disable-sigusr1` exists (F-20) | CONFIRMED | https://raw.githubusercontent.com/nodejs/node/main/doc/api/cli.md | Added v23.7.0 and v22.14.0; stable in v24.8.0 and v22.20.0. Whether today's Claude Code or Codex host is a Node process: UNVERIFIED. |
| 34 | Claude Code sandbox off by default, Seatbelt, MCP servers outside, `allowUnixSockets`/`allowMachLookup` (F-20) | CONFIRMED | https://code.claude.com/docs/en/sandboxing.md | |
| 35 | Codex default sandbox blocks network and Unix sockets (F-20) | CORRECTED | https://developers.openai.com/codex/agent-approvals-security.md | Network off: confirmed. Unix-socket allowlist is in the opt-in `network_proxy`; base behavior UNVERIFIED. |
| 36 | macOS 13 as minimum OS (4.2 item 6) | CORRECTED | https://support.apple.com/en-us/100100 | Only 27, 26 and 15 got the 9 Nov 2026 security fixes. Floor should be macOS 15. |
| 37 | Data protection keychain, Secure Enclave keys and biometric items are not available to a launchd daemon (not in R1) | CONFIRMED (new) | developer.apple.com/documentation/technotes/tn3137-on-mac-keychains | "You can't use it, for example, from a launchd daemon"; SE keys and biometric protection require it. |
| 38 | Role-account creation advice, `sysadminctl -roleAccount`, "pretty much deprecated" (F-03, S11) | UNVERIFIED | Apple forums still not opened | Not re-tried. |
| 39 | Responsible-process inheritance and disclaim attribute (F-17) | UNVERIFIED | private API; no primary source found | |

### 8.2 Challenges

**Strongest alternative.** A same-uid core (per-user LaunchAgent or the GUI itself) that keeps its data in its app-group container and its keys in the data protection keychain under Kexat's access group, with Secure Enclave wrapping. Pros: no role account (removes S1 and S11), one fewer admin step, direct Secure Enclave and Touch ID access in the same process, matches PD-24's app-only install, and macOS 27 already denies other teams' processes access to that container by default (F-19). Cons: same uid as agents, so `task_for_pid` and signals are no longer blocked by uid (protection rests on Hardened Runtime alone), any same-user process can delete or corrupt the files (DoS, which PD-26's "change or delete" forbids), the container protection is a user-manageable TCC setting, and it inherits the same Full Disk Access hole as option B. Verdict: option B still wins on PD-26's "change or delete", but the margin on "read" depends on T-01 and on R5's key design together. If T-01 shows Full Disk Access reads another account's 0600 files and the core uses a policy gate (A1), option B's read protection is weaker than the alternative's, whose key sits in the data protection keychain or Secure Enclave that Full Disk Access cannot read; only delete protection would then favor option B. With a crypto gate, both designs keep the data key out of reach of file reads. Run T-01 before any installer work and decide it jointly with R5.

A second alternative worth adopting inside option B: privilege separation. The `_kexat` core keeps storage and policy; parsing of agent-supplied input (requests, imports, Bitwarden export, HTTP for the middleman) runs in a separate sandboxed process with no file access, as OpenSSH does. A parser bug then cannot read the vault files.

**Attacks and failure modes R1 missed.**
- **A1. Daemon cannot hold Secure Enclave keys or prompt Touch ID (systemic).** TN3137: the data protection keychain is unavailable to a launchd daemon, and Secure Enclave keys and biometric protection need it. So every Touch ID operation (approval signing for PD-23, the unlock for PD-04) happens in the GUI, which runs as the owner's uid next to the agents. The core can only verify signatures with a pinned public key. For PD-04 there are two shapes, and R1 cannot choose between them: a policy gate (the core keeps its own data key in a `_kexat` 0600 file and refuses service until it sees a valid Secure Enclave signed unlock from the pinned GUI key; no key material crosses, but the data key at rest is protected only by Unix permissions) or a crypto gate (the data key is wrapped by a Secure Enclave key in the GUI; unwrapped key material crosses from a same-uid process to the core). Either way the Touch ID trust anchor sits in the agents' uid. Consistent with PD-23. R2 and R5 own the design; R1's isolation story must not imply the core does any of this itself. Confidence medium-high (TN3137 is explicit; the CryptoKit non-keychain Secure Enclave path was not checked).
- **A2. Same-team confused deputy against the bundle.** macOS lets binaries with Kexat's Team ID write into the Kexat bundle by default (`NSUpdateSecurityPolicy` doc). If any agent-runnable vault binary can write to a caller-chosen path, a hostile agent replaces the in-bundle core through it and App Management never prompts.
- **A3. In-bundle plist tampering.** Under option II the daemon plist (`UserName`, `BundleProgram`, `SpawnConstraint`) is inside the admin-writable bundle. Whether BTM records and re-checks the approved plist is UNVERIFIED. If it does not, changing `UserName` to root would turn an App Management bypass into root code execution. Adds weight to option I.
- **A4. Other local accounts.** The Mach service is in the system bootstrap, so a second local user (fast user switching, a family member, a second admin) can connect and run the genuine signed CLI. R1 lists uid as trustworthy but never says to require uid equal to the owner. Fixed inline in 4.2 item 2.
- **A5. Popup attribution as a phishing tool.** A hostile agent controls what the ancestor walk finds (it can run the genuine `claude` binary as its parent, or race pid reuse, F-21), so it can make the popup say "Claude Code, started 09:12". PD-23 signs Kexat's text, including the false label, and the owner approves on the basis of it. Attribution must be shown as "reported", below the request itself, never styled as verified.
- **A6. Quarantined plists.** macOS 27 launchd refuses plists that carry the quarantine attribute. PD-24 has the owner download the app in a browser, which sets quarantine. Whether in-bundle SMAppService plists are affected after Gatekeeper's first-launch check is UNVERIFIED. New test T-16.
- **A7. GUI input channels.** Launch arguments, URL schemes, Apple Events and Services are same-user channels into the only peer class allowed to submit approvals. Fixed inline in 4.2 item 5.
- **A8. Peer token after exit.** `LOCAL_PEERTOKEN` resolves `last_pid` at query time (row 24), so a fast-exiting client lets the server read an unrelated process's token. Reinforces the rejection of socket tokens.
- **A9. Login Items toggle as DoS.** An agent that drives the GUI with Override may switch off the daemon in Login Items. Whether that toggle needs admin authentication is UNVERIFIED. Impact is availability, not secrecy.
- **A10. sudo with Touch ID.** If the owner enables Touch ID for sudo, any agent-triggered `sudo` prompt that the owner touches gives root, which defeats the whole design (S4). User documentation should advise against it during agent work. Default macOS sudo configuration was not checked: UNVERIFIED.

**Conflicts with PD decisions.**
- **PD-26 and PD-14 step 2 ("one administrator approval").** Unproven, as R1's S1 says: SMAppService approves launching only and does not create the account. Confirmed by re-reading the SMAppService pages. A maintainer decision is needed if T-02 shows two admin steps or a `.pkg`.
- **PD-24 (app download) versus option I (`.pkg`).** Option I is the only option where launch constraints and Unix permissions protect the core binary and plist (A2, A3). Maintainers must choose between PD-24's single app download and a stronger core install.
- **PD-26 wording ("cannot read, change or delete").** True only against non-root processes and only if T-01 fails to read. Not true against anyone with the owner's admin password (S4, A10). The decision text should carry that limit.
- **PD-03 (popup names agent program and start time).** Feasible from the core (row 13 correction), but advisory and spoofable (A5). PD-03 already says no safety limit depends on sessions; the popup design must follow that.
- **PD-23 and PD-04.** Consistent, but per A1 the Touch ID side lives in the owner's uid; the PRD should not imply the core performs biometric checks.

### 8.3 Corrected and strengthened recommendations

1. Keep option B (role-account LaunchDaemon). Prefer option I (root-owned binary and plist) because A2 and A3 leave option II's core protected only by consent; run T-01, T-02, T-04 and T-17 before choosing.
2. XPC only, one Mach service name per peer class, one requirement per listener, never set twice; on macOS 26 and later set it on each peer session.
3. Require `euid` equal to the recorded owner uid on every connection; log `asid`.
4. Never authorize by pid. Identity comes from the requirement check or `SecCodeCreateWithXPCMessage`. pid-based ancestor walks are labels only and are shown as "reported".
5. No agent-runnable vault binary writes to caller-chosen paths, unpacks archives or updates anything.
6. GUI ignores launch arguments, URL schemes and Apple Events for any action.
7. Minimum OS macOS 15, not 13.
8. Owner setup tells the owner to grant agent hosts System & App Protection Override for specific apps excluding the vault, and not to enable Touch ID for sudo.
9. Separate agent-input parsing into a sandboxed helper with no file access.
10. Design all Touch ID and Secure Enclave work in the GUI with the core holding only public keys (hand to R2 and R5).

### 8.4 New hands-on tests

- **T-16. Quarantine and launchd.** Download the signed app through a browser, open it, register the daemon, and check whether launchd loads the in-bundle plist; repeat for a `.pkg`-installed legacy plist.
- **T-17. In-bundle plist tamper.** After approval, change `UserName`, `BundleProgram` and `SpawnConstraint` in the in-bundle plist as the owner (with and without App Management for Terminal) and record whether BTM re-prompts or launchd refuses.
- **T-18. Same-team write.** Have a Kexat-team-signed test binary write into the Kexat bundle with no App Management grant; then test whether `NSUpdateSecurityPolicy` `AllowProcesses` naming only the updater blocks it.
- **T-19. Other local account.** From a second standard account, connect to the core's Mach service with the genuine CLI and confirm the owner-uid check refuses it.

### 8.5 Still UNVERIFIED after this pass

- Whether Full Disk Access or Override lets a non-root process read another account's 0600 files (T-01).
- Account creation path and number of admin prompts (F-03, T-02); role-account support statements (S11).
- Whether SMAppService daemons honor `SpawnConstraint`, and whether BTM re-checks the daemon's signature or plist at launch (T-04, T-13, T-17).
- Whether `NSUpdateSecurityPolicy` can narrow the same-team default.
- First macOS version of `SecCodeCreateWithXPCMessage`.
- Base Codex sandbox behavior for Unix sockets and Mach lookups on macOS (T-09).
- Whether Claude Code and Codex hosts are Node processes and whether they are signed with stable identities.
- Responsible-process behavior (F-17); SMAppService update behavior (F-05, T-03).
- Whether the Login Items toggle for an approved daemon needs admin authentication (A9).
