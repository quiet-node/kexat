# ADR 0035: Forward-only staged migration and a 12-month format support window

## Status

Accepted 2026-12-07 (design review REL-03, OPE-02, OPE-03). Pending a fault-injection spike on generation promotion and the format compatibility corpus in the release gate. Amended 2026-12-08 (PD-47, see Amendment): access group chain pending F1/SP-14. Amended 2026-12-09 (PD-50, see Amendment): Rust core, socket listener. Amended 2026-12-22 (see Amendment, ADR 0035 read for release 0.1; Proposed, pending PRD OQ-178): in 0.1 the core writes the pre-migration snapshot, "acknowledged" has the 0.1 reading, the crash-loop counter and the `degraded` state apply with no Touch ID and no app, and no keychain access group is used. Amended 2026-12-26 (see Amendment, a start at which SQLCipher did not start; Proposed with the ADR 0013 amendment "a failed first start of SQLCipher is final" and accepted only with it): such a start counts for the crash-loop counter, and when it is the last of the three, `degraded` shows that reason and names no build. Amended 2026-12-26 (see Amendment, the clock of the crash-loop counter, a missing record and a damaged one; Proposed): the ten minutes are measured with the continuous clock within one run of the Mac, a missing record counts no failed start, and a damaged record is cleared by the start that finds it, so one restart ends that state.

## Date

2026-12-07

## Context and problem

The design raised the core floor to the running build at every unlock and fixed bad releases only by shipping a higher build, but had no migration design. A migration that fails at unlock becomes a crash loop that consumes a Touch ID on every cycle while Free stays down; a migration that corrupts data cannot be rolled back because the floor is already raised. A new Mac must also restore backups written by older builds, and the published emergency decrypt script must keep working. Separately, owners who skip a security release hold Secure Enclave keys in a keychain access group the new app has no entitlement for, which forces a needless re-enrolment.

## Requirements and constraints

- PD-04, PD-18, PD-19, FR-35, FR-37; REL-02, REL-03, OPE-02, OPE-03 (high); ADR 0007 (peer floor), ADR 0009 (access-group versioning), ADR 0016 (staged operations).

## Options considered

1. **Forward-only migration staged as a new generation, floor raised after verified promotion, one 12-month support window for formats and access groups (chosen).**
2. **In-place migration inside one database transaction:** no recovery from a migration bug that commits bad data.
3. **Reversible down-migrations:** doubles migration code and is rarely tested; the floor rule forbids running older builds anyway.
4. **Support only the previous format (N-1):** breaks restores from an older copy 2 and owners who skip releases.

## Trade-off analysis

Staging the migration as a complete new generation reuses the mechanism every key-changing operation already needs (REL-02), so the old generation stays intact until the new one is proven. Raising the floor only after promotion keeps the old build able to open the old generation if the migration fails. Twelve months is longer than the 30-day retention plus the copy 2 staleness window, so any backup an owner can still hold is restorable by a current build.

## Security and operational implications

- Every key-changing or schema-changing operation builds a complete generation directory (`data/g<epoch>/` with the database, both slot files and the hints) and commits it with one atomic rename of a small `CURRENT` pointer. The old WAL is checkpointed and closed first and never shared across generations. Old generations are deleted only after the next successful unlock (REL-02).
- A migration runs after unlock: snapshot first (written by the courier), build the migrated database in a new generation with `sqlcipher_export`, verify row counts, `integrity_check` and the log head, then promote. The core floor is raised only after the promotion commits and is verified (SA 5.7 item 5); the pre-migration generation is kept until the first post-migration snapshot passes its pre-encryption check and is acknowledged by the courier (SA 5.3.1 step 5).
- A crash-loop counter (3 starts in 10 minutes that fail before `unlocked`) and a failed migration put the core in the `degraded` state (ADR 0006 amendment): it stays up, never opens the database for agents, stops asking for Touch ID and names the build to reinstall.
- The core opens and restores every format version released in the last 12 months and refuses older ones with a message naming the last package that can read them.
- The app carries entitlements for every keychain access group still in the support window and rotates through the chain (for example k1 to k2 to k3) in one unlock (OPE-03).
- A format compatibility corpus (one fixture vault and one backup per released format version) is restored in CI on every release; this also proves the emergency decrypt script. Release gate.

