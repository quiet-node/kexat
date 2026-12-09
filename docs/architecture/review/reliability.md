# Reliability and Performance Review

**Reviewer role:** Performance and Reliability Engineer. **Date:** 2026-12-07. **Scope:** [SYSTEM_ARCHITECTURE.md](../SYSTEM_ARCHITECTURE.md) (cited as SA), [SECURITY_ARCHITECTURE.md](../../security/SECURITY_ARCHITECTURE.md) (SEC), [THREAT_MODEL.md](../../security/THREAT_MODEL.md) v2 (TM), [ADRs 0001 to 0033](../../adr/README.md), against [PRD.md](../../product/PRD.md). Design phase only: nothing here was run, and every performance number below is arithmetic on the documents' own assumptions, not a measurement.

**Ground rules followed.** The CTO rulings are not reopened. These are treated as accepted and are not findings: PD-04 (any restart locks), the PD-07 cut-off and its counting rules including app-gone popups (F1 RT-10), the 5-minute popup wait, and the C-2 clock rule. Where a finding touches a ruling, the fix is written to leave the ruling intact, or the question is marked as a founder item.

**Severity.** Critical: a likely path to permanent loss of the vault or a silent loss of the backups the product promises. High: a realistic path to losing the vault locally, a long outage of Free, or a broken promise in the PRD. Medium: a bounded outage, a budget that will not hold, or a gap that is cheap to close now and costly after build. Low: noted for completeness.

**Evidence labels.** SA, SEC, TM and ADR citations are to the files in this repository. UNVERIFIED marks a platform behaviour that was not confirmed against a primary source in this review.

## Summary of findings

| ID | Severity | Title |
|---|---|---|
| REL-01 | High | Per-unlock slot rotation has no crash-safe ordering against the slot-epoch anchor |
| REL-02 | High | Staged promotion is internally contradictory and ignores the old WAL |
| REL-03 | High | No schema-migration design; a failing migration is a crash loop that no rollback can leave |
| REL-04 | High | Backups are never proven restorable after day one, and the core does not self-check what it writes |
| REL-05 | High | Successful uses are unbounded and never aggregated, so a runaway Free loop fills the disk and the backups |
| REL-06 | High | The upload-volume budget in SA 9.3 is wrong by one to two orders of magnitude |
| REL-07 | High | A hung or unreachable core is undetected, and agents and the app have no defined behaviour for it |
| REL-08 | Medium | Free latency budget holds only uncontended: per-use fsync, single writer, disk saturated by the agent's own work |
| REL-09 | Medium | Egress has no concurrency cap, no total deadline and no request body cap, and its timeout disagrees with MCP clients |
| REL-10 | Medium | Helper slots can be pinned by idle streams; connection and descriptor caps are unspecified; launchd spawn rate is untested |
| REL-11 | Medium | The courier queue in `tmp/` is unbounded when the app or the destination is down |
| REL-12 | Medium | Refusal-flood control is per connection only, and the aggregation key includes the target |
| REL-13 | Medium | Disk-full handling has no low-water mark, no reserve and an unbounded refusal buffer while unlocked |
| REL-14 | Medium | Stale queued requests and the screen-locked case turn honest churn into cut-off trips |
| REL-15 | Medium | The unlock-time rollback check hashes files that may be cloud-evicted before the vault opens |
| REL-16 | Medium | Backup retention is keyed to the wall clock |
| REL-17 | Medium | Local database damage forces a full recovery-key restore and rotation |
| REL-18 | Medium | Growth over years: log entry size is understated, chain walking is repeated at every unlock, segment retention is ambiguous |
| REL-19 | Low | Logout polling every 2 seconds costs power for no gain once the notification path is proven |

---

## Findings

### REL-01 (High): Per-unlock slot rotation has no crash-safe ordering against the slot-epoch anchor

**Evidence.** SA 6.3 step 6: the core "writes `{e+1, K_{e+1}, new outer}` atomically, forgets K_e, and raises `slot_epoch`". SA 5.1 lists "slot epoch" as a trust anchor that lives inside the encrypted database, and says "any mismatch fails closed". SA 5.3.1 lists the staged operations (setup, restore, re-issue, re-enrolment) and does not list the per-unlock rotation. SA 6.3 step 8 rotates the Secure Enclave keys on a release with a new access group: the core enrols the new keys, re-wraps slot D, and "the app deletes the old keys". SA 8 only covers a failed slot write, not a crash between two writes.

**Failure scenario.** The rotation touches two stores: `slot_d.bin` (a file) and the slot-epoch anchor (a database row). Neither the order nor the comparison rule is defined. Take the order the text implies, file first. Power is lost or the core is killed after `slot_d.bin` is renamed to epoch e+1 and before the anchor commits e+1. At the next unlock the anchor says e and the file says e+1. If the check is equality, which "any mismatch fails closed" says it is, the vault relocks on every unlock from then on. The only defined exits are the device-code re-enrolment (6.16, written for keychain loss and fingerprint change, not for this case) or an RK restore (6.14) that rotates every key and loses up to an hour of changes. Take the other order, anchor first, and a crash leaves the anchor ahead of the file, which is the same failure. The window is milliseconds wide, but it is entered at every login and every update, for the life of the product, on laptops that lose power and are force-restarted. SA 6.3 step 8 widens it: if the app deletes the old Secure Enclave keys while the core's new anchor or re-wrapped slot D is not yet durable, the vault has no key that opens slot D.

**Fix.**

