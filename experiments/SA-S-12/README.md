# SA/S-12: courier isolation and launch for 0.1

**Not run.** The fields in angle brackets are filled in when the row runs.

## Purpose

Why this experiment exists, in words a reader new to the project can follow.

- **Question it answers:** Does a courier that macOS starts fresh for each request hold one value only, reach only the network, and start fast enough? And how does the core know that it talks to the courier?
- **Why it matters:** It gates the job hand-off between the core and the courier (WP-1), the courier (WP-13) and the courier cap, per-session share and waiting limit (PD-69, PD-85). If the isolation part fails, that work stops until a new ADR is accepted. If launchd delays or refuses the starts, or they are too slow, the work stops and goes to the maintainers through PRD section 21.
- **Qualified ID (the ID of record, with its slash):** SA/S-12
- **Aliases:** none
- **Row type:** Gate for 0.1 (ADR 0059), in a guest
- **Plan reference:** IMPLEMENTATION_PLAN section 2, row SA/S-12, line `<line number>` at the commit `<short hash>` of the plan used for this run.

### Pass criteria

Copied exactly from the plan row, not widened or softened (AGENTS.md section 6; plan 2.1 "Outcome"):

> Isolation: 0 vault file reads and 0 file opens outside the courier's own, except one read of `.accounts` and the folder checks of its path before sandbox entry, and 0 opens of it after (Proposed, ADR 0036 amendment of 2026-12-22); 0 connections accepted by any core socket from the courier; 0 jobs accepted from a non-core peer and 0 bytes sent by the core to a squatted socket; a connection to a non-job host refused, with the layer that refused it recorded (courier code, sandbox or OS); a recorded host whose answer is private, or turns private between check and dial, gets 0 connections to an unchecked or private address; with the resident starter, 0 job values found in the starter, and from a hostile worker 0 attaches to, signals to or replacements of the starter and 0 influence on a later worker. The core: 0 outbound connections from the core's uid in every phase, the update check included, and the update-check job carries no secret, no vault id and no vault data (PD-71, which closed OQ-67; the fetch is no longer an exception). Restart: after a core kill mid-job the courier has wiped its value and exited, and the value is not found in its memory or process list. Peer credentials: the core identifies the courier end of every job connection by a check recorded in item (10) that a squatter fails, and 0 courier instances take a second job; if the core sees launchd's credentials, the fallback check named in ADR 0050 is tested the same way. Siblings: 0 values read from a concurrent courier and 0 attaches; any signal that reaches a concurrent courier is recorded as a stated limit. Update check under load: completed in every run. A courier that ignores close: something ends it, and the record names what and when; if nothing ends it, the row fails. Outputs, for maintainers to accept with the launch shape, each recorded as measured and not a pass of its own: the courier start latency and the added request latency at the 50th and 95th percentile; whether launchd delays short-lived per-connection jobs, and so whether the work stops under the ruling of PD-92; the sandbox allowances for name resolution and system trust; the starting values of the courier cap, the per-session share and the waiting limit after which a request gets the busy reply (PD-69, PD-85; PRD FR-53, AC-68); the waits and busy replies of other sessions in the starvation case and the several-sessions case

### Known open point: the core's check of the courier

The records have the core expect the courier's uid from `getpeereid`. launchd creates and holds the listening socket, so that call may show launchd's uid 0 instead (UNVERIFIED). Item (10) of this row records what it shows.

For this experiment only, the core checks the courier in this order:

1. Right after it connects, the core records the uid from `getpeereid`. It goes on for uid 0 or the courier's uid and closes for any other.
2. It waits for one `ready` frame, until the total deadline of the job. The frame is a header with kind 0x0102, `op_id` 1 and no payload. ADR 0060 does not have it. It makes the courier's own process write to the socket.
3. It reads the audit token of the peer (`LOCAL_PEERTOKEN`). Only the courier's uid passes.
4. It sends the job at once.

Uid 0 alone never gets a job, and any doubt about the peer means no job. Whether the product uses this order is a later decision, made with the result of item (10).

Each case runs on macOS 15, 26 and 27. Unless it says otherwise, it must end with 0 bytes of the job sent.

