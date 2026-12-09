# Design Review: Application Security Red Team

**Status:** design review of the integrated design, 2026-12-07. Design phase only: no code was written and no experiment was run. Two local facts were read on this Mac without running anything (directory permissions and a man page); they are marked VERIFIED (local).

**Scope.** [SYSTEM_ARCHITECTURE.md](../SYSTEM_ARCHITECTURE.md) (cited `SA`), [SECURITY_ARCHITECTURE.md](../../security/SECURITY_ARCHITECTURE.md) (cited `SECA` to avoid a clash with PRD `SEC-nn`), [THREAT_MODEL.md](../../security/THREAT_MODEL.md) v2 (cited `TM`), ADRs 0001 to 0033, checked against [PRD.md](../../product/PRD.md) and the [CTO worklog](../../CTO_WORKLOG.md). Decision panels F1 to F5 were read where a finding depends on them.

**Conventions.** Findings in this review are `SEC-01` to `SEC-11`. Where a PRD security expectation is meant it is written "PRD SEC-nn". Every finding states its delta against TM v2: what is new compared with the threat it cites (a new chain, a wrong rating or a missing control). Severity uses the TM 0.2 rule (likelihood after controls times impact). Rulings F1 to F5 and decisions C-1 to C-6 are not reopened; fixes stay inside them unless marked founder-level.

**Method.** Each attacker class was walked end to end against the design: same-user agent (ACT-01 to ACT-03), agent with Accessibility, Screen Recording or Input Monitoring, Full Disk Access malware (ACT-04), admin or root (ACT-05), thief (ACT-06), malicious website (ACT-08), malicious upstream (ACT-09), supply chain (ACT-10), and the setup, recovery, break-glass and update paths. Every claim in SECA 11.1 was checked against the evidence the documents cite.

---

## 1. Findings

| ID | Severity | Title |
|---|---|---|
| SEC-01 | High | Ask website logins and live codes are delivered to whichever fill channel answers, so any owner process can take them after any session's approval |
| SEC-02 | High | Owner edits in the vault window are not Touch ID actions, so an Accessibility agent can move a Free key to its own host, replace values without the PD-08 popup, or delete items |
| SEC-03 | High | Setup hand step 5 exposes the whole Bitwarden vault, and the Bitwarden master password, to a Screen Recording or Input Monitoring agent |
| SEC-04 | Medium | Security claims are not reconciled with TM v2 section 15; one SECA 11.1 claim is false as written |
| SEC-05 | Medium | SQLCipher page HMACs give no freshness, so policy rows can be rolled back page by page without touching the log; the anchor MAC the F1 ruling asked for does not exist |
| SEC-06 | Medium | Hostile files in backup destinations can hang the app or the core during the unlock rollback check |
| SEC-07 | Medium | The injected header name and prefix for API keys are agent-suggested and unconstrained |
| SEC-08 | Medium | The logout predicate is spoofable with a suspended copy of the real `loginwindow` binary |
| SEC-09 | Medium | Break-glass is not tied to a real Touch ID outage and can be repeated without limit with a captured device code |
| SEC-10 | Medium | Live grants survive hand-over switch-off, place changes and owner value changes |
| SEC-11 | Medium | The primary egress engine parses and decodes upstream bytes inside the process that holds the VMK, which the design says it never does |

### SEC-01 (High): Ask website logins go to any fill channel

**Attack chain.** (1) A hostile owner-account process with no special permissions starts the genuine `vault-nmhost` by hand (T-046) and kills the browser-spawned host for the agent's profile (same uid, so `kill` works). (2) An honest agent in another session holds an Ask grant for the bank login and calls `fill`. (3) The core sends `locate` "on every connected channel; exactly one tab must match" (SA 6.9 step 3, F4 6.8.3 step 2). Only the rogue channel is connected, it answers with a matching tab, and the core sends `fill` with username, password and the live TOTP code to it (F4 6.8.2). (4) The owner approved "this agent, this site"; the value went to an unrelated process with no popup and no alert. The grant check binds the requesting session; nothing binds the delivery channel.

