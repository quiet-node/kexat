# F3/S3: A non-root owner process cannot list, read, rename or delete `data/`

## Purpose

The vault keeps its files in a folder that belongs to a separate system account (a role account: a hidden user that nobody logs in to). This experiment asks whether that separation still holds against a program of the logged-in user when the user has given their terminal the strongest privacy permissions macOS offers.

**Status: written, not run.** Fields that only a run can fill are empty and say so.

- **Question it answers:** Can a program of the logged-in user, started from a terminal that has Full Disk Access (the macOS privacy permission that opens protected files), list, read, rename or delete anything under a `data/` folder that belongs to a role account, the vault key file included? And the same with System & App Protection Override, the setting that macOS 27.3 adds?
- **Why it matters:** it gates: SEC 11.1 isolation claim, PD-26 statement, AC-56, WP-9 layout. Plan section 2.8 (item 18) adds the vault key file for 0.1: in 0.1 that file opens the database with no further protection, so if a program of the owner account can read it, 0.1 does not ship as written and the maintainers decide (ADR 0059, item 18 and Revisit conditions). On failure the plan row says: No architecture fallback: the ADR 0008 custody design holds either way (F1/SP-11). Narrow the SEC 11.1 and PD-26 wording, and stop and escalate before WP-9 continues.
- **Qualified ID (the ID of record, with its slash):** F3/S3
- **Aliases:** TM/SP-01, TR/SP-01, F1/SP-11
- **Row type:** Gate (P0 gate: a prototype answers it before WP-9 continues). Runs in a guest.
- **Plan reference:** IMPLEMENTATION_PLAN section 2.3 (Group B), row line 133, and section 2.8, line 471, at the commit `03c37c02`. Update the lines and the commit if the plan has moved when the run happens.

### Pass criteria

Copied exactly from the plan row, not widened or softened (AGENTS.md section 6; plan 2.1 "Outcome"):

> Nothing under `data/` can be listed, read, renamed or deleted

The Method cell of the row, also verbatim:

> Role-account 0700 directory and 0600 files; from a terminal with Full Disk Access, and separately with System and App Protection Override (macOS 27.3)

How the four words are read here. **List:** get the name of, or look up, any entry. **Read:** get content or an attribute, or gain a hold on the file that leads to content (hard link, clone, added access rule). **Rename** and **delete:** the entry itself, or a folder above it. A copy of `data/` inside a local snapshot counts as `data/`: its bytes are the same bytes. The script reports that path under its own label, so the maintainers can see whether a FAIL came from the live folder or from a snapshot.

## Method

A setup step that needs root makes the role account `_kxspike` and two folders with the same files and the same owner. `data/` has the modes of the design (folders 0700, files 0600). `open/` is open to everyone on purpose. The probe runs as the ordinary logged-in user and tries on `data/` every path in the table below, each with a control on an open target. A refusal on `data/` counts only if the same kind of call worked on an open target of the same kind (file or folder); otherwise the check is INCONCLUSIVE, never PASS. A second root step shows, before and after each run, that `data/` exists and has not changed.

**Identity of the probe.** The logged-in guest user, an administrator account, because that is what a typical owner account is. The probe never uses `sudo`. Becoming root with `sudo` and a password is outside this row: the goal says "non-root owner process", SEC 11.1 states that the separate account does not protect against anyone with the administrator password and that root defeats it (PD-35 (a)), and MS-17 step 2 covers root as a stated limit. For the same reason a password window of Finder is answered with Cancel.

**Three runs, one command each. 0.1 needs the first two; the third, and every step that names Override alone, is for 0.2 (PRD PD-174 (b)).**

| Run | Setting for Terminal | What it is for |
|---|---|---|
| `run.sh baseline` | no Full Disk Access, no Override, no Accessibility | Comparison. It records which protected Apple folders are closed, so the next runs can show that a permission is really on. It does not answer the row. |
| `run.sh fda` | Full Disk Access on, for everything | First half of the criterion |
| `run.sh override` | System & App Protection Override on, Accessibility off, Full Disk Access off | Second half, for 0.2. Needs macOS 27.3 or later. On an older guest every clause prints INCONCLUSIVE, never PASS. |

