# R4: SSH agent signing and browser fill (passwords, TOTP, passkeys)

**Note (2026-12-09):** later decisions changed the conclusion of this record. The browser extension, website fill, signup password fill and passkeys are out of the first release (PD-48, ADR 0046, which supersedes ADR 0023, ADR 0026 and ADR 0040), so the browser fill, native messaging and passkey findings below are kept as the research record for the roadmap. The SSH agent findings stand; the agent is now implemented in the Rust core (PD-50, ADR 0044). the product is named Kexat (PD-56); "the vault" in this record means the product unless it names the vault file or database. **Note (2026-12-11):** that cut was reversed in part: website login, signup and passkeys return in the first release through a Chrome extension and a native messaging bridge (PD-63, PD-65 to PD-67, ADR 0052, accepted 2026-12-12, PD-93), so the browser findings below are again input to first-release work.

Date checked for every source below: 2026-12-06. Method: fresh fetches of primary sources (RFC text, OpenSSH source, Chromium source, W3C spec source, vendor docs) plus read-only inspection of files on the owner's Mac. Nothing was run, installed or launched. Labels: VERIFIED means fetched and read today from the cited URL or file. UNVERIFIED means not confirmed today. Inference means my reasoning from verified facts, not a sourced claim.

## 1 Questions

- Q1. What is the current authoritative SSH agent spec, and is "RFC 9987" real?
- Q2. How does `session-bind@openssh.com` plus destination constraints let an agent learn and check the server host key, and what are its limits (forwarding, ProxyJump, old clients)?
- Q3. How do 1Password and Secretive implement SSH agents on macOS, and what can the vault reuse?
- Q4. What rules must Kexat apply to an SSH sign request to meet PD-25 (sign only if the server key matches a recorded one)?
- Q5. How do per-session sockets work on macOS (PD-03)?
- Q6. What can a Chromium MV3 extension plus native messaging do, where do host manifests live per browser, and how do existing managers fill and submit?
- Q7. Does Ego Lite accept extensions and native messaging?
- Q8. What can an agent driving the browser through CDP read (confirm PD-22)?
- Q9. TOTP parameters (RFC 6238, RFC 4226) and otpauth handling.
- Q10. Passkeys: how extensions act as authenticators in Chromium, UP and UV flags in WebAuthn Level 3, how to require Touch ID per assertion (PD-22, PD-23).
- Q11. Vault-generated passwords on signup and change pages (P-06).

## 2 Findings

### 2.1 SSH agent protocol

**S1. RFC 9987 is real and is the current SSH agent spec. It does not define session-bind or destination constraints.**
- Claim: "Secure Shell (SSH) Agent Protocol" is RFC 9987, Standards Track, May 2026, author D. Miller (OpenSSH). It was draft-ietf-sshm-ssh-agent (v16 at the end). Its Section 5.8 defines the extension mechanism and a `query` extension, and 5.2.7.3 defines constraint extensions. A text search of the full RFC finds no mention of `session-bind` or `restrict-destination`.
- Evidence: https://www.rfc-editor.org/rfc/rfc9987.txt (full text downloaded and searched, header says "Request for Comments: 9987 ... Standards Track ... May 2026"); https://datatracker.ietf.org/doc/draft-ietf-sshm-ssh-agent/ (redirects to the RFC, last update 2026-05-28). OpenSSH's own file says "The SSH agent protocol is described in https://datatracker.ietf.org/doc/html/rfc9987" and documents the OpenSSH extensions separately: https://raw.githubusercontent.com/openssh/openssh-portable/master/PROTOCOL.agent (rev 1.26, 2026/06/02).
- Confidence: high. VERIFIED.
- RFC 9987 Section 10 also says SSH implementations SHOULD NOT forward an agent by default and agents SHOULD implement extra controls for forwarded connections. [corrected in verification] The RFC says access to the agent endpoint SHOULD be controlled (Introduction, pointing to Section 10), not "must". The `SSH_AUTH_SOCK` convention and the "implicit mechanism" sentence are in the Introduction, not Section 10. Section 10 also says agents SHOULD use side-channel resistant cryptographic implementations, because a local client can request many signatures.

**S2. What `session-bind@openssh.com` carries and what the agent verifies.**
- Claim: the client sends `hostkey`, `session identifier` (the key-exchange hash), `signature` (the server's signature over the session identifier, made with the host key during the initial key exchange) and `is_forwarding`. The agent verifies the signature, checks consistency, refuses a duplicate session ID and refuses re-binding a connection already bound for authentication, then records the binding for the life of the connection. [corrected in verification] The code in `process_ext_session_bind` is more exact than this prose: any bind on a connection that already holds an authentication (non-forwarding) bind is refused; among earlier forwarding binds, the same session ID with the same host key is accepted as a no-op, and the same session ID with a different host key is refused. The duplicate check is per connection, not global, so a bind captured elsewhere can be replayed on a new connection (harmless to the destination check, see 4.1). Caps: `AGENT_MAX_SID_LEN`, `AGENT_MAX_SESSION_IDS`.
- What this proves: the holder of the private half of `hostkey` took part in the key exchange that produced that session ID. The agent learns the host key from the client, but cannot be lied to about it, because forging the signature needs the server's private key.
- What it does not prove: that this host key is the right server for the owner's purpose. That judgement needs a recorded list of acceptable host keys (in OpenSSH, supplied by `ssh-add -h`; in this product, the owner's recorded place of use, FR-07).
- Evidence: PROTOCOL.agent (URL above); https://raw.githubusercontent.com/openssh/openssh-portable/master/authfd.c (`ssh_agent_bind_hostkey`).
- Confidence: high. VERIFIED.

**S3. OpenSSH `ssh` binds first, then lists identities, and ignores a failed bind.**
- Claim: in `sshconnect2.c` the client calls `ssh_agent_bind_hostkey(agent_fd, ssh->kex->initial_hostkey, ssh->kex->session_id, ssh->kex->initial_sig, 0)` and only logs failure at debug2, then calls `ssh_fetch_identitylist`. So Kexat can answer the identity list after it already knows the destination host key, and an agent that rejects the bind (like Secretive) still works with ssh.
- Evidence: https://raw.githubusercontent.com/openssh/openssh-portable/master/sshconnect2.c (lines near 1650 to 1668). In the same file, `publickey-hostbound-v00@openssh.com` is used as the auth method when the server advertises support (lines near 1332 to 1338).
- Apple's bundled `/usr/bin/ssh` reports `OpenSSH_10.3p1, LibreSSL 3.3.6` and its binary contains the strings `session-bind@openssh.com`, `publickey-hostbound-v00@openssh.com` and `restrict-destination-v00@openssh.com` (local read of `/usr/bin/ssh` with `strings` on 2026-12-06). So the system client sends the bind. That does not prove git, VS Code Remote-SSH, JetBrains, Go, libssh2 or Homebrew ssh do.
- Confidence: high for OpenSSH; UNVERIFIED for every other client. 

**S4. The OpenSSH agent's own sign-time checks are the reference to port.**
- Claim: for a destination-constrained key, `process_sign_request2` in `ssh-agent.c` does the following. (1) Refuses to sign on a connection with no bind ("refusing use of destination-constrained key to sign on unbound connection"). (2) Parses the data as a user-auth request and refuses anything else ("unidentified signature"). (3) Checks the constraints against the bound hop list (`identity_permitted`). (4) Requires the session ID inside the data to equal the most recent bound session ID. (5) If the data embeds a host key (host-bound method), requires it to equal the most recently bound host key. (6) With more than one hop, refuses data that has no embedded host key. (7) Refuses signing on a binding marked as forwarding. Also: `AGENT_MAX_LEN` is 256 KiB per message. [corrected in verification] The list omits two checks the port needs: the user name in the request is length-checked (`AGENT_USER_CONSTRAINT_MAX_LEN`) and matched against the constraint's `to_username` inside `identity_permitted`; and the parser (`parse_userauth_request`) requires `sig_follows` = 1, service `ssh-connection`, the request key equal to the signing key, a matching algorithm, method `publickey` or `publickey-hostbound-v00@openssh.com`, and no trailing bytes. OpenSSH applies these checks only to destination-constrained keys; Kexat applies them to every key.
- Evidence: https://raw.githubusercontent.com/openssh/openssh-portable/master/ssh-agent.c (functions `identity_permitted`, `process_sign_request2`, line with `AGENT_MAX_LEN`).
- Confidence: high. VERIFIED.