1. Make slot rotation a two-phase operation. Phase one, in one database transaction with full fsync: record `pending_epoch = e+1` in the anchors. Phase two: write and rename `slot_d.bin` at e+1. Phase three: commit `slot_epoch = e+1` and clear `pending_epoch`.
2. Define the unlock rule as: accept a slot file whose epoch is in {slot_epoch, pending_epoch}; reject anything lower than slot_epoch (this keeps the rollback detection the anchor exists for) and anything above pending_epoch. Complete or clear the pending state at that unlock.
3. For SA 6.3 step 8, the app deletes the old Secure Enclave keys only after the core has acknowledged that the new anchors and the re-wrapped slot D are durable on disk. Keep the old keys until then.
4. Add the "power loss between slot rename and anchor commit" case to the F1/SP-9 lifecycle spike with fault injection at each of the three points, and name the recovery path for a mismatch that still occurs (SA 8 table row).

### REL-02 (High): Staged promotion is internally contradictory and ignores the old WAL

**Evidence.** SA 5.3.1 step 3: "Promotion is one ordered sequence of renames, finished by an atomic rename of a `committed` marker; at start the core completes a promotion whose marker exists and deletes any staging directory without one." Step 4 then claims "a crash during re-issue or rotation leaves the previous keys, slots and backups in force". SA 5.3 puts `vault.db`, `vault.db-wal`, `slot_d.bin`, `slot_l.bin`, `owner.hint` and `floor.hint` in `data/`.

**Failure scenario.** The two sentences cannot both be true. If the marker is the last rename, then "completes a promotion whose marker exists" has nothing to complete, and a crash after some renames and before the marker leaves a mixed state that step 3 then deletes the staging copy of: for example a new `vault.db` next to the old `slot_d.bin`. Neither opens. The owner has already typed back a new recovery key and device code that no longer match anything on disk, and the old keys are gone. If the marker is the first step (a roll-forward intent record), the text is coherent but then the promotion must be idempotent, and the document does not say so. Separately, replacing `vault.db` while an old `vault.db-wal` is present makes SQLite replay the old database's WAL frames into the new file (SQLite WAL files are tied to the database by salt values and checkpoint state; behaviour with a swapped main file is undefined for our purposes and must not be relied on). The text does not mention deleting or checkpointing the WAL before the swap.

**Fix.** Replace the rename sequence with one atomic commit point. Build every generation in a directory named for its epoch (`data/g<epoch>/` holding `vault.db`, both slot files and the hints) and make the switch a single atomic rename of a small `CURRENT` pointer file (or `renamex_np` with `RENAME_SWAP` on the directory; support on APFS is UNVERIFIED and must go in a spike). At start the core opens the generation `CURRENT` names, and deletes every other generation directory only after the next successful unlock. The old WAL is checkpointed and closed before the new generation is built, and is never shared across generations. Closed log segments and `tmp/` stay outside the generation. Add a fault-injection spike that kills the core at every step of setup, restore, re-issue and re-enrolment and asserts that the vault opens with either the full old or the full new key set.

### REL-03 (High): No schema-migration design; a failing migration is a crash loop that no rollback can leave

**Evidence.** A search of SA, SEC, the ADRs and F5 for "migrat" finds only Migration Assistant. The schema version appears in the vault entity (SA 5.1) and in the manifest (SA 5.4). SA 6.3 step 5 raises the core floor "to the running core's build at every unlock", and SA 6.17 step 5 says "bad releases are rolled back by shipping a higher build". SA 5.4 says a restore raises the core floor to the writer build. There is no statement of when migrations run, whether they are transactional, what is backed up first, or how a restore handles a snapshot older than the running schema.

**Failure scenario.** Release N+1 changes the schema. It migrates at unlock (the only time the core has K_db). The migration traps or fails on one owner's data. The core exits, launchd restarts it locked, the owner unlocks, and the same migration runs and fails again: a crash loop in which every cycle consumes a Touch ID and Free stays down. A bug that corrupts rather than fails is worse: the floor has already been raised, so the old build refuses to open the result (SA 6.17 step 5) and the owner is forced to restore a snapshot that is up to an hour stale and rotate all keys. There is also a latent restore problem: a snapshot from schema N restored by build N+2 needs a defined upgrade path, and the manifest carries a writer build that raises the floor above what some older fallback could run.

**Fix.**

1. Run a migration as a staged operation in the SA 5.3.1 sense: take a snapshot first (and let the courier write it), build the migrated database in `staging/` with `sqlcipher_export`, verify counts, `integrity_check` and the log head, then promote with the REL-02 pointer switch. The old generation stays on disk until the next verified backup.
2. Raise the core floor only after the migration is promoted and verified, not at the start of unlock.
3. Add crash-loop handling in the core: a counter in a small plaintext file (the same class as `floor.hint`); after 3 starts in 10 minutes that crash before reaching `unlocked`, the core stays up in a `degraded` state, stops asking the app for Touch ID, and shows "this build cannot open your vault, install the previous build or restore" in the vault window.
4. Specify the restore-from-older-schema path and test it with a snapshot from every released schema in the release gate.

### REL-04 (High): Backups are never proven restorable after day one, and the core does not self-check what it writes

**Evidence.** SA 6.13 steps 2 to 3: the core exports, builds the manifest, encrypts through the age child, then checks only the age header (one `mlkem768x25519` stanza) and records the ciphertext hash. SA 5.2: the recovery key is paper only, so the core cannot decrypt any backup it writes after setup. SA 6.2 step 7 runs a real restore once, at setup. PRD FS-06: "The setup check catches this on day one... Whether later checks run is not settled." PRD PD-18 and FR-35 promise copy 1 is "rewritten after every change". SA 6.15 step 3 and 6.14 step 6 test-restore after a rotation, because the owner types the new key then.

**Failure scenario.** Every restore test is tied to a moment when the owner holds the recovery key. Between those moments, every backup is written blind. A regression in a later release (a SQLCipher or SQLite upgrade changing `sqlcipher_export`, an age rebuild, a tar padding bug, a manifest field the restore code rejects, a wrong K_val wrap) produces up to 30 days of daily snapshots that all pass the header check and none of which restore. The owner learns this on the worst day of the product's life (FS-01, FS-02). The ciphertext hash check in SA 5.6 only proves the file was not swapped, not that it decrypts.