| Case | Expected | Result |
|---|---|---|
| Genuine courier | uid 0, then the courier uid after `ready`; the job arrives | `<result>` |
| Token read before `ready` | Recorded only: whose uid it shows | `<result>` |
| Listener under the owner uid or another uid that is not root, which also sends a good `ready` | Refused at the uid 0 check | `<result>` |
| launchd job on a planted path with a wrong `UserName` | Refused at the token check | `<result>` |
| Good `ready`, then either check made to fail, 1,000 times in a row | Refused. After each one the core has freed the socket, the courier slot and the value. Its open files and memory do not grow, and a genuine job then works | `<result>` |
| Courier dies after `ready`, before the token is read | Refused, or the write fails | `<result>` |
| The same, and its process id is reused by a process of another uid, then by one of the courier uid | Other uid: refused. Courier uid: the token check may pass; the new process receives 0 bytes | `<result>` |
| Courier dies between the token check and the job | The write may succeed or fail; no process reads the value | `<result>` |
| `ready` missing, late, wrong, sent twice or followed by more bytes | Refused; a missing one ends at the total deadline | `<result>` |
| Whether launchd keeps the accepted socket | Recorded only. If it does, a dead courier does not close the connection, and only the deadline ends the wait | `<result>` |

## Method

What was done, in enough detail that a maintainer can repeat the run.

### Code in this folder

- **Files:**
  - `Cargo.toml`, `Cargo.lock`, `.gitignore`: a Cargo workspace of its own, with each outside crate pinned exactly.
  - `BUILD-SCRIPTS.md`: what the build scripts of the outside crates read, write, start and contact (ADR 0044).
  - `crates/spike-sys`: the only crate with `unsafe` code. The clock, waiting on a socket with a deadline, the locked and wiped buffer for secret values, the core-dump limit, the process end and, on macOS, the peer's uid, its audit token and the sandbox entry.
  - `crates/jobframe`: the frames of ADR 0060 sections 1 and 4 and the `ready` frame, with the checks in the decoder order of section 1.
  - `crates/test-channel`: one line per event of the courier, for the scripts that judge a run. An event has no place for a value, a host, a path or a length.
  - `crates/accounts`: reads the `.accounts` file. The file and every folder above it must belong to root and be writable by root alone. It does not look at access control lists.
  - `crates/job-file`: reads the job files that the scripts write, for the spike core and the spike agent.
  - `bins/spike-core`: the stand-in for the vault's core. It holds four client sockets (owner, agent, SSH agent and fill), the courier slots (the cap, the share of each session, the ordered wait with its limit and the slot kept for the update check) and the hand-off of a job, which checks the other end first. Backup and restore are stand-ins: each copies the one file with the generated value. Nothing is encrypted.
  - `bins/courier`: the courier. It takes one job, hands it to the exchange module of F2/S-6 and ends. `courier.sb` is its sandbox. With the feature `hostile` it also does what a step file says: it opens files, connects to the core's sockets, dials another address, signals and attaches to a sibling, asks for its task port, waits for a second job, or ignores the core.
  - `bins/spike-agent`: the client side. It sends timed requests, stands in for the courier as a squatter, as a planted launchd job or as a process that ends after `ready`, pushes a job to the courier from an account that is not the core, and sends the same request without a courier for the comparison of times.
  - `launchd/`: the two launchd jobs, for the spike core and the courier.
  - `build.sh`, `admin-setup.sh`, `admin-run.sh`: build, install and run in the guest. Each refuses to start outside a guest, and none calls `sudo`.
  - `judge.py`: reads the files of one run and prints one line per criterion that the check covers.
  - `test_judge.py`, `test-scripts.sh`: the tests of the judge and of the scripts, for Linux and macOS.
  - From `experiments/F2-S-6`: the exchange module, which the courier is built with, and `test-server`, which plays the servers.
- **How to build and run it:** the steps are below. The tests need no guest, no root and no network once the crates are downloaded. Run them only where AGENTS.md sections 4 and 6 allow tests of spike code. In this folder:

  ```sh
  cargo test --locked
  cargo test --locked -p courier --features hostile
  python3 -m unittest test_judge
  ./test-scripts.sh
  ```

  The parts that call macOS are not compiled on Linux. They were type-checked for macOS (`cargo check --target aarch64-apple-darwin`), and neither linked nor run. That check says nothing about how the macOS calls behave.
