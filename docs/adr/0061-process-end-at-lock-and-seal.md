# ADR 0061: The core process ends at a logout, at a Seal and after a key change

## Status

Proposed 2026-12-28. Four parts are open in PRD section 21, and each says below what holds until its question is decided: PRD OQ-198 (a Seal cuts off a request that is on its way, a point of wording, and the limit that SEC section 11 states for the log), PRD OQ-199 (one more Touch ID in 0.2 after a new recovery key or a restore), PRD OQ-200 (the spike row SA/S-33 may run) and PRD OQ-205 (the end after a 0.2 restore that leaves the vault not open and after "remove everything"). The rest does not depend on their answers. The form of the persisted seal state and the order inside a Seal are proposed here as an answer to those two parts of PRD OQ-65, which stays open, with its other parts, until it is ruled on. Carries dated amendments of 2026-12-28 to ADRs 0012, 0035, 0044, 0048, 0055 and 0059, each proposed with this ADR and accepted only with it. No new security claim: SEC section 11 is unchanged until PRD OQ-198 (c) is decided, which can only narrow it.

## Date

2026-12-28

## Context and problem

A lock and a Seal have to take every key of the vault out of memory (SA 3.1, 6.21, SEC 6). The core wipes its own secret buffers. That does not reach the copies that other code made: the key copies of SQLCipher in each open connection, key schedules inside the cryptography crates, the working memory of the `age` crate, and what is left on stacks and on the heap. ADR 0055 leaves the reach into the connections of other threads to the storage work, and SEC 6 lists the rest as known residual copies.

A close of every connection is no full answer. It can fail or wait: a statement can be unfinished, a backup can be running, a thread can be in the middle of a query. When it succeeds, it still leaves the copies outside SQLCipher. The same holds after a restore and after the step for a new recovery key: the keys that went out of use can stay in a process that goes on running.

The records do not say how it is ensured that no connection keeps its key, or what follows when a close fails.

## Requirements and constraints

- A Seal is applied at once and never delayed, needs no Touch ID, holds across a restart and a reboot, and only Touch ID unseals (PD-64, PD-82 (b), ADR 0048).
- A courier job in flight at a Seal finishes or hits its deadline, and its reply is withheld (PD-64, PD-82 (a)).
- Every start of 0.2 is locked (PD-04, FR-40). A logout locks within 5 seconds (`F1/SP-9`).
- A hung core is reported and not restarted by itself (REL-07, SA-D14).
- A build that fails at each unlock reaches `degraded` (ADR 0035, SA 5.7 rule 7).
- After a crash at any moment the vault opens with exactly the old or exactly the new key set (`SA/S-7`, `SA/S-24`).
- The owner is never left with a vault that cannot be opened by the means that exist today.
- 0.1 has no lock and no Seal (ADR 0059 items 2 and 17). Its root steps `restore` and `new-recovery-key` replace every key.

## Options considered

1. **The process stays, with a checked close of every database connection.**
2. **The process ends itself, and launchd starts it again (chosen).**
3. **The process replaces itself in place with `execve`.**
4. **A child process alone holds the open vault, and the parent ends it at a lock.**

## Trade-off analysis

| | 1: checked close | 2: end of the process | 3: `execve` in place | 4: child process |
|---|---|---|---|---|
| Copies in SQLCipher | Gone if each close succeeds | Gone | Gone | Gone |
| Copies in crates, on stacks and on the heap | Stay for as long as the process runs | Gone | Gone | Gone |
| A close that fails or waits | Needs the end of the process as its last step | Does not matter | Does not matter | Does not matter |
| Time without an answer | None | One start, or the rest of 10 seconds if the last start was that recent | Shorter | None |
| New parts | A close procedure for each kind of connection, and that last step | The marker file and the rules below | Those of option 2, the care for inherited descriptors and locks below, and the end of the process for an `execve` that fails | A second protocol, a second decoder and a new process boundary |

Option 1 keeps the core reachable, but leaves key material in a process that says it is sealed, and still needs option 2 for a close that fails. Option 4 is the strongest, but every request, the log, the grants and the backups would cross a second protocol. Option 2 uses a start that has to work anyway, after every crash, update and reboot.

**Why not in place.** With `execve` the core would come back sooner and would not need launchd. What a reader has to know about the time between the wipe and the new image, and why the option is rejected:

- *What an attacker gains in that time.* No key and no access: nothing is served, and the old memory is readable only to root and to code with kernel rights, as before. The kernel ends every other thread of the old image and waits for it, and then removes the old memory, before the new image runs. This wait cannot be interrupted, so a thread that is stuck on a broken disk holds up this option as well.
- *Sockets.* A descriptor that is not marked close-on-exec stays open in the new image. An agent connection from before the Seal could live on there without a session, with bytes that were queued before the Seal. Each one has to be marked, and one that is forgotten fails silently.
- *Locks.* POSIX record locks belong to the process and pass to the new image, which does not know that it holds them.
- *Audit tokens.* The process id stays the same and only its version number changes. A program that remembers the id alone cannot tell the two apart. In the other direction every connection that stays open would keep a check that the old image made.
- *A call that fails.* `execve` reads the program from the disk and can return an error, for example during an update or on a damaged disk. The old process then goes on with the copies that the wipe did not reach, so the end of the process is needed all the same. Whether the `SpawnConstraint` of the plist, which launchd applies when it starts a job, also holds for `execve` is not known (UNVERIFIED).

Each of these has a repair. Together they are more to build and to test than the few seconds are worth, and option 2 stays necessary beside them.

## Security and operational implications

**The same points for the chosen option.**

- *Between the wipe and the end.* The bound of rule 3, or up to 55 seconds longer while a courier job runs, until PRD OQ-198 (a) is decided. The core serves nothing in that time. Copies outside its own buffers are still in memory. If the thread that owns a buffer hangs, that buffer is not wiped either, the one of the master key included, and it stays until the process ends. Only those who could read them before the click can read them now.
- *Between the end and the new start.* No process holds a key. An agent gets `vault_unavailable` from its own `kexat`, for every request alike, so the answer tells nothing about a record (PD-10).
- *Sockets.* Every descriptor of the old process is closed before launchd learns of the end. Nobody listens until the new core has bound its sockets. No other account can put its own socket in that place, because only the core account can create a node in `run/` (SA 3.3).
- *Locks.* They go with the descriptors, before the new process can start, so the two never hold a file at the same time.
- *Audit tokens.* No connection survives. Each peer connects again and is admitted again by the checks of SA 4.1 on its new connection. The core has a new process id with a new version number. No session, grant or approval is carried over.
- *The one owner connection.* Another program of the owner that passes admission can take it in this time, as at every restart today (SA 4.1). It gets no key and no approval, but it can delay the unseal. The app connects at once and names the program that holds the connection. This is the real new cost of option 2, because there are more restarts than before.

**What nobody new can do.** Nothing on the agent socket causes a lock, a Seal or an end of the process (INV-03). A program that drives the screen can seal again after each unseal, as before (T-132). It can also make the core absent for a few seconds each time, in which agents would be refused anyway.

**Guards.** None of AGENTS.md section 3 rule 3 is loosened. The Seal reaches a hung actor, which it could not before: the process ends, although the actor cannot wipe its own buffers. The log entry of a Seal is written at the unseal from the marker, so a Seal does not wait for the database.

**What the end of a process gives, and what not.** In 0.2 no core process holds a key of the vault after it, until the next unlock. In 0.1 the new process opens the vault at once: it holds the keys in force and none of the replaced ones. In both, no other process can read the old memory. It is not an erasure of the memory chips: a freed page keeps its bytes until it is used again, and is filled with zeros before another process gets it. This ADR makes no claim from it. SEC section 11 stays as it is.

## Evidence

Apple's published source, read on 2026-12-27 and 2026-12-28; nothing was run. Kernel files are those of tag `xnu-12377.121.6` (macOS 26.5) at `https://github.com/apple-oss-distributions/xnu`, launchd files those of tag `launchd-842.92.1` at `https://github.com/apple-oss-distributions/launchd`.

