# QA/S-1: T2 virtual machine capability

## Purpose

The T2 test tier installs Kexat, loads its background services and logs an owner out and in, so each of its jobs needs a Mac that can be thrown away afterwards. T2 runs on GitHub-hosted runners for the jobs they can do; the other place is a guest: a macOS virtual machine that runs on the owner's Mac. This experiment asks whether such a local guest can do every step those tests need, so that T2 can rely on one.

- **Question it answers:** Can a disposable macOS virtual machine on the owner's Mac do everything the T2 test tier needs: create accounts, install, reboot, log out and in, keep privacy permissions, start each job from a clean image, and run beside a second guest?
- **Why it matters:** It gates M1 CI, every T2 suite and ADR 0036. T2 is the tier that tests the installer, launchd and socket admission in a virtual machine. If the row fails, the self-hosted design of TESTING_STRATEGY section 2 stands, as the row's Fallback cell says, and an item the local guest itself cannot do is raised to maintainers.
- **Qualified ID (the ID of record, with its slash):** QA/S-1
- **Aliases:** none
- **Row type:** Gate; P0 gate (plan 2.8: gates 0.1 before its work package)
- **Plan reference:** IMPLEMENTATION_PLAN section 2.4, row line 255 at the commit `e4e058b` of the plan used to prepare this run.

### Pass criteria

Copied exactly from the plan row, not widened or softened (AGENTS.md section 6; plan 2.1 "Outcome"):

> As TESTING_STRATEGY 13.3

TESTING_STRATEGY section 13.3, row QA/S-1, reads:

> A disposable macOS guest on Apple silicon can: create accounts and role accounts, install a package, load launch daemons, reboot and come back, show the login window and log out and in an owner, preload privacy permissions needed by tests, run under a clean-image restore per job, run two guests at once if the host allows, and expose or hide hardware features as ADR 0036 assumes. If hosted runners cannot do these, the local virtual machine of section 2 stands (the owner's Mac, PD-46)

## Method

What was done, in enough detail that a maintainer can repeat the run.

Every check prints `PASS`, `FAIL` or `INCONCLUSIVE` with its evidence. A missing tool, an error or an unanswered question is never a `PASS`. A `FAIL` is read against the raw output before it is recorded.

| Part of the criteria | Check | What decides it |
|---|---|---|
| Accounts and role accounts | `admin-setup.sh` | Each of the three role accounts answers `id` with the number asked for; `kxspikeu` exists and can log in (`after-login`), and its number is not checked |
| Install a package | `admin-setup.sh` | A new receipt appears and one of its files is on disk |
| Load launch daemons | `admin-setup.sh`, `after-reboot` | A start line of `_kxspike` for the current boot session, before and after the reboot |
| Reboot and come back | `after-reboot` | Boot session UUID and boot time both changed; the person saw it return with no help |
| Login window, log out and in | `after-login` | The person saw the login window; both users have a new console session in the same boot session, and only one is open |
| Preload privacy permissions | `control`, `base`, `restored` | Full Disk Access is denied before the grant and works after the restore |
| Clean-image restore per job | `plant`, `restored` | The planted marker is gone, the base marker is present, and the code is the one of this job ("What a restore `PASS` proves" below); done twice |
| Two guests at once | `pair` in both guests | Both sample over the same time with no gap above 5 s, and the person saw both react |
| Expose or hide hardware features | `hardware` | ADR 0036 assumes no Touch ID and no Secure Enclave: absent is `PASS`, present is `FAIL` |
| Hosted runners | none | See "What this run cannot decide" |

**What a restore `PASS` proves**

A restored guest remembers nothing of the job before, so what is fresh comes from outside it: from the report and from what the person copied.

- `plant` prints a code that belongs to one job number. Job 1 needs nothing. A later job needs the receipt that `restored` printed when the job before it passed both checks (the clean image and the privacy permission), so its marker was planted after that `PASS`.
- `restored` asks how many restore jobs the report already holds as `PASS`, and refuses the code unless it belongs to the next job. A code already used, given twice or from an earlier job is refused, and so is a code when nothing is answered.
- So the `PASS` lines of job 1 and job 2 show two separate restores: each marker was planted in this image after the `PASS` before it and is gone.
- **What it relies on:** the person reads the number from the report. With a wrong number a used code can print its line again, but the line still names the old job, so two lines with the same job number count as one job. The codes guard against mistakes, not against a person who deletes the marker or computes a code.

**What this run cannot decide**

- **Hosted runners.** Testing them needs a workflow file, which is a harness path outside this folder. Until that is done, the local virtual machine stands, as the criteria say.
- **A package of our own.** `pkgbuild` needs a package identifier, and the spike receipt identifier is fixed in plan 2.1 "Identity values" (PRD OQ-103). This run installs a package that its own maker signed and identified. An unsigned package with our own install scripts is a later run.
- **Permissions set by a script.** A person grants the permission once and the snapshot carries it. A configuration profile cannot do it without device management, and editing the permission database needs System Integrity Protection off, which no record allows. Accessibility and screen recording belong to QA/S-4. Whether a grant to an ad hoc signed program survives a rebuild is UNVERIFIED.
- **Jobs with no person.** Logging in, logging out and restoring are done by hand here. Automating them is not tested.
- **Other macOS versions.** The T2 matrix is macOS 15, 26 and 27. This run uses the newest guest the host can run; the row stays open until it is rerun on the named versions (OQ-130). No timing is measured (OQ-107).

### Code in this folder

- **Files:**
  - `run.sh`: every check of the ordinary guest user, one phase for each step a person does.
  - `admin-setup.sh`: the part that needs root: three role accounts, one ordinary account, one package, one LaunchDaemon.
  - `invalid.kexat.spike.qa-s-1.plist`, `qa-s-1-daemon.sh`: the LaunchDaemon, which writes one line per start.
  - `hw-probe.swift`: asks the guest for a Touch ID sensor and a Secure Enclave.
  - `test-scripts.sh`: checks parts of `run.sh` and `admin-setup.sh` with stub programs, as an ordinary user and with no guest: `./test-scripts.sh`.
  - `.gitignore`: keeps outputs and packages out of the repository.
- **How to build and run it:** nothing is built beforehand. In the guest, from this folder: `/bin/bash run.sh <phase>` in the order of the steps below; `run.sh hardware` compiles `hw-probe.swift` in the guest. To check that the probe compiles without running it, from this folder: `mkdir -p target && swiftc -typecheck -module-cache-path target/module-cache hw-probe.swift`, then delete `target/`.
- **Imported by product code:** no. Nothing in `crates/` or `app/` depends on, builds or imports this folder (plan 2.1 "Throwaway code"). Once this report is written, the code stays here unchanged as the archive of what was run (ADR 0047, amendment of 2026-12-14).

### Environment

- **Date of the run:** empty until the run
- **macOS version and build:** empty until the run; `run.sh` prints both
- **Hardware model:** empty until the run, for the Mac and for the guest; `run.sh` prints the model of the guest
- **Keyboard:** not applicable
- **Where it ran:** a disposable local macOS guest (PD-98), made with UTM `v5.0.9-2` (step 1). Output of `csrutil status`: empty until the run; `run.sh` prints it and refuses to start unless System Integrity Protection is enabled
- **Account and spike identity used:** on the host, the separate test account (Standard); in the guest, prefix `invalid.kexat.spike`, role accounts `_kxspike`, `_kxspike-parse`, `_kxspike-courier` with free numbers from 450 to 499 (the three numbers chosen: empty until the run), install root `/Library/Application Support/KexatSpike/` (PD-99). No socket path, keychain identifier or package receipt identifier is used. The ordinary guest account `kxspikeu` is a name of this run only. `run.sh` signs `hw-probe` ad hoc with the identifier `invalid.kexat.spike.qa-s-1.hw-probe`.
- **Guest created fresh and deleted after the run:** empty until the run
- **State of the Mac noted before the run:** empty until the run
- **Secrets used:** generated throwaway values only: two random login passwords that start with `throwaway-`, one for the guest's administrator account (command in step 1) and one for `kxspikeu` (`admin-setup.sh`), and one Secure Enclave key that exists only inside the probe if the guest allows it. The person types the passwords and keeps them on paper until the guests are deleted; they are not in this report or in the output folder
- **Tests passed before any real secret was used:** not applicable, no real secret is used
- **Toolchain versions:** UTM `v5.0.9-2` on the host; its SHA-256 and the output of `codesign` and `spctl` (step 1): empty until the run. Swift from the Command Line Tools in the guest (step 13): empty until the run. Rust, Xcode and Go toolchains: none; the Go installer of step 9 is only the package under test, and its file name and SHA-256 are empty until the run

### Steps

**Before step 1,** the owner writes the private note that [CLEANUP.md](../CLEANUP.md) section 2 describes. The checks after the run compare with it.

The exact commands, in order, with the working directory of each:

**What is needed**

- **People:** one person at the Mac for the whole run, who is also the guest's administrator. Agents type no administrator password.
- **Passwords:** never type a password of your own, or one used anywhere else, into the guest. Use only the two generated ones, write them on paper, and copy them into no file and not into this report.
- **Time:** about 2 to 3 hours, of which about 1 hour is hands-on. This is an estimate; the download is extra.
- **Host:** macOS 27 or later, because UTM offers snapshots of macOS guests only from macOS 27. 24 GB of memory is enough for two guests with 8 GB each.
- **Disk:** about 80 GB free (estimate, UNVERIFIED). The restore image alone is 25.7 GB.
- **Guest tools:** Command Line Tools, for step 13 only.
- **Guests:** at most two installed at any time (PD-98). Finish the cleanup of any other spike before the private note of this run is written: every row of [CLEANUP.md](../CLEANUP.md) section 3 that names its run, then section 5.

**Host: make the guest** (test account; about 60 minutes, mostly waiting)

1. Download `UTM.dmg` of release `v5.0.9-2`, the version that the facts below rely on, from the official release page https://github.com/utmapp/UTM/releases. Check it before UTM starts for the first time, and stop if a check fails:

   - Before opening the file, compare `shasum -a 256 ~/Downloads/UTM.dmg` with the SHA-256 that GitHub publishes for it. Read that value with the command below, or in the `digest` field for `UTM.dmg` at https://api.github.com/repos/utmapp/UTM/releases/tags/v5.0.9-2.

     ```sh
     gh api repos/utmapp/UTM/releases/tags/v5.0.9-2 --jq '.assets[] | select(.name == "UTM.dmg") | .digest'
     ```

   - Copy UTM to `~/Applications`, for the test account only. Both commands must succeed, and the second must say `accepted`:

     ```sh
     codesign --verify --deep --strict --verbose=2 ~/Applications/UTM.app
     spctl --assess --type execute --verbose=2 ~/Applications/UTM.app
     ```

   - Record the version, the SHA-256 and the output of both commands in this report, under "Toolchain versions".

   In UTM, choose Create, Virtualize, macOS, with no restore image chosen, so that UTM fetches the newest one the host supports. Give it 8192 MB of memory and a 64 GB disk, add no shared folder, and name it `qa-s-1`. Start it and install macOS. Generate the password of the guest's administrator account in the Terminal of the test account:

   ```sh
   echo "throwaway-$(openssl rand -hex 6)"
   ```

   Create one administrator account in the guest with exactly that password, not one of your own. Skip the Apple Account. When macOS runs, delete the downloaded `.ipsw` file from UTM's caches folder to get the space back.
2. In the guest's Terminal, fetch this folder at the commit under test. `<commit>` is the full hash:

   ```sh
   cd ~ && curl -L -o kexat.zip https://github.com/quiet-node/kexat/archive/<commit>.zip
   ditto -x -k kexat.zip . && cd kexat-<commit>/experiments/QA-S-1
   ```

Do every guest step as the first account, except where step 11 names another. A new Terminal window starts in the home folder, so after Terminal was quit, and after every start, restore or login of the guest, run `cd ~/kexat-<commit>/experiments/QA-S-1` first.

**Guest: permission and clean image** (about 30 minutes)

3. Open Safari once and quit it, so that its protected folder `~/Library/Safari` exists. Then run `/bin/bash run.sh control`. It must print `PASS`: Terminal has no Full Disk Access yet. `INCONCLUSIVE` with "No such file or directory" means that the folder is missing.
4. Administrator step, done by the owner in person: in System Settings, Privacy & Security, Full Disk Access, turn on Terminal. On macOS 27.3 or later choose the full grant ("Bypass System Protections", then "Turn On Full Disk Access"), not "Choose Folder". Then quit Terminal, open it again, return to the folder, and run `/bin/bash run.sh base`. It must say that the base image is ready.
5. Shut down the guest. On the host, take a snapshot of the stopped guest named `clean`: in UTM, or with `~/Applications/UTM.app/Contents/MacOS/utmctl snapshot create qa-s-1 --name clean`.
6. Start the guest and run `/bin/bash run.sh plant`. Write down the code, which starts with `p1-`. Shut down, restore the snapshot in UTM (or `~/Applications/UTM.app/Contents/MacOS/utmctl snapshot restore qa-s-1 --snapshot clean`), and start the guest.
7. `/bin/bash run.sh restored <code>`. When it asks how many restore jobs the report already holds as `PASS`, count them in this report and type the number: `0` for the first job. Expect two verdict lines that say `PASS`, one receipt that starts with `r1-`, and no permission prompt. Copy the verdict lines and the receipt into this report now: the next restore deletes them. Administrator step, done by the owner in person: every restore turns Remote Login off again, so turn it on in the guest as step 16 says, then bring the lines out from the test account on the host with `scp '<user>@<guest address>:invalid.kexat.spike.qa-s-1/restored-*.txt' .`. If the script says that the code is not one that `plant` printed, or that the code is for another job than the number you typed, look for a typing error first and run the command again. The receipt is printed only when both lines say `PASS`. If there is still no receipt, copy the lines that were printed and stop here: do not start the second job.
8. Do steps 6 and 7 once more, as the second job, with the administrator step of step 7 after the restore, with `/bin/bash run.sh plant <receipt of the first job>`. The code now starts with `p2-`, and the answer is `1`.

**Guest: accounts, package, daemon** (the owner in person; about 15 minutes)

9. Administrator step, done by the owner in person: download the current Go installer for Apple silicon (`.pkg`) from https://go.dev/dl/ and compare `shasum -a 256 <file>` with the value on that page. Then run `sudo /bin/bash admin-setup.sh <path of the .pkg> <SHA-256 from that page>` in the Terminal window, with no redirection. It shows a random password for `kxspikeu`, only on the screen: copy it to paper and type it when asked, never a password of your own. The script reads the package and its own daemon files with the rights of your account, copies them into files that only root may change, and checks and installs only the copy of the package; if the SHA-256 differs, it stops before it changes anything else. Expect a verdict line for each of the three role accounts, the ordinary account, the package and the daemon. Write the number (`uid=`) in the verdict line of each role account into this report, under "Account and spike identity used" (PD-99).

**Guest: reboot, logout, login** (about 15 minutes)

10. `/bin/bash run.sh before-reboot`, then Apple menu, Restart. Touch nothing in UTM. When the login window is back, log in as the first account and run `/bin/bash run.sh after-reboot`.
11. Apple menu, Log Out. Do not use fast user switching. At the login window, log in as `Kexat spike user` with the password from step 9, wait for the desktop, and log out again.
12. Log in as the first account and run `/bin/bash run.sh after-login`.

**Guest: hardware features** (about 20 minutes with the tools download)

13. Administrator step, done by the owner in person: `xcode-select --install`. The command returns at once: wait until the install window reports that it is done. Then run `swiftc --version | tee ~/invalid.kexat.spike.qa-s-1/swiftc-version.txt` and `/bin/bash run.sh hardware`. Step 16 brings the version out; record it in this report, under "Toolchain versions". A `FAIL` means that the guest has a feature that ADR 0036 assumes is absent: raise it to maintainers. A `PASS` means only that the interfaces the probe calls report no Touch ID and no Secure Enclave access; it does not prove that no access exists. Also record whether UTM's settings for the guest offer a switch for either feature.

**Host: two guests at once** (about 15 minutes; last, because it changes both guests)

14. Shut down the guest. In UTM settings, Network, turn on "Regenerate MAC addresses on clone". Clone `qa-s-1` as `qa-s-1-b`. Start both. If the host refuses the second one, record its exact message: the criterion says "if the host allows".
15. In both guests, run `/bin/bash run.sh pair` within a minute of each other and click in both windows while they sample. Answer in both. In the report, compare the two sampling windows: they must overlap. Record both machine lines too; UTM copies the machine identifier into a clone, and Apple says that two running machines should not share one.

**Bring the output out, then clean up** (about 10 minutes for the output and the deletion; the other rows are not estimated)

16. Administrator step, done by the owner in person: in the guest `qa-s-1`, turn on Remote Login in System Settings, General, Sharing. Then, from the test account on the host: `scp -r '<user>@<guest address>:invalid.kexat.spike.qa-s-1' '<user>@<guest address>:/Library/Application Support/KexatSpike/qa-s-1-admin.txt' .`. Copy the `pair` output of `qa-s-1-b` the same way, with the same administrator step in that guest. Read the files before any part goes into this report. Copy the three numbers of the `role account` lines of `qa-s-1-admin.txt` into "Account and spike identity used" (PD-99).
17. Clean up: rows 1 to 4 of [CLEANUP.md](../CLEANUP.md) section 3 first, then delete both guests (row 5), then the other rows that name a guest run, and last its section 5. Deleting the guests removes only what the run made inside them. For row 5, delete both guests in UTM, with their data. Check that UTM lists neither and that `~/Library/Containers/com.utmapp.UTM/Data/Documents` in the test account holds no `qa-s-1` file. Turn the MAC address setting back to its earlier value. The paper with the two passwords is destroyed in row 17.

**Facts this method relies on**

- UTM manages snapshots of macOS guests only on macOS 27 or later, and the guest must be stopped for every operation except delete: VERIFIED (UTM scripting documentation and source of v5.0.9-2, 2026-12-22).
- A UTM clone gets a new name and UUID, and new MAC addresses only with the setting of step 14; the machine identifier is copied: VERIFIED (UTM source v5.0.9-2, `Platform/UTMData.swift`, 2026-12-22).
- Two machines that run at once should not share a machine identifier: VERIFIED (Apple documentation, `VZMacMachineIdentifier`, 2026-12-22). What a guest shows when they do is UNVERIFIED.
- The privacy permission payload cannot be installed by hand and needs user-approved device management: VERIFIED (Apple `device-management` repository, `com.apple.TCC.configuration-profile-policy`, 2026-12-22). `tccutil` can only reset: VERIFIED (`man tccutil`, macOS 27.0.1, 2026-12-22).
- Apps can no longer access the local TCC database directly, so `TCC.db` cannot show whether Full Disk Access is on: VERIFIED (macOS 27 release notes, TCC, Deprecations, 90775556, 2026-12-22).
- `~/Library/Safari` exists after Safari has been opened once, and is closed to Terminal without Full Disk Access and open with it: UNVERIFIED. The guest user owns the folder, so "Operation not permitted" is read as the answer of the privacy system. Step 3 is the control: `base` refuses to run unless the read was denied there.
- From macOS 27.3, Full Disk Access can be limited to chosen folders: VERIFIED (support.apple.com/en-us/149699, 2026-12-22). One folder cannot tell a limited grant from a full one, so step 4 names the full grant.
- Release `v5.0.9-2` of UTM is a full release, not a prerelease, and GitHub publishes a SHA-256 for its `UTM.dmg`: VERIFIED (GitHub releases API, 2026-12-22). That `codesign` and `spctl` accept the app is UNVERIFIED until step 1.
- Role accounts need a leading underscore and a number from 450 to 499: VERIFIED (`sysadminctl` usage text, macOS 27.0.1, 2026-12-22).
- `pkgbuild` fails without an identifier, except for a single component from which it infers one: VERIFIED (`man pkgbuild`, macOS 27.0.1, 2026-12-22).
- `kern.bootsessionuuid` exists: VERIFIED (`sysctl`, macOS 27.0.1, 2026-12-22). That it changes on every boot and only then is UNVERIFIED, so the boot time is compared too.
- The newest restore image listed for virtual Macs is macOS 27.3.1 (26C91), 25.7 GB: VERIFIED (ipsw.me, a third-party index, 2026-12-22). It lists no signed image among the macOS 26 versions checked, so whether the macOS 26 and 15 reruns can still be installed is UNVERIFIED.
- The output can leave the guest through Remote Login and `scp`, in steps 7 and 16: UNVERIFIED.
- The location of UTM's files in step 17 is UNVERIFIED; UTM's "Show in Finder" on the guest shows the real one before deletion.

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
| Whether a macOS guest has Touch ID | ADR 0036, amendments ("Touch ID inside a virtual machine") | UNVERIFIED | empty until the run | empty until the run |
| Each fact marked UNVERIFIED in "Facts this method relies on" that the run settles | This report, Steps | UNVERIFIED | empty until the run | empty until the run |

### Claims affected

The claims in SEC section 11 that depend on this spike, and what happens to each (a claim is written only after the spike passes, AGENTS.md section 6):

| Claim in SEC 11 | Effect of this result |
|---|---|
| none: no claim in SEC section 11 names QA/S-1 | not applicable |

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

- **Regression case ID:** none: TESTING_STRATEGY section 10 names no case for QA/S-1. If the row passes, a case has to be added there (plan 2.1 "Record per run")
- **Owner:** none until that case exists