## Evidence

- Design review concerns REL-02, REL-03, OPE-02, OPE-03 (plain ids; open concerns in [RISK_REGISTER](../architecture/RISK_REGISTER.md)); [SYSTEM_ARCHITECTURE SA-D11, SA-D12](../architecture/SYSTEM_ARCHITECTURE.md).
- APFS support for `renamex_np` with `RENAME_SWAP` on directories is UNVERIFIED; the pointer-file rename does not depend on it.

## Decision

Migrations are forward-only and staged as a new generation after a snapshot, promoted by one atomic pointer rename, with the core floor raised only after verified promotion. Formats and keychain access groups share one 12-month support window, enforced by a compatibility corpus in the release gate.

## Consequences and accepted compromises

- Disk use briefly doubles during a migration or rotation while two generations exist.
- Formats older than 12 months need an intermediate package to restore.
- The app's entitlement profile lists several access groups at once.

## Revisit conditions

- Spike results show the pointer switch is not atomic under power loss on APFS.
- Owners are seen holding backups older than the window.

## Amendment (2026-12-08, PD-47 no paid Apple account)

Read with ADR 0043. The 12-month support window and the chain of keychain access groups (k1 to k2 to k3) assume a Team ID access group, which the first release does not have. What replaces the group chain for key rotation is decided after spike F1/SP-14 (ADR 0009 amendment). The format window and forward-only migration rules are unchanged.

## Amendment (2026-12-09, PD-50)

The core is the Rust daemon of ADR 0044, which supersedes ADR 0006 (XPC listeners). The `degraded` state named above (from the ADR 0006 amendment) is a state of the core, not of XPC: in it the core stays up, never opens the database for agents, stops asking for Touch ID and names the build to reinstall, and it answers over the local Unix socket of ADR 0044. The migration runs in the Rust core with `sqlcipher_export` through rusqlite with bundled-sqlcipher (ADR 0045). The generation directories, the atomic `CURRENT` rename, the floor rule, the 12-month format window and the compatibility corpus are unchanged.

## Amendment (2026-12-22): ADR 0035 read for release 0.1 (Proposed)

Proposed, pending PRD OQ-178; it takes effect only when maintainers accept it. A part that rests on another amendment still pending takes effect only with that amendment. It applies to 0.1 only, restates ADR 0059 and its amendments, and decides nothing of its own. Release 0.1 has no app, no Touch ID and no Secure Enclave key, and the core opens the vault on its own (ADR 0059 item 2). The item numbers below are those of ADR 0059.

- **Snapshot before a migration.** The core writes it through the normal backup path, with its pre-encryption check, into its own backup directory, and the copier copies it to copy 1 and copy 2 (item 21 and its amendment pending PRD OQ-165; SA 5.4). Where the text above says that the courier writes the snapshot, 0.1 reads the core. The daily snapshot limit does not hold it back (ADR 0038, amendment of the same date for release 0.1).
- **The acknowledgement that lets the old generation go.** The pre-migration generation is kept until the first post-migration snapshot passes its pre-encryption check and is acknowledged. In 0.1 "acknowledged" reads "finished in the backup directory, read back from there and equal to its recorded SHA-256" (ADR 0059, amendment pending PRD OQ-165, "Acknowledged in 0.1"), which states the cost: the old generation can go before the new backup has left this Mac.
- **Crash-loop counter.** It applies unchanged: 3 starts in 10 minutes that fail before `unlocked` put the core in the `degraded` state (ADR 0059, Consequences, M3; SA 5.7, 0.1 paragraph).
- **The `degraded` state.** The core stays up, never opens the database for agents and names the build to reinstall, as the amendment of 2026-12-09 says. With no Touch ID there is no request to stop, and with no app there is no Kexat window (SA 5.7, 0.1 paragraph). The owner sees the state and its reason in `kexat status` (ADR 0059, amendment pending PRD OQ-149).
- **Keychain access groups.** 0.1 holds no Secure Enclave key and has no app, so the access-group bullet above, its chain and the amendment of 2026-12-08 do not apply; the key that opens the vault is the 0.1 key file (item 2). They return with the app in 0.2, and the format window of 12 months covers formats only in 0.1. The migration from 0.1 to 0.2 is a full master-key rotation in a staged generation (ADR 0059, Consequences, M6).