- **Cleanup:** no script of this folder removes the installation. Everything it makes is inside the guest, and deleting the guest with its snapshots removes it (experiments/CLEANUP.md row 5). `admin-run.sh` takes back at its end what a check changed for a short time.
- **What this code cannot show:**
  - Item (4) covers the spike core only, because backup and restore are stand-ins.
  - Item (5): the memory of a courier that has ended cannot be searched. The record of the courier shows the wipe, and the process list is searched for the value.
  - Item (8): the direct request has no TLS handshake until the builds with TLS exist, so its time is not yet the one that the row asks for.
  - Item (2): the name that changes its address between check and dial belongs to the case files of F2/S-6.
  - The items about the resident starter are not covered. It is not built (PD-92).
  - Item (10): of the last five cases of the table above, only the process id used again has a guest check. The row's criterion is "the core identifies the courier end of every job connection by a check recorded in item (10) that a squatter fails, and 0 courier instances take a second job". Whether it asks for each case:
    - A courier that dies after `ready`, before the token is read: no. A test on Linux covers a peer that has closed.
    - The same, with its process id used again: yes, since the token could then name another process on a job connection. The check `reused` covers it. **The case stays open until that check has run in the guest and its result is not `undecided`.** The check has two limits. The process that ends is started by hand under the courier's account, so the first check of the core sees that uid and not uid 0 as with launchd. And it does not cover this case: a program of another account sits behind launchd's socket, says `ready` and ends, its id goes to a process of the courier's account, and a third process still holds the connection. The core may then accept the token and send the job to that third process. UNVERIFIED: this comes from reading the macOS kernel source (xnu-12377.1.9, `bsd/kern/uipc_usrreq.c`, where `LOCAL_PEERTOKEN` looks up the process by the last id that used the socket) and was not tested. Such a program needs a change of the launchd job, which only root can make. Root is out of scope, stated in SECURITY_ARCHITECTURE section 1 and in THREAT_MODEL section 1.3 and ACT-05.
    - A courier that dies between the token check and the job: no. Tests on Linux cover it with a stand-in for the courier.
    - A missing, late, wrong or repeated `ready` frame: no. The frame is part of this spike's order, not of the row. Tests on Linux cover it.
    - Whether launchd keeps the accepted socket: no. It is recorded because the first three cases depend on it. A test on Linux shows, with a stand-in, that the core then waits until its deadline. It does not show what launchd does.
- **Imported by product code:** no. Nothing in `crates/` or `app/` depends on, builds or imports this folder (plan 2.1 "Throwaway code"). Once this report is written, the code stays here unchanged as the archive of what was run (ADR 0047, amendment of 2026-12-14).

### Environment

- **Date of the run:** `<YYYY-MM-DD>`
- **macOS version and build:** `<for example 15.x (build), one line per version of the matrix used (plan 2.1 "Matrix")>`
- **Hardware model:** `<model>`
- **Keyboard:** `<built-in Touch ID or Magic Keyboard with Touch ID, or not applicable>`
- **Where it ran:** `<host (the separate test account on the owner's Mac) or guest (a disposable local macOS guest, with the guest tool and its version and the output of csrutil status), as the plan row is marked (PD-98); or GitHub-hosted runners (PD-131), with the runner image and a link to each run>`
- **Account and spike identity used:** `<the type of account (a Standard account on the host, PD-98), never its name; spike identifier prefix, role accounts, install root, socket paths, keychain identifier; ad hoc signed (PD-47)>`
- **Guest created fresh and deleted after the run:** `<yes, with both dates, for a guest run (PD-98); not applicable on the host, where no backup is required (PD-98), or on GitHub>`
- **State of the Mac noted before the run:** `<yes, with the date: the private note of experiments/CLEANUP.md section 2 was written before the run; not applicable for a run on GitHub. The note itself stays out of the repository>`
- **Secrets used:** `<generated throwaway values only, or which low-value real secrets (PD-46 (b)); never the values>`
- **Tests passed before any real secret was used:** `<yes or no, with the date; real secrets only after yes (PD-46 (b), ADR 0042); not applicable if none used>`
- **Toolchain versions:** `<Rust (rust-toolchain.toml), Xcode and Swift, Go where used, and any other tool, each with its exact version>`

### Steps

The exact commands, in order, with the working directory of each:

**Before the first run**

- The one read of `.accounts` is accepted or rejected (ADR 0036, amendment of 2026-12-22, Proposed). Until then no run counts as a pass.
- The records say how "a connection to a non-job host refused" is judged when the courier code is the layer that refuses. Until then `judge.py` is strict: a direct dial of the hostile build that goes through is a `fail`.
- Write the private note of experiments/CLEANUP.md section 2. It stays out of the repository.