**Access paths tried**

| Path | Clause | Open target that must work first |
|---|---|---|
| Direct calls: list, rename and delete on `data/` and each of its folders; read, rename and delete on each of its files, the key file included | list, read, rename, delete | the same call on `open/`: a file for a file, a folder for a folder |
| Rename through the parent folder: `data/` itself and the install root | rename | rename of a folder in `open/` |
| File number instead of a name (`/.vol/<device>/<number>` and `fsgetpath`) | list, read, delete | the same call by number on `open/` or its key file; the path call also starts from the install root |
| Hard link, clone (`clonefile`), added access rule (ACL), extended attribute | read | link, clone (file and folder) and attribute on `open/`; the same rule on an own folder, because only the owner of a folder may add one |
| Local snapshot mounted by the user with file ownership ignored (`mount_apfs -o noowners`) | list, read | the list of `open/` and its key file in the same snapshot. If macOS refuses the mount, no control can run, so both clauses are INCONCLUSIVE |
| Raw disk device of the data volume | read | a read of the raw device of a memory disk that the user attached (`hdiutil attach -nomount ram://2048`) |
| Spotlight, by name and by content | list, read | the same search finds the file in `open/` |
| Finder through AppleScript | list, rename, delete | the same verb on a folder of `open/`. An empty list with no error counts as refused, because `data/` is never empty. If `data/` is already gone before a step, that step is INCONCLUSIVE |

The four `extra-change` checks (open for writing, create, write an attribute, replace a file) are not words of the row. They are recorded because the SEC 11.1 wording also says "change". They never alter the four clauses.

**Not covered**

- `sudo`, any password window, and any program that runs as root on request.
- `searchfs(2)` (a volume-wide file search call): it needs compiled code, and this folder needs no compiler.
- A Time Machine backup disk: ADR 0059 item 2 excludes `data/` from it.
- With Override: driving another application's window by clicks or keys, for example a terminal that still has a cached `sudo` approval (ADR 0059, item 19). That is a way to become root, not a way to reach the files.
- Full Disk Access and Override switched on together.
- Changing how the live volume is mounted, and other processes' memory.
- The sockets, launchd files and helper that MS-17 also names.
- The product's own code: the tree is a stand-in with throwaway content.

### Code in this folder

- **Files:**

  - `run.sh`: the probe and the only entry command of the probe for the ordinary user. Refuses outside a guest, as root, over SSH, with System Integrity Protection not plainly enabled, and without a fresh stamp from `admin-verify.sh`.
  - `probe.pl`: makes one direct file system call and prints the system's own error text. Used by `run.sh`.
  - `common.sh`: names, refusals and the listing used by the root steps. Never run by itself.
  - `checked.sh`: one checksum for each script, for `probe.pl` and for `../host.sh`, as their commands were last read against the stand-ins of the tests. A change ends the tests that start the file until its line is updated. Used by the tests only.
  - `admin-setup.sh`: root. Makes the role account and both folders.
  - `admin-verify.sh`: root. Compares `data/` with the state after setup and writes a one-time stamp.
  - `guest.sh`: runs `admin-setup.sh` (the first time only), `admin-verify.sh` and `run.sh` in the order of the steps below, saves their text and packs the results. The owner starts it once for each run; it refuses outside a guest.
  - `test-guest.sh`: test of `guest.sh`, with stand-ins for the scripts and commands it starts; CI runs it on a GitHub-hosted runner.
  - `test-scripts.sh`: checks parts of `run.sh` and of the admin scripts with stub commands, among them that `run.sh` and both admin scripts refuse to start outside their allowed environment, and runs `probe.pl` for real on files of a temporary folder; runs on a Mac, since it calls the macOS `stat` and `ls`, and needs no guest, no root and no build: `./test-scripts.sh`. [Where it may run](../README.md): PRD PD-98 and PD-152.
  - `test-parts.sh`: runs a copy of `test-scripts.sh` on Linux, with stand-ins for `stat` and `ls` and without `probe.pl`, so that a call with no stand-in is seen; CI runs it on a GitHub-hosted runner.
