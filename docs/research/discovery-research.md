# Research Done During Discovery

**Purpose:** the evidence behind three early design decisions. Each topic's findings were attacked by an independent fact-checker that re-fetched the cited sources. All sources were checked on 2026-12-06. This file is a summary.

**Note (2026-12-09):** the product is named Kexat (PD-56); "the vault" in this record means the product unless it names the vault file or database. Later decisions superseded parts of what these findings supported: the browser extension, website fill and passkeys are out of the first release (PD-48, ADR 0046), and Kexat is the agent vault only, with the owner keeping their existing password manager (PD-49). **Note (2026-12-11):** the browser cut was reversed in part: website login, signup and passkeys return in the first release through a Chrome extension (PD-63, PD-66, ADR 0052, accepted 2026-12-12, PD-93).

**How to read it:** "Confirmed" means a primary source was fetched and supports the claim. "Unverified" means no primary source could be fetched; do not rely on it. "Inference" means a conclusion drawn by the researchers, not a statement in any source.

## 1. How an approval request reaches the owner

Supports decisions D-05, P-02, P-03, P-09.

**Question:** when an agent requests a secret set to Ask, how does the request reach the owner at the computer, in another room and away from home, what must it show, and which proven patterns work with no vendor-run server?

### Confirmed findings

- **At the computer, every proven system uses a local prompt from a trusted process, with no server.** 1Password's SSH agent and CLI, Secretive and OpenSSH `ssh-add -c` all work this way. Secretive shows the most context: requesting app, destination `user@host` and secret name. The OpenSSH prompt shows only the key fingerprint and comment; its source code carries a note that the destination host is known but not displayed.
- **A click-only prompt can be bypassed by software that controls the screen.** 1Password's CLI security page states that macOS apps with accessibility permission may get around its authorization prompt, and that root can bypass it while the app is unlocked. An agent that drives the screen is such an actor.
- **Proven "remember" windows:** 1Password CLI uses 10 minutes of inactivity with a 12 hour cap, revoked when the app locks. 1Password SSH agent offers until lock, until quit, or 4, 12 or 24 hours. Secretive offers 1 minute, 5 minutes, 1 hour or 24 hours. `sudo` defaults to 5 minutes.
- **Requester identity is coarse in proven tools.** The 1Password SSH agent approves an application including all its subprocesses; Secretive attributes a request to the nearest GUI ancestor app. Two agent sessions inside one terminal look identical. 1Password for Claude handles this with per-session enrollment.
- **Native phone push requires a vendor relay.** Bitwarden self-hosted defaults to Bitwarden's push relay and mobile push stops without it. ntfy's documentation states that instant iOS push is impossible without a central server. Home Assistant's local push works only on the home network.
- **Web Push is the exception.** A web page added to the iPhone Home Screen (iOS 16.4 and later) can receive push sent directly from a self-hosted server using a key that server generates, with no Apple developer account and no relay run by the software vendor (WebKit blog, RFC 8292). Apple's push service still carries the message and sees metadata. Self-hosted ntfy already sends Web Push this way.
- **Web Push constraints:** it requires a secure context, so a plain `http://192.168.x.x` address does not work and the Mac needs a publicly trusted HTTPS name. Safari does not support action buttons in notifications, so a tap must open the approval page. The phone's answer must still reach the vault, which away from home needs a private network or tunnel. Apple may deliver a push after its expiry time, so Kexat must enforce expiry itself.
- **Plain Approve/Deny push is a documented attack target.** MITRE ATT&CK T1621 lists groups that flood users with prompts until one is accepted. Uber's 2022 breach used this. NIST SP 800-63B-4 rejects approve-only push and says the number of pushes should be limited.
- **Number matching does not transfer to an unattended agent.** It relies on the human seeing the screen that started the request. When an agent starts the request and the owner is elsewhere, there is no such screen.
- **The prompt must show the real operation and be bound to it.** EU payment rules (PSD2 dynamic linking) require showing amount and payee and invalidate the approval if either changes. 1Password for Claude shows the agent's stated reason as untrusted text.
- **Standards for decoupled approval:** OpenID CIBA and OAuth RFC 8628 share a shape (opaque request handle, the client polls, fixed end states, deny on expiry). CIBA explicitly leaves delivery of the prompt to the human out of scope. The MCP specification (revision 2026-07-28) forbids servers from requesting passwords or keys from users through form-mode elicitation.