**Fix.** Three layered checks, none of which needs the recovery key.

1. **Pre-encryption self-check, every snapshot.** Before encrypting, open the serialised `vault.sqlite` image in memory, run `PRAGMA integrity_check` (or `quick_check` if the time budget in REL-08 demands), recompute the manifest's SHA-256 and compare row counts for items, versions and places with the live database. Refuse to write on any mismatch and raise a backup-failed notice.
2. **Pipeline self-test, per core build and weekly.** Encrypt a fixed-size synthetic snapshot built from a throwaway database to a throwaway `mlkem768x25519` recipient the core generates, decrypt it with the age child, and run the same verification the restore path runs. This proves the binary, the tar layout, the padding and the manifest code. It does not prove the real recipient, which setup already proved for that epoch.
3. **Owner restore drill.** A "verify my backup" owner action in the vault window, reminded at 90 days, in which the owner types the recovery key once and the vault restores the newest snapshot into `staging/` and discards it. This is the only check that proves the paper key still matches the files. Whether a periodic type-back of the recovery key is acceptable given the phishing concern behind E-7 is a founder item, listed in the founder section.

### REL-05 (High): Successful uses are unbounded and never aggregated, so a runaway Free loop fills the disk and the backups

**Evidence.** SA 4.4 step 2 limits "refusals per connection" to 10 per second; the fill, write and helper limits do not cover ordinary uses. SA 5.5 and ADR 0014: "Uses, approvals, changes and owner actions are never aggregated", and a use that releases a value or a signature is log-before-act with full fsync. SA 9.3 sizes the log at "5,000 logged uses a day" and 200 bytes an entry. TM 11 (growth limits) covers agent writes (L-1 to L-3) and refusal floods, not uses. SEC 4.6 has no use-rate limit.

**Failure scenario.** A bug or a retry loop in one agent (a polling loop against a Free API key, a retry storm after a 429) issues 20 `http_request` calls a second. Each is a legitimate Free use. That is 1.7 million log entries a day. At the 200-byte assumption that is 350 MB a day; at a realistic 500 bytes to 1 KiB for fixed-width fields (REL-18) it is 0.9 to 1.7 GB a day. Segments close at 64 MiB, so roughly 14 to 27 closed segments a day, each written once to copy 1 and, per SA 5.4, kept while any retained snapshot lists them. The disk fills, then the fail-closed rule (SA 8, INV-05) refuses every use with `storage_error`, which is an outage of every Free secret caused by one misbehaving agent. The 256 MiB notice (TM 11.2) is a notice only. The cost to the system is also a latency cost: each use is a serialised fsync (REL-08).

**Fix.**

1. Add a sustained use-rate limit in the check order step 2 (SA 4.4), derived from a log budget rather than picked by feel. Budget: at most 250 MB of new log a day from uses, which is under 4 closed segments a day. At 500 bytes an entry (REL-18) that is 500,000 entries a day, or an average of 5.8 a second across the whole vault. So set the vault-wide token bucket to a sustained refill of 5 a second with a burst of 200, and each session to a refill of 2 a second with a burst of 100, answered with `rate_limited`. Worst case then is 5 x 86,400 = 432,000 entries, about 216 MB a day at 500 bytes, and one runaway session alone is bounded to 2 x 86,400 = 172,800 entries, about 86 MB a day. Honest heavy use of 5,000 a day averages 0.06 a second and is never throttled; a burst of 100 covers a parallel tool-call fan-out. The numbers are starting values for F5/SP-3 to confirm, and the point is that the cap is derived from a daily byte budget.
2. Add a hard size policy for the log: past a configured total (starting 2 GiB local), the vault stops retaining segments older than the newest N in the backup lists and raises a vault-window notice. Never delete an entry silently.
3. Founder item: aggregate repeated identical successful Free uses (same program, secret, place, outcome class) within one second into one counted entry, keeping log-before-act for the first entry of each window. This is a stricter reading of FR-31 than the refusal aggregation already pending confirmation, so it must not be assumed.

### REL-06 (High): The upload-volume budget in SA 9.3 is wrong by one to two orders of magnitude

**Evidence.** SA 5.4 cadence table: an owner change triggers a snapshot within 60 seconds; an agent-caused change triggers one within 60 seconds for the first three in an hour and then one every 10 minutes; "log-only appends ride with the next snapshot, or one snapshot at most hourly". SA 9.3: a snapshot is about 15 to 45 MiB, and "upload volume under 2 GiB a month at the agent-caused backup cap". ADR 0014 itself rejects whole-log snapshots because they pass iCloud's free 5 GB.

**Arithmetic.**

| Case | Snapshots per day | Per day at 15 to 45 MiB | Per month |
|---|---|---|---|
| Log-only, hourly (any day with agent activity) | 24 | 0.35 to 1.05 GiB | 11 to 32 GiB |
| Agent-caused at the cap (3 in the first hour, then every 10 minutes) | up to 144 | 2.1 to 6.3 GiB | 63 to 190 GiB |
| SA 9.3 stated | n/a | n/a | under 2 GiB |

The hourly log-only row needs no abuse: ordinary use writes log entries all day, so the "at most hourly" snapshot fires every hour. Each snapshot has a unique name (SA 5.4), is fully encrypted (so it cannot be delta-synced), and is written by the courier into iCloud Drive or Dropbox. Consequences: cloud quota exhaustion within weeks (the very failure ADR 0014 argues against), sustained upload on metered or tethered networks, about 1 GiB a day of SSD writes, and a sync client that falls behind so that "copy 1 is acknowledged within 2 hours" (PD-18 warning) fires falsely. Whether iCloud or Dropbox keep prior versions of replaced or deleted files in a way that counts toward quota is UNVERIFIED and should be measured in F5/SP-5.