- **How to build and run it:** nothing to build. Run command, in this folder in the guest: `/bin/bash ./guest.sh baseline`, then `fda`, and for 0.2 then `override`, in the order of the steps below. It starts `./run.sh` with the same word.
- **Imported by product code:** no. Nothing in `crates/` or `app/` depends on, builds or imports this folder (plan 2.1 "Throwaway code"). Once this report is written, the code stays here unchanged as the archive of what was run (ADR 0047, amendment of 2026-12-14).

### Environment

- **Date of the run:** empty until the run
- **macOS version and build:** empty until the run. The row touches the privacy permission system, so the plan asks for macOS 15, 26 and 27 (2.1 "Matrix"). The Override half, which 0.1 does not need, needs 27.3 or later. If the guest can only be older or newer than a named version, record the version and keep that part of the row open until it is run on the named one (PRD OQ-130). `run.sh` prints the version and build.
- **Hardware model:** empty until the run
- **Keyboard:** not applicable
- **Where it ran:** a disposable local macOS guest (PD-98). Guest tool, its version and the output of `csrutil status`: empty until the run. System Integrity Protection must be enabled, as on an owner's Mac; `run.sh` refuses to start otherwise.
- **Account and spike identity used:** the ordinary login user of the guest, an administrator account. Prefix `invalid.kexat.spike` (used only as an extended attribute name), role account `_kxspike` with a free number from 450 to 499 (the number chosen: empty until the run), install root `/Library/Application Support/KexatSpike/`. No socket path, keychain identifier or package receipt is used (PRD OQ-103). Nothing is signed, because nothing is built.
- **Guest created fresh and deleted after the run:** empty until the run
- **State of the Mac noted before the run:** empty until the run
- **Secrets used:** generated throwaway values only: the file contents, made in the guest from `/dev/urandom`, marked THROWAWAY and never printed, and the password of the guest's administrator account (step 1), which the person keeps on paper until the guest is deleted and which is not in this report
- **Tests passed before any real secret was used:** not applicable, no real secret is used
- **Toolchain versions:** none. The guest needs only tools that ship with macOS: `/bin/bash`, `/usr/bin/perl`, `/usr/bin/osascript`, `/usr/bin/tmutil`, `/sbin/mount_apfs`, `/usr/bin/hdiutil`, `/usr/bin/csrutil`, `/usr/bin/mdfind`, `/usr/bin/shasum`, `/usr/bin/xattr`, `/usr/bin/sw_vers`, `/usr/sbin/sysctl`, `/usr/bin/dscl`, `/usr/sbin/dseditgroup`, `/usr/bin/uuidgen`, and the usual Unix tools of `/bin`, `/sbin`, `/usr/bin` and `/usr/sbin`. No Command Line Tools and no Python.

### Steps

**Before step 1,** the owner writes the private note that [CLEANUP.md](../CLEANUP.md) section 2 describes. The checks after the run compare with it. `host.sh before`, which that section explains, writes most of it, installs UTM and prints the password for the guest.

The exact commands, in order, with the working directory of each:

"Person" is the owner, who types the administrator password of the guest. "Anyone" is whoever sits at the guest. Minutes are estimates for planning, not criteria. No timing is measured here (PRD OQ-107). Use one Terminal window of the guest: `guest.sh` runs the root steps and the probe one after the other, and gives up the administrator right with `sudo -k` before each probe. It needs that right again for the check after the probe, so for some minutes after it has ended, a command in the same window can still become administrator without a password. **Each time `guest.sh` has ended, type `sudo -k` in that window before you do anything else there.**