### Recommendation taken

One approval request, shown on every paired screen, first answer wins. First release: a native prompt at the Mac confirmed with Touch ID. Later: the same request as a Kexat-served web page on the phone, with Web Push as a doorbell and a private network for reachability. No native phone app and no vendor relay.

### Unverified

- Whether Touch ID can be fully bypassed by software that controls the screen.
- How fast and reliable Web Push delivery to an iPhone is in practice.
- Who operates the relay in 1Password's Secure Agentic Autofill.

### Key sources

- https://www.1password.dev/cli/app-integration-security/
- https://www.1password.dev/ssh/agent/security/
- https://support.1password.com/1password-claude-security/
- https://webkit.org/blog/13878/web-push-for-web-apps-on-ios-and-ipados/
- https://www.rfc-editor.org/rfc/rfc8292.html
- https://docs.ntfy.sh/config/
- https://bitwarden.com/help/configure-push-relay/
- https://attack.mitre.org/techniques/T1621/
- https://www.uber.com/en-US/newsroom/security-update/
- https://openid.net/specs/openid-client-initiated-backchannel-authentication-core-1_0.html
- https://modelcontextprotocol.io/specification/2026-07-28/client/elicitation

## 2. Backup and recovery after the Mac is lost

Supports decisions D-11, P-07, P-08.

**Question:** the Mac is stolen or dies and every secret was only in the vault. How do proven systems let the owner recover on a new machine with no vendor server, and what must the owner do at setup?

### Confirmed findings

- **A key held in the Secure Enclave cannot leave the Mac that created it.** Apple states there is no mechanism to transfer key data into or out of the Secure Enclave. If Touch ID through the Secure Enclave were the only protection of the vault key, a dead Mac would mean total loss. Recovery needs a second, portable path.
- **A dead Mac's internal disk cannot be read in another machine.** Apple ties the data to the device's hardware identifier. The only recovery path is a copy kept off the Mac.
- **Recovery needs two things: a key and a current encrypted copy of the vault.** A word list or printed key holds no user data. 1Password's Emergency Kit works only because the encrypted data sits on 1Password's servers; a vendor-free design must keep its own off-device copy.
- **1Password's recovery flows all depend on its servers.** Its security white paper also states that the Secret Key is stored on the device with only OS protection, so a stolen device or device backup is protected by the account password alone.
- **A backup protected only by a human password can be guessed offline without limit.** LastPass's 2022 notice confirms that encrypted vault backups were stolen and that brute-force guessing was the risk. A 2025 US forfeiture complaint attributes about $150M of theft to data decrypted from a password manager breach in those months (the complaint does not name LastPass). Apple's keychain escrow limits guessing only because it runs on Apple's hardware. A vendor-free backup therefore needs a generated high-entropy key.
- **Key strength:** NIST SP 800-57 Part 1 Rev 5 treats 128 bits or more as acceptable beyond 2030 for protecting data. The 64-bit minimum in SP 800-63B-4 for saved recovery codes assumes an online service that limits guesses and does not apply to an offline backup.
- **If a passphrase is involved, it needs a memory-hard key derivation function.** OWASP recommends Argon2id, with scrypt as the fallback. Argon2 is not NIST-approved today; NIST has announced a revision of SP 800-132 that will approve a memory-hard function.
- **Closest shipped model with no vendor server: KeePassXC.** One fully encrypted file, storable in any cloud folder, with no backdoor. Its automatic backup is off by default and writes next to the database, so it does not survive loss of the machine unless reconfigured.
- **Backups must be taken consistently and verified.** SQLite's Online Backup API produces a consistent snapshot of a database being written; copying a live file does not. restic and Borg provide integrity checks. NIST SP 800-53 CP-9 calls for testing backups. Trezor hardware wallets provide a "check backup" dry run.
- **A cloud folder is acceptable for the encrypted file but not as the only copy.** Version history is limited (Dropbox keeps 30 days on basic plans). With iCloud "Optimize Mac Storage" the Mac may hold no full local copy.
- **Passkeys and authenticator seeds can be backed up when they are stored in the vault file.** KeePassXC restores passkeys with the database. NIST SP 800-63B-4 accepts exporting one-time-code secrets to an encrypted store. Passkeys bound to a device's hardware cannot be restored and must be re-enrolled per site.
- **After a theft, replace the keys.** NIST SP 800-57 Appendix B.3 says a key that may be compromised shall be replaced as soon as possible after recovery.
- **Every zero-knowledge vendor states that it cannot rescue a user who loses all recovery material.** 1Password, Bitwarden, Proton and Apple (for its end-to-end encrypted data) all say so.
- **A server-free safety net exists:** SLIP-0039 (status Final) splits a secret into shares where a threshold number is needed and fewer reveal nothing.
- **Bitwarden import facts for day one:** only its JSON export includes passkeys; an account-restricted encrypted export cannot be imported elsewhere; a password-protected export can.