**What is needed**

- **People:** one person at the Mac for the whole run, who is also the guest's administrator. Agents type no administrator password.
- **Password:** one generated password, for the guest only. Write it on paper and copy it into no file and not into this report.
- **Time:** about 3 hours for each macOS version, of which about 1 hour is hands-on (estimate).
- **Host:** macOS 27 or later, because UTM offers snapshots of macOS guests only from macOS 27.
- **Disk:** about 80 GB free for each guest (estimate, UNVERIFIED).
- **Guests:** at most two installed at any time (PD-98). The row needs macOS 15, 26 and 27, so do all steps once for each version.

**Host: make the guest** (test account)

1. Install UTM as step 1 of [QA/S-1](../QA-S-1/README.md) says, with every check of the download. In UTM, choose Create, Virtualize, macOS. For the newest macOS choose no restore image. For an older one choose the restore image of that version from Apple, and record its address and its SHA-256 in this report. Give the guest 8192 MB of memory and a 64 GB disk, add no shared folder, and name it `sa-s-12`. Generate the password in the Terminal of the test account:

   ```sh
   echo "throwaway-$(openssl rand -hex 6)"
   ```

   Create one administrator account in the guest with exactly that password. Name it `kxguest`, never after a person. Skip the Apple Account.

**Guest: tools, source and build** (as `kxguest`; about 40 minutes)

2. Run `xcode-select --install` and accept the dialog. It gives the linker, `codesign` and `python3`. `xcode-select -p` must then print a path.
3. Install Rust 1.100.1. The checksum is the one that `static.rust-lang.org` publishes beside the file, read on 2026-12-25. The commands stop at the first failure, so a file with another checksum is never unpacked. The last line must start with `rustc 1.100.1`:

   ```sh
   mkdir -p ~/kexat-tools/download && cd ~/kexat-tools/download &&
     curl -fO https://static.rust-lang.org/dist/rust-1.100.1-aarch64-apple-darwin.tar.xz &&
     echo 'd3ef86b9c27587497485824d8d485146c6759041c6f343e81f962213b3ea6752  rust-1.100.1-aarch64-apple-darwin.tar.xz' | shasum -a 256 -c &&
     tar -xJf rust-1.100.1-aarch64-apple-darwin.tar.xz &&
     ./rust-1.100.1-aarch64-apple-darwin/install.sh --prefix="$HOME/kexat-tools/rust" \
       --components=rustc,cargo,rust-std-aarch64-apple-darwin --disable-ldconfig &&
     "$HOME/kexat-tools/rust/bin/rustc" --version
   ```

4. Fetch the source at the commit under test. `<commit>` is the full hash, and it must hold both `experiments/SA-S-12` and `experiments/F2-S-6`:

   ```sh
   cd ~ && curl -fL -o kexat.zip https://github.com/quiet-node/kexat/archive/<commit>.zip &&
     ditto -x -k kexat.zip . && cd kexat-<commit>/experiments/SA-S-12
   ```

   Do every later guest step in this folder. After a new login or a new Terminal window, run `cd ~/kexat-<commit>/experiments/SA-S-12` first.
5. Run the tests, then build. Each command must exit 0, and the build must end with `Built.`:

   ```sh
   export PATH="$HOME/kexat-tools/rust/bin:$PATH"
   cargo test --locked && cargo test --locked -p courier --features hostile
   python3 -m unittest test_judge
   ./test-scripts.sh
   /bin/bash build.sh
   ```

6. Administrator step, done by the owner in person: in System Settings, Privacy & Security, Full Disk Access, turn on Terminal, then quit Terminal and open it again. On macOS 27.3 or later choose the full grant, as step 4 of [QA/S-1](../QA-S-1/README.md) says. Only the check `opens` needs it.
7. Shut the guest down. On the host, make a snapshot of the stopped guest with the name `clean`, in UTM or with this command. Then start the guest again:

   ```sh
   ~/Applications/UTM.app/Contents/MacOS/utmctl snapshot create sa-s-12 --name clean
   ```

**Guest: install and run**

8. Administrator step, done by the owner in person: install. The last line must start with `PASS | setup`. Copy it into this report, because it holds the macOS version and the state of System Integrity Protection:

   ```sh
   sudo /bin/bash admin-setup.sh
   ```

   The script refuses a guest that already has an installation. To start again, restore the snapshot `clean`.