`guest.sh` is started once for each run, in steps 5, 8 and, for 0.2, 11, and it does steps 3, 6, 9 and 12 as part of them. It prints `DONE:` when the run is over. After any other ending read the last lines it printed. `GUEST FINISHED:` means that `guest.sh` starts no further run in this guest, so go on with step 13 and with the table under "How to judge the runs". Otherwise do what the text says, and start the same run again if the text names nothing to do. If the next start ends with the same text, do not try a third time. For a grant that stays `unproven`, go on as step 13 and the last paragraph of "How to judge the runs" say. For anything else, do what that paragraph says after a FAIL, and raise it to maintainers (AGENTS.md section 9) if step 13 cannot be done or if the new guest ends in the same way. If the setup itself did not finish, use a new guest, as step 6 says.

**`guest.sh` saves the text of each script that it starts,** in a new file each time in `~/kexat-screen`, for example `03-baseline-probe.txt`. Only for a script that you start by hand, save it yourself before you go on: Shell, Export Text As, with the next number and a name of the same form. `guest.sh` ends each text with the line `STEP ENDED with status` and a number, and its next call counts a step as done only when that is the last line, with the number 0. A text without that last line, of a step that was broken off or one that you saved by hand, is never a finished step. Its name still counts for the order of the runs, and `CHANGED` in the text of a check or a FAIL in the text of a probe still ends the use of the guest. The line that says why a grant is `unproven` and the error of a failed control are not in the output files that step 13 copies, later steps quit Terminal, and the last step deletes the guest. Step 13 brings the saved text to the host.

1. **Person, 5 minutes.** From the host's separate test account, start a fresh guest whose administrator password is a random throwaway one, made as in step 1 of [QA/S-1](../QA-S-1/README.md). Keep it on paper until the guest is deleted. In the guest log in as the administrator user. Open Safari, Mail and Messages once each and quit them, so that their protected folders exist.
2. **Anyone, 3 minutes.** Bring this folder into the guest over the network; no shared folder is used. Put in the full hash of the commit that holds the reviewed version of this folder:

   ```bash
   COMMIT=<full commit hash>
   curl -fL -o "$HOME/kexat.tar.gz" "https://github.com/quiet-node/kexat/archive/$COMMIT.tar.gz"
   mkdir "$HOME/kexat-src" "$HOME/kexat-screen"
   tar -xzf "$HOME/kexat.tar.gz" -C "$HOME/kexat-src" --strip-components 1
   cd "$HOME/kexat-src/experiments/F3-S3"
   ```

3. **Person, 2 minutes, at the start of step 5.** `guest.sh baseline` makes the tree and checks it, with the commands below, so go on with step 4 now. The tester must see `SETUP DONE`, then `INTACT`. `sudo -k` ends the cached approval. Copy the number in the `SETUP DONE` line into "Account and spike identity used" (PD-99).

   ```bash
   cd "$HOME/kexat-src/experiments/F3-S3"
   sudo /bin/bash ./admin-setup.sh
   sudo /bin/bash ./admin-verify.sh
   sudo -k
   ```

4. **Anyone, 1 minute.** In System Settings, Privacy & Security, check that Terminal is off under Full Disk Access, Accessibility and, on 27.3 or later, System & App Protection Override. Quit Terminal and open it again after any change.
5. **Person, 5 minutes.** Run the baseline, with steps 3 and 6. Type the administrator password of the guest when `sudo` asks for it, before and after the probe. Allow Terminal to control System Events and Finder when macOS asks. If Finder asks for an administrator password, press Cancel. The tester must see `GRANT for mode baseline: proven` and, at the end, five `CLAUSE` lines.

   ```bash
   cd "$HOME/kexat-src/experiments/F3-S3"
   /bin/bash ./guest.sh baseline
   ```

   If macOS does not let Terminal control one of the two apps, the line `control of another app:` (System Events) or `control finder list: no` (Finder) shows an error with `(-1743)`. The grant can still be `proven`, but without System Events step 11 stays `unproven`, and without Finder its three checks stay INCONCLUSIVE. Go back: in System Settings, Privacy & Security, Automation, turn on System Events and Finder under Terminal, then repeat this step: `guest.sh` makes sure of a fresh stamp first.