**Fix.** Make log-only appends cheap. Ship a log-delta file (encrypted to the same recipient, like a segment, covering entries since the last snapshot or delta) hourly instead of a full snapshot, and take a full snapshot only on a change to items, versions, places or settings, bounded to one every few minutes with coalescing. Restore applies the newest snapshot plus the deltas. Retention counts deltas as part of the snapshot they extend. Replace the SA 9.3 row with a computed worst case per cadence and an F5/SP-3 measurement. Whether "rewritten after every change" (PD-18, FR-35) permits log-only deltas for log entries is a founder-level reading and is listed in the founder section.

### REL-07 (High): A hung or unreachable core is undetected, and agents and the app have no defined behaviour for it

**Evidence.** SA 3.1 failure behaviour covers a core that exits: launchd restarts it locked. SA 7.1: "The core is a single process... shared state is owned by one actor, so every transition is serialised." SA 8 has no row for a hung core, a core stuck in a database or disk call, or a core that cannot start. SA 5.3 says that if `PRAGMA cipher_version` is empty or the provider differs, the core "refuses to start", while SA 8 says a damaged database leaves the core "locked with 'database damaged'". The 4.12 vocabulary has no code for "the core did not answer". The app opens its XPC connection "at launch" (SA 3.3, 4.2) and no text says it reconnects when the core restarts. A search of SA, SEC and the ADRs for watchdog, heartbeat, deadlock and health finds nothing.

**Failure scenario.**

1. **Hang.** Any blocking call on the actor (a stalled fsync on a saturated disk, a wedged SQLCipher call, a scrubber carry-over loop, an unbounded wait on a helper reply) stalls grants, popups, the cut-off, the 2-second logout poll and every request. launchd restarts only on exit, so a hang is worse than a crash: no lock, no restart, no message. Agents see client timeouts or hang indefinitely.
2. **Cannot start.** "Refuses to start" with `KeepAlive true` is a respawn loop at launchd's throttle interval, during which agents get raw XPC errors (`XPC_ERROR_CONNECTION_INVALID`) that the shim has no mapping for.
3. **App never reconnects.** The core restarts after a crash, the app's connection is invalidated, and if the app does not re-establish it with backoff the vault stays locked with the owner sitting in front of it and no Touch ID prompt.

**Fix.**

1. Add an internal watchdog: the actor updates a heartbeat counter every second; a separate thread that holds no locks kills the process with a distinct exit status if the counter is stale for 15 seconds, so launchd restarts it locked. This triggers PD-04's lock by design, which the founder rulings accept for crashes, but it applies it to a state that is not a crash today. If the founder prefers a hang to a lock, the alternative is a visible "vault not responding" state; mark this a founder item.
2. Specify one outcome for "core unreachable": a new refusal code `vault_unavailable` that the shim emits itself on XPC failure, an exit code, and a message ("The vault is not running or not responding; ask the owner"), with a per-call deadline of 10 seconds on every XPC call that is not a deliberate wait.
3. Replace "refuses to start" for the SQLCipher runtime guard with a `degraded` state that stays up, answers `vault_locked` with a distinct reason, and never opens the database.
4. State in SA 4.2 that the app re-establishes the owner connection on invalidation with exponential backoff capped at 5 seconds, re-sends `hello`, and shows the unlock prompt only when the owner has been in the vault window or after a login, not on every core restart.
5. Add the crash-loop counter from REL-03.

### REL-08 (Medium): Free latency budget holds only uncontended

**Evidence.** SA 9.1: Free `http_request` p50 under 25 ms and p95 under 60 ms, with one log commit of about 17 ms (UNVERIFIED forum figure, ADR 0014). SA 5.3: `journal_mode=WAL`, `synchronous=FULL`, `fullfsync=ON`; SA 7.1: one writer connection. SA 5.5: only refusals and log-only entries are group-committed; release entries are "log-before-act with full fsync". SA 6.13 step 2: the snapshot export runs "inside a read transaction".

**Failure scenario.**

1. **Serialised fsyncs.** With one writer and one `F_FULLFSYNC` per release entry, N concurrent agent calls queue behind each other: eight parallel tool calls take 8 x 17 ms for the last one, which breaks the 60 ms p95 at modest concurrency. Parallel tool calls are normal for current agent hosts.
2. **Saturated disk.** The agent's own work (builds, package installs, model downloads) is what saturates the SSD, and `F_FULLFSYNC` forces a full device flush, which takes far longer than 17 ms when the device queue is deep (the 17 ms figure is an idle-disk number; the contended figure is UNVERIFIED and must be measured). The budget is untested at the exact moment agents use the vault most.
3. **Where the wait happens.** If the commit is awaited on the core actor, one slow fsync stalls the cut-off, the logout poll and every other request (REL-07).
4. **Snapshot read transaction.** SA 6.13 step 2 reads "inside a read transaction" and then streams to age for up to 10 minutes. If the read transaction stays open while age runs, WAL checkpointing is blocked and the WAL grows for the duration. The text is ambiguous.

**Fix.**

1. Group-commit the release entries too: collect entries that arrive within the same short window (start 2 ms, bounded by 20 ms), write them in one transaction, fsync once, and release each waiting request after its batch's fsync. This keeps log-before-act (INV-05) for every request and removes the linear queueing.
2. Run the fsync on a dedicated writer queue; the actor never awaits it synchronously, and every awaiting request has a deadline (suggested 5 seconds) after which it gets `storage_error` or `vault_busy` and nothing is released.
3. State that export runs on a read connection, finishes the read transaction (copy to the in-memory database) before age starts, and that checkpointing is unblocked during the age run.
4. Add to F5/SP-3: p50, p95 and p99 with 8 and 32 concurrent Free requests while a sustained `dd` or build load runs on the same volume.