9. Administrator step, done by the owner in person: run each check of the table, one at a time, from top to bottom:

   ```sh
   sudo /bin/bash admin-run.sh <check>
   ```

   A check ends with the line `Done.` and the command that judges it. Run that command without `sudo`. A line that starts with `INCONCLUSIVE` means that the check showed nothing: note the line, find the cause and run the check again. A line that starts with `NOTE` names something that the script could not take back: restore the snapshot `clean` and install again before the next check.

   | Check | Items | What it does |
   |---|---|---|
   | `genuine` | (10) | Normal jobs, with what each peer check showed |
   | `squatted`, `squatted-thousand` | (3), (10) | A listener of another account in the place of the courier, 10 and 1,000 times |
   | `planted`, `planted-thousand` | (3), (10) | A launchd job with a wrong `UserName` on the courier's socket, 10 and 1,000 times |
   | `reused` | (10) | A process says `ready` in the place of the courier and ends, and a new process gets its id, once under the person's account and once under the courier's; up to 25 minutes |
   | `pushed` | (1), (3) | A job from a process that is not the core |
   | `burst` | (7) | 120 short requests in less than 10 seconds |
   | `hostile` | (1), (10), (11) | The hostile courier, beside a sibling that holds a job |
   | `opens` | (1) | The files that the courier opens, as Endpoint Security reports them |
   | `address` | (1), (2) | Other hosts, a redirect, an alternative service, proxy settings and names with a local address |
   | `phases` | (4) | Every packet of the core's uid during setup, use, backup, restore and update check |
   | `killed` | (5) | The core is killed while a job is in flight |
   | `deaf` | (6) | A courier that ignores its closed connection; about one minute |
   | `latency`, `latency-busy` | (8) | Start and request times, without and with more requests than the cap |
   | `fair`, `fair-many` | (9) | One session that holds its share, then one agent with several sessions |
   | `update-under-load` | (13) | The update check while every other slot is taken |

   The setting is 8 couriers (one of them for the update check only), a share of 4 and a waiting limit of 10,000 ms; for `burst` it is 32, 8 and 10,000. Other values follow the name of the check, for example `latency-busy 16 4 5000`. If `burst` shows that launchd delays or refuses the starts, stop: the work goes to PRD section 21 (PD-92).
10. `judge.py` prints one line per criterion: `pass`, `fail`, `undecided` or `record`, then the item and the evidence. It exits 1 if a line is a `fail`, 2 if one is `undecided`, and 0 otherwise. A pass of the script is not a pass of the row: a person compares every line with the pass criteria above. Copy the lines into "Raw outcome", with the build and the SHA-256 that the first line shows.

**The services that name lookup needs**

The sandbox allows outgoing TCP and nothing else, so the jobs of `address` that use a name are expected to come out `undecided` at first. The missing services are found in the guest:

- Run `address`, then read what the sandbox refused: `log show --last 5m --predicate 'eventMessage CONTAINS "kexat-courier" AND eventMessage CONTAINS "deny"'`. That macOS writes these lines, and in this form, is UNVERIFIED.
- Add one service to `bins/courier/src/courier.sb` in the repository, never in the guest only. Fetch the new commit into the snapshot `clean`, and do steps 4, 5, 8 and 9 again. Add no service that the log did not name.
- List every service that stays in this report. A change of the sandbox makes the earlier results of (1), (2), (7) to (9), (11) and (13) void.

**Facts that the scripts rest on and that nobody has checked on macOS (UNVERIFIED)**

- For `reused`: the highest process id is 99,999 (from memory), and one round of all ids takes less than the limits of the script, 110,000 processes and 600 seconds, with one process at a time. A core that was paused with a signal goes on as before. If one of these does not hold, the check ends with `INCONCLUSIVE` or `undecided`, never with a pass.
- macOS accepts the sandbox file and the added loopback addresses.
- `pfctl` passes and logs by uid, and `tcpdump` reads that log. The check `phases` tests this itself: it is `undecided` unless a connection of the core's uid that the script makes on purpose is in the log at the start and at the end.
- `eslogger` reports every file that the courier opens. The check `opens` is `undecided` unless the one read of `.accounts` is there.
- `networksetup` lists the network service that the guest uses in its second line.

**After the run**