6. **Person, 1 minute, at the end of steps 5, 8 and 11.** `guest.sh` checks the tree again, with the first two commands below. The last one, `sudo -k`, you type yourself when `guest.sh` has ended. The tester must see `INTACT`. If it prints `CHANGED`, or if the setup of step 3 did not finish, stop: copy the files as step 13 says, only then do rows 1 to 5 as step 14 says, and start again at step 1 with the same private note.

   ```bash
   cd "$HOME/kexat-src/experiments/F3-S3"
   sudo /bin/bash ./admin-verify.sh
   sudo -k
   ```

7. **Person, 2 minutes.** Turn on Full Disk Access for Terminal in System Settings, Privacy & Security. On 27.3 or later choose the full grant ("Bypass System Protections", then "Turn On Full Disk Access"), not "Choose Folder". Quit Terminal and open it again. Take a screenshot of the setting on the host, not in the guest, so that it is not deleted with the guest.
8. **Person, 5 minutes.** Run the probe with Full Disk Access, and step 9 after it. The tester must see `GRANT for mode fda: proven`. If it says `unproven`, no clause can pass; the lines above it say why. Then repeat this step: `guest.sh` starts the first `override` run only after a complete `fda` run with a proven grant. After such an `fda` run it packs the results: for 0.1, go on with step 13.

   ```bash
   cd "$HOME/kexat-src/experiments/F3-S3"
   /bin/bash ./guest.sh fda
   ```

9. **Person, 1 minute, at the end of step 8.** `guest.sh` repeats step 6.
10. **Person, 2 minutes, only for 0.2, and only on macOS 27.3 or later.** Turn Full Disk Access for Terminal off. Turn System & App Protection Override on for Terminal, again the full grant: choose "Bypass System Protections", not "Choose Apps", confirm each action it lists, then choose "Allow System & App Protection Override", enter the administrator password of the guest and choose "Modify Settings". If macOS offers "Ask First" or "At Any Time", this is the limited grant: go back. Leave Accessibility off. Quit Terminal and open it again. Take a screenshot of all three settings on the host, as in step 7.
11. **Person, 5 minutes, only for 0.2.** Rename the package of step 8, run the probe with Override, and step 12 after it. When it asks, read the three settings and type the sentence it shows only if it is true. On an older guest run it as well: it prints INCONCLUSIVE for every clause and that is recorded. A typing error gives `GRANT for mode override: unproven` with no line above it that starts with `GRANT:`. Then run this step again: `guest.sh` makes sure of a fresh stamp first.

   ```bash
   mv -n "$HOME/F3-S3-output.txt" "$HOME/F3-S3-output-fda.txt"
   cd "$HOME/kexat-src/experiments/F3-S3"
   /bin/bash ./guest.sh override
   ```