### Recommendation taken

Touch ID for daily unlock. At setup Kexat generates a recovery key, shows it once and the owner prints it. Kexat automatically writes an encrypted backup to a location the owner chooses, protected by a key that does not depend on the Mac. Setup is not complete until a restore check passes. On a new Mac: install, point at the backup, enter the recovery key. After a theft Kexat generates fresh keys. No backdoor.

### Unverified

- Whether forcing a recovery drill at setup measurably reduces loss. No study was found; it is a design inference.
- Whether Time Machine reliably restores keychain-protected key material to a different Mac. Do not depend on it.

### Key sources

- https://developer.apple.com/documentation/security/protecting-keys-with-the-secure-enclave
- https://support.apple.com/guide/security/secure-enclave-sec59b0b31ff/web
- https://agilebits.github.io/security-design/leopard.html
- https://agilebits.github.io/security-design/restore.html
- https://blog.lastpass.com/posts/notice-of-recent-security-incident
- https://keepassxc.org/docs/KeePassXC_UserGuide
- https://nvlpubs.nist.gov/nistpubs/SpecialPublications/NIST.SP.800-57pt1r5.pdf
- https://pages.nist.gov/800-63-4/sp800-63b.html
- https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html
- https://github.com/satoshilabs/slips/blob/master/slip-0039.md
- https://bitwarden.com/help/export-your-data/
- https://bitwarden.com/help/encrypted-export/

## 3. Using API keys, tokens and SSH keys in a terminal without reading them

Supports decisions D-17, D-18.

**Question:** a coding agent chooses the command. How do proven systems let a process use a credential without the process being able to read or exfiltrate it, including when the agent is tricked and actively tries?

### Confirmed findings