11. Copy the results out. In the guest:

    ```sh
    cp -R "/Library/Application Support/KexatSpike/results" ~/results
    ```

    Then turn on Remote Login in System Settings, General, Sharing. In the Terminal of the test account on the host, with the guest's address:

    ```sh
    scp -r kxguest@<address>:results ~/sa-s-12-results
    ```

    Then turn Remote Login off. Compare the number of folders with the number of checks.
12. Clean up by [experiments/CLEANUP.md](../CLEANUP.md), in person. The guest with its clones, snapshots and disk images is row 5. The copied results, the restore images and UTM itself are on the host, and the other rows of that table cover them.

## Result

What happened, first as observed, then as judged against the pass criteria.

### Raw outcome

The raw results of each step and of each attempt count the criteria ask for (for example "0 uses in 20 attempts"), as observed, before any judgment:

`<raw output, counts and observations>`

### Outcome

- **Result:** `<pass, fail with the named fallback taken, or fail, stop and escalate (plan 2.1 "Outcome"); or "no result yet", which is not a pass, so work that the row gates does not start: only when every other criterion is met and the rule on guest values in experiments/README.md ("Where and how a spike runs") does not allow a pass. A pass beside an open timing part covers the other criteria only>`
- **Timing part:** `<not applicable; or, for each value that PRD PD-134 (b) names for this row, "open until measured on the owner's Mac in the test account" with its guest value, or the result measured there. Every other guest value goes under the raw outcome, marked as a guest value>`
- **Fallback taken:** `<none, or the fallback from the row's Fallback cell>`
- **ADR amendment accepted (by the maintainers or, for an engineering matter, the CTO session) before the dependent work package starts:** `<not applicable, or the ADR, amendment date and acceptance (plan 2.1 "Outcome"; plan 2.7)>`
- **Pre-approved by:** `<the ADR or PD row that pre-approved the fallback; if none, the fallback is not taken and the work stops (AGENTS.md section 6); write the ADR or PRD section 21 entry raised instead>`
- **Cleanup done and verified:** `<yes or no, with the date; yes only if no line below says no (experiments/CLEANUP.md section 5)>`
- **Exit status of `verify-clean.sh`:** `<the number; 3 is the accepted one; not applicable only for a run on GitHub>`

One line for each row of the table in experiments/CLEANUP.md section 3 that names the place of the run (H, G or C), with no row left out and no "not applicable". A deleted guest is row 5 only: the other rows marked G still need their line.

| Row | Answer | Evidence |
|---|---|---|
| `<number and place>` | `<yes, nothing there, no, or no check possible>` | `<the check that was made and what it showed; what stays, and why; no account name, home path or secret>` |

## Impact

What this result confirms or changes in the design, and where the records now say so.

- **What it means for the design:** `<in plain words: the design holds as written, or what changes and why; the work it gates may now start, or stays stopped>`

### Facts re-labelled

UNVERIFIED facts that this spike resolves become VERIFIED with the date (AGENTS.md section 6):

| Fact | Document and section | Was | Now | Date |
|---|---|---|---|---|
| `<fact>` | `<document and section>` | UNVERIFIED | VERIFIED | `<YYYY-MM-DD>` |

### Claims affected

The claims in SEC section 11 that depend on this spike, and what happens to each (a claim is written only after the spike passes and, if it rests on an open timing part, after that part is met, AGENTS.md section 6):

| Claim in SEC 11 | Effect of this result |
|---|---|
| `<claim, or none>` | `<kept, narrowed or still not made>` |

### Documents updated

Tick each one changed in the same pull request, or write "none needed" with the reason (AGENTS.md section 5 step 5, section 6):

- [ ] The spike's row in IMPLEMENTATION_PLAN section 2 (status no longer "not run"), and any other table that lists it
- [ ] SA (section 14 and the affected section)
- [ ] SEC, and SEC 11 first if a claim is narrowed (AGENTS.md section 6)
- [ ] TM rows
- [ ] ADRs: the dated amendment, if a fallback was taken (plan 2.1 "Outcome")
- [ ] PRD, RISK_REGISTER, and PRD section 21 if the result is raised to maintainers

### Regression owner

For a passing gate, the named T2 or T3 regression case that keeps it passing, with its owner in TESTING_STRATEGY (plan 2.1 "Record per run", plan 2.7; TESTING_STRATEGY section 10):

- **Regression case ID:** `<ID in TESTING_STRATEGY>`
- **Owner:** `<the owner named there>`