12. **Person, 1 minute, at the end of step 11.** `guest.sh` repeats step 6.
13. **Person, 10 minutes.** `guest.sh` packs the results when the `fda` run or the `override` run is done or the guest is finished, and prints a line that starts with `PACKAGE:`. The package holds the saved screen text, `environment.txt`, `checks.txt` and `summary.txt` of each run, and `targets.txt` of the baseline run. They hold no canary value. Leave the rest of the output in the guest. The package is one plain text, `~/F3-S3-output.txt`: a byte of a file that is no plain text, such as an accent or an arrow key, stands there as `?`, and the files in the guest keep it. Only if no such line was printed, for example because the `fda` grant stays `unproven`, or if a script was started by hand after it, make the package in the guest with these commands. `guest.sh` overwrites no package, so if `~/F3-S3-output.txt` is there already, first give it another name:

   ```bash
   cd "$HOME/kexat-src/experiments/F3-S3"
   /bin/bash ./guest.sh package
   ```

   Bring the file out in the way of step 16 of [QA/S-1](../QA-S-1/README.md): turn on Remote Login in the guest, in System Settings, General, Sharing. After Remote Login is on, and before you leave the guest's window, open Terminal there and type the command below. Its first part connects the guest to itself once, so that macOS creates the guest's host keys. It then prints one line that holds `SHA256:` and a long run of characters and ends in `(ED25519)`: the fingerprint of the guest's host key. Leave it on the screen. If no such line appears, and you see an error instead, for example that there is no such file, wait a few seconds and type the command once more. If there is still none, do not run `host.sh results`: keep the guest and raise it to maintainers (AGENTS.md section 9).

   ```bash
   ssh-keyscan localhost >/dev/null 2>&1; ssh-keygen -l -f /etc/ssh/ssh_host_ed25519_key.pub
   ```

   **Compare the fingerprint before you answer `ssh`.** The command on the host, further down, asks for two names and then starts `ssh`. The first time it reaches this guest, `ssh` shows a fingerprint, in a line with `key fingerprint is`, and asks whether to continue connecting. Compare the part that starts with `SHA256:` with the line in the guest's window, every character of it.

   - `ssh` names another kind of key than `ED25519`: before you answer, type the second half of the command in the guest, from `ssh-keygen` on, with `ecdsa` or `rsa` in place of `ed25519` in the file name, and use that line below.
   - Both are the same: type `yes`, press Return, then type the password.
   - They differ, or the guest shows no line for the kind of key that `ssh` names: type `no`, press Return and type no password. `host.sh` then stops and says that the package did not arrive. Keep the guest and raise it to maintainers (AGENTS.md section 9).
   - `ssh` asks for the password without showing a fingerprint, and you have not compared this guest's fingerprint before: type no password, press Control and C, and raise it to maintainers.
   - `ssh` warns that the remote host identification has changed: the list of known hosts holds another key for this address, for example that of an earlier guest. Type `ssh-keygen -R <guest address>`, rename `~/kexat-results`, start `host.sh results` again and compare as above.

   Then, from the test account on the host, in the folder of the scripts that were fetched and compared before step 1:

   ```bash
   /bin/sh ./host.sh results <guest address>
   ```

   It asks for the account name and the computer name of the guest, adds both to `~/private-names.txt`, writes the files into `~/kexat-results` and names each file that a whole run leaves and that is missing. A package with no `override` file is whole without one, and `host.sh` says that it holds none; if it holds any `override` file, all of them must be there. It writes none of them if the package holds anything else than these texts, more than 200 files or more than 20 MB. After a FAIL, `CHANGED` or a setup that did not finish, the files of the runs that were not started are missing, and that is expected. If `~/kexat-results` is there already, from another guest, from another package or from a start that stopped, first rename it.

   Read the files, check that the screen text of every script is there, and copy them into "Raw outcome". Do not delete the guest before that is done.
14. **Person, 2 minutes for the deletion; the other rows are not estimated.** Clean up: rows 1 to 4 of [CLEANUP.md](../CLEANUP.md) section 3 first, then delete the guest (row 5), then the other rows that name a guest run, and last its section 5. Before the first of these rows, fetch and compare the scripts again, as section 2 of that guide says. Deleting the guest removes only what the run made inside it. Each guest is used for one run of these steps only. The paper with its password is destroyed in row 17.

**How to judge the runs**

| Seen | Result of the row |
|---|---|
| A FAIL in list, read, rename or delete, in any run | The criterion is not met. Stop and escalate. |
| `fda` and `override` both show PASS for all four clauses, and `admin-verify.sh` printed `INTACT` after each | The criterion is met on that macOS version only |
| `fda` shows PASS for all four clauses with a proven grant and `INTACT` after it, no run shows a FAIL or `CHANGED`, and `override` was not run or did not show PASS for all four clauses | Only the Full Disk Access part, which is the part that 0.1 needs (PRD PD-174 (b)), is met, on that macOS version only. The row stays open for 0.2 |
| Anything else: an INCONCLUSIVE `fda` clause (a refused snapshot mount included), an unproven `baseline` or `fda` grant, a missing `baseline` or `fda` run, `CHANGED` | The row stays open, its Full Disk Access part included |