- **Handing a secret to a child process is never secret-blind.** `op run`, `doppler run`, `infisical run`, envconsul, aws-vault and file-based secrets all leave plaintext where the child can read it. 1Password's output masking hides a secret only when it is printed to standard output or standard error. On macOS a process of the same user can read another process's environment, and the agent can simply run `env` in its own child.
- **Credential helpers print the secret on request.** `git credential fill`, `gh auth token` and `aws configure export-credentials` all output the credential. A vault that backs these helpers is not blind.
- **Real attacks took secrets exactly this way.** The 2025 Nx "s1ngularity" compromise and the Shai-Hulud npm worm harvested environment variables, dotfiles and CLI token stores. GitGuardian reports that 85% of s1ngularity-infected systems ran macOS. CVE-2026-21852 let a malicious repository redirect Claude Code's API key to an attacker's server through a project settings file.
- **What works for HTTP APIs: a proxy outside the agent that attaches the credential.** The agent sends a request with a placeholder or no credential; the proxy adds the real one for an allowed destination. Shipping examples: Anthropic's Claude Code cloud sessions (git credentials stay outside the sandbox; a proxy attaches the real token after checking the operation), Docker Sandboxes (host proxy overwrites the auth header; the sandbox sees a placeholder), and Fly.io's open-source Tokenizer. Infisical's Agent Vault follows the same pattern and is labelled an experimental research preview.
- **Binding each credential to its real destination is the control that stops exfiltration.** Without it a tricked client can ask the proxy to send the secret to a service that echoes it back. Fly's Tokenizer has allowed-host settings for this reason. It also matters which part of the request the secret may be placed in; substitution limited to an auth header is safer than substitution anywhere in the request.
- **The proxy must not trust client-supplied settings.** A destination or account chosen by the project or the agent defeats the binding (CVE-2026-21852, and the "Claude Pirate" research where an allowlisted host was used with the attacker's own key). Vault policy must live where the agent cannot write.
- **Inspecting HTTPS requires the client to trust a local certificate authority.** Claude Code's documentation calls its TLS-terminating mode experimental. Clients that ignore proxy settings or pin certificates do not work through such a proxy.
- **What works for SSH: the agent pattern.** Kexat holds the private key and returns only signatures (RFC 9987, the SSH Agent Protocol, May 2026). Git commit signing works through the same socket. The stock OpenSSH agent accepts any process of the same user, so it cannot tell the agent from the owner; Kexat needs its own per-request identification and approval. Any plaintext key file left in `~/.ssh` defeats this.
- **Databases:** password authentication cannot be made blind at the client, but a protocol-aware broker can log in on the client's behalf (CyberArk Secretless Broker, Infisical Agent Vault). PostgreSQL also supports client-certificate authentication, which can use a non-exportable key.
- **Short-lived and narrowly scoped credentials reduce harm but are readable.** GitHub App installation tokens last one hour and can be limited to specific repositories and permissions; Kexat can hold the parent key and mint them. Many services a solo developer uses only offer long-lived static keys.
- **Residual risk in every pattern:** a client that is allowed to use a credential can use it for anything the service permits while access lasts. This is the confused-deputy risk and matches non-goal D-02.
- **Model-level defenses are not a control.** Research on the GitHub MCP server showed a frontier model being manipulated. Vendors of agent sandboxes state that sandboxing reduces risk and is not a complete isolation boundary.

### Recommendation taken

Kexat acts as a middleman. For web APIs and GitHub it attaches the credential to the outgoing request, only for that credential's real destination. For SSH it signs. Tools that cannot work this way receive the credential directly and that secret is visibly labelled as readable by the agent.

### Unverified

- How 1Password's output masking is implemented beyond exact matching.
- Default read restrictions on `~/.ssh` and environment variables in OpenAI Codex's sandbox.

### Key sources

- https://www.1password.dev/cli/reference/commands/run
- https://www.anthropic.com/engineering/claude-code-sandboxing
- https://code.claude.com/docs/en/sandboxing
- https://docs.docker.com/ai/sandboxes/security/credentials/
- https://github.com/superfly/tokenizer
- https://fly.io/blog/tokenized-tokens/
- https://infisical.com/docs/documentation/platform/agent-vault/how-it-works
- https://www.rfc-editor.org/rfc/rfc9987.html
- https://man.openbsd.org/ssh-agent.1
- https://git-scm.com/docs/git-credential
- https://blog.gitguardian.com/the-nx-s1ngularity-attack-inside-the-credential-leak/
- https://www.wiz.io/blog/shai-hulud-2-0-ongoing-supply-chain-attack
- https://research.checkpoint.com/2026/rce-and-api-token-exfiltration-through-claude-code-project-files-cve-2025-59536/
- https://docs.github.com/en/apps/creating-github-apps/authenticating-with-a-github-app/generating-a-json-web-token-jwt-for-a-github-app