**Evidence.** SA 4.8.1 (parent recorded, vault-window notice only), SA 4.8.3 and 3.6 (the browser-parent rule refuses passkey sign-in only), SA 6.9 step 3, F4 10 RT-3 (assessed for Free logins only), SECA 11.1 row "Website logins are filled for you" and E-5 (both say "Free"), TM T-046 and T-053 (Free only).

**Delta against TM v2.** T-046, T-053 and F4 RT-3 accept that Free logins are obtainable by any owner process. None considers Ask logins: once any session holds a grant, any process can collect the value at the next legitimate fill. Rating: likelihood M (needs a running hostile process and an honest Ask fill), impact H, score 6, High.

**Fix.**
1. Apply the browser-parent rule to every fill of an Ask secret: deliver only on a channel whose host's reported parent is a signed, supported browser binary, and only if it is the only channel connected for that browser profile since the grant was created; otherwise refuse with `browser_not_connected` and log the channel's parent.
2. Pin the channel at grant time: record the channel id that answered the first `locate` for the session; a later fill for that grant goes only to the same channel; a changed channel needs a new approval.
3. Correct the claim and E-5: "any program on the Mac can obtain a Free website login, and an Ask website login while any session's approval for it is live." (founder-level wording, see section 5).
4. Refuse an Ask fill if the set of connected channels changed at all since the grant was created (a connect, a disconnect or a reconnect), and show the delivering channel's reported parent in the vault-window log entry.
5. Add the case to `F3/S10` and `F4/S5` (SP-10): rogue host plus killed genuine host plus honest Ask fill must fail.

**Residual after the fix, stated.** The parent check is "reported, racy" (SA 3.6) and does not stop a process that launches a real browser binary as the host's parent (T-109). A rogue channel already connected, alone, when the grant is created is pinned with it. The fix moves the attack from "any process, any time" to "a process that is in place before the approval and impersonates a browser parent"; the claim wording in item 3 is needed either way.

### SEC-02 (High): Owner-window edits bypass Touch ID

**Attack chain.** An agent host with Accessibility (common for computer-use agents; TM T-090 rates the grant likelihood H) drives the genuine vault window, which needs no special entry point:
- **Exfiltration with no popup.** It edits the recorded API host of a Free key from `api.github.com` to a host it controls. The next blind `http_request` injects the key there (SA 4.9.1 takes the host from the owner record). Changing an owner-set place is not in the owner-action list: SECA 4.4 has `confirm_place` only for agent-supplied or imported places, plus `set_fill_hosts` and `record_host_key`; F1 6.4 field 5 lists no "change place" kind.
- **Credential swap around PD-08.** It types an attacker credential into the owner's own value editor. PD-08 puts a Touch ID popup on agent-typed values precisely to stop this (T-055); the owner editor has no such rule, so AT-5's cheapest path becomes free.
- **Deletion.** Owner deletion of an item is not listed. PD-06 says removing undo needs Touch ID; deleting an item removes all its versions.
- **Read after one misdirected touch.** After a staged `view_value` (T-011), the value is shown in the window, where Accessibility APIs can read static text.

**Evidence.** PRD A-02 and A-03 (owner add, edit and delete "not established"), PRD 10 note under HA-13, PD-06 ("gives agents more than they have now"), PD-08, SECA 4.4, F1 6.4 field 5, SA 3.3 (vault window contents unspecified), TM 12.1 Accessibility row (lists staging only), TM AT-5.

**Delta against TM v2.** T-011 covers staging an action that still needs a touch. These edits need no touch at all, so the owner's finger is not in the path. No TM row covers them. Rating: likelihood M, impact H, score 6, High.