Forward-only migration, the staged generation, the atomic `CURRENT` rename, the floor rule, the 12-month format window and the compatibility corpus are unchanged. The text above stays in force for 0.2.

## Amendment (2026-12-26): a start at which SQLCipher did not start (Proposed)

**Status of this amendment: Proposed**, with the ADR 0013 amendment "a failed first start of SQLCipher is final" and accepted only with it. It concerns the crash-loop counter above: 3 starts in 10 minutes that fail before `unlocked`. No limit changes.

- **Such a start counts.** It is one of the 3, although no unlock began and the core did not exit. The core records it in `state/` with the note that SQLCipher did not start.
- **Its own reason is shown.** When the counter has reached three and the last counted start ended this way, the next start does not try to start SQLCipher and is not counted. The core is in `degraded` with the reason "SQLCipher did not start". It names no build to reinstall, because too little free memory on the Mac can be the cause, and another build does not change that. The next attempt is possible ten minutes after the first of the three starts.
- **Every other case is unchanged.** When the last counted start ended in another way, `degraded` names the build to reinstall, as the text above says. The next start still tries to start SQLCipher. If SQLCipher does not start then, the reason is "SQLCipher did not start", no build is named, and that start is not counted.
- **A damaged record.** A record that its decoder refuses, one with an unknown note included, is damaged. What the core does then is in point 2 of that ADR 0013 amendment.

This also holds in release 0.1, for which the amendment of 2026-12-22 says that the counter applies unchanged. What the owner can do in this state is in point 2 of that ADR 0013 amendment.

## Amendment (2026-12-26): the clock of the crash-loop counter, a missing record and a damaged one (Proposed)

**Status of this amendment: Proposed.** It answers the questions of PRD OQ-189 on the crash-loop record. The limit does not change: 3 starts in 10 minutes that fail before `unlocked`. What changes is the moment at which a start is counted (point 6): before the call of SQLCipher, and no longer only when the unlock begins (SA 5.7 rule 7), so that the counter covers the starts that these words name. Point 4, and in point 6 a start that cannot be counted, need an act of the owner, one restart of the core by hand, so they take effect only with the maintainers' decision. That decision is pending (PRD OQ-189); until it is given, a damaged record stays as it is and keeps the vault closed, as the ADR 0013 amendment says, and no rule covers a start that cannot be counted.

**Context.** The text above names a window of ten minutes and no clock. No record says what a record from before a restart of the Mac is worth, what the core does when it finds no record, or what ends the state after a damaged one. The reading of the continuous clock alone cannot tell two runs of the Mac apart: it counts from an arbitrary point, whether it begins again at a restart of the Mac is UNVERIFIED, and if it does, the readings of two runs overlap, because a core that fails at its start fails at about the same time after every start of the Mac.

1. **The clock.** The ten minutes are measured with `mach_continuous_time`, the clock of SA 3.13 item 3, which also runs while the Mac sleeps. The record holds the reading of each counted start and, once for the whole record, the boot session id of the Mac (`kern.bootsessionuuid`), which the kernel makes anew at each start of the Mac. The wall clock is not used, because whoever sets it could end or extend the wait, so the closed list of its callers in SA 3.13 stays as it is.
2. **What a stored time is worth.** The core decides in this order:
   - The decoder refuses the record: it is damaged (point 4), whatever boot session it names.
   - The record names another boot session: it is from before a restart of the Mac. None of its starts count, whatever their times, and the next counted start replaces the whole record.
   - The boot session is the present one and a stored time is later than the present reading: this cannot be true, because the clock never goes back within one run of the Mac. The record is damaged (point 4).
   - The boot session is the present one and a stored time is ten minutes or more before the present reading: that start no longer counts.

   So the limit holds within one run of the Mac, and a restart of the Mac allows up to three further starts, as a wait of ten minutes does. A restart of the Mac is usually an act of the owner, but a fault of macOS or another program can cause one too. This is accepted: the counter stops a loop, launchd restarts the core and not the Mac, and the counter does not decide who may open the vault.