### REL-09 (Medium): Egress has no concurrency cap, no total deadline and no request body cap, and its timeout disagrees with MCP clients

**Evidence.** SA 4.5 `http_request`: 60-second first-byte limit, response cap 256 KiB default and 1 MiB maximum, "streaming responses are accumulated into a truncated result". No cap on the request `body` or `body_base64`, no limit on in-flight `http_request` calls (the helper cap of 32 and 8 applies to helper processes, SA 3.2), no total or idle deadline after first byte. SA 4.5 `request_access` blocks "at most 50 seconds", and F4 section 2 and its risk table record why: Codex kills a tool call at 60 seconds by default (F4, citing R3 F11 and V9, marked VERIFIED there; Claude Code backgrounds an MCP call after 2 minutes). SA 4.9.1: "No upstream connection is shared across sessions or secrets", and 4.9.2 uses an ephemeral URLSession configuration. SA 9.2 budgets the core at 80 MiB.

**Failure scenario.**

1. A server-sent-events or long-poll endpoint, or a slow upstream that drips one byte a second, holds the connection and its buffers far beyond the 1 MiB cap's intent: the cap limits bytes kept, not time.
2. An agent issuing 200 parallel calls puts 200 sockets, TLS contexts and up to 200 MiB of response buffers (plus five scrubber encodings each) in the process that holds the VMK. Memory pressure behaviour for launchd daemons is UNVERIFIED; the safe assumption is that a large allocation spike risks termination, which is a PD-04 lock.
3. A request body of 100 MB in `body_base64` is accepted by the envelope with no stated limit.
4. The 60-second first-byte limit equals the Codex default tool timeout that F4 designed `request_access` around (other clients' defaults are UNVERIFIED), so the client gives up while the core's upstream request, and its log entry, continue. The agent retries a non-idempotent POST that already executed.
5. "Not shared across sessions or secrets" does not require a fresh TLS handshake per call within one session and one secret. An ephemeral configuration built per request pays a full handshake (one to three round trips to the upstream) on every call, which the vault-overhead budget in SA 9.1 excludes as "upstream time" but the owner will attribute to the vault.

**Fix.** Add limits to SA 4.9: at most 8 in-flight egress requests per session and 32 vault-wide (then `vault_busy`); a request body cap of 1 MiB; a total deadline of 55 seconds from request to last byte (under the 60-second client floor) with a 20-second idle timeout; and per (session, secret) connection reuse with a 60-second idle expiry and a hard bound on pooled connections. State the memory ceiling for the egress path in SA 9.2 and a 100 MiB restart-and-alert backstop.

### REL-10 (Medium): Helper slots can be pinned by idle streams; connection and descriptor caps are unspecified; launchd spawn rate is untested

**Evidence.** SA 3.2: "one process per stream" including each SSH connection and each native-messaging port, vault-wide cap 32, 8 per session, 2-second wait then `vault_busy`; timeouts are "30 s per SSH message" and idle "5 minutes" only for the per-session fields helper. SA 3.8: the ssh-agent socket serves every connection and nothing caps connections. SA 3.2 notes the `inetdCompatibility` mechanism "should be avoided for new projects" (`man launchd.plist`). Appendix C SA/S-2 tests spawn latency (20 ms p95) and isolation, not sustained spawn rate or launchd throttling. No `RLIMIT_NOFILE` or `SoftResourceLimits` for the core is specified.

**Failure scenario.**

1. A loop opening idle connections to `agent.sock` (any owner process may, since the socket ACL admits the owner uid) holds one helper per connection until the 32 slots are gone; every later session gets `vault_busy`, including `fields` helpers for `http_request`. One session can take 8 by itself (SA 3.2), four sessions take all 32.
2. Honest parallel SSH (`git submodule update --jobs 16`, `xargs -P 20 ssh`, Ansible forks) exceeds 8 helpers per session and fails with `SSH_AGENT_FAILURE`, which ssh reports as an authentication failure, not as "busy".
3. The core's descriptor limit defaults to a launchd value that is UNVERIFIED (`SoftResourceLimits` in `man launchd.plist`). Each XPC peer, socket connection, helper pipe, database file, log segment and egress socket takes descriptors.
4. Whether launchd throttles or queues a burst of `inetdCompatibility` spawns (for example 50 connections in one second) is not tested.

**Fix.** Set per-uid caps on ssh-agent and XPC connections (suggest 64 and 32). Release the stream helper of an SSH connection after 60 seconds idle and respawn on the next message (the connection state lives in the core). Give `fields` helpers a reserved quota (8) that stream helpers cannot consume. Set `SoftResourceLimits` and `HardResourceLimits` for `NumberOfFiles` explicitly in the core plist (suggest 4096). Add to SA/S-2: sustained 20 spawns a second for 60 seconds, a 100-connection burst, and the `Wait` true fallback under the same load. Make the SSH helper-busy case return a distinct vault-window notice so the owner can tell it from a key problem.

### REL-11 (Medium): The courier queue in `tmp/` is unbounded when the app or the destination is down

**Evidence.** SA 5.3 (`tmp/` holds "ciphertext files awaiting the courier"), SA 6.13 step 6 ("if the app is not running, backups queue"), SA 3.4 (the owner can possibly disable the LaunchAgent), SA 8 ("Cloud folder full or signed out": warning only). SA 5.4 triggers snapshots on the cadence regardless of acknowledgement. Nothing bounds the queue and nothing says how `tmp/` is cleaned after a crash.

**Failure scenario.** The owner is logged out, or the app is stopped, or the cloud folder is full. The core keeps producing snapshots on the cadence (up to 24 a day log-only and 144 with agent changes, REL-06), each 15 to 45 MiB, into `tmp/`. A few days can fill the disk, which triggers REL-13 and then stops Free.

**Fix.** `tmp/` holds at most one pending snapshot (the newest; each new snapshot deletes the older queued one) plus the closed segments and deltas that the newest snapshot depends on and that have not been acknowledged. Cap `tmp/` at 256 MiB and, when full, stop producing files and show one notice. Delete orphaned `tmp/` files at core start. Do not produce new snapshots while the last one is unacknowledged beyond the 2-hour warning.

### REL-12 (Medium): Refusal-flood control is per connection only, and the aggregation key includes the target

**Evidence.** SA 4.4 step 2 and SEC 4.6: refusals limited to 10 a second per connection. SA 5.5: identical refusals (same reported program, request kind, target and reason) within 60 seconds aggregate. TM 11.2 and T-029 treat the flood as handled.

**Failure scenario.** The limit is per connection, and connections are free to open (REL-10). The aggregation key includes the target, so a flood that varies the place string produces a distinct row each time. 1,000 connections at 10 a second is 10,000 distinct refusal rows a second, group-committed every 20 ms on the single writer that also serialises the use commits (REL-08), filling the log and the disk (REL-13). Collapsing by target would break PD-10 and F5 RT-4 (fixed-length, identical-effect refusals), so the fix must keep rows indistinguishable by content.

**Fix.** Add a vault-wide budget for refusal rows: for example 50 distinct rows a second vault-wide. Beyond it, refusals still answer correctly and increment one aggregate counter per (reported program, reason class) per 60-second window, with no target in the key; the log shows "N further refusals in window, targets not itemised". The decision to stop itemising is the same for a Never place and an empty place, so it adds no oracle. Extend F5 RT-4's identical-effect test to cover the budget being hit. Whether this is within the founder's reading of FR-31 belongs with the pending aggregation question.

### REL-13 (Medium): Disk-full handling has no low-water mark, no reserve and an unbounded refusal buffer while unlocked

**Evidence.** SA 8 disk-full row: "Uses that release a value or signature refused (`storage_error`); refusals still answered (buffered in memory)". SA 5.5 bounds only the locked-period buffer (10,000 entries). TM T-084 rates it Medium and "availability only". SA 4.12 `storage_error`: "Ask the owner to check the Mac's free disk space".

**Failure scenario.** The cause of a full disk on a developer's Mac is the agent's own work, so the failure correlates with heavy vault use. Free then stops for every secret at once, with no warning beforehand, and the only message is delivered to the agent, not the owner. The in-memory refusal buffer while unlocked is not bounded in the text, so a disk-full state combined with a flood grows core memory. Backups (REL-06, REL-11) need space too, and the in-memory export needs three times the database size (SA 9.2).

**Fix.** Check free space every minute with `statvfs`. At 2 GiB free, show a vault-window notice and pause segment and snapshot production except the newest. At 500 MiB, stop all optional writes (deltas, aggregates beyond the minimum), keep a 64 MiB reserve file in `data/` that the core releases on the first `ENOSPC` so that log-before-act entries for owner actions and slot rotation still succeed, and raise a menu bar badge. Bound the unlocked refusal buffer like the locked one (10,000 entries plus a dropped counter). Add disk-fill under agent load to F5/SP-3, with the pass criterion that Free resumes within one minute of space returning.

### REL-14 (Medium): Stale queued requests and the screen-locked case turn honest churn into cut-off trips

**Evidence.** SA 7.3: 64 requests can be queued vault-wide, 3 per session, and a request never shown expires at 15 minutes unshown (C-2). SA 7.4: a session ends when its root exits; nothing says queued requests of an ended session are dropped. SA 6.12 step 1 and F4 RT-11: a popup whose requester exited stays on screen and counts. PRD EC-06 and AC-09: with the screen locked an Ask request waits 5 minutes and counts; OQ-29 (founder) is open on what a screen lock does to approvals. PRD FR-09 keeps Free working with the screen locked.

**Failure scenario.** Three agent sessions are running while the owner is at the Mac, and the owner quits or restarts the agent host (an update, a crash, a change of window). Each session had a queued Ask request. The sessions have exited, but nothing drops their requests, so within the 15-minute unshown window (C-2) the popup slot shows them one after another. Each is a popup for a requester that no longer exists, the owner correctly closes or ignores each, each counts, and the third trips the cut-off, so the owner's reward for restarting their tools is a Touch ID to resume popups. (A long lid-close does not produce this: the 15-minute expiry runs on the continuous clock, which counts sleep, so those requests expire uncounted.) Separately, if popups can be shown on a locked screen at all, overnight agent runs that need Ask secrets time out one by one (5 minutes each) and trip the cut-off in 15 minutes. The ruling that these counts are intended covers popups that were shown to an owner. It does not obviously cover a popup for a requester that no longer exists, queued before the owner left.

**Fix.** (a) Drop queued, never-shown requests when their session ends; they were never popups, so by PD-07's own text ("refusals with no popup... are logged, not counted") they do not count. (b) Have the app report screen-locked and display-asleep state to the core (distributed notifications are public API) and, while the screen is locked, answer Ask requests immediately with a distinct non-counted code instead of showing a popup nobody can answer. This is a change to what AC-09 and EC-06 say today (a 5-minute wait that counts), so it is a founder item tied to OQ-29, and the architecture should carry both options.

### REL-15 (Medium): The unlock-time rollback check hashes files that may be cloud-evicted before the vault opens

**Evidence.** SA 6.3 step 7 and SA 5.6: at every unlock the app lists copy 1 (and copy 2 if mounted), and "the core hashes the newest three files per destination through descriptors from the app" before it sets `unlocked` (or `held`). SA 6.14 step 3 acknowledges evicted iCloud files need "a bounded wait" on restore. SA 9.1 budgets unlock at under 1 second.

**Failure scenario.** iCloud Drive and Dropbox evict or lazily materialise files ("Optimize Mac Storage", smart sync). Opening a descriptor to a 45 MiB evicted snapshot blocks while the file downloads; three of them on a slow network means unlock takes tens of seconds or never completes, and with the cloud folder offline there is no stated bound: the 60-second bound in SA 7.1 is written for "awaiting `unlock_inner`", and the rollback step runs after the inner layer has opened, so nothing in the text limits it. The owner is at the Mac, authenticated, and cannot open the vault because of a network condition.

**Fix.** Gate `unlocked` on the name-only check (names carry the log count, epoch and an authenticating tag, SA 5.6), with a hard 3-second bound; if the listing is slow, proceed as `unlocked` with a "backup check pending" notice. Do content hashing of the newest three files in the background, only for files already materialised (check the ubiquitous download status first), and treat a not-yet-available file as "not checked", not as a mismatch. A mismatch found later raises the existing warn-and-snapshot response; it does not relock.

### REL-16 (Medium): Backup retention is keyed to the wall clock

**Evidence.** SA 5.4 retention: "newest two snapshots plus the last snapshot of each of the previous 30 local calendar days (retention uses the wall clock; ordering never does)". SA 8 clock row: "retention and display use the wall clock (stated)".

**Failure scenario.** The clock jumps forward by more than 30 days. A manual change needs the administrator's authorisation, so the realistic causes are a wrong-year hardware or firmware clock after a failure, or a hostile or faulty network time source; whether macOS time sync will step the clock by that much from the network is UNVERIFIED. The next retention pass sees every daily snapshot as older than 30 days and deletes all but the newest two. The clock then corrects, and the 30 days of history the owner expected is gone. If it happens it silently destroys exactly the files meant to survive a bad newest backup (FS-06).

**Fix.** Keep ordering and retention on the log count and epoch (monotonic, authenticated through the name tag), and use the wall clock only to bucket days. Guard deletion: never delete more than a fixed number of files per day (suggest 3), never delete when the current wall clock is earlier than the newest snapshot's recorded time or more than 24 hours ahead of the elapsed continuous time since the previous retention run, and always keep the newest snapshot of the previous epoch until the new epoch has been restore-tested (REL-04).

### REL-17 (Medium): Local database damage forces a full recovery-key restore and rotation

**Evidence.** SA 8 corrupted-database row: the core stays `locked` with "database damaged" and recovery is "Restore from backup (6.14 steps 3 to 6 on this Mac)". SA 6.14: restore needs the recovery key, rotates every key and loses all changes after the newest backup (up to about an hour of log entries and about a minute of changes, ADR 0015). SA 5.3: a single `vault.db`.

**Failure scenario.** A single bad sector, an interrupted APFS operation or a SQLCipher or SQLite bug damages `vault.db` while the keys (slots) are fine. Every cause of damage costs the owner a paper-key restore, a fresh set of all keys, new printed recovery key and device code, and a loss of recent data. Owners with the recovery key stored in a safe at another location are one drive error from a bad day.

**Fix.** Keep a local, verified copy of the database as an ordinary SQLCipher file in `data/` under the same K_db, refreshed after a successful `integrity_check` once a day and before any migration (REL-03), kept two deep. Damaged primary then recovers to the copy with no recovery key and without rotation. This adds no new key, since the file is under K_db, and adds only local disk (about 15 to 45 MiB per copy). The fix is acceptable only with two conditions, because a retained copy would otherwise keep data the product promises to remove: the copy is deleted and rebuilt on `clear_versions` (PD-21 and the SEC 11 claim "cleared, never erased" must keep holding, and the claim text must say the local copy is refreshed within a day or at once), and the copy is deleted on every K_db rotation (re-issue, restore, re-enrolment that rotates MK) so it never holds pre-rotation data. Corruption found by an export failure (SA 6.13) should raise the same state rather than a generic backup warning. Note the copy does not protect against loss of the whole `data/` directory (SA 8 "Database deleted by an owner process"), which stays a restore.

### REL-18 (Medium): Growth over years: log entry size is understated, chain walking is repeated at every unlock, segment retention is ambiguous

**Evidence.** SA 9.3 assumes 200-byte log entries. SA 5.5 makes refusal fields fixed-width blobs (item, version, place, reason) and allows agent text up to its cap, plus a 32-byte previous hash and a 32-byte entry hash; `reason` is up to 280 characters (SA 4.5). SA 5.5 and 6.3 step 7: "at unlock the core walks the chain in the background". SA 5.4 retention: segments are "kept while any retained snapshot lists them". SA 9.3: "growing by about 360 MiB a year".

**Failure scenario.**

1. A fixed-width place field must hold the longest place (a host name is up to 253 bytes), so a refusal row is at least 400 bytes with the hashes; a use entry with a reason and program label is larger. At 500 bytes the log grows 2.5 MB a day (not 1 MB) at 5,000 entries, and the 64 MiB segment closes in about 26 days, not a month. The conclusions of SA 9.3 shift by the same factor.
2. Walking the chain from the beginning at every unlock reads and hashes the entire history (SQLCipher decrypt plus SHA-256). At 10 years of heavy use that is several GiB read at every login on a laptop, in the background but at the moment the owner starts work.
3. The two retention statements disagree: if a snapshot lists only segments it needs, 30 days of snapshots keep about two segments and storage does not grow; if a snapshot lists every closed segment (the chain must reach the head, SA 5.5), segments grow without bound and are never deleted. The 360 MiB a year assumes the second without saying so.

**Fix.** Replace the 200-byte assumption with a measured size from F5/SP-3 and state the realistic range. Verify each closed segment once when it closes, store its verified head in the anchors, and at unlock verify only the open segment plus the anchored heads. State plainly that closed segments are kept for the life of the vault (so the chain is complete and the cloud footprint grows about 0.4 to 1 GiB a year at honest heavy use), publish the cloud footprint in the setup screen, and give the owner an explicit "archive and clear old log segments" owner action (`clear_log_archive` already exists, SEC 4.4).

### REL-19 (Low): Logout polling every 2 seconds costs power for no gain once the notification path is proven

**Evidence.** SA 3.1: the core evaluates the logout predicate "every 2 seconds and immediately on each `SCDynamicStore` console-user change notification". It scans the process table for the owner's `loginwindow`.

**Failure scenario.** A 0.5 Hz wakeup with a full process enumeration is small per cycle but constant, prevents the deepest idle states while the Mac is awake with the display off (Power Nap, clamshell, long agent runs), and runs for the life of the install. The 5-second lock bound (F1/SP-9) needs the poll only as a backstop for a missed notification.

**Fix.** If SA/S-1 shows the console-user notification reliably precedes logout, poll at 15 seconds and keep the immediate evaluation on notification. Alternatively watch the owner's `loginwindow` pid with a kernel process-exit event (whether a non-root process may watch another user's pid this way is UNVERIFIED and belongs in SA/S-1). Keep the 5-second pass criterion in SA/S-1 as the arbiter.