- VERIFIED: the exit ends the task and its memory map (`bsd/kern/kern_exit.c:1762`, `osfmk/kern/task.c:3187`) and closes every descriptor (`kern_exit.c:2384`) before it reports the exit (`:2703`). The same functions of `task.c` in tag `xnu-11417.140.69` (macOS 15).
- VERIFIED: a task that is already marked for a crash report keeps its memory until the report ends (`task.c:3036`).
- VERIFIED: a new page is filled with zeros before a process gets it (`osfmk/vm/vm_fault.c:1035`, `:1477` to `:1486`, `:2181`), except where the kernel sets `no_zero_fill` for the page (`:1480`); which memory that is was not looked up. No zeroing was found where a page is freed (`osfmk/vm/vm_resident.c:5728`).
- VERIFIED: swapped pages are encrypted with a random key of the running system when the kernel is built with `ENCRYPTED_SWAP` (`osfmk/vm/vm_compressor_backing_store.c:263` to `:285`, `:1334`; `config/MASTER:173`). That the shipped kernel is: UNVERIFIED.
- VERIFIED: a new process gets a new version number beside its process id (`bsd/kern/kern_fork.c:980`). `execve` keeps the id and changes the number (`bsd/kern/kern_exec.c:7786` to `:7796`), keeps each descriptor that is not close-on-exec and hands on the mark for POSIX locks (`bsd/kern/kern_descrip.c:791` to `:850`), and stops the other threads of the old image and waits for them before it goes on (`bsd/kern/mach_loader.c:1124` to `:1131`, `osfmk/kern/task.c:3411` to `:3428`).
- VERIFIED: the token that `LOCAL_PEERTOKEN` returns is read from the peer process at the time of the question (`bsd/kern/uipc_usrreq.c:902` to `:921`).
- VERIFIED: with `KeepAlive` true launchd restarts a job after every exit, and by default starts it at most once in 10 seconds: `launchd.plist(5)`, `KeepAlive` and `ThrottleInterval`. In the published source the 10 seconds count from the last start (`src/core.c:4406` to `:4413`), and no number of restarts was found after which it gives up. Newer versions of launchd have no published source, so how today's behaves is UNVERIFIED until `SA/S-33`.
- UNVERIFIED: that the exit does not wait for a thread that is stuck in the kernel before it empties the memory; compressed memory and the sleep image; macOS 27, whose kernel source is not published.
- VERIFIED by reading, 2026-12-28: SQLCipher registers a clean-up that runs when the process ends (ADR 0013, amendment of 2026-12-27, Evidence). `_exit` does not run it. Nothing is lost by that, because the kernel takes the memory back.

## Decision