3. **No record.** A start that finds no record counts no failed start and goes on, on a new Mac and on one with a vault. This is also the normal case on a Mac with a vault, because the core clears the record each time it reaches `unlocked`. A missing record is therefore no sign of a fault and no cause of `degraded`. A sound record that holds no start means the same.
4. **A damaged record.** A record that is there but cannot be read counts as damaged too. The start that finds one does what point 2 of the ADR 0013 amendment "a failed first start of SQLCipher is final" says: it is not counted, reads no key and stays in `degraded` with state reason 12 and state detail 0. In addition it now clears the record durably, in the same way as at `unlocked` and before it does anything else, the call of SQLCipher included.
   - **What ends the state.** The next start of the core, as a new process. The core needs no sign to recognise it: that start finds no record and goes on as in point 3. The process that found the damage never opens the vault.
   - **No loop.** That process stays up in `degraded`, so launchd has nothing to restart. The owner starts a new one with the `launchctl kickstart` command of SA 7.1 or restarts the Mac. If the process ends by a fault instead, launchd starts a new one, which finds no record and is counted as in point 6. One rare loop is left, and it is accepted: every counted start damages the record, and every start that clears it ends by a fault too. No rule for the damaged record could stop it, because the counts themselves are lost each time.
   - **The clearing fails.** The damaged record and the state stay, and this start does not call SQLCipher (point 6). Each later start finds the record again, ends in the same way and tries once more to clear it, so the vault stays closed until a write to the disk works again.
   - **What the owner sees until then.** `kexat status`, and in 0.2 the Kexat window, show `degraded` with reason 12. The text that `kexat` holds for this reason says that Kexat is closed, gives the restart command, and says that the newest build has to be installed or the disk checked when the same line returns after the restart. An agent gets `vault_locked`.
   - **Why the record is not kept.** Only root and the core's own account can change a file in `state/` (SA 5.3; that an agent cannot is UNVERIFIED until TM/SP-01 and F3/S3 pass), and whoever can damage the record can also delete it. A damaged record thus protects no more than a missing one. What is lost is at most three counts with their notes.
   - **An older or a newer build.** A build that finds a record or a note that it does not know, for example after a downgrade, treats it as damaged in the same way. No build has to understand the record of another.