---

## Areas that hold up

- **Crash means locked (PD-04, SA 3.1, 8).** Restart in `locked` with all grants, popups and sessions gone is simple, correct and safe. The recovery cost is a Touch ID. This is accepted by ruling and is not criticised; REL-07 is about the cases that are not crashes.
- **The PD-04 lock as a denial of service.** The lock is reachable by an agent only through four routes: an input-induced trap in the core (closed by the non-trapping rules, ADR 0005, helper-side parsing and a zero crash budget in fuzzing), a memory spike on the egress path (open until the REL-09 limits), a watchdog restart if the founder accepts REL-07's fix (self-inflicted, and only for a hang), and a spurious logout lock (T-108, bounded by the two-consecutive-reads rule and spike SA/S-1). Apart from those routes the design holds: the helper cannot lock the vault (F4 RT-12), a core restart cannot be forced from the owner account (only root can kill it), and Free needs only one Touch ID to return. Verdict on this item: acceptable as designed, provided REL-09 closes the memory route and SA/S-1 passes.
- **Helper isolation and failure containment (SA 3.2, 4.3, 8).** A helper crash, hang or lie ends one job and never locks the vault, with per-job timeouts and hostile-reply decoding in the core. The structural separation is sound; REL-10 only concerns slot accounting and tests.
- **Continuous clock for grants and popups (SA 7.2, 8).** `mach_continuous_time` for expiry, sequence numbers for log order, and the "a grant older than one hour is expired on wake" rule handle sleep and wall-clock changes correctly for anything security-relevant. Only retention (REL-16) uses the wall clock.
- **Setup staging principle (SA 5.3.1).** Building everything off to the side and promoting only after verification is the right pattern; REL-02 is about the commit point, not the pattern.
- **Database settings (SA 5.3).** WAL, `synchronous=FULL`, `fullfsync`, `foreign_keys`, the cipher-version runtime guard and `secure_delete` are the correct choices for a small, durability-first store. Throughput is not a concern at the assumed volumes; the concern is latency under contention (REL-08).
- **Fail closed on storage errors (SA 8, INV-05).** Refusing to release a value or signature when the log cannot be written is the right trade for a vault. REL-13 improves the approach to the edge and the warning; it keeps the rule.
- **Immutable segments and fixed-width refusals (SA 5.4, 5.5).** Writing a segment once and never rewriting it is the right shape for cloud sync. The fixed-width design is correct for PD-10; REL-12 and REL-18 only concern budgets and sizing.
- **Popup queue (SA 7.3).** One slot, round-robin across sessions, FIFO within a session, 3 per session and 64 vault-wide, join-on-same-request and a 15-minute unshown expiry are well bounded and starvation-free.
- **Agent write limits and agent-caused backup caps (SEC 4.6, ADR 0028).** The caps on writes are in the right place and bound the version growth. They do not cover uses (REL-05) or the real upload volume (REL-06).
- **Memory budgets for steady state (SA 9.2).** 80 MiB for the core and 100 MiB for the app are plausible for this design; the snapshot peak of three times the database is fine at 15 to 45 MiB. REL-09 adds a ceiling for the egress path.