1. **Which moments end the process.**

   | Moment | Release | Rule | State |
   |---|---|---|---|
   | Seal | 0.2 | Rule 3, if the process has held a key (rule 2). While a courier job is in flight, the core waits for its end, at most its 55-second deadline | Proposed; whether it waits is PRD OQ-198 (a) |
   | Logout | 0.2 | Rule 8, at once, if the process has held a key (rule 2) | Proposed; for a courier job in flight it follows the recommendation of PRD OQ-60 |
   | End of the root steps `restore` and `new-recovery-key` | 0.1 | Rule 9 | Proposed |
   | End of a re-issue, a rotation or a restore | 0.2 | No end of the process until PRD OQ-199 is decided, except when a database connection cannot be closed; where the vault is `held` or `degraded` it stays even then (rule 13). Recommended there: the end, and one more Touch ID | Open |
   | An unlock that fails once a key was read (a key that does not open the database, a failed SQLCipher runtime guard, an anchor mismatch, a core below the core floor, a wrong `owner.hint` or vault id, a failed page check), and every move from service to `degraded` | both | No end, except after a failed close in 0.2 that leads back to `locked` (rule 13): the core goes back to `locked`, or stays in `degraded` to give the reason (SA-D14). It closes its connections and checks each result (rule 13) | Proposed |
   | Setup, a check of a backup, a schema migration that keeps the master key | both | No end: no key of the vault goes out of use. Stated limit: copies of the recovery key that was shown or typed stay until the process ends. While the vault is open, the same process holds what that key protects | Unchanged |

   **Known gap.** In 0.2 a restore that leaves the vault `locked` or `uninitialized`, committed or not, and "remove everything" (SA 6.19) end nothing by this ADR, except after a failed close (rule 13). Copies of a typed recovery key and of replaced keys can then stay until the process ends for another reason. This is open (PRD OQ-205, ticket [#458](https://github.com/quiet-node/kexat/issues/458)) and is decided before either is built.

2. **Only a process that has held a key since its start ends itself.** The test is not whether the vault was opened. A key is the master key or one derived from it, a recovery key that was typed or shown, or a key of a backup or of a generation that is not committed. An unlock that later failed a check counts too. A Seal or a logout first cancels the work that needs such a key and is not finished: an unlock, an ordinary one as well as an Unseal, whether it is queued, waits for Touch ID or runs, and a setup, a restore, a re-issue, a rotation or a check of a backup. Then the process ends if it has held a key by then. A step is cancelled only before its rename of `CURRENT`, and a new start then removes what it had built, as after a crash. After the rename nothing is removed, and the new start finishes the step (rule 11). A Seal on a process that has held none writes the marker and restarts nothing, and a logout on it does nothing more; there is no key in its memory. The flag of rule 3 is then cleared once the work is cancelled and, at a Seal, the write of the marker has ended, so the owner can unseal later in the same process. So the last click wins, and clicks alone cannot keep the core in a loop of restarts. A program that drives the screen can start a restore, type any text as the key, click Seal and do it again; each round costs one start. That is denial of service only, as in T-132.
3. **The sequence at a Seal.**
   1. The thread that reads the owner socket sets one flag. It does not wait for the actor. From then on every request gets `vault_locked`, and every grant, session and popup is over. Whoever writes a value, a signature or a job to an agent, an SSH client, the bridge host or the courier, a value for a hand-over included, first registers that connection and then reads the flag, and takes the registration back when the write is complete. No lock is held during a write, so a slow peer cannot hold up the Seal. The thread of the owner socket calls `shutdown` on every registered connection and, as SA 6.21 says, on every connection of the fill socket. So once this step has ended, no value, signature or job reaches any of them any more. What was written in full before counts as sent before the Seal, and PD-64 does not recall it. A courier that did not get its whole job sends nothing. Other connections that carry nothing at that moment stay open: a request that waits gets `vault_locked`, and one whose job is with the courier gets the reply-withheld code from the core (PD-82). If a reply was cut in the middle, or the process ends before the core has answered, `kexat` gives that code itself for an `http_request` that it had written in full, as in 0.1 (ADR 0007, amendment of 2026-12-22). On the owner connection only the answer to the Seal and the state follow.
   2. The core wipes its secret buffers where that needs no waiting.
   3. A thread that is kept ready writes the marker (rule 4). On a full disk the core releases the `reserve` file first.
   4. After it the same thread removes the open unlock record of the crash-loop counter (rule 6). It writes that record as it writes the marker, by temporary name, flush and rename, so an end in the middle leaves the old record or the new one and never a damaged one.
   5. A watchdog thread ends the process when steps 3 and 4 are done, or after a fixed bound if they are not. The starting value is 2 seconds; the times that `SA/S-33` records inform it. It waits for no connection, no query and no other thread. **A close that fails, or that never returns, therefore changes nothing.**
   6. *Until PRD OQ-198 (a) is decided, and after it if the answer is no:* if a courier job is in flight, the watchdog also waits for the end of the last one, at most for its deadline. Its connection to the courier stays open, and its reply is thrown away unread (SA 6.21 step 3). Meanwhile the core closes its database connections where that needs no waiting, and starts no unlock. *If the answer is yes*, there is no such wait: the connections to the courier are shut down in step 1, the courier wipes its value and exits, and the agent gets the reply-withheld code at once.
4. **The marker.** One small file of fixed length and with a fixed name in `state/`. It holds a format version, a random id, the number of Seals under this id as a 64-bit value, and the time and the process id of the peer for the first and for the latest of them. So there is never more than one, however often a program clicks. It is not encrypted and not authenticated, like the crash-loop counter beside it: only the core account and root can write there, and both could stop the core anyway. A forged marker only seals. A deleted one leaves the vault locked, which also needs Touch ID.
   - A Seal without a marker, or with one that cannot be read, makes a new one. A Seal with a marker writes it again with the number raised by one and the latest time and process id. If that write fails, the earlier marker stays, and the vault is still sealed; only this one click is missing from the number. A program that clicks between two others is in the number, but its process id is not kept.
   - It is written under a temporary name, flushed with `F_FULLFSYNC` and renamed; then come a directory fsync and one more `F_FULLFSYNC`, because only the last flush makes the rename durable (ADR 0014, amendment of 2026-12-27 on the restore entry, rule 4). One thread does every write and the deletion.
   - A start is sealed if it finds a marker. A marker that cannot be read counts as one.
   - Such a start writes the marker again, unchanged, and does every step of its commit before it reports "sealed", because a later flush need not cover a write that failed. A marker that cannot be read is only flushed. If the rewrite fails, on a full disk for example, the marker that was found stays, and the start reports "sealed" with the reason and offers Unseal all the same. A sealed start makes no update check and opens no courier job until the unseal (PD-64).
   - If there is no `CURRENT`, a marker stops neither a setup nor a restore.
5. **The unseal.** After the Touch ID unlock the core writes one log entry with the content of the marker. Once that entry is durable, the thread of rule 4 deletes the marker, unless the flag of rule 3 is set or the marker has changed since the unlock began. A Seal that arrives before the deletion therefore keeps the marker, and one that arrives after it makes a new one. The core writes no second entry for an id and number that the log already holds, so a crash between the entry and the deletion does no harm. If the log gets a further entry with the same id, its number includes the earlier ones. For a marker that cannot be read the entry gives its content as unknown, and the file is deleted too. The fields for the content join the 0.2 layout of that entry (ADR 0014) with the code. If the entry cannot be written, the vault still opens, the marker stays, and the next start is sealed again. Whether a restore clears the Seal stays with PRD OQ-65; if it does, the same order holds: the entry first, then the deletion.
6. **A planned end is no crash.** The unlock record of SA 5.7 rule 7 also holds the id and number of the marker at the moment the unlock began, or that there was none, or that it could not be read. An unlock that a Seal or a logout ended is not counted in two cases: the old process removed the record before it ended, or the start finds an open record and a marker that differs from the one in it, because the owner sealed during that unlock. In every other case an open record counts as today, and the start counts it before it takes a connection, so a Seal that comes later cannot hide an earlier crash. A build that crashes at each unseal still reaches `degraded`.
7. **What the app does.** It shows "Closing" from the click, and "Sealed" only when a core confirms that a marker is durable. A new core that reports "sealed" confirms the click, so the app does not send it a second time. Until then it keeps the click and sends the Seal again after a reconnect to a core that is not sealed, before it asks for Touch ID. A Seal whose marker failed is so made good by the next process. If that one cannot write it either, or if a core that stays up (rule 2) cannot, the core reports this on the same connection: the app then shows "Locked. The Seal could not be saved" with the reason, offers the Seal again, and lets the owner unlock. The core keeps the entry of that Seal in the buffer for the locked period (SA 5.5), and the unlock writes it to the log. The app clears a recovery key that it shows or holds at the click, as far as it can reach it; copies in the text fields of the system can stay until the app ends. It connects again at once and then every second for 15 seconds, and after that shows "Kexat not responding" with the restart command of SA 7.1. If the owner picks Unseal while the old process still waits for a courier job, the app says so and unlocks when the new core is there.
8. **Logout.** The logout watcher runs steps 1, 2, 4 and 5 of rule 3 with a bound of 0.5 seconds and without a marker, so the new process starts locked. Two polls take up to 4 of the 5 seconds of `F1/SP-9`. A courier job in flight ends with its connection, as PRD OQ-60 recommends. If that question is decided otherwise, step 6 of rule 3 holds for a logout too.
9. **The end of the two root steps in 0.1.** It holds for a step that has held a key which the vault in force does not use: the recovery key that was typed or shown, or a key of another generation or of a backup, whether the step committed or not.
   - The core first does everything of the step that only this process can do: the check of the new generation against the values in memory, and what the list of rule 3 of the ADR 0059 amendment on a restore whose commit cannot be made durable lets it delete at once: what was never finished, what a clean run replaced, which it knows only in memory, and what the owner agreed to delete in this run. Work that this amendment and point 9 of the amendment on a new recovery key leave to a later try is not waited for, because every start does it too. The deletion of what a clean run replaced has no later try: if it fails, that generation stays until the owner agrees to delete it.
   - The hold does not end in between. From the rename until the commit is durable and the check has passed, agents get `vault_locked`, as rule 1 of that amendment says. From then on, or from the end of a step without a commit, they get `vault_busy` until the process ends. After a step at which the process stays, they get what the state of the vault gives, `vault_locked` in `held` and `degraded`. Courier jobs in flight run to their end, at most 55 seconds, and their entries and the refusals held in memory are written to the log, as far as SA 5.5 lets them be stored at that moment; what still waits, on a full disk for example, is lost, as at every restart.
   - `kexat` gives its closing message, which also says that Kexat now restarts and that agents wait for a few seconds. The owner connection stays taken until the end, so no second step starts in between.
   - The process ends, and the new one opens the vault, if there is one, by itself, as at every start of 0.1.
   - *The process ends only from `unlocked` and from `uninitialized`,* the second after a restore on a Mac without a vault that ended without a commit. If the step leaves the vault `held` or `degraded`, it stays, and rule 13 holds. A new start decides about `held` anew from what is on the disk (ADR 0017), and must not be a way out of it. In `degraded` the tries of rule 2 of that amendment need the pair of values that the core keeps in memory for them. Stated limit: the copies then stay until the next start.
10. **How it ends.** The core calls `_exit` through `kexat-sys` (ADR 0044). No destructor, exit handler or unwinding runs, and no signal is raised. Once the process has held a key (rule 2), every panic calls it too, for as long as the process runs, in place of the abort of ADR 0055 item 9, so that a panic leaves no crash report with copies of keys. The cost is that such a panic leaves none for diagnosis either; ADR 0059 (M3) wants no crash reports of the core anyway. Stated limit: a memory fault, in SQLCipher for example, is no panic and can still leave a report until the core has opted out of crash reporting (SEC 11.3.2 for 0.1). launchd starts the core again, because `KeepAlive` is true (SA 3.1).
11. **Two rules for every start, 0.2 included.** What point 9 of the ADR 0059 amendment of 2026-12-27 on a new recovery key says about a start holds in full: the directory fsync and the flush of `CURRENT` come before anything else, and if the disk shows open work, a second generation for example, `CURRENT` is first written, flushed and renamed again. So an end between a rename and its flush, also after an error, is treated like a crash at that moment. What APFS keeps across a real power cut stays UNVERIFIED (RISK_REGISTER R-63). Once these steps have succeeded, a start also deletes half-written files under a temporary name in `tmp/` and in `state/`.
12. **The gate.** Rules 3, 8 to 10 and 13 are built only after `SA/S-33` has passed. That row runs nothing until PRD OQ-200 is decided. It has no fallback that is approved in advance: if it fails, the work stops and the question goes to PRD section 21.
13. **Where the process stays, every close is checked.** This holds for a 0.1 step that leaves the vault `held` or `degraded`, for each step of 0.2 until PRD OQ-199 is decided, and, once a key was read, for every return to `locked` and every move to `degraded` (rule 1). There the core closes every connection to a database that it no longer needs. It first finishes or gives up open statements and a running backup, and it reads the result of each close. A close that returns an error, or gives no result within the bound of rule 3, has failed. Only then does the step or the unlock attempt end. From the commit of a step, or from the failed check, until the last of these results the core serves no agent: agents get `vault_busy` if the vault is `unlocked`, and otherwise `vault_locked`. The Seal, a logout and the status are served as always.
    - *After a step of 0.2 that leaves the vault neither `held` nor `degraded`:* if a close failed, the process ends, as after a crash, and starts locked, or `uninitialized` if there is no vault.
    - *After a failed check in 0.2 that leads back to `locked`:* if a close failed, the process removes its unlock record and ends, so this does not count as a crash. The next unlock gives the reason again.
    - *Where the vault is `held` or `degraded`:* the process stays, for the reason in rule 9. If a close failed, the status says that copies of keys can still be in its memory; the field for it joins the reply with the code. In `degraded` it adds that a restart of the Mac clears them. While the vault is `held` it does not, because Kexat must not point to a restart as a way out of that state.
    - *The one new attempt of 0.1 after a wrong `owner.hint`* (ADR 0017, amendment of 2026-12-22) goes on, because it needs the same keys again.

    Copies outside SQLCipher are not reached by a close. They stay until the process ends, and SEC 6 lists them.

**A Seal that leaves no marker.** The core wipes first and writes the marker after that. It can die in between, or fail to write the marker.

- *What the next start shows and asks for.* It is locked, like every start of 0.2. Every agent request gets `vault_locked`, Free included, and only the owner's Touch ID opens the vault. No agent gets anything without it.
- *What is missing against a sealed start.* The core may ask for Touch ID after a login, and not only after the owner picks Unseal. The screen does not say that the owner sealed the vault. The start may make its update check, which carries no secret. The log has no entry of the Seal.
- *What closes this.* The app keeps the click and sends the Seal again to the new core before any prompt for Touch ID (rule 7). If the marker fails again, the app says so, and the unlock writes the log entry.
- *Stated limit.* If the core and the app are both gone before that, in a power cut for example, the Seal is forgotten and the vault is locked. ADR 0048 accepts this for a crash before the marker is durable.

**What the owner can meet, and the way out.**

| What happens | What the owner sees | Way out |
|---|---|---|
| Seal within 10 seconds of the last start | "Closing" for the rest of the 10 seconds | None needed |
| Crash or power cut before the marker is durable | Locked instead of sealed, until the app sends the Seal again | None needed; Touch ID is asked for in both cases |
| The marker cannot be written, by the next process either | "Locked. The Seal could not be saved", with the reason | Unlock with Touch ID, or free space or check the disk and seal again |
| The marker cannot be deleted after an unseal | The vault works, and is sealed again at the next start | Unseal again; have Disk Utility check the disk |
| A thread is stuck in the kernel on a broken disk | "Kexat not responding": the end is reported only when that thread ends | Restart the Mac |
| Another program holds the owner connection | The app names that program | End it, or restart the Mac |
| The new process does not start | As after every failed start today | The restart command, an installed build, or a restore. The vault files are not touched |
| Sealed, and Touch ID no longer works | As for every locked vault | Restore with the recovery key |
| The disk refuses the marker and step 4 at three Seals, or step 4 at three logouts, during an unlock within 10 minutes | `degraded`, "this build cannot open your vault" | Free space or check the disk, and restart the core 10 minutes after the first |

## Consequences and accepted compromises

- After every Seal and every logout of a core that has held a key since its start, Kexat is away for one start. AC-62 and FR-55 say that every request then gets `vault_locked`. As at every restart, that holds once the core answers again. PRD OQ-198 (b) asks for this reading.
- The return from a Seal depends on launchd and on a start without a fault. In each case of the table above the vault is closed, which is what the click asked for, and its files are not touched.
- What waits in the memory buffer of SA 5.5 is lost when the process ends at a Seal, at a logout or after a failed close, as at every restart. That is the refusals of the locked period, and also entries of an open vault that could not be stored yet, on a full disk for example (SA 5.5 and 5.3.1 step 7 have the cases). The entry of a Seal whose marker could not be written is lost with it. Stated limit: a program of the owner account can bring this about without Touch ID, and only a Seal whose marker was written leaves a marker; a logout, a failed close and a Seal without a marker leave none. No secret was given out for a refused request (T-132). Rule 9 stores the entries first, as far as that is possible. SEC section 11 names this loss for the locked period only; whether its limit has to name an open vault too is PRD OQ-198 (c).
- A log view while sealed is not possible, so the entry of a Seal becomes readable with the unseal that writes it. The sealed screen takes the time from the marker.
- In 0.2, until PRD OQ-199 is decided, copies of keys that went out of use can stay after a re-issue, a rotation or a restore until the next lock, Seal or restart. SEC 6 lists them.
- REL-07 stays: a hung core is reported and not restarted by itself. The planned end is a different case, which the owner, a logout or a root step starts. A close that gives no result in time can end the process as well (rule 13), but only at the end of such a step or of an unlock.
- `kexat-sys` gains one call. It is an OS call without a safe binding, which ADR 0044 already places there, and ADR 0057 (Proposed) names the same call for the courier. The list in brackets in AGENTS.md section 7.1 names it once this ADR is accepted, by a pull request of its own, because that file is a harness path.
- **Tests** (TESTING_STRATEGY): SL-12 for the end at a lock and a Seal, FI-21 for the end of the two root steps, and additions to SL-01, SL-02, SL-04, SL-09, SL-11, LM-06, the rows of AC-62, AC-67 and MS-20 and the Seal row of section 7.1. AC-62, SL-01 and MS-20 ask for `vault_locked` as before; only a yes to PRD OQ-198 (b) changes that, with a longest wait of 15 seconds in the test, which promises nothing to the owner. In AC-67 the limit on who gets the reply-withheld code now has two parts, one for the core and one for `kexat`, because rule 3 lets `kexat` make that code in 0.2 as ADR 0007 does in 0.1.
- No time is promised for the return after an end. `SA/S-33` runs in a guest or on a hosted machine, whose times meet no time limit (PD-134 (a)), so it records them only. The one exception is asked for in PRD OQ-200: a start within 10 minutes after each end.
- **Spikes:** the new row `SA/S-33`. `F2/S-2` and `SA/S-21` keep their criteria.

## Revisit conditions

- `SA/S-33` fails, or shows an absence that owners will not accept.
- PRD OQ-60, OQ-65, OQ-198, OQ-199, OQ-200 or OQ-205 is decided against its recommendation.
- The product leaves launchd, or runs on a system whose service manager does not restart it.
- A later release moves the open vault into a process of its own (option 4).