5. **The boot session cannot be read.** The core can then neither judge a record nor write one, so the limit would not hold. With or without a record, the start ends as one that cannot be counted (point 6). The next start tries again. A macOS version that no longer gives the id would keep the vault closed until a build that supports this version is installed, which `degraded` allows; the T2 part of that row in TESTING_STRATEGY 7.2 shows such a change before a release names the version as supported.
6. **When a start is counted.** The counter exists for a core that launchd restarts without end and that never stays up to answer `kexat status`. A fault before the unlock begins, for example inside the call of SQLCipher after an update of macOS, causes such a loop too, so the count no longer waits for the unlock.
   - **The order.** The core reads the boot session id and the record (points 1 to 5). If it finds three counted starts within the ten minutes, it enters `degraded` and is not counted, as before. Otherwise it writes its own count durably, and only then makes the one call that starts SQLCipher (point 1 of the ADR 0013 amendment named in point 4).
   - **The count is taken back** when the core reaches a state in which it stays up on purpose. At `unlocked` and at `held` it clears the whole record, as before (ADR 0017 amendment of 2026-12-22, Proposed). At `uninitialized`, at `degraded` and, in 0.2, at `locked` while it waits for Touch ID, it takes back only the count of this start, so earlier failures still count. In 0.2 an unlock that begins later from `locked` is counted again at its beginning, as SA 5.7 rule 7 says, so a loop of failed unlocks still ends without a fourth Touch ID request. If a count cannot be taken back, it stays, which can only close the vault sooner.
   - **`degraded` for another reason.** A start at which SQLCipher did not start keeps its count, as the amendment above says. For every other reason the accepted text is silent. SA 5.7 rule 7 counts only starts that ended with the core exiting, and this stays: the core is up and shows the reason, and a kept count would hide that reason behind the one of the crash loop while the owner repairs the cause and restarts the core.
   - **The note.** The note of a counted start (point 2 of that ADR 0013 amendment) now has three values: the call of SQLCipher has not come back, SQLCipher started, and SQLCipher did not start. The first is written with the count and replaced right after the call. The count of an unlock from `locked` in 0.2 is written with the second, because SQLCipher runs already. If the replacement cannot be written, the first value stays and the start goes on.
   - **A start that finds three.** It calls SQLCipher only when the note of the last counted start says that SQLCipher started; then a restore and the log stay available. When the note says that SQLCipher did not start, it makes no call, as that ADR 0013 amendment says. When the call has not come back, it makes none either, because the call could end this process too, without a count, and launchd would go on without end. The reason is then the one of the crash loop, which names the build to reinstall; as after a failed call, setup and `restore` are refused and `kexat log` gives only the reason. In every case the next attempt is possible ten minutes after the first of the three or after a restart of the Mac, also for a build that is installed in between, and the text shown with the reason says so.
   - **A start that cannot be counted.** When the count cannot be written, for example on a full disk, when a damaged record cannot be cleared, or when the boot session id cannot be read, the core makes no call of SQLCipher, reads no key and enters `degraded` with state reason 12 and state detail 0. The record stays as it is, and what is refused is the same as after a failed call. In 0.2, an unlock from `locked` whose count cannot be written does not go on: the core wipes every key it holds, does not open the database and enters `degraded` in the same way. The cost is that a start on a full disk leaves the vault closed, with no `restore`, until the owner has freed space and restarted the core. The count does not use the `reserve` file, whose uses stay as they are.
   - **What stays uncounted.** A fault before the count is written, the exit after a failed check of the install identity included (SA 3.1), and, as before, a fault after the count was taken back. Also as before, a loop goes on when each start finds fewer than three counts within the last ten minutes.
   - **A stop that is no fault.** A core that is stopped during its start, for example by the owner with `launchctl kickstart -k`, keeps its count, as a stop during the unlock did before. Three such stops within ten minutes close the vault until the next attempt is possible; this is accepted. A stop by a shutdown of the Mac counts nothing afterwards (point 2). A logout or a Seal during an unlock leads back to `locked`, which takes the count back; 0.1 has neither.

**What this replaces.** Statements of the ADR 0013 amendment named in point 4: that a start with a damaged record leaves it as it is and always makes the call of SQLCipher, that a restart does not end the state, that the owner is not told to restart the core, and that a start that finds three makes the call whenever the last counted start ended in another way than with the note that SQLCipher did not start (the amendment above says the same). The sentence of the ADR 0013 tests that the next start with a damaged record ends in the same way goes with them. Both amendments also name only the end of the ten minutes as the way to the next attempt; a restart of the Mac is now a second one. ADR 0013 gets an amendment that says so. The exception in the amendment of ADR 0017 of 2026-12-22 (Proposed) that repeats them is changed with this one. Everything else there stays.

**One more read in `kexat-sys`.** The boot session id is read with `sysctlbyname`, an OS call without a safe binding, which ADR 0044 allows in that one crate. This amendment is the ADR that a further FFI site needs. The function takes no argument, reads this one name into a buffer of fixed size, refuses any other length or form, and sets nothing. The clock interface returns the id together with the reading, so the tests inject both. The list of sites in AGENTS.md section 7.1 and its copy in the `rust-standards` skill change at acceptance, in a change of their own.

**Evidence.**