**S5. Limits of destination constraints, per OpenSSH's own design page.**
- Requires cooperating client, agent and (for forwarded hops) server; old or non-OpenSSH implementations simply do not bind. The agent cannot see that.
- "The final destination cannot be forged because of the binding between the signature and the server hostkey." The forwarding path is weaker: a malicious hop can replay bind messages (the agent has no freshness check) and can relay agent use to other hosts with non-cooperating tools. OpenSSH says to treat constraints as permitting use "through" a host.
- Restrictions only work for user authentication, because the agent must parse the signed data. Not usable for `ssh-keygen -Y sign` (sshsig) or CA operations.
- Constraints identify hosts by host key. A host may have several keys and names, so the list must be curated; host CA keys are simpler.
- Evidence: https://www.openssh.org/agent-restrict.html ("OpenSSH 8.9 will include an experimental set of agent restrictions", sections "Limitations", "Fail-safe operation"). `www.openssh.com` redirects to `www.openssh.org`.
- Confidence: high. VERIFIED. [corrected in verification] The OpenSSH release notes (https://www.openssh.org/releasenotes.html) confirm OpenSSH 8.9 was released 2022-02-23 with agent restrictions.

**S6. ProxyJump.**
- Claim: OpenSSH's page recommends ProxyJump over agent forwarding. Inference: with ProxyJump the local `ssh` opens a TCP forward through the jump host and runs the SSH key exchange end to end with the target, so the bind Kexat sees is for the target host key and the jump host never touches the agent. So ProxyJump works without forwarding support; the jump host's own login is a separate `ssh` process with its own bind and needs its own recorded host key and key.
- Evidence: agent-restrict page (recommendation); the end-to-end property is Inference, not sourced.
- Confidence: medium. UNVERIFIED (test T3 below).
- [corrected in verification] The mechanism is now confirmed from source: `ssh.c` turns `ProxyJump` into a `ProxyCommand` that runs a child `ssh ... -W '[%h]:%p' <jump host>` (https://raw.githubusercontent.com/openssh/openssh-portable/master/ssh.c, near line 1352). The outer `ssh` does its own key exchange with the target over that stdio channel, so each hop opens its own agent connection and sends its own bind. Runtime behavior against Kexat still needs T3.

**S7. Server login timer.**
- Claim: `sshd` `LoginGraceTime` defaults to 120 seconds ("disconnects after this time if the user has not successfully logged in"). PD-07 waits 5 minutes for an Ask popup. For SSH, an unanswered first popup will usually outlive the server's grace time, so the connection dies before the owner answers. Because a PD-02 approval lasts for the session (up to an hour), the retry after approval succeeds immediately.
- Evidence: https://raw.githubusercontent.com/openssh/openssh-portable/master/sshd_config.5 (`LoginGraceTime`, "The default is 120 seconds"). Servers can be configured otherwise.
- Confidence: high on the default. VERIFIED.

**S8. Secretive on macOS.**
- Claim: Secretive stores keys in the Secure Enclave (not exportable, cannot be backed up or moved, new keys per Mac), can require Touch ID or Apple Watch, notifies on use, has no third-party dependencies. In its agent code the `session-bind` branch is disabled with the comment "This is disabled until forward enforcement is handled" and returns failure, so ssh proceeds unbound. It parses sign data into `sshConnection` (username, public key, host key, host name looked up from known hosts) and `sshSig` and shows them to the user, and if a bound session existed it would compare host keys. The SSH client's own `known_hosts` provides a display name only.
- Evidence: https://github.com/maxgoedjen/secretive ; https://raw.githubusercontent.com/maxgoedjen/secretive/main/Sources/Packages/Sources/SecretAgentKit/Agent.swift ; https://raw.githubusercontent.com/maxgoedjen/secretive/main/SECURITY.md ; FAQ.md (relies on `SSH_AUTH_SOCK`).
- Consequence: Secretive is no precedent for enforcing a destination. Its hardware-bound keys also conflict with PD-18 and PD-19 (backup and recovery); Kexat's SSH keys are software keys held by the core.
- Confidence: high. VERIFIED.

**S9. 1Password SSH agent on macOS.**
- Claim: keys stay in 1Password; clients use `SSH_AUTH_SOCK`; authorization scope is configurable: default per key per application (until app quits or agent session ends), per key per application per terminal tab, per key per request, or until 1Password locks. The doc states "Approve for all applications" lets every process of the OS user use the key and "Access is only restricted by file permissions on the agent socket". The prompt names the requesting process; no further process verification is described. Servers may reject after more than six offered keys. The security page fetched says nothing about forwarding protections, session binding or destination constraints (absence on those pages is not proof the product lacks them).
- [corrected in verification] 1Password has a separate agent forwarding page (https://www.1password.dev/ssh/agent/forwarding/); a text search of it found no mention of session binding or destination restriction either. The "file permissions on the agent socket or named pipe" quote is confirmed on the security page.
- Evidence: https://www.1password.dev/ssh/agent/ ; https://www.1password.dev/ssh/agent/security/ (redirected from developer.1password.com).
- Confidence: medium (summarized by a fetch tool, not read in full). VERIFIED for the quoted scope options.

**S10. Per-session sockets and caller attribution on macOS.**
- Claim: on macOS a Unix socket peer can be identified with `LOCAL_PEERCRED`, `LOCAL_PEERPID`, `LOCAL_PEEREPID`, `LOCAL_PEERUUID`, `LOCAL_PEEREUUID` and `LOCAL_PEERTOKEN` (audit token). `sun_path` is 104 bytes, so a per-session socket path must be short. A launcher that creates one socket per session and exports `SSH_AUTH_SOCK` gives attribution for honest agents only (any process can read the environment and connect to any socket it can open), which matches PD-03. `LOCAL_PEERTOKEN` is preferable to the pid because it resists pid reuse (Inference).
- Evidence: https://raw.githubusercontent.com/apple-oss-distributions/xnu/main/bsd/sys/un.h (`LOCAL_PEER*`, `sun_path[104]`).
- Connect permission on a Unix socket is write permission on the socket file, so under PD-26 (core in a separate system account) the socket needs an ACL or group that admits the owner account, and then every process of the owner can connect (Inference; matches the 1Password note above).
- Confidence: high for the constants; medium for the design inference. 

### 2.2 Browser extension and native messaging

**B1. Native messaging basics (Chrome docs).**
- Host manifest fields: `name`, `description`, `path` (absolute on macOS), `type` "stdio", `allowed_origins` (no wildcards). The extension needs the `nativeMessaging` permission; content scripts cannot call it, so the service worker relays. The browser launches the host as a separate process (as the logged-in user); the first argument is the caller origin `chrome-extension://<id>/`. Host-to-browser messages are limited to 1 MB, browser-to-host to 64 MiB. `connectNative` keeps one host process per port; `sendNativeMessage` starts a new process per message.
- macOS locations: system-wide `/Library/Google/Chrome/NativeMessagingHosts/` (Chrome) or `/Library/Application Support/Chromium/NativeMessagingHosts/` (Chromium); user-level `~/Library/Application Support/Google/Chrome/NativeMessagingHosts/` (Chrome) or `~/Library/Application Support/Chromium/NativeMessagingHosts/` (Chromium). The docs say system hosts are at a fixed location and user-level hosts are in the `NativeMessagingHosts/` subdirectory of the user data directory.
- Evidence: https://developer.chrome.com/docs/extensions/develop/concepts/native-messaging (and the `.md.txt` copy). Chromium source: https://chromium.googlesource.com/chromium/src/+/main/chrome/common/chrome_paths.cc (`DIR_NATIVE_MESSAGING`: Google Chrome branding gives `/Library/Google/Chrome/NativeMessagingHosts`, Chrome for Testing gives `/Library/Google/ChromeForTesting/...`, any other build gives `/Library/Application Support/Chromium/NativeMessagingHosts`; `DIR_USER_NATIVE_MESSAGING` is `DIR_USER_DATA/NativeMessagingHosts`).
- Confidence: high. VERIFIED. 
- Lookup precedence between system-level and user-level manifests, and the `NativeMessagingUserLevelHosts` policy: UNVERIFIED (I could not fetch the Chromium finder code or the policy text). The Chromium code does pass an `allow_user_level_hosts` flag into the launcher (`native_process_launcher.cc`), which suggests a policy switch exists.
- [corrected in verification] Precedence is now VERIFIED from source, and the user-level manifest wins. `LaunchContext::FindManifest` in https://chromium.googlesource.com/chromium/src/+/main/chrome/browser/extensions/api/messaging/launch_context_posix.cc looks in `DIR_USER_NATIVE_MESSAGING` first and only falls back to `DIR_NATIVE_MESSAGING` (system) if no user-level file exists. `allow_user_level_hosts` is true unless the managed preference `NativeMessagingUserLevelHosts` is set to false (`chrome_messaging_delegate.cc`, `IsManagedPreference` check). So a root-owned system manifest is not a control: any process of the owner can write a same-named user-level manifest that points to its own binary, and the browser will launch that binary instead.

**B2. Per-browser manifest locations on this Mac (local evidence).**
- `~/Library/Application Support/Chromium/NativeMessagingHosts/` contains `com.8bit.bitwarden.json` (Bitwarden desktop bridge; path `/Applications/Bitwarden.app/Contents/MacOS/desktop_proxy`, `type` stdio, four extension origins) and `com.anthropic.claude_code_browser_extension.json`. `~/Library/Application Support/Google/Chrome/NativeMessagingHosts/` has the same two plus a symlink `com.apple.passwordmanager.json` into `/System/Cryptexes/App/Library/Google/Chrome/NativeMessagingHosts/` (Apple Passwords extension). `/Library/Google/Chrome/NativeMessagingHosts` exists, root-owned and empty. Brave has the Bitwarden and Claude manifests under its own folder.
- Ego Lite's user data directory is `~/Library/Application Support/Citro Labs/ego lite/` (bundle id `com.citrolabs.ego.lite`), not the `Chromium/` folder. By the Chromium code above its user-level host folder would be `~/Library/Application Support/Citro Labs/ego lite/NativeMessagingHosts/` (Inference: Ego is a closed Chromium fork). That folder does not exist today. The Chromium-branded system path is also a candidate; which path Ego's build compiled in is UNVERIFIED (its binary contains both the `/Library/Google/Chrome/...` and `/Library/Application Support/Chromium/...` strings, as any Chromium build does).
- Evidence: local file reads on 2026-12-06 (paths above).
- Confidence: high for the files; the Ego path is inference.

**B3. The host cannot authenticate the extension.**
- Claim: the browser enforces `allowed_origins`, but the host only learns "the caller" from an argument string. Any process of the owner can start the host binary with any origin argument and speak the same protocol. `LOCAL_PEERTOKEN` can prove which signed binary connected to the core, but not whether the browser or an agent started that binary. Inference from the cited docs; it also follows from an earlier review of OQ-03.
- Consequence: the page URL or origin that the extension reports (A-19 site check) is a claim by an unauthenticated peer. Against an agent that can run the shim, the site check is not a boundary. Guard levels and Touch ID are the boundary.
- Confidence: high on the mechanism. 

**B4. MV3 facts that shape the design.**
- Content scripts run in an isolated world by default and can use only a few extension APIs directly (`storage`, `runtime.sendMessage`/`connect`, `i18n`); `"world": "MAIN"` runs in the page's world where the page CSP applies. Extensions cannot execute remote code. The blocking `webRequest` API is being deprecated in favor of `declarativeNetRequest`.
- The service worker is stopped after 30 seconds idle (Chrome 110 and later: extension API calls reset the timer); an open `connectNative` port keeps it alive since Chrome 105; global variables are lost on stop.
- Evidence: https://developer.chrome.com/docs/extensions/develop/concepts/content-scripts ; https://developer.chrome.com/docs/extensions/develop/migrate/what-is-mv3 ; https://developer.chrome.com/docs/extensions/develop/concepts/service-workers/lifecycle.
- Confidence: high. VERIFIED. 

**B5. How existing managers do it.**
- Bitwarden (MV3 manifest): `minimum_chrome_version` 134, `host_permissions` for all http and https, permissions include `scripting`, `tabs`, `webNavigation`, `webRequest`, `offscreen`, `clipboardRead/Write`, `sidePanel`; content scripts at `document_start` in all frames [corrected in verification: one content script entry has `all_frames: true` and another `all_frames: false`; `nativeMessaging` is an optional permission in the Chrome manifest, requested at runtime]; `content/fido2-page-script.js` is a web accessible resource injected for passkeys. Desktop biometric unlock goes through a native messaging host (`desktop_proxy`, local file above). TOTP: the extension autofills the code, or copies it to the clipboard when autofill on page load is on; automatic copy is on by default. Evidence: https://raw.githubusercontent.com/bitwarden/clients/main/apps/browser/src/manifest.v3.json ; https://bitwarden.com/help/authenticator-keys/ .
- KeePassXC-Browser: talks to the desktop app through a proxy; messages are encrypted with a NaCl box (random nonce, per-session client and host key pairs) plus a permanent "identification key" whose secret half the browser stores; `get-logins` sends `url` and `submitUrl`; `get-totp` by entry uuid; `passkeys-get` and `passkeys-register` send the WebAuthn options and `origin` and return a `PublicKeyCredential` (2.7.7 and later). Evidence: https://raw.githubusercontent.com/keepassxreboot/keepassxc-browser/develop/keepassxc-protocol.md . The page does not say the transport is native messaging (the proxy detail is from my memory: UNVERIFIED). [corrected in verification] Now CONFIRMED: the KeePassXC-Browser README says it uses native messaging and talks to KeePassXC through `keepassxc-proxy` (https://raw.githubusercontent.com/keepassxreboot/keepassxc-browser/develop/README.md). The protocol document itself notes that only the public half of the identification key is ever used, so its pairing does not authenticate the browser against a local process that can read extension storage. This supports B3.
- 1Password for agents: the agent describes the need, the desktop app shows an approval prompt, approval is per agent session ("no standing approvals"), 1Password fills, submits and checks the result, and "the agent sleeps: it stops reading and tracking the page" while it works; "The agent never handles secrets." This holds for a cooperative agent; the protections "don't defend against a fully compromised machine". Evidence: https://support.1password.com/1password-claude-security/ .
- Confidence: medium to high. VERIFIED for quoted items.

**B6. Ego Lite.**
- Engine: Chromium 158.0.8127.89 (`Last Version` file in the Ego data directory; app version 0.6.4.31). Closed source for the browser; the repo https://github.com/citrolabs/ego-lite publishes the CLI, skills and docs.
- The vendor README says on first launch "Say yes and your agent inherits your existing logins, cookies, extensions, and bookmarks." (https://raw.githubusercontent.com/citrolabs/ego-lite/main/README.md). So extensions are at least migrated.
- The Ego binary contains Chromium's extension machinery strings (`chrome://extensions`, `--load-extension`, `ExtensionInstallBlocklist`, `NativeMessagingHosts`); standard Chromium code, so weak evidence. The profile has `Extension Rules`, `Extension Scripts` and `Extension State` folders and zero installed extensions (`Preferences` extensions settings count 0 for Default and Profile 1). [corrected in verification] There are now three profiles (Default, Profile 1, Profile 2), all with zero extensions; still no `NativeMessagingHosts` folder in the Ego data directory and no `/Library/Managed Preferences` on this Mac (local read, 2026-12-06). The migration flag in Local State shows no browser data was imported (`onboarding_imported_browser_data` 0). No managed policy is present (`enterprise_mdm_mac` 0).
- Ego exposes raw CDP to agents: `ego.sendCDPMessage()`, `ego.onCDPMessage` per task space (https://raw.githubusercontent.com/citrolabs/ego-lite/main/docs/native-bindings-api.md). The earlier review's claim that `page.cdp()` takes Page, Runtime, DOM, Network and Input and `task.cdp()` takes Target and Browser comes from the installed guide printed by `ego-browser skill`, which I did not run (design phase, no execution). So that exact split is UNVERIFIED by me.
- Whether agent task spaces load the profile's extensions, whether chrome://extensions and the Web Store work, and whether native messaging runs: not documented anywhere I could reach. The wiki pages (Home, CLI Architecture, Native API Reference) do not mention extensions. Verdict: extension install is likely, native messaging is UNVERIFIED. How to check: tests T1 and T2 below.
- Confidence: high for the facts listed; the verdict is low confidence.

### 2.3 What an agent with CDP can read (PD-22)

**C1. PD-22 is confirmed: a fill is not blind to an agent that has CDP.**
- Evidence: the DevTools protocol definitions fetched from https://raw.githubusercontent.com/ChromeDevTools/devtools-protocol/master/json/browser_protocol.json and js_protocol.json (version 1.3, tip of tree) contain these commands. I checked each by name.
  - `Runtime.evaluate` and `Runtime.callFunctionOn`: read `input.value` of any element, including `type=password` and the one-time-code field. A DOM property value has no protection.
  - `DOMSnapshot.captureSnapshot`: the `inputValue` field of a node is "the input's associated text value", a second read path that needs no script.
  - `DOM.getOuterHTML`, `DOM.getDocument`, `Accessibility.getFullAXTree`, `Page.captureScreenshot` (a TOTP field is plain text on screen).
  - `Network.getRequestPostData`: reads the submitted login form body. `Fetch.fulfillRequest` and `Fetch.continueRequest`: the agent can serve its own page content for the real site's URL, so the browser reports the real origin while the agent controls the page script. That defeats the origin check against a hostile agent.
  - `Page.addScriptToEvaluateOnNewDocument`: injects script before page scripts in every frame; it can wrap `HTMLInputElement.prototype.value` setters and form submit.
  - `Input.dispatchKeyEvent`, `Network.getAllCookies`, `Storage.getCookies`: the session cookie obtained after login.
  - `Target.getTargets`, `Target.attachToTarget`: extension service workers are targets; the earlier review cites Puppeteer's `worker.evaluate` on them.
  - `Extensions.loadUnpacked`, `Extensions.getExtensions`, `Extensions.getStorageItems`, `Extensions.setStorageItems` (experimental): read and write extension storage. Secondary sources say loading needs special launch flags (UNVERIFIED).
  - `WebAuthn` domain (experimental): virtual authenticators with credentials that include a private key; never use it for the vault.
- Confidence: high that these commands exist. Which of them Ego's agent channel permits is UNVERIFIED (test T4).
- Consequences: never store secrets, association keys or session tokens in `chrome.storage`; Kexat's "never returns the value to the agent" is true only of replies to the agent's tool calls.

### 2.4 TOTP

**T1. RFC 6238 and RFC 4226 parameters.**
- RFC 6238 (Category: Informational, not Standards Track): time step X default 30 seconds, T0 default 0 (Unix epoch), T = floor((now - T0) / X); HMAC-SHA-1 is the HOTP base, and implementations MAY use HMAC-SHA-256 or HMAC-SHA-512; verifier SHOULD set a delay window and RECOMMENDS at most one time step of delay; "The verifier MUST NOT accept the second attempt of the OTP after the successful validation"; recommended default step 30 seconds.
- RFC 4226: the HOTP value must be at least 6 digits (R4); the shared secret MUST be at least 128 bits and 160 bits is RECOMMENDED (R6).
- Evidence: https://www.rfc-editor.org/rfc/rfc6238.txt ; https://www.rfc-editor.org/rfc/rfc4226.txt (both downloaded and searched).
- Confidence: high. VERIFIED.

**T2. otpauth URI has no IETF standard; the de facto spec is Google's wiki.**
- `otpauth://TYPE/LABEL?PARAMETERS`; `secret` is base32 without padding (required); `issuer`, `algorithm` (default SHA1; SHA256, SHA512), `digits` (default 6; 8 allowed), `counter` (hotp), `period` (default 30). Google Authenticator ignores `algorithm` and `period` everywhere and `digits` on Android, so most real sites use the defaults, but seeds from other apps can carry non-defaults.
- Bitwarden accepts a QR code, a raw secret, an edited `otpauth://totp/` URI and `steam://SECRET`; supports SHA-1, SHA-256 and SHA-512, digits 1 to 10, any period above 0; Steam codes are five alphanumeric characters and unofficial. Bitwarden's JSON export field that holds this string (I recall `login.totp`) is UNVERIFIED; check against a real export before writing the importer.
- Evidence: https://github.com/google/google-authenticator/wiki/Key-Uri-Format ; https://bitwarden.com/help/authenticator-keys/ .
- Confidence: high on the format; medium on Bitwarden specifics (summarized by a fetch tool).

### 2.5 Passkeys

**P1. WebAuthn Level 3 status.**
- Claim: W3C Recommendation, dated 2026-08-25 (previous version: Candidate Recommendation Snapshot 2026-05-26; "no substantive changes since"). For `authenticatorGetAssertion`, `requireUserPresence` is "The constant Boolean value TRUE"; `requireUserVerification` is the effective UV requirement from the client; if `requireUserPresence` is true the authorization gesture MUST include a test of user presence; if UV is true it MUST include user verification. For `create()` with `mediation: conditional`, `requireUserPresence` may be FALSE when consent was collected earlier. [corrected in verification] The spec is stronger: "The client MUST set BOTH requireUserPresence and requireUserVerification to FALSE" for conditional create, "unless they may be explicitly performed during the ceremony" (index.bs near line 1721). So conditional create is a silent passkey registration path; Kexat must decide what it does with it (see recommendation 6). Autofill token `webauthn` exists for conditional UI.
- Evidence: https://raw.githubusercontent.com/w3c/webauthn/main/index.bs (metadata `Status: REC`, `Date: 2026-08-25`; get-assertion section near line 5323; conditional create text near line 1721); https://html.spec.whatwg.org/multipage/form-control-infrastructure.html#autofill-field-names . The published page https://www.w3.org/TR/webauthn-3/ returned a bot check (HTTP 403) from this environment, so the status comes from the spec source repository; I did not see the TR page itself.
- Confidence: high on the text; medium on publication status (source repo, not the TR page). VERIFIED with that caveat.
- Note: nothing technically stops a software authenticator from setting UP without a gesture, and a relying party cannot detect it. PD-22's Touch ID per assertion is a conformance commitment of the vault, enforced by vault code and PD-23's signed approval, not by hardware. Passkey keys are software keys in the vault (imported and backed up), unlike Secretive's Enclave keys (Inference).

**P2. How extensions provide passkeys in Chromium today.**
- Bitwarden injects a page script that reassigns `navigator.credentials.create` and `.get`; "the only way an extension can provide passkeys is by completely replacing the native implementation". It keeps references to the native functions for fallback (hardware keys, iCloud Keychain, etc.). Its embedded authenticator is a simplified FIDO2 model, not full CTAP2. UP is always required: it does not answer until the user confirms on the device. UV is "not yet fully supported". Evidence: https://contributing.bitwarden.com/architecture/deep-dives/passkeys/implementations/provider/browser-extension ; manifest in B5.
- KeePassXC-Browser follows the same shape: the extension sends options and origin, the app returns a `PublicKeyCredential` (B5).
- The override is in the page's main world, so page scripts (and CDP-injected scripts) can see or replace it; a security write-up on 1Password's wrapper makes this point (https://scotthelme.co.uk/passkeys-permissions-policy-and-bug-hunting-in-1passwords-webauthn-wrapper/, summary only, not read in full). A community thread dated mid-2026 reports 1Password now blocks other extensions from overriding these APIs (UNVERIFIED, shows two managers conflict).
- Confidence: high for Bitwarden's approach. 

**P3. `chrome.webAuthenticationProxy` is not suited.**
- Purpose: remote desktop software intercepts WebAuthn calls to handle them on a local client. `attach()` makes the extension the active proxy and "regular processing of WebAuthn requests is suspended" (the owner's iCloud Keychain, hardware keys and Chrome's own passkeys stop working while attached); only one extension can attach; every request must be answered. A `CreateRequest` or `GetRequest` carries only `requestDetailsJson` and `requestId`: no origin, tab or frame is documented, and the extension answers with a full serialized `PublicKeyCredential` (so it must build `clientDataJSON` itself). Availability: Chrome 115 and later, listed since Chrome 148 for MV3. [corrected in verification] The page reads "Chrome 115+ browser.* since Chrome 148 MV3+": the API is available from Chrome 115 for MV3, and Chrome 148 is when the `browser.*` namespace alias was added, not when MV3 support began.
- Evidence: https://developer.chrome.com/docs/extensions/reference/api/webAuthenticationProxy (and `.md.txt`).
- How Chrome supplies or validates the origin in this path: UNVERIFIED (could not reach the implementing source). Without a reliable origin Kexat cannot show the owner the site in the Touch ID prompt, so this path is rejected unless test T7 shows otherwise.
- Confidence: high on the documented surface.

**P4. No general credential-provider API for Chromium extensions.**
- Searches found no proposal or shipped API, and no confirmation that Chrome on macOS honors macOS credential-provider extensions (`ASCredentialProviderViewController`); Chrome on macOS supports iCloud Keychain passkeys since Chrome 118 (https://developer.chrome.com/blog/passkeys-on-icloud-keychain). A Corbado table (dated August 2026) lists several managers creating passkeys silently on macOS without saying how. Absence of evidence only.
- Confidence: low. UNVERIFIED.

### 2.6 Vault-generated passwords (P-06)

**G1. Signals the page and the ecosystem give.**
- WHATWG autofill field names: `new-password` ("A new password (e.g. when creating an account or changing a password)"), `current-password`, `one-time-code`, `username`, `webauthn`. Evidence: https://html.spec.whatwg.org/multipage/form-control-infrastructure.html#autofill-field-names (first half of the page read).
- Apple's open `password-manager-resources` (MIT): `quirks/password-rules.json` (per-domain generation rules), `quirks/change-password-URLs.json`, `quirks/shared-credentials.json`; the `passwordrules` attribute is "an open WHATWG proposal and supported in Safari". Evidence: https://github.com/apple/password-manager-resources .
- `/.well-known/change-password`: W3C Working Draft of the Web Application Security WG, latest dated 3 June 2024; Chrome password manager supports it since version 86 (search result summary; https://www.w3.org/TR/change-password-url/ was not fetched, so the date and status are medium confidence).
- Confidence: high for the first two; medium for the third.

**G2. Design consequence.**
- Generation and storage happen in the core (OS CSPRNG, no custom construction). The field value is then in the page, so the generated password inherits the "agent can see this" label under PD-22. EC-27 (site rejects, or accepts but vault fails to store, or the reverse) is a two-phase problem: Kexat must store the candidate as a pending version before the form is submitted and confirm it only after the site accepted it (Inference). PD-21 already keeps every earlier version, so a failed change can fall back.

## 3 Options compared

### 3.1 SSH signing

| Option | Pros | Cons | Security | Reliability | Performance | Operational cost |
|---|---|---|---|---|---|---|
| A. Vault core speaks the agent protocol with full bind enforcement (recommended) | Meets PD-25 for cooperating clients; works with stock `ssh`, git over ssh, ProxyJump; fail-closed for others | Must implement the parser, bind verification and the sign-data checks; ssh clients that never bind are unusable | Strong against MITM and wrong host; only recorded hosts reachable; a hostile client can still use the key against recorded hosts | High for OpenSSH-based clients; unknown for others | One local round trip per login | Medium: fuzz the parser, keep host-key records |
| B. Plain agent with no bind (Secretive style, 1Password style) | Simple; works with every client | Cannot verify the destination; PD-25 cannot be met; any process can ask the key to sign for any server | Weak | High | Same | Low |
| C. `vault ssh` wrapper where the core is the SSH client | Vault sees the real destination directly; could add command policy later | Needs a full SSH client in the core (large audited surface or a vetted library), breaks every tool that shells out to `ssh`, git remotes need `GIT_SSH_COMMAND` | Strong, plus command-level control | Medium | Medium | High |

### 3.2 Browser fill transport

| Option | Pros | Cons | Security | Reliability | Performance | Operational cost |
|---|---|---|---|---|---|---|
| A. MV3 extension + native messaging shim + core over a local socket (recommended) | Standard pattern (Bitwarden desktop bridge, KeePassXC, Apple Passwords); no network listener; browser restricts which extension may start the shim | Shim cannot authenticate its caller (B3); per-browser manifests; Ego support unverified | Moderate; boundary is guard level and Touch ID, not site check | Good; SW kept alive by open port | Low latency | Medium: ship and sign shim, write manifests per browser |
| B. Extension to core over localhost HTTP or WebSocket | No per-browser manifest | Any local process or web page can try the port; DNS rebinding and CSRF defenses needed; no allowed-origins gate | Worse than A | Medium | Low | Medium |
| C. Core drives the page itself through CDP (outside the extension) | No extension | Needs a debugging endpoint the agent can reach too; Chrome restricts debugging on the default profile (UNVERIFIED for Ego) [corrected in verification: confirmed for Chrome 136 and later, `--remote-debugging-port` and `--remote-debugging-pipe` are ignored on the default data directory, https://developer.chrome.com/blog/remote-debugging-port ; still UNVERIFIED for Ego] | Worse | Low | Low | High |
| D. Vault-run login with session hand-off (OQ-03, deferred) | Only route where the agent never sees the password | Second browser engine; some sites break | Best | Unknown | Slow | High |

### 3.3 Passkey authenticator in the browser

| Option | Pros | Cons | Security | Reliability | Operational cost |
|---|---|---|---|---|---|
| A. Main-world override of `navigator.credentials` with native fallback (recommended) | Proven (Bitwarden, KeePassXC); origin available from the extension side; owner's other authenticators keep working | Page or CDP script can interfere; fragile across Chromium changes; conflicts with other managers | Assertions are not secret; private key never leaves the core | Medium | Medium |
| B. `chrome.webAuthenticationProxy` | Official API, below page level | Remote-desktop purpose; suspends all other WebAuthn; no origin in the request; single attach | Unknown (origin) | Unknown | Medium |
| C. CDP WebAuthn virtual authenticator | Easy | Private key crosses to the agent side (protocol `Credential` carries the key); experimental | Rejected | Low | Low |
| D. macOS credential-provider extension | OS-native | No evidence Chromium honors it; UNVERIFIED | Unknown | Unknown | High |

### 3.4 Agent attribution on the SSH socket

| Option | Pros | Cons |
|---|---|---|
| A. One socket per agent session, created by a vault launcher that exports `SSH_AUTH_SOCK` (recommended) | Clean mapping to PD-03 sessions; `LOCAL_PEERTOKEN` as a second signal | Needs a launcher; clients that override `IdentityAgent` or env bypass it (they then get no keys) |
| B. One shared socket, attribute by peer process ancestry | No launcher | Ancestry walks are racy; weaker attribution |

## 4 Recommendation for this product

1. **SSH: build Option A.** Implement RFC 9987 plus the three OpenSSH extensions Kexat needs (`session-bind`, and its own recorded-host check in place of `restrict-destination`). Apply these rules at sign time. Each rule comes from S4, adapted to PD-25:
   1. Refuse to sign on a connection with no valid bind (fail closed).
   2. The bound host key must be in the owner's recorded host-key list for that key.
   3. The data must parse as a user-auth request (SSH_MSG_USERAUTH_REQUEST); its session ID must equal the most recent bound session ID.
   4. If the request is host-bound, its embedded host key must equal the bound host key.
   5. Refuse any bind with `is_forwarding` true on day one, so no agent forwarding.
   6. Refuse all non-user-auth data, including sshsig, which is already PD-25's "no git commit signing".
   - [corrected in verification] The sentence above says "three OpenSSH extensions" but names two; Kexat needs `session-bind@openssh.com` (plus RFC 9987's `query`), and replaces `restrict-destination-v00@openssh.com` with its own recorded-host list. Add these rules, each taken from OpenSSH's code or its own security fixes:
   7. Accept exactly one bind per connection, with `is_forwarding` false. Any failed, refused or second bind poisons the connection: refuse every later list and sign request on it (OpenSSH 9.6 added the same rule after a fail-open case).
   8. Process and record binds the same way whether Kexat is locked or not (PD-04). OpenSSH 10.5 (2026-08-11) fixed a security bug where binds were refused while the agent was locked, which let destination-restricted keys be used remotely. The invariant is: a connection never becomes usable without a valid recorded bind.
   9. A bind with a host-key type Kexat cannot verify fails and poisons the connection; it never degrades to "unbound but usable".
   10. Check the user name in the request against the owner-recorded user for that host when one is recorded, and always show it in the popup. Port OpenSSH's caps (`AGENT_MAX_LEN`, `AGENT_MAX_SID_LEN`, `AGENT_MAX_SESSION_IDS`, `AGENT_USER_CONSTRAINT_MAX_LEN`).
   11. Refuse SHA-1 RSA signatures (sign requests without the `SSH_AGENT_RSA_SHA2_256` or `SSH_AGENT_RSA_SHA2_512` flags, RFC 9987 Sections 5.6.1 and 8.3) for imported RSA keys; generate Ed25519 for new keys (the refusal policy is Inference, the flags are sourced). Use a side-channel resistant signing library (RFC 9987 Section 10).
   - Reason: these are OpenSSH's own checks, so behavior matches a trusted implementation and Kexat adds no new protocol idea. Verify bind signatures with a vetted library; do not hand-write signature verification. Cap message size at 256 KiB like OpenSSH, and fuzz the parser.
   - Return an empty identity list on an unbound connection, and filter the list to keys whose recorded hosts contain the bound host key. S3 shows ssh binds before it lists identities, so this also avoids the six-key limit that 1Password documents and leaks nothing to a hostile client (PD-10).
   - Inference, not sourced: a replayed bind yields only a signature for a dead session, so it is harmless to PD-25; a hostile local client can only ever reach recorded hosts, because a valid bind needs the real server's host-key signature.
   - Recorded host keys are an owner action under PD-06. Never read them from a `known_hosts` file the agent can write; the owner confirms the fingerprint in Kexat's own window.
   - ProxyJump works if each jump host is also recorded with its own key (S6, to be tested).
   - SSH approvals: show the popup as soon as the bind arrives, state the recorded host and user (Kexat writes the text, FR-12). Document that an unanswered first prompt can outlive `LoginGraceTime` (S7); the next attempt after approval is immediate.
   - Rejected: B (cannot meet PD-25), C (large surface, breaks tooling; revisit when command-level policy is wanted).
2. **Sockets: Option A in 3.4.** Short path (104 bytes), ACL or group so the owner account can connect while the core stays in its own account (PD-26), attribution by `LOCAL_PEERTOKEN` for the popup text only. State plainly that this is attribution for honest agents (PD-03).
3. **Browser fill: Option A in 3.2.** Extension in MV3 with the service worker relaying to a native messaging shim, and the shim relaying to the core over a Unix socket. The core owns all secrets and never stores them in extension storage. Install system-level host manifests (root-owned, written during the PD-14 administrator step) for every supported browser; do not rely on a user-level manifest the agent can edit. Rejected: B, C. D stays deferred as OQ-03 says.
   - [corrected in verification] A root-owned system manifest does not stop the agent: Chromium reads the user-level manifest first (B1). The only browser-side control is the managed policy `NativeMessagingUserLevelHosts` = false, which needs a configuration profile or MDM, adds an owner step beyond PD-14's five, is per browser (Ego Lite's policy domain is unknown), and disables every other user-level host on the Mac (today the Claude extension host and Bitwarden's bridge are user-level). The extension ID is also clonable: an unpacked extension whose manifest `key` copies the vault's public key gets the same ID and passes `allowed_origins` (https://developer.chrome.com/docs/extensions/reference/manifest/key). Design consequence: treat the whole extension-shim channel as reachable by the agent (B3 already says this), put nothing behind it that the guard level and Touch ID do not already gate, and state the limit under PD-22 rather than claiming a manifest-based control.
4. **Treat the shim as untrusted input everywhere.** The core must apply the guard level and the Touch ID rules to every fill request, whatever the origin string says. The site check only protects against web pages, not against an agent (B3, C1). Keep PD-22's label and warning exactly as written.
5. **Fill and submit.** Fill and submit in one step in the extension's isolated world, as 1Password does, with the secret passing from core to extension to the page only at the moment of fill. This reduces accidental exposure only.
6. **Passkeys: Option A in 3.3.** Override `navigator.credentials.create/get` in the main world with a native fallback. Take the origin from the extension side (frame URL via the service worker `sender`), never from the page script. The core shows the relying-party ID and origin in its own Touch ID prompt and signs only after a fresh Touch ID (PD-23), setting UP and UV in the authenticator data. Handle `mediation: conditional` for get as a normal prompt, never silently. Do not use `webAuthenticationProxy` or CDP virtual authenticators.
   - [corrected in verification] Passkey creation was not covered. Conditional create requires the client to set UP and UV to FALSE unless performed explicitly (P1). Kexat must never create a passkey silently: either pass conditional create through to the native implementation, or perform Touch ID explicitly (the spec allows it). Any passkey registered while an agent drives the page is an agent-supplied place of use (PD-08: marked and unused until the owner approves it once) and an agent-created secret (PD-09: Ask).
7. **TOTP.** Store the seed as given. Importer accepts raw base32 (ignore spaces, case and padding), `otpauth://totp` with algorithm, digits and period, and `steam://` as a flagged unofficial type. Day one: skip HOTP (needs a persisted counter). The core computes the code; defaults 30 seconds and 6 digits; if fewer than about 3 seconds remain, wait for the next step (Inference, protects against the one-step delay rule in RFC 6238). Never reuse a code twice in the same step.
8. **New passwords (P-06).** The core generates with the OS CSPRNG. Rules source order: the field's `passwordrules` or `minlength`/`maxlength`/`pattern`, then Apple's quirks list, then a conservative default. Fill both password fields, store as a pending version first, mark confirmed only after the page navigates away from the form without an error (heuristic) and tell the owner when the outcome was uncertain (EC-27). `autocomplete="new-password"` and the `.well-known/change-password` URL are hints, not guarantees. [corrected in verification] On a signup page the site is supplied by the agent, so PD-08 applies: the new secret's place of use is marked and unused until the owner approves it once; the generated value was placed in an agent-readable page, so PD-09's label is set.
9. **Ego Lite gate.** Do not build the fill path until tests T1 and T2 pass. If Ego Lite cannot run the extension and its host, the owner's own browser has no fill path; the fallbacks are Option D in 3.2 or a supported Chromium browser the owner uses for the agent.

## 5 Systemic risks

1. **Ego Lite may not support extensions or native messaging (gating).** Closed-source fork, no docs, profile empty. If it does not, FR-20 has no path in the owner's own workflow (B6).
2. **The extension and shim are indistinguishable from an agent that runs the shim or uses CDP.** A hostile agent can ask for any Free login or TOTP code for any site and the site check will not stop it; `Fetch.fulfillRequest` also lets it serve its own page under the real origin. This is already the PD-22 position, but it means Free website logins are readable by the agent in practice, and "log shows only fills" is not evidence of safe use (B3, C1).
3. **User-level native messaging manifests are writable by the owner account (the agent).** If a user-level manifest takes precedence (UNVERIFIED), an agent can point the extension at its own host. [corrected in verification: CONFIRMED, the user-level manifest takes precedence unless a managed policy disables user-level hosts; system-level root-owned manifests are not a mitigation, see B1 and recommendation 3.] The extension then sends it fill requests and anything the extension captures. Mitigation: system-level root-owned manifests, and the extension must never send typed credentials to the host (no "capture on submit" in the first release) (Inference).
4. **Per-assertion Touch ID is incompatible with unattended passkey use, and the prompt can be gamed by an agent that chooses rpId and challenge.** An approved assertion is a bearer artifact for one login at that relying party, usable from another client if the agent relayed the challenge. The prompt text is the only defense (Inference). Also PD-07's 5-minute wait may exceed the WebAuthn `timeout` the site asked for (UNVERIFIED; the spec treats it as a hint).
5. **SSH is blind to the key, not to the server.** After a signed login the agent has a shell on the recorded host and can read whatever that host holds. Also: non-cooperating SSH clients (VS Code Remote-SSH, JetBrains, Go, libssh2 tools) will fail closed (UNVERIFIED which ones bind); `ssh -J` users must record every hop.
6. **No macOS precedent for destination enforcement.** Secretive disables bind and 1Password's docs do not describe it. The first release will be the first real test of the agent-side checks; port OpenSSH's logic faithfully and budget for fuzzing and an external review of the parser.
7. **Passkey override is a main-world patch.** Page script, a CDP-injected script or another extension (1Password reportedly blocks overrides) can break it. A Chromium change can too. Bitwarden itself says there is no other API (P2, P4).
8. **Hardware-bound SSH keys would conflict with backup and recovery.** Kexat chose software keys (PD-18, PD-19) so the key can leave the Enclave only by design; compromise of the core account exposes every key (Inference).
9. **Port-pinned assumptions about Chromium:** MV3 service worker lifetime, `minimum_chrome_version` 134 in Bitwarden, and Ego tracking Chromium 158; extension APIs can change under a closed fork Kexat does not control.

## 6 Open items needing a hands-on test on a real Mac

Describe only; do not run during this design phase.

- **T1. Does Ego Lite load an MV3 extension?** In Ego Lite, open `chrome://extensions`, enable developer mode, load a minimal MV3 extension that has `nativeMessaging`, and also try to install from the Chrome Web Store. Repeat inside an agent task space (created through `ego-browser`), because the profile and the task space may differ. Record whether extensions run in task spaces.
- **T2. Which native messaging manifest location does Ego Lite read, and in which order?** Put a harmless echo host manifest in turn at `~/Library/Application Support/Citro Labs/ego lite/NativeMessagingHosts/`, `~/Library/Application Support/Chromium/NativeMessagingHosts/`, `/Library/Application Support/Chromium/NativeMessagingHosts/` and `/Library/Google/Chrome/NativeMessagingHosts/`. Note which one Ego launches, what happens when two disagree (system vs user precedence), and whether a managed policy such as `NativeMessagingUserLevelHosts` is honored. Also confirm the host receives the origin argument.
- **T3. Bind coverage.** Run `ssh -vvv` (and `-J`) against a test server with a throwaway agent that logs messages; check that "bound agent to hostkey" appears for: `/usr/bin/ssh`, git over SSH using Apple Git, Homebrew ssh, VS Code Remote-SSH, one libssh2 tool and one Go tool. Confirm that clients without a bind fail closed against the vault and what error the agent sees. Confirm ProxyJump binds the target's host key, and what happens with `ForwardAgent yes`.
- **T4. Which CDP commands reach Ego's agent channel.** Through `ego.sendCDPMessage` and the CLI, test `Runtime.evaluate` on a test password field, `DOMSnapshot.captureSnapshot` `inputValue`, `Network.getRequestPostData`, `Fetch.fulfillRequest` on a real origin, `Target.getTargets` listing the extension service worker, `Extensions.getStorageItems` and `Extensions.loadUnpacked`. This sets the true scope of PD-22 and decides whether any extension storage is exposed.
- **T5. Shim spoofing.** Start the native host directly from a shell with the extension origin as argument and confirm the core cannot tell it from the browser launch (B3), and check what `LOCAL_PEERTOKEN` shows for each.
- **T6. Passkey flow in Ego.** With a test relying party, confirm main-world override works with a document_start content script, that `mediation: conditional` and the `webauthn` autofill token reach the override, and that the browser's native passkey path remains reachable via the saved fallback. Measure how long a site keeps a `get()` pending (its `timeout`) against the 5-minute popup.
- **T7. `webAuthenticationProxy` origin.** Only if the team wants to keep this option: attach a minimal extension and log what `onGetRequest` delivers (is the origin present, is `rpId` required in `requestDetailsJson`), and whether other authenticators stop working while attached.
- **T8. Login grace and Ask timing.** Measure how often an SSH login to a typical server (default `LoginGraceTime`) is lost while the first Ask popup is waiting, and whether `ssh` prints something the agent can act on.
- **T9. Password rules and change flow.** On a sample of 20 real signup and change-password pages, check how often `autocomplete="new-password"`, `passwordrules`, Apple quirks and `.well-known/change-password` give a working generated password on the first try, and how reliably success can be detected.
- **T10. Bitwarden export.** Export a password-protected JSON (PD-16) with a TOTP item, a Steam item and an SSH key; confirm the TOTP field name, how a bare secret versus an `otpauth` URI is stored, and the SSH key format. [corrected in verification] Partly resolved from source: Bitwarden's export model has `login.totp`, `login.fido2Credentials`, and SSH key fields `privateKey`, `publicKey`, `keyFingerprint` (https://raw.githubusercontent.com/bitwarden/clients/main/libs/common/src/models/export/login.export.ts and `ssh-key.export.ts`). The test is still needed for value formats and for whether passkey private keys are present in the export.

## 7 Sources list

All fetched or read on 2026-12-06.

- RFC 9987, SSH Agent Protocol: https://www.rfc-editor.org/rfc/rfc9987.txt ; https://datatracker.ietf.org/doc/draft-ietf-sshm-ssh-agent/
- OpenSSH `PROTOCOL.agent`: https://raw.githubusercontent.com/openssh/openssh-portable/master/PROTOCOL.agent
- OpenSSH source: `ssh-agent.c`, `sshconnect2.c`, `authfd.c`, `sshd_config.5` under https://raw.githubusercontent.com/openssh/openssh-portable/master/
- OpenSSH agent restrictions design page: https://www.openssh.org/agent-restrict.html
- Secretive: https://github.com/maxgoedjen/secretive ; https://raw.githubusercontent.com/maxgoedjen/secretive/main/Sources/Packages/Sources/SecretAgentKit/Agent.swift ; https://raw.githubusercontent.com/maxgoedjen/secretive/main/SECURITY.md
- 1Password SSH agent: https://www.1password.dev/ssh/agent/ ; https://www.1password.dev/ssh/agent/security/
- 1Password for agents: https://support.1password.com/1password-claude-security/
- xnu `un.h`: https://raw.githubusercontent.com/apple-oss-distributions/xnu/main/bsd/sys/un.h
- Chrome native messaging: https://developer.chrome.com/docs/extensions/develop/concepts/native-messaging
- Chromium paths: https://chromium.googlesource.com/chromium/src/+/main/chrome/common/chrome_paths.cc ; https://chromium.googlesource.com/chromium/src/+/main/chrome/browser/extensions/api/messaging/native_process_launcher.cc
- Chrome extension docs: https://developer.chrome.com/docs/extensions/develop/concepts/content-scripts ; https://developer.chrome.com/docs/extensions/develop/migrate/what-is-mv3 ; https://developer.chrome.com/docs/extensions/develop/concepts/service-workers/lifecycle ; https://developer.chrome.com/docs/extensions/reference/api/webAuthenticationProxy
- Bitwarden: https://raw.githubusercontent.com/bitwarden/clients/main/apps/browser/src/manifest.v3.json ; https://contributing.bitwarden.com/architecture/deep-dives/passkeys/implementations/provider/browser-extension ; https://bitwarden.com/help/authenticator-keys/
- KeePassXC-Browser protocol: https://raw.githubusercontent.com/keepassxreboot/keepassxc-browser/develop/keepassxc-protocol.md
- Ego Lite: https://github.com/citrolabs/ego-lite ; https://raw.githubusercontent.com/citrolabs/ego-lite/main/README.md ; https://raw.githubusercontent.com/citrolabs/ego-lite/main/docs/native-bindings-api.md ; https://github.com/citrolabs/ego-lite/wiki ; local files under `/Applications/ego lite.app` and `~/Library/Application Support/Citro Labs/ego lite/`
- DevTools protocol: https://raw.githubusercontent.com/ChromeDevTools/devtools-protocol/master/json/browser_protocol.json ; https://raw.githubusercontent.com/ChromeDevTools/devtools-protocol/master/json/js_protocol.json
- WebAuthn Level 3 source: https://raw.githubusercontent.com/w3c/webauthn/main/index.bs ; published page https://www.w3.org/TR/webauthn-3/ (blocked by bot check from this environment)
- WHATWG autofill field names: https://html.spec.whatwg.org/multipage/form-control-infrastructure.html#autofill-field-names
- Apple password manager resources: https://github.com/apple/password-manager-resources
- W3C change-password URL: https://www.w3.org/TR/change-password-url/ (status from search results only)
- RFC 6238 and RFC 4226: https://www.rfc-editor.org/rfc/rfc6238.txt ; https://www.rfc-editor.org/rfc/rfc4226.txt
- Google Authenticator Key URI format: https://github.com/google/google-authenticator/wiki/Key-Uri-Format
- Passkeys in Chrome on macOS: https://developer.chrome.com/blog/passkeys-on-icloud-keychain
- Prior project research reused as context, not as evidence: earlier project research (OQ-03)

## 8 Independent verification (2026-12-06)

Reviewer: independent fact-checker. Method: fresh fetch of each primary source on 2026-12-06 (source text downloaded and searched, not summarized), plus read-only local file reads. Nothing was run or installed. Verdicts: CONFIRMED (matches the fresh source), CORRECTED (wrong or imprecise; fix made inline and marked "[corrected in verification]"), UNVERIFIED (not re-checked or not checkable today).

### 8.1 Verdict

The SSH design (Option A) and the browser transport (Option A) stand. The SSH facts are accurate and well sourced. One recommendation is wrong and one is incomplete: system-level native messaging manifests do not protect the shim (user-level wins in Chromium), and the passkey section ignores silent conditional create. The SSH sign-time rules miss three fail-closed rules that OpenSSH itself had to add after security bugs.

### 8.2 Checked claims

| # | Claim (section) | Verdict | Primary source checked 2026-12-06 |
|---|---|---|---|
| 1 | RFC 9987 "SSH Agent Protocol", Standards Track, May 2026, D. Miller; defines `query` (5.8.1) and constraint extensions (5.2.7.3); no `session-bind` or `restrict-destination` (S1) | CONFIRMED | https://www.rfc-editor.org/rfc/rfc9987.txt |
| 2 | RFC 9987 Section 10 says socket access "must" be controlled; `SSH_AUTH_SOCK` and implicit mechanism text (S1) | CORRECTED: SHOULD, and the text is in the Introduction | same |
| 3 | `PROTOCOL.agent` rev 1.26 (2026/06/02) points to RFC 9987; `session-bind@openssh.com` carries hostkey, session ID, signature, `is_forwarding` (S2) | CONFIRMED | https://raw.githubusercontent.com/openssh/openssh-portable/master/PROTOCOL.agent |
| 4 | Agent "refuses a duplicate session ID" (S2) | CORRECTED: per-connection only; same ID plus same key is a no-op on forwarding binds; any bind after an auth bind is refused | https://raw.githubusercontent.com/openssh/openssh-portable/master/ssh-agent.c (`process_ext_session_bind`) |
| 5 | `ssh` binds then lists identities, bind failure logged at debug2 only; hostbound method used when server supports it (S3) | CONFIRMED | https://raw.githubusercontent.com/openssh/openssh-portable/master/sshconnect2.c (`get_agent_identities`, lines 1640 to 1662; 1332 to 1338) |
| 6 | `process_sign_request2` checks (1) to (7); `AGENT_MAX_LEN` 256 KiB (S4) | CONFIRMED, CORRECTED for omissions (user-name check, parser strictness, caps) | ssh-agent.c lines 94, 905 to 975, 733 to 800 |
| 7 | Destination constraints introduced in OpenSSH 8.9; replay and "through" limits; user-auth only (S5) | CONFIRMED (8.9 released 2022-02-23) | https://www.openssh.org/agent-restrict.html ; https://www.openssh.org/releasenotes.html |
| 8 | ProxyJump runs key exchange end to end with the target (S6) | CONFIRMED as mechanism (child `ssh -W`); runtime still T3 | https://raw.githubusercontent.com/openssh/openssh-portable/master/ssh.c (near line 1352) |
| 9 | `LoginGraceTime` default 120 seconds (S7) | CONFIRMED | https://raw.githubusercontent.com/openssh/openssh-portable/master/sshd_config.5 |
| 10 | Secretive disables session-bind ("disabled until forward enforcement is handled") (S8) | CONFIRMED | https://raw.githubusercontent.com/maxgoedjen/secretive/main/Sources/Packages/Sources/SecretAgentKit/Agent.swift (lines 93 to 104) |
| 11 | 1Password scopes; "Approve for all applications"; access restricted only by socket file permissions (S9) | CONFIRMED; forwarding page also has no bind or destination terms | https://www.1password.dev/ssh/agent/security/ ; https://www.1password.dev/ssh/agent/forwarding/ |
| 12 | `LOCAL_PEERCRED` to `LOCAL_PEERTOKEN` (0x001 to 0x006), `sun_path[104]` (S10) | CONFIRMED (public under `_DARWIN_C_SOURCE`) | https://raw.githubusercontent.com/apple-oss-distributions/xnu/main/bsd/sys/un.h |
| 13 | Native messaging: 1 MB host-to-browser, 64 MiB browser-to-host, no wildcards in `allowed_origins`, origin as first argument, macOS paths, not callable from content scripts (B1) | CONFIRMED | https://developer.chrome.com/docs/extensions/develop/concepts/native-messaging.md.txt |
| 14 | System vs user manifest precedence UNVERIFIED (B1); system root-owned manifest as mitigation (Rec 3, Risk 3) | CORRECTED: user-level is read first; only managed `NativeMessagingUserLevelHosts=false` disables it | https://chromium.googlesource.com/chromium/src/+/main/chrome/browser/extensions/api/messaging/launch_context_posix.cc ; `chrome_messaging_delegate.cc` (same folder) |
| 15 | SW stops after 30 s idle; Chrome 110 API calls reset timer; `connectNative` keeps SW alive since Chrome 105 (B4) | CONFIRMED; missed: a single request over 5 minutes also terminates the SW | https://developer.chrome.com/docs/extensions/develop/concepts/service-workers/lifecycle.md.txt |
| 16 | Bitwarden manifest: `minimum_chrome_version` 134, permissions, all frames (B5) | CONFIRMED with small correction (`nativeMessaging` optional; one script not all-frames) | https://raw.githubusercontent.com/bitwarden/clients/main/apps/browser/src/manifest.v3.json |
| 17 | KeePassXC-Browser uses a proxy over native messaging (B5, was UNVERIFIED) | CONFIRMED | https://raw.githubusercontent.com/keepassxreboot/keepassxc-browser/develop/README.md ; protocol doc |
| 18 | Ego Lite engine Chromium 158.0.8127.89, app 0.6.4.31, zero extensions, no NativeMessagingHosts folder (B2, B6) | CONFIRMED locally; now three profiles | local files under `~/Library/Application Support/Citro Labs/ego lite/` and the app's `Info.plist` |
| 19 | All CDP commands listed in C1 exist | CONFIRMED; `DOMSnapshot`, `Accessibility.getFullAXTree`, `Storage.getCookies`, `Extensions.*`, `WebAuthn.*` are experimental; `Network.getAllCookies` is deprecated; WebAuthn `Credential` type includes `privateKey` | https://raw.githubusercontent.com/ChromeDevTools/devtools-protocol/master/json/browser_protocol.json and js_protocol.json |
| 20 | `Extensions.loadUnpacked` needs special launch flags | UNVERIFIED: search results quote the protocol text as requiring `--remote-debugging-pipe` and `--enable-unsafe-extension-debugging`; the PDL file itself was not decoded | search result pointing to https://chromium.googlesource.com/devtools/devtools-frontend/+/main/node_modules/devtools-protocol/pdl/domains/Extensions.pdl |
| 21 | Chrome restricts debugging on the default profile (3.2 C) | CONFIRMED for Chrome 136 and later | https://developer.chrome.com/blog/remote-debugging-port.md.txt |
| 22 | RFC 6238 Informational; X 30, T0 0; SHA-256/512 MAY; at most one step delay RECOMMENDED; no second acceptance (T1) | CONFIRMED | https://www.rfc-editor.org/rfc/rfc6238.txt |
| 23 | RFC 4226: at least 6 digits; secret at least 128 bits, 160 RECOMMENDED (T1) | CONFIRMED | https://www.rfc-editor.org/rfc/rfc4226.txt |
| 24 | otpauth defaults; Google Authenticator ignores `algorithm`, `period`, and `digits` on Android (T2) | CONFIRMED | https://raw.githubusercontent.com/wiki/google/google-authenticator/Key-Uri-Format.md |
| 25 | Bitwarden export TOTP field is `login.totp` (T2, was UNVERIFIED) | CONFIRMED in the export model source; also `fido2Credentials` and SSH key fields | https://raw.githubusercontent.com/bitwarden/clients/main/libs/common/src/models/export/login.export.ts |
| 26 | WebAuthn Level 3 REC 2026-08-25; previous CR 2026-05-26; get-assertion `requireUserPresence` constant TRUE (P1) | CONFIRMED from spec source (TR page returned HTTP 403 again) | https://raw.githubusercontent.com/w3c/webauthn/main/index.bs |
| 27 | Conditional create: UP "may be FALSE" (P1) | CORRECTED: client MUST set UP and UV FALSE unless performed explicitly | same, near line 1721 |
| 28 | Bitwarden: only way is replacing the native implementation; UP always; UV not fully supported; not full CTAP2; native fallback (P2) | CONFIRMED | https://contributing.bitwarden.com/architecture/deep-dives/passkeys/implementations/provider/browser-extension |
| 29 | `webAuthenticationProxy`: remote desktop purpose; suspends regular WebAuthn; one extension; only `requestId` and `requestDetailsJson` (P3) | CONFIRMED; availability line CORRECTED (Chrome 115+, MV3; 148 is the `browser.*` alias) | https://developer.chrome.com/docs/extensions/reference/api/webAuthenticationProxy.md.txt |
| 30 | Chrome iCloud Keychain passkeys from Chrome 118 (P4) | CONFIRMED (macOS 13.5 or later) | https://developer.chrome.com/blog/passkeys-on-icloud-keychain.md.txt |
| 31 | Extension ID can be fixed by manifest `key` (new, used in 8.3) | CONFIRMED | https://developer.chrome.com/docs/extensions/reference/manifest/key.md.txt |
| 32 | `/.well-known/change-password` W3C WD dated 3 June 2024; Chrome support since 86 (G1) | UNVERIFIED (w3.org returned HTTP 403) | https://www.w3.org/TR/change-password-url/ |
| 33 | datatracker v16 and last update 2026-05-28 (S1); Apple `/usr/bin/ssh` is OpenSSH_10.3p1 with bind strings (S3); 1Password-for-agents quotes (B5); Ego CDP split `page.cdp()`/`task.cdp()` (B6) | UNVERIFIED by this reviewer (not re-fetched or would require running a binary) | as cited in sections 2.1, 2.2 |

### 8.3 Challenges

**C-1. Native messaging precedence breaks recommendation 3 (high).** Chromium launches the user-level manifest when one exists. A hostile agent writes `~/Library/Application Support/<browser>/NativeMessagingHosts/<vault host>.json` pointing to its own binary and gets every message the extension sends to the host, and can answer the extension with forged replies (for example a fake "filled" status). It can also clone the extension ID through the manifest `key` and load its own extension where unpacked loading is possible (Chrome removed `--load-extension` from branded builds in 137 per the Chromium extensions PSA https://groups.google.com/a/chromium.org/g/chromium-extensions/c/1-g8EFx2BBY , seen through search results, not read directly; Ego Lite is not Chrome-branded, so the flag likely still works there: UNVERIFIED). Fix: drop the system-manifest claim; keep the core as the only gate; never let the extension send data to the host that the guard level does not already allow the agent to have; no credential capture on submit.

**C-2. SSH rules miss OpenSSH's own fail-open lessons (high).** The release notes show destination enforcement failing open three times in the reference implementation: OpenSSH 9.3 (2023-03-15) `ssh-add -h` constraints silently not sent for smartcard keys; 9.6 (2023-12-18) added "refuse signing operations on destination-constrained keys if a previous session-bind operation has failed" to prevent a fail-open with mismatched key-type support; 10.5 (2026-08-11) fixed binds being refused while the agent was locked, which let restricted keys be used remotely. PD-04 makes the vault "locked" at every start, so the 10.5 bug class applies directly. Rules 7 to 9 were added to recommendation 1.

**C-3. Host-key recording has no trust source (high, missed).** The bind tells the vault a host key, never a host name. Recommendation 1 says the owner confirms the fingerprint in the Kexat window, but an owner cannot judge a fingerprint, and recording the key seen on first connection trusts whatever answered (possibly a MITM, possibly a host the agent chose). The design must name what the record trusts: the provider's published fingerprints (GitHub publishes its host key fingerprints at https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/githubs-ssh-key-fingerprints, checked 2026-12-06; other providers UNVERIFIED), a fingerprint the owner obtains out of band (for example from the server's console), or a host CA. The owner's `known_hosts` is a display hint only, never a trust source: it is writable by the agent and Kexat cannot tell when an entry was made (recommendation 1, PD-15 logic). PD-25's guarantee is only as good as this step.

**C-4. Strongest SSH alternative not considered.** Run the stock, pinned OpenSSH `ssh-agent` under the PD-26 core account, load keys with `ssh-add -h` destination constraints and `-c`, and set `SSH_ASKPASS` to the Kexat prompt. Pros: inherits OpenSSH's audited parser and every future fix. Cons: the confirm answer is an exit code (a flag, which conflicts with PD-23's signature rule), one socket loses PD-03 attribution, no PD-02 session approvals, decrypted keys live in `ssh-agent` memory, and the prompt text cannot name the destination (the source carries an "XXX display fwd_host/dest_host in askpass UI" note). Verdict: keep Option A, but use stock `ssh-agent` with equivalent constraints as a differential-test oracle for Kexat's parser and checks. A Rust library (`ssh-agent-lib`) appears to parse `SessionBind`; this is a lead from search results only.

**C-5. Passkey creation path (medium).** Silent conditional create plus an agent driving the page means a new credential could appear without the owner. Covered in recommendation 6 with PD-08 and PD-09.

**C-6. Service worker 5-minute request limit vs PD-07 5-minute wait (medium).** Chrome terminates a service worker when a single event or API call takes longer than 5 minutes. A fill or passkey request that waits on a 5-minute Ask popup sits exactly at that limit. Design the relay as asynchronous port messages (request, later reply), never one long call, and add this to T6 and T8.

**C-7. Signup and change flows conflict with PD-08 unless handled (medium).** A site supplied by the agent is an agent-supplied place of use. Recommendation 8 now says so.

**C-8. Side channels (low).** RFC 9987 Section 10 says agents SHOULD use side-channel resistant implementations because a local client can request many signatures. Bind enforcement limits what is signed but not how often; add rate limits per connection (Inference, not sourced).

**C-9. No PD conflict found in the SSH design.** Rule 5 (no forwarding) and rule 6 (no sshsig) match PD-25. The browser design matches PD-22 once C-1 is accepted as a stated limit rather than a control. Recommendation 3's "PD-14 administrator step" writing root files is no longer needed.

### 8.4 Remaining UNVERIFIED

- Whether Ego Lite loads extensions, runs native messaging, honors Chromium managed policies, and under which preference domain (T1, T2).
- Which CDP commands Ego's agent channel permits (T4); exact gating of `Extensions.loadUnpacked`.
- Which non-OpenSSH clients send `session-bind` (T3).
- Whether a manually installed macOS configuration profile counts as a managed preference for `NativeMessagingUserLevelHosts` in Chrome and in Ego Lite.
- Whether a pending native-port reply counts toward the service worker 5-minute limit.
- Whether Bitwarden's export includes passkey private keys in `fido2Credentials` (T10).
- `.well-known/change-password` status, WebAuthn TR page itself, 1Password-for-agents page, Apple `/usr/bin/ssh` version (not re-checked).