## Verdict

**Do not move to the implementation plan until REL-01 to REL-07 are folded into the architecture.** The design is sound in its structure: the separation of the helper, the cryptographic lock, the fail-closed log, the immutable segments and the staging principle are what a reliable vault needs, and the failure table in SA 8 is unusually complete for a design-phase document. The gaps are in the places where several of those good ideas meet: crash-safe ordering across two stores (REL-01, REL-02), upgrades (REL-03), proof that the backup promise holds after the first day (REL-04), unbounded inputs to the log and the cloud (REL-05, REL-06), and a core that fails by hanging rather than crashing (REL-07). Each has a small, concrete fix that costs far less now than after the first release, and none requires reopening a ruling. REL-08 to REL-18 are worth fixing in the same pass and are mostly budgets, caps and sequencing. REL-19 can wait for the SA/S-1 result.

## Founder-level items arising from this review

1. **Aggregating repeated successful Free uses (REL-05).** A stricter reading of FR-31 than the refusal aggregation already pending. Without it the log is bounded only by rate limits.
2. **Log-only deltas instead of full snapshots (REL-06).** Whether "rewritten after every change" (PD-18, FR-35) allows a small delta file for log entries.
3. **Watchdog restart of a hung core (REL-07).** It locks the vault (PD-04) in a state that is not a crash today. The alternative is a visible "not responding" state with no lock.
4. **Periodic recovery-key type-back for a restore drill (REL-04).** Trades a small phishing exposure against knowing the backups work.
5. **Screen-locked Ask requests (REL-14).** Immediate non-counted refusal versus the 5-minute counted wait in EC-06 and AC-09; ties to OQ-29.