- `mach_continuous_time` "increments monotonically in tick units (starting at an arbitrary point), including while the system is asleep": VERIFIED 2026-12-26 ([Apple, Kernel framework](https://developer.apple.com/documentation/kernel/1646199-mach_continuous_time)). That it begins again at a restart of the Mac: UNVERIFIED until the row on the boot session id in TESTING_STRATEGY 7.2 shows it; nothing here rests on it.
- The kernel makes the boot session id with `uuid_generate` in `IOPMrootDomain::start`, through `initializeBootSessionUUID` ("Initialize the boot session uuid at boot up"), and nothing else in that file writes it; `kern.bootsessionuuid` is declared read-only (`CTLFLAG_RD`): VERIFIED 2026-12-26 in the XNU source, tag `xnu-12377.121.6` ([`IOPMrootDomain.cpp`](https://github.com/apple-oss-distributions/xnu/blob/xnu-12377.121.6/iokit/Kernel/IOPMrootDomain.cpp), lines 1864 and 4298 to 4308, and [`kern_sysctl.c`](https://github.com/apple-oss-distributions/xnu/blob/xnu-12377.121.6/bsd/kern/kern_sysctl.c), lines 3015 to 3017). No Apple document that names it was found.
- That the core's account can read it on the macOS versions of release 0.1, that two processes of one run read the same value, and that the value differs after a restart of the Mac: UNVERIFIED until the row on the boot session id in TESTING_STRATEGY 7.2 passes. If two runs had the same id, the stored times would decide, and a time later than the present reading leads to `degraded`. If the id changed within a run, the limit would not hold, so the storage code of 0.1 is not released before that row passes. Its part with a sleep and a restart belongs to MS-06, which runs by hand on the macOS version of the owner's Mac; for the other versions PD-130 (b) (2) applies.
- `kern.boottime` is no such mark: the kernel moves it when the wall clock is set ("Adjust the boottime based on the delta."): VERIFIED 2026-12-26 in the same source, [`clock.c`](https://github.com/apple-oss-distributions/xnu/blob/xnu-12377.121.6/osfmk/kern/clock.c).

**Options considered.**

- **The wall clock.** It goes on across a restart of the Mac, but it can be set, and the counter would become a fourth caller of it. Refused.
- **The continuous clock without the boot session.** It needs no new read. Old readings would count again when the two runs overlap, so a restart of the Mac could leave the vault closed for up to ten more minutes for no reason that the owner can see. Refused.
- **A damaged record counts as none in the same start.** It needs no owner. A fault that damages the record at every failed start would then never reach the limit, and launchd would restart the core without end. Refused.
- **The count stays at the beginning of the unlock.** One durable write less at each start. A core that ends by a fault inside the call of SQLCipher would then loop without end, and the owner would see nothing. Refused.
- **A start that finds three never calls SQLCipher.** The note would need no third value. After every crash loop, a restore and the log would then be refused, although SQLCipher works. Refused.
- **A damaged record ends only with a fixed build or a restore.** Neither replaces `state/`, so nothing would end the state. Refused.

**Tests.** The rows are in TESTING_STRATEGY 7.2 to 7.4, FZ-11 and MS-06. They come before the code (AGENTS.md section 4).

**Dependents.** In the same change: the ADR index; the ADR 0013 amendment of the same date; the exception in the amendment of ADR 0017 of 2026-12-22 (Proposed); SA 3.13 items 3 and 5, the `state/` row and the start-up rule of SA 5.3, SA 5.7 rule 7, 7.1, section 8 and the rows of section 14; the list of FFI sites in SEC section 6; the `kexat-sys` row and the crash-loop rule of IMPLEMENTATION_PLAN; TESTING_STRATEGY 7.2 to 7.4, FZ-11, MS-06 and section 14; PRD OQ-189. ADR 0044 and ADR 0060 need no amendment: the first already covers the new read, and a damaged record and a start that cannot be counted are causes without a number of their own, which reason 12 with state detail 0 already stands for. No claim of SEC section 11 and no score of the threat model changes.

**Revisit conditions.** The row on the boot session id fails, or Apple documents another mark of a run of the Mac.