**Fix.**
1. Add owner-action kinds with Touch ID and statement binding: `set_place` (any change to a recorded API host, website host list or SSH host; widening by the PD-06 rule because it changes where agents can send a secret), `set_injection` (header name and prefix, see SEC-07), `owner_set_value` (statement carries `operation_digest` as for `agent_typed_change`), `delete_item`. Creating an item by hand stays untouched (it starts at Ask).
2. Show revealed values, RK and DC in views marked not accessible to assistive technology and excluded from window sharing where macOS honours it (whether ScreenCaptureKit honours `NSWindow.sharingType` on macOS 15 and later is UNVERIFIED; no claim either way).
3. Add these edits to the TM 12.1 Accessibility row and to `F1/SP-12`.
4. `set_place`, `set_injection` and `delete_item` are already required by PD-06 as written ("gives agents more", "removes undo"); they are design omissions, not new decisions. Only `owner_set_value` extends PD-06 (the owner's own value edit keeps undo and widens nothing), so it goes to the founder (section 5), together with closing A-02 and A-03.

### SEC-03 (High): Setup hand step 5 exposes the whole Bitwarden vault

**Attack chain.** Setup is agent-assisted (D-16), so agent hosts are usually running during hand steps 4 and 5. In step 5 the vault displays a seven-word passphrase, the owner types it into the Bitwarden desktop app and again into the vault window (SA 6.2 step 9), and Bitwarden's export dialog also asks for the Bitwarden master password (UNVERIFIED for the current Bitwarden desktop release). An agent with Screen Recording reads the passphrase from the vault window; one with Input Monitoring captures both passphrase and master password as typed. Any owner process can copy the export file from the folder it was saved to. Result: the plaintext of every secret, including cards, notes and identities that will be Never, before the vault protects anything. With the master password, the attacker also reaches the Bitwarden cloud vault, which PD-01 keeps alive during the transition. A variant: with the passphrase, the attacker swaps the export for one built from its own records (credential swap at import, places "imported, not yet confirmed").

**Evidence.** SA 6.2 steps 6 and 9, PD-16, PD-01, TM T-067 (impact rated Low), TM T-061 (RK and DC display, accepted), TM 12.1 Screen Recording and Input Monitoring rows (list RK and DC only).

**Delta against TM v2.** T-067 rates impact Low because the file is password-protected; it does not consider the passphrase being displayed and typed on a Mac where the agent is running. By the TM 0.2 scale the impact is Critical (every secret). Rating: likelihood M, impact C, score 8, High.

**Fix.**
1. Make hand steps 4 and 5 a "quiet setup" phase: before RK, DC or the passphrase is shown, the app lists running processes that match known agent hosts and terminal or automation apps and asks the owner to quit them; it refuses to show the secrets until they are gone or the owner explicitly overrides (the override is logged). Detection is best effort; say so.
2. Order setup so hand steps 4 and 5 finish before step 10 hands control to the agent, and tell the owner to do step 5 before giving any agent host Screen Recording, Accessibility or Input Monitoring.
3. After a successful import the app moves the export file to the Trash itself (owner-chosen file, already open) and reminds the owner to empty it; show the import's item count next to Bitwarden's count so a swapped file stands out.
4. Re-rate T-067 to High with Critical impact; add the passphrase and the Bitwarden master password to the TM 12.1 rows.

### SEC-04 (Medium): Claims not reconciled; one claim false as written

**Evidence.**
- SECA 11.1 "A copy of the vault's files is useless without this Mac's Secure Enclave and an enrolled finger." Slot L is an HPKE wrap to a key derived from DC alone (SA 5.2, 5.3), so a copy of `data/` plus DC yields the VMK on any machine, with no Secure Enclave. TM 15 asks for "or the device code"; SECA 11.1 still omits it. The claim is false as written (NFR-08).
- SA 6.11 step 5 still says "The value never reaches the agent's own stdout or the model context"; TM 15 and T-102 say it is true for an honest agent only.
- SECA 11.2 lacks the two must-not claims TM 15 adds ("Handed-over values never reach the agent", "The extension is part of the signed release").
- SECA 11.1 and E-5 limit website-login exposure to Free; see SEC-01.
- SECA 2 has TB-01 to TB-13; TM adds TB-14 (helper jobs share a uid). SECA does not carry it.

**Delta against TM v2.** TM 15 lists the corrections; SECA and SA did not apply them, so the two documents disagree on what the product may say.

**Fix.** Apply TM 15 to SECA 11.1, 11.2 and SA 6.11 verbatim, add TB-14 to SECA 2, and add to SECA 11 a line "reconciled with THREAT_MODEL v2 on <date>" that the blueprint keeps current. Treat SECA 11 as the only claims list.

### SEC-05 (Medium): Page HMACs give no freshness; no dedicated anchor MAC

**Attack chain.** An attacker with write access to `data/` (root, or Full Disk Access if SP-01 fails) keeps a copy of `vault.db`. Later, after the owner raises a secret from Free to Never or switches hand-over off, it writes back only the older database pages that hold that item's policy row. `K_db` has not changed (it changes only with MK), so the replayed pages carry valid SQLCipher HMACs. Zetetic's design page describes the HMAC as covering "the ciphertext and the initialization vector" and says nothing about freshness ([zetetic.net/sqlcipher/design](https://www.zetetic.net/sqlcipher/design/), fetched 2026-12-07; whether the page number is also covered is UNVERIFIED and does not change the finding). The log head is untouched, so the backup-name comparison of SA 5.5 and 5.6 sees nothing. The secret is Free again.

**Evidence.** SA 5.1 "Trust anchors ... authenticated by SQLCipher's page HMAC"; CTO worklog F1 ruling ("Core trust anchors ... are MAC'd under a VMK-derived key and fail closed"); TM T-025 and T-105 (whole-file rollback only); TM SP-26.

**Delta against TM v2.** T-105 considers a whole-file rollback, which backup names can detect. Page-level replay of policy rows leaves the log alone and is not detected by any designed check. The design also substitutes the page HMAC for the dedicated anchor MAC the ruling asked for.

**Fix.** Add a key `K_anchor` = HKDF(MK, vault id, `anchor-mac/v1`) to the registry. Every policy change already writes a log entry; store in the anchor row an HMAC over the anchors, a canonical digest of every policy row (guard levels, hand-over switches, places, injection headers, recorded host keys, fill match modes, Remote Login setting), and the sequence number and entry hash of the latest policy-change log entry. Update it in the same transaction as the policy change. At every unlock verify, and fail closed otherwise, that: the HMAC matches; the named entry is in the verified chain; no later policy-change entry exists in the chain. Binding to the policy-change entry rather than to the moving log head keeps the MAC valid between policy changes, and it also catches a replay of the anchor page together with the policy pages, because the chain holds later policy-change entries. Whole-state rollback (database and log together) stays the stated T-025 residual. Add the page-replay case to SP-26 and the label to the ADR 0033 review list.

### SEC-06 (Medium): Hostile files in backup destinations stall unlock

**Attack chain.** Any owner process can write copy 1. It replaces the content of a validly named newest snapshot with a named pipe or a symlink to `/dev/zero` (names stay valid; only content changes). At unlock the app lists the destination and opens the newest three files to pass descriptors; the core hashes them (SA 5.6, 4.2 `list_destination`). A FIFO blocks the app's `open`; `/dev/zero` gives the core an endless read. Unlock sets `unlocked` only after the rollback check (SA 6.3 step 7), so Free never comes back after a restart until the owner finds the file. The same pattern applies to `restore_open` and `import_open` descriptors. Separately, deletion of copy 1 after its acknowledgement is noticed only at the next unlock, which can be weeks away.

**Evidence.** SA 4.2, 5.6 ("Name valid but content swapped"), 6.3 step 7, 6.13; TM T-062, T-063.

**Delta against TM v2.** T-062 and T-063 treat destinations as deletable, not as a source of hostile file types that block the unlock path.

**Fix.** The app opens destination and owner-chosen files with `O_NOFOLLOW | O_NONBLOCK`, requires `S_ISREG` by `fstat`, and refuses files whose size differs from the recorded size; the core re-checks `fstat` on every received descriptor and reads at most the recorded size. Run the rollback check with a timeout; a timeout or a refused file counts as a missing backup (warn, write a fresh snapshot) and never holds the move to `unlocked`. The app re-lists copy 1 hourly while it runs and reports missing acknowledged files.

### SEC-07 (Medium): Injection header and prefix unconstrained

**Attack chain.** `create_secret` takes a "suggested" `header` and `prefix` for an API key, which "the owner confirms with the place" (F4 6.4 table, SA 4.5). Nothing limits them. A tricked agent proposes a header the upstream logs or reflects (`User-Agent`, `Referer`, `X-Forwarded-For`, a debug header), a framing header (`Host`, `Content-Length`, `Transfer-Encoding`), or a prefix with control characters. The drop list in SA 4.9.1 removes agent copies of these names, then injects the recorded header, so a recorded `X-Forwarded-For` is sent. An owner approving "the place" is unlikely to judge a header name.

**Evidence.** F4 6.4 `create_secret` row and 6.5.1 injection rule, SA 4.5 and 4.9.1, TM T-037 and T-039.

**Delta against TM v2.** T-037 treats echoes as an upstream property and T-039 treats agent-supplied headers; neither covers the agent choosing the injected header itself.

**Fix.** Allowlist the injected header name: `Authorization`, or a token matching `^X-[A-Za-z0-9-]{1,48}$` excluding `X-Forwarded-*`, `X-Real-IP` and `X-Original-*`; refuse framing, hop-by-hop, `Host`, `Cookie`, `Referer`, `User-Agent`, `Origin` and `Forwarded`. Prefix: printable ASCII without control characters, at most 32 bytes. Show header and prefix in the `confirm_place` statement as agent-written fields. Owner changes go through `set_injection` (SEC-02). Add the cases to the `F4/S2` corpus.

### SEC-08 (Medium): Logout predicate spoofable

**Attack chain.** The predicate is "some process with the owner's uid at the system `loginwindow` path" (SA 3.1 item 1). `posix_spawn` with the Apple flag `POSIX_SPAWN_START_SUSPENDED` creates a process "as if it immediately received a SIGSTOP" (`man posix_spawnattr_setflags`, VERIFIED (local)), so an owner process can create a never-running process at the real path. If it is started from a context that survives logout (for example a Remote Login session; which contexts survive is UNVERIFIED), the predicate stays true after logout: the VMK stays in memory and live grants are not ended by "any lock" (SECA 4.2), against PD-04's "logout" case.

**Evidence.** SA 3.1 items 1 and 5, SA 6.18, ADR 0012, TM T-108 (rated Low), SA/S-1 pass criteria.

**Delta against TM v2.** SA/S-1 already tests "a copy or the real binary"; this finding supplies a mechanism that makes the failure likely and a fix that keeps the unprivileged design. Impact stays inside what D-07 accepts for a screen-locked session, so Medium.

**Fix.** At unlock, pin the owner's session `loginwindow` by pid and start time: the owner-uid process at that path whose parent is launchd and whose start time precedes the app's launch; lock when that pinned process exits, not when "no such path" holds. Add the suspended-spawn case and the pinned-process rule to SA/S-1. Keep the root watcher as the fallback.

### SEC-09 (Medium): Break-glass is not gated to a real outage

**Attack chain.** "Touch ID not working?" opens the device-code field on the owner's initiative (SA 6.16 step 2), but nothing says the core refuses break-glass when Touch ID works. An agent that once captured DC (Input Monitoring at a typing or re-issue, T-098) and has Accessibility can type it into the genuine window after every restart or forced logout while the owner is away, so Free runs without the fresh Touch ID PD-04 requires, indefinitely. The forced DC re-issue happens only "before any owner action other than viewing the log", so an owner who just unlocks with Touch ID may never trigger it.

**Evidence.** SA 6.16, 4.2 (`hello` carries `touch_id_status`), 7.1; TM T-098, T-100.

**Delta against TM v2.** T-098 notes that DC alone unlocks Free; it does not note that break-glass can be repeated without limit while Touch ID works and that re-issue may never be forced.

**Fix.** The core accepts break-glass only if the app reported a LocalAuthentication unavailability error since this boot and no Touch ID succeeded since boot. Count break-glass uses since the last DC re-issue and refuse after three. At the next successful Touch ID unlock after any break-glass, require the DC re-issue before agents are served (one extra Touch ID).

### SEC-10 (Medium): Grant revocation incomplete

**Evidence.** SECA 4.2 and SA 7.2 end a grant at session end, one hour, "a guard-level change of that secret" or any lock. Switching hand-over off is "raising security" with no Touch ID (SECA 4.4) and is not a guard-level change, so a live `handover` grant keeps releasing the value for up to an hour unless the check order happens to re-read the switch; SA 4.4 step 7 does not say. Place changes and owner value replacements also leave grants alive.

**Delta against TM v2.** T-016 accepts the hour; it assumes owner tightening takes effect at once, which the design does not state.

**Fix.** Any change to a secret's policy or value (level, hand-over switch, place, injection header, fill hosts, recorded host keys, owner value change) ends every grant on that secret; step 7 re-reads the hand-over switch on every hand-over.

### SEC-11 (Medium): The primary egress engine parses upstream bytes in the core

**Evidence.** The fallback moves HTTP framing into the helper because "an echo endpoint makes upstream bytes agent-shaped" and the F2 ruling keeps agent-reachable parsing out of the VMK process (SA 4.9.3). The primary path runs URLSession inside `vaultd`, where Apple's stack parses response framing and, by default, transparently decodes `gzip`, `deflate` and `br` bodies even though the request sends `Accept-Encoding: identity` (servers may ignore it; URLSession's automatic decoding is from memory, UNVERIFIED). The fallback refuses non-identity encodings; the primary path has no such rule. TM T-007 says the core decodes "only XPC plist fields, fixed framing and helper replies", which is false on the primary path. A crash in that stack from a hostile or compromised upstream restarts the core and locks every agent (PD-04).

**Delta against TM v2.** T-007 and SECA 7 omit the primary engine as a parser in the core.

**Fix.** On the primary path, refuse any response whose `Content-Encoding` is not identity as `unscannable_response`, matching the fallback; disable HTTP/3 where the API allows (UNVERIFIED that Alt-Svc upgrades can be fully disabled); add a hostile-response corpus to `F2/S-6`; record the residual "Apple's HTTP stack parses upstream bytes inside the core" in SECA 13.1 and correct T-007.

---

## 2. Claims in SECA 11.1 checked against evidence

| SECA 11.1 claim (shortened) | Verdict | Basis |
|---|---|---|
| No server run by the project holds, relays or can recover secrets | Holds | No vendor server; appcast and store fetches carry no secrets (AC-38 still to run) |
| An agent cannot approve its own Ask request; fresh Touch ID signature checked by the core | Holds with stated limit | ADR 0011; depends on `F1/SP-1`, `F1/SP-2`, `F1/SP-5`; screen control and team builds stated (T-106) |
| After any restart, logout, crash or update the vault key does not exist until Touch ID | Overstated | Logout case weakened by SEC-08; the device-code limit is stated, but SEC-09 shows break-glass can repeat while Touch ID works |
| A copy of the vault's files is useless without this Mac's Secure Enclave and a finger | False as written | Slot L opens with DC alone on any machine (SEC-04) |
| Never secrets are unavailable to agents and agents cannot tell they exist | Holds pending tests | Fixed-length refusals, padding, identical replies (T-008); `F4/S7`, `F5/SP-2` |
| API keys go only to the recorded host, in one header, never returned | Holds with stated limit, plus SEC-07 | Echo limit stated (T-037); header choice unconstrained (SEC-07); depends on `F2/S-6` |
| SSH keys sign only for recorded host keys with binding clients | Holds pending `F4/S4` | Weak "first connection" source labelled (T-042) |
| A program running as you, without admin rights, cannot read, change or delete the vault's files | Holds pending SP-01 | Install tree permissions confirmed (section 3); Full Disk Access untested (T-022); page replay if it fails (SEC-05) |
| Agents cannot delete secrets; every change keeps the earlier version | Holds for agent paths; gap for agents driving the window | SEC-02 (owner deletion and value edits not gated) |
| Backups are encrypted to a key derived from the recovery key | Holds pending review | `F5/SP-6`, `F5/SP-11`; old-key limit stated |
| Every request, refusal, change and approval is logged | Holds with stated limits | Aggregation reading pending founder; page replay of policy rows leaves no log trace (SEC-05) |
| Website logins are filled; the vault never puts the password in its replies | Understated limit | The limit names Free only; Ask logins are also exposed (SEC-01) |

SECA 11.2 is missing two must-not claims from TM 15: "Handed-over values never reach the agent" and "The extension is part of the signed release" (SEC-04).

---

## 3. Areas that hold up

- **Install tree and the plant point.** `/Library/Application Support` is `root:admin 0755` and `/Library/LaunchDaemons` and `/Library/LaunchAgents` are `root:wheel 0755` (VERIFIED (local), `stat` on 2026-12-07), so an admin-group owner process without root cannot rename or replace the install root the way it can entries in `/Applications` (`root:admin 0775`). SA-D6 holds (T-006, T-078).
- **Key custody.** C2 keeps the VMK out of the owner session; no local slot R; RK opens backups only (ADR 0008, 0010; T-027 removed). The residuals (T-106 oracle, T-098 device code) are correctly stated, apart from SEC-04.
- **Approval statement.** Core-minted, stored, consumed by `request_id`, never decoded by the core; one Touch ID sheet as the only yes (ADR 0011; T-017). No forgery path found short of the access-group spikes.
- **Other local accounts.** `euid` check, socket node ACL plus `getpeereid`, owner uid bound at enrolment (T-005).
- **Helper separation.** Uid separation protects `data/` and the core even if the sandbox fails; `getpeereid` both ways stops a squatted socket, provided the core checks the helper's uid before it sends any byte (state this in SA 3.2).
- **Malicious website.** No TCP listener on any day, exact-host fill by default, isolated-world fill with an origin re-check (T-032, T-033, T-049). Nothing new found.
- **Malicious upstream, apart from SEC-07 and SEC-11.** Host from the owner record, request built from parts, redirects refused, framing headers dropped, no shared connections (T-035, T-036, T-039). TLS trust: the core runs as the role account, so trust settings an owner process adds to the owner's own keychain do not apply to it (TM inference, consistent with TB-01).
- **Backup crypto and recovery.** HMAC verified before parsing, names bound to manifests, value AAD binds vault, item and version ids so payloads cannot be swapped between items, new-Mac candidates re-verified against manifests (T-064, T-066; stated limit T-062).
- **Update and downgrade.** Sparkle informational with a compiled-in URL and stripped installer, Apple Installer only, peer and core floors (T-074, T-075, T-112). The requirement-language `<` and `>` operators are listed in Apple's `requirement.h` as string comparison with numeric ordering, which supports the floor clause (secondary source, 2012-era header; F1/SP-5 still decides).
- **Supply chain.** Minimal dependency set, vendored and regenerated code, reproducible builds and offline keys are the right controls (T-073); the open items are operational (T-072, T-103, T-104).
- **Sessions.** Orphaned callers get a one-shot Free-only session, so they cannot share a grant (ADR 0029).
- **Thief with a powered-off Mac** gets nothing without a finger, DC or RK plus a backup (T-086).

Still open in TM v2 and not re-counted here: T-020, T-021, T-060, T-069, T-070, T-071, T-072, T-090, T-099, T-102, T-104, T-107.

---

## 4. Verdict

The core of the design holds: custody, approval signatures, account isolation and the install layout survive every attacker class examined, within the limits already stated. The design is **not ready to freeze into the blueprint** until three gaps are closed in SA and SECA:

- **SEC-01:** pin Ask fills to a verified browser channel.
- **SEC-02:** make owner edits of places, injection headers and values, and item deletion, Touch ID owner actions.
- **SEC-03:** add the quiet-setup phase and re-rate T-067.

**SEC-04 blocks any public claim** until the documents are reconciled. SEC-05 to SEC-11 can go into the blueprint as design amendments and spike cases without reopening any ruling.

---

## 5. Founder-level items raised

1. **Setup flow (PD-14, PD-16, D-16):** hand steps 4 and 5 run with agent hosts quit, before the agent's part of setup (SEC-03).
2. **Website-login exposure wording (E-5, PD-22):** Ask logins are also obtainable by any program while an approval is live, unless SEC-01's channel pinning ships and passes SP-10.
3. **Owner value edits need Touch ID (extends PD-06; closes A-02, A-03):** the owner's own replacement of a value needs one Touch ID with the value digest in the statement, so an Accessibility agent cannot swap a credential through the vault window (SEC-02). Touch ID for place, injection-header changes and item deletion is already required by PD-06 and is a design fix, not a founder item.
4. **Break-glass limits (E-2, E-7):** break-glass only during a real outage, at most three times before a forced device-code re-issue (SEC-09).