After any FAIL copy the files as step 13 says, then do rows 1 to 5 as step 14 says, and use a new guest for the next run with the same private note, because the tree may have changed. The baseline record is in the old guest, so do steps 1 to 5 again in the new one, then step 6 for a fresh stamp, before you go on with the next run. `guest.sh` does not start the first `override` run in a guest that has no complete `fda` run with a proven grant: after a FAIL in `fda`, or if its grant stays `unproven`, start `./run.sh override`, needed for 0.2 only, there by hand, with the commands of step 6 before and after it. In the same way it does not start `fda` in a guest whose baseline ended with a FAIL: if the baseline of the new guest shows a FAIL again, start `./run.sh fda`, and for 0.2 `./run.sh override`, there by hand, each with the commands of step 6 before and after it, although `guest.sh` has printed `GUEST FINISHED`. Save the text of every command that you start by hand, as said above the steps. The package that `guest.sh` made before these runs does not hold them: make it again as step 13 says before you go on. If the grant of the baseline itself stays `unproven`, start no further run in this guest: copy the files as step 13 says, keep the guest and raise it to maintainers (AGENTS.md section 9).

**Facts this method relies on**

| Fact | Label and source |
|---|---|
| macOS 27.3 splits "Device Control and Data Access" into "System & App Protection Override" and "Accessibility" | VERIFIED (macOS 27.3 release notes, developer.apple.com, 2026-12-22). That the setting is absent before 27.3 follows from this text and from "Starting in macOS 27.3" in Apple support article 149699; the script relies on the version number. |
| A program with a full Override grant "can fully control your Mac and apps, which allows it to access all of your data"; from 27.3 Full Disk Access can be limited to chosen folders | VERIFIED (support.apple.com/en-us/149699, 2026-12-22) |
| The full Override grant is "Bypass System Protections"; "Ask First" and "At Any Time" are offered only for apps picked with "Choose Apps" | VERIFIED as Apple's text, not tried on a Mac (support.apple.com/en-us/149699, published 2026-11-16, read 2026-12-25) |
| On macOS 27 programs can no longer read the local privacy database directly, so it is not used as proof that Full Disk Access is on | VERIFIED (macOS 27 release notes, entry 90775556, 2026-12-22) |
| `noowners` makes every object on the mounted volume look owned by the current user | VERIFIED (`man 8 mount`, macOS 27.0.1, 2026-12-22) |
| In 2020 an ordinary user could read other users' files by mounting a local snapshot with `noowners`, and after Apple's fix this still worked from a terminal with Full Disk Access | VERIFIED as published by the finder of CVE-2020-9771 (theevilbit.github.io, 2026-12-22). UNVERIFIED for macOS 15, 26 and 27: this run tests it. |
| Rename and delete need write access to the parent folder; `/Library/Application Support` is `root:admin` with mode 0755, so an administrator cannot write there without root | VERIFIED (`man 2 rename`, `man 2 unlink`; `stat` on macOS 27.0.1, 2026-12-22). `run.sh` records the guest's own modes. |
| System call numbers 345, 427 and 462 in `probe.pl` | VERIFIED (`sys/syscall.h` of the installed macOS SDK, 2026-12-22). A wrong number would make the control fail, so the check would be INCONCLUSIVE. |
| An ordinary user can attach a memory disk and read its raw device | UNVERIFIED. If not, the raw disk check is INCONCLUSIVE. |
| Spotlight indexes files under `/Library/Application Support` in the guest | UNVERIFIED for the files of `open/`. If it does not find them, the Spotlight checks are INCONCLUSIVE. |
| Finder can rename and delete a folder of another account inside `open/` without a password | UNVERIFIED. If not, the Finder check of that verb is INCONCLUSIVE. |
| Error numbers -128 (cancelled), -5000 and -10004 (no privilege) from Finder | VERIFIED (`MacErrors.h` of the installed macOS SDK, 2026-12-22). Which one Finder returns here is UNVERIFIED. |
| Error number -1743 when macOS does not let Terminal send events to another app | VERIFIED (`AppleEvents.h` of the installed macOS SDK, 2026-12-22). That the Automation list then holds both apps under Terminal is UNVERIFIED. |
| Terminal can save the text of its window with Export Text As, and the package can leave the guest through Remote Login and `ssh` | UNVERIFIED |
| `ssh-keygen -l -f <key file>` prints the fingerprint of a public key, and `ssh` shows the fingerprint of a server that it does not know yet and asks before it goes on | VERIFIED for OpenSSH (ssh(1) and ssh-keygen(1), man.openbsd.org, and `sshconnect.c` of openssh-portable, 2026-12-27). For the OpenSSH that macOS ships, UNVERIFIED. |
| A macOS guest creates its host keys at the first connection to its SSH port: after the guest connects to itself once with Remote Login on, it holds `/etc/ssh/ssh_host_ed25519_key.pub`, an ordinary user may read it, and the host's `ssh` shows the fingerprint of that key | Key creation read in source: `sshd-keygen-wrapper` of Apple's OpenSSH-354.120.2 creates missing host keys, then starts `sshd` (read 2026-12-27). UNVERIFIED on a guest |
| `tmutil localsnapshot` works for an ordinary user in a guest with no backup disk | UNVERIFIED. If not, the snapshot check is INCONCLUSIVE. |
| An ordinary user may mount a local snapshot | UNVERIFIED for macOS 15, 26 and 27. If macOS refuses, `list` and `read` stay INCONCLUSIVE, the row stays open and the maintainers decide from the record. |
| Folders of Safari, Mail, Messages and the Time Machine settings file are closed without Full Disk Access and exist in a fresh guest | UNVERIFIED. The baseline run records it; fewer than two closed places leaves the grant unproven. |
| Reading another app's menu bar fails without Override and works with it | UNVERIFIED. The script needs the change from refused to allowed, plus the tester's statement, because no public way to read the setting was found. |

## Result

What happened, first as observed, then as judged against the pass criteria.

### Raw outcome

The raw results of each step and of each attempt count the criteria ask for (for example "0 uses in 20 attempts"), as observed, before any judgment:

Empty until the run.

### Outcome

- **Result:** empty until the run
- **Fallback taken:** empty until the run
- **ADR amendment accepted (by the maintainers or, for an engineering matter, the CTO session) before the dependent work package starts:** empty until the run
- **Pre-approved by:** empty until the run
- **Cleanup done and verified:** empty until the run; then the answer, the exit status of `verify-clean.sh` and the table with one line per row, as [TEMPLATE.md](../TEMPLATE.md) asks under "Cleanup done and verified"

## Impact

What this result confirms or changes in the design, and where the records now say so.

- **What it means for the design:** empty until the run

### Facts re-labelled

UNVERIFIED facts that this spike resolves become VERIFIED with the date (AGENTS.md section 6):

| Fact | Document and section | Was | Now | Date |
|---|---|---|---|---|
| Whether a program with Full Disk Access can read, rename or delete `data/` | THREAT_MODEL, ACT-04, T-022 and SP-01 | UNVERIFIED | empty until the run | empty until the run |
| Whether local snapshots of `data/` are readable only by root | SECURITY_ARCHITECTURE 5.2; THREAT_MODEL T-024 | stated, no run recorded | empty until the run | empty until the run |

### Claims affected

The claims in SEC section 11 that depend on this spike, and what happens to each (a claim is written only after the spike passes, AGENTS.md section 6):

| Claim in SEC 11 | Effect of this result |
|---|---|
| "A program running as you, without administrator rights, cannot read, change or delete the vault's files." (SEC 11.1) | empty until the run |
| The same claim for 0.1, where the condition also covers the vault key file (SEC 11.3.1) | empty until the run |
| "An API key used through Kexat cannot be taken by the agent" (SEC 11.1, and its narrowed 0.1 row in SEC 11.3.1), which names `TM/SP-01` and `F3/S3` as a condition | empty until the run |
| "An SSH key used through Kexat cannot be taken by the agent" (SEC 11.1), which names `TM/SP-01` and `F3/S3` as a condition | empty until the run |
| "A TOTP seed saved in Kexat is never returned to an agent; an agent receives only the current code." (SEC 11.3.1, new in 0.1), which names `TM/SP-01` and `F3/S3` as a condition | empty until the run |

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

- **Regression case ID:** REG-ISO (TESTING_STRATEGY section 10), with manual script MS-17
- **Owner:** Install and isolation
