# Cleanup after a spike

This guide removes what a spike leaves behind and checks that it is gone. It exists because spikes can run on the project's only Mac, which is also the owner's daily machine (PD-46, RISK_REGISTER R-54): a key, permission or program that stays there is a security risk. It covers a run on the host, a run in a guest and a run on GitHub's machines. The rules of [README.md](README.md) and [AGENTS.md](../AGENTS.md) sections 3, 6 and 9 apply in full.

**How to use it.** Fetch the scripts and write the private note, both as section 2 says, before the run. After the run, save each failing input as the start of section 4 says, then go through the table of section 3 from top to bottom, with row 21 last of all, in section 5. For each row that names the place of the run, carry out the step with the same number in section 4: first **Remove**, then **Check**. End with section 5. The order matters: accounts are signed out before the guest is deleted, and keys are deleted while the app that made them still exists.

**Words.** The *host* is the separate test account on the owner's Mac, a Standard account in which no spike uses `sudo`. A *guest* is a disposable macOS guest that is run from that account, or from such an account on another suitable Mac (PD-98, PD-167). On such a Mac "host" means that account, and the person the Mac belongs to does what this guide gives to the owner. A *C run* is a run on GitHub-hosted runners (PD-131, PD-167).

## 1. Rules

1. **The owner does the cleanup in the test account,** in a Terminal window in which no agent program runs. No agent runs a cleanup command. The rows for GitHub and for the report (20 and 21) are the exception: the author of the report does them, except the check of row 21, which needs the private note.
2. **An administrator step is done by the owner in person** (PD-98), in the System Settings or Finder window that asks for it, never with `sudo`. The steps say where one can be needed.
3. **List, read, then remove.** Remove only what the listing showed and the spike made. Remove by exact path or exact name, never with a wildcard, and never by sending a listing into a removal command.
4. **An empty result counts only when the listing itself worked, in the right account.** Check first with `id -un` that this is the test account: in another account the listings show nothing and look clean. Where a command says that it may not read a folder, open that folder in Finder and look.
5. **Never touch a production vault** (AGENTS.md section 6). Leave product files, labels and accounts alone if a listing shows them.
6. **No command that resets more than the spike:** no `tccutil reset` without a spike bundle identifier, no `sfltool resetbtm`, no `spctl --reset-default`, nothing that turns Gatekeeper off, no `bioutil -p` or `bioutil -d`, and no `launchctl bootout` of a whole domain.
7. **No secret on the screen or in a text.** Never use `security` with `-g` or `-w`, which print secret values.
8. **Stop and raise it to maintainers** (AGENTS.md section 9) when a listing shows something that nobody can explain, when a removal fails, or when a check still finds something. The next spike does not start until it is settled. No backup exists to go back to (PD-98).

## 2. The scripts and the private note

**The scripts** of the owner are fetched into a new folder and compared with the SHA-256 values below before one of them is run: once before the run, and once more after it, before anything else of this guide, because the run can have changed the first copies. No clone and no git is needed. Copy the command from this page on `main` at github.com, opened in the browser: not from a chat message, a ticket, a comment or a file in the test account. Paste it into a Terminal window of the test account:

```sh
commit='853deafb3582f0165e7d6c0510898a0a498a729e'
folder="$(mktemp -d "$HOME/kexat-scripts.XXXXXX")" && cd "$folder" &&
curl --proto '=https' -fsS --remote-name-all "https://raw.githubusercontent.com/quiet-node/kexat/$commit/experiments/{host.sh,verify-clean.sh,check-report.sh}" &&
shasum -a 256 -c << 'EOF'
d006aebde4f494211de65d546e3cf1fc6d65c97c2dd100358a89464ef7e4aa04  host.sh
731b8469a86d3be9cb0f32691225c7de9ee9be06d93c178b385a759144aeee00  verify-clean.sh
de1072cf1d036e2398fe5865823e1161af678087236c784e18fbd731ac5f4c05  check-report.sh
EOF
echo "exit status $?"
```

Only exit status 0 is accepted. With any other result, run none of the three scripts, stop and raise it (rule 8). The Terminal window is now in the new folder, and the commands of this guide that start with `/bin/sh ./` are run there.

The page and `git fetch origin main` rest on the same two things: GitHub over HTTPS, and `main`, which changes only through a reviewed pull request. The comparisons catch a script that a run changed or left behind by accident. They do not hold against a program that sets out to deceive the owner inside the test account, because it could also change the browser, the shell or the commands used here. Outside that account only the checksum, the characters of the names, the kinds of entries and the right to run a file are looked at again, by the command of step 4.21. Nothing there repeats the check of the places and the text, the search for names or the end check.

**The private note.** The report is public, so it holds no account name, home path, computer name, address or device name. Those go in a private note: a text and the files `~/private-names.txt`, `~/state-before.txt` and `~/state-after.txt`, and for a guest run also `~/settings-before.txt` and each `~/state-after` and `~/answers` file that `host.sh` writes, which the owner keeps outside the repository and deletes in section 5. In the report, write `<test account>`, `~` or `<guest>` in their place.

**Before a guest run,** start this once. It saves the items of the list below that it can read with a command, installs UTM for the test account alone, prints a throwaway password for the guest and names what is left to write down by hand:

```sh
/bin/sh ./host.sh before
```

It stops if one of these is there already, and names it: `private-names.txt`, `state-before.txt`, `settings-before.txt`, `state-after.txt`, `answers.txt`, `UTM.dmg` or `kexat-results` in the home folder, `~/Applications/UTM.app` or `/Applications/UTM.app`. What to do then depends on where the file comes from:

- **From a start of `host.sh before` that did not reach its end:** if a disk image of UTM is still open, close it. `hdiutil info` shows its place under `/Volumes`, and `hdiutil detach "<place>"` closes it. Then delete by hand each of these that is there: `~/private-names.txt`, `~/state-before.txt`, `~/settings-before.txt`, `~/UTM.dmg` and `~/Applications/UTM.app`. An empty `~/Applications` may stay.
- **From an earlier run:** finish its cleanup first, item 8 of section 5 included. Step 4.16 leaves UTM there, so delete `~/Applications/UTM.app` by hand as well.
- **From the run that is going on:** delete nothing, and do not start `host.sh before` again. The checks after the run compare with these files.
- **`/Applications/UTM.app`,** which no script of this folder makes: stop and raise it (rule 8).

**If `host.sh` stops,** do what its text says. If the text names nothing to do, start it again. If the next start stops with the same text, do not try a third time: stop and raise it (rule 8).

**Before the run,** write down the state that a later check compares with. For a host run, all of it is done by hand:

- the entries of every list in System Settings, Privacy & Security, and of Login Items & Extensions;
- the settings of row 13;
- the items that Keychain Access lists in the login keychain;
- every private name, one on each line of `~/private-names.txt` and with no empty line: what `id -un`, `id -F`, `hostname`, `scutil --get ComputerName` and `scutil --get LocalHostName` print, the names of the other accounts of the Mac, and the names of its devices (phone, watch, keyboard, drives). Write them in plain ASCII, and a name with an accent as it is spelled without it. Of a name with several words or an accent, add the longest plain part on its own line too, because raw output can write the rest as codes;
- the files, installer receipts and trust settings of the Mac, saved by this command:

  ```sh
  { find ~ /Applications /Library /Users/Shared -maxdepth 3 -print; pkgutil --pkgs; security dump-trust-settings; security dump-trust-settings -d; security dump-trust-settings -s; } 2>&1 | sort > ~/state-before.txt
  ```

**The comparison,** which several checks ask for, is the same command written to `~/state-after.txt`, then `diff ~/state-before.txt ~/state-after.txt`. A line that starts with `>` is new since the run began. Each new line is either made by macOS or by a program that was there before, or it belongs to the run and is removed in its row. A message that a folder may not be read is in both files; open such a folder in Finder and look (rule 4). After a guest run, this makes the comparison, runs commands that section 4 checks with, and writes an answer sheet with one line for each row of section 3. These checks of section 4 it does not run, so type them yourself: `ls -A` for an external drive (step 4.3), `ls` for each path of the private note (steps 4.5, 4.7 and 4.10), `git status` in each clone (step 4.14), those for GitHub (step 4.20) and those for the report (step 4.21):

```sh
/bin/sh ./host.sh after
```

Start it once before the removals, to see what is there, and once after them. It removes nothing. It names each path that this comparison shows as new, down to three levels below the home folder, `/Applications`, `/Library` and `/Users/Shared`. It also names, at any depth in the home folder, what has `kexat` in its name, but not what lies inside it, and what lies directly in the folder of the scripts in use. From both it leaves out these exact paths: that folder, its three scripts, the files of the private note, its own files, UTM, the `Contents` folder in it and the folder that holds it. A folder that either of the two could not read is listed as `READ`, or as `FAILED` if the script does not know the message: open it in Finder and look (rule 4). A clone of this repository that lies deeper under another name is not named, so look for it by hand; step 4.14 says when a clone may stay. A line break in the name of a file shows as `?`. The processes are listed for you to read (step 4.9). What it marks "by eye" or `READ` is checked by hand as the row says, and the answers stay the owner's.

**During the run,** write down each thing as it is made: every key and the app that made it, every copied key blob, captured ciphertext, app copy, command-line program, library, disk image, guest copy, snapshot and safety copy of a keychain file with its full path, every online account, cloud folder, drive, guest and shared folder that was used, and every setting that was changed. Before a guest is deleted or set back to an earlier state, in the middle of a run too, save each failing input first, as the start of section 4 says. Add to `~/private-names.txt` the account name and computer name of every guest, and every email address, user name, network address and device name that the run used.

## 3. What a spike can leave, who removes it and who checks it

**H** is a host run, **G** a guest run, **C** a C run. A guest run leaves things on the host too, so most rows apply to it. A host run that also uses a guest (F1/SP-6 can) counts as both. The plan rows named are examples: the row applies to every run of its kind, also when the plan row is not named.

| # | Place | Run | Plan rows, for example | Who removes | Who checks, and how |
|---|---|---|---|---|---|
| 1 | Online accounts: logins, listed devices, stored items, keys, chat history; lines on remote SSH hosts | H, G | F1/SP-2, F2/S-4, F3/S11, F4/S1, F4/S2, F4/S4, SA/S-13 | Owner, in the run's place and at the service | Owner, in the device and session lists of the service |
| 2 | Cloud copies, with versions and deleted items | H, G | F5/SP-4, SA/S-14, SA/S-22 | Owner, at the service | Owner, on the service's website |
| 3 | External drive, with its trash | H, G | F5/SP-4, F5/SP-7, F5/SP-9, SA/S-22 | Owner | Owner, by listing the drive |
| 4 | Folder shared with a guest; the clipboard | H, G | any row that uses them | Owner | Owner, by looking at both |
| 5 | The guest, with its clones, snapshots, saved states and disk images | G | every guest row | Owner, in the guest tool | Owner, in the guest tool and with a search |
| 6 | Secure Enclave keys and keychain items; a damaged keychain | H, G | every host row; F1/SP-8 for the damage | Owner, with the spike app that made them | Owner: the same app finds no key |
| 7 | Copied key blobs, captured ciphertext | H | F1/SP-1, F1/SP-6, F1/SP-14 | Owner | Owner, at each path of the private note |
| 8 | Privacy permissions | H, G | every host row; the guest tool | Owner | Owner, against the private note |
| 9 | Running processes, launchd jobs, login items | H, G | every host row; the guest tool | Owner | Owner, with `verify-clean.sh` and by eye |
| 10 | Every copy of a spike app or command-line program | H, G | every host row; a guest row whose program is built on the host | Owner | Owner, with a search |
| 11 | Test software of plan 2.2 item 5, with its data | H, G | no host row of the plan names it; in a guest run only by mistake | Owner | Owner, against the private note |
| 12 | Test certificates, signing identities, trust settings | H, G | F1/SP-1; in any other run only by mistake | Owner | Owner, with `security` and Keychain Access |
| 13 | Settings: fingerprints, Touch ID, Watch unlock, sleep, keyboard, Remote Login, debugging | H, G | F1/SP-2, F1/SP-4, F1/SP-10 | Owner | Owner, against the private note |
| 14 | Other files in the home of the test account, and its Trash | H, G | every row | Owner | Owner, with a search and by eye |
| 15 | Files of the test account outside its home | H, G | every row | Owner | Owner, with a search |
| 16 | Tools: guest tool and its restore images, Rust, Go, Xcode | H, G | every row | No record says who or when | Owner: the report names what stays |
| 17 | Paper or photo with a guest password or a recovery key | H, G | F3/S3, QA/S-1 | Owner | Owner |
| 18 | System records: crash reports, system log, network records | H, G | every row | Owner for crash reports of the account; the rest ages out | Owner for these crash reports; no check for the rest |
| 19 | Content of deleted files: disk blocks, swap, local snapshots, a backup of the Mac | H, G | every row | Nobody | No check is possible |
| 20 | GitHub: run logs, artifacts, caches, test packages, attestations | C, G | F2/S-1, SA/S-26, TM/SP-23 | Author of the report | Author of the report, on the run and release pages |
| 21 | The public report, its raw output and pull request | H, G, C | every row | Author of the report, before publishing | Owner, with a search for the private names; then the reviewers of the pull request |

**What is not in the table.** Everything else that a run makes inside a guest goes with row 5: role accounts, daemons, the install root, packet-filter rules, installer receipts, the root-owned background job of the backup copier (SA/S-14), the core-owned backup directory and its copier (SA/S-22), and any memory dump. None of these may exist on the host; section 5 looks there for the accounts, daemons, receipts and install root. Rows that are blocked under PRD OQ-106 (for example F4/S5, SA/S-11 and F2/S-2) do not run, so they leave nothing; this table is checked against such a row when a ruling lets it run. F5/SP-11 leaves only a review record.

**Why the table is complete.** Without `sudo`, a Standard account can write only to its home, to places that every user can write to, to what macOS keeps for that account, and to places outside the Mac. The rows follow those places, not the spikes, so an effect that nobody planned still belongs to a row.

## 4. Steps

**Save each failing input before the first removal.** That is an input that ended in a crash, a trap, a hang, a cap violation, or growth of memory or open files. Copy it from wherever it lies, such as the guest, the host, a drive or a cloud folder, with the corpus of its job, the crash text and the seed, but never a memory dump or a core file (PD-133). Each failing input goes into a new folder of its own in the home of the test account, which nobody else can read: `mkdir -m 700 ~/failing-input` if there is none yet, then `mkdir -m 700 ~/failing-input/<date>-<number>` with the next free number of that day. No name in it holds `kexat`, because step 4.14 and `host.sh after` search for that. Then raise it (rule 8) without showing it in public, and go on with the cleanup. The folder is as private as the note of section 2, but it is not one of its files, and no step here deletes it: the owner does, once the defect counts as fixed. Until then the input is not published. The one exception is the pull request that fixes the defect, and only from the moment on which ADR 0054 allows that pull request to be opened (amendment on failing fuzz inputs). On a Mac that is not the owner's, copy nothing: leave the guest as it is, stop and raise it (rule 8). For a run on GitHub, step 4.20 names the place.

The options of `launchctl`, `tccutil`, `bioutil`, `DevToolsSecurity`, `ps` and of the password and trust commands of `security` were read in the manual pages of macOS 27.0.1 (build 26A434) on 2026-12-13. The other commands, and how System Settings, the guest tool and the online services behave, are UNVERIFIED on a Mac until a spike report states them. If a command does not work as written, stop at that row (rule 8).

### 4.1 Online accounts

- **Remove.** Before the guest is deleted, sign out of every online account in it; on a host run, sign out in the test account. That includes a GitHub login and iCloud. Then, at each service, delete the test items, keys and conversations of the run, end its sessions, and remove the guest or the Mac's test account from the list of devices, also when the sign-out worked. Only the website of row 2 is signed out later, right after that row. The report needs no GitHub login in the test account (step 4.21). On each remote SSH host, remove the key line that the run added.
- **Check.** The service lists no device, session or key of the run. What the service keeps internally cannot be checked.

### 4.2 Cloud copies

- **Remove.** Delete the spike folders on the website of the service, then delete them from its deleted items. Deleting the guest does not remove them.
- **Check.** The website shows neither the folders nor a deleted or older version of them. Then sign out of it.

### 4.3 External drive

- **Remove.** Attach the drive to the host, delete each spike folder or test backup on it, and empty the Trash while the drive is attached. Deleting the guest does not remove them.
- **Check.** `ls -A` of the drive shows no spike folder, and the Trash is empty. A virtual test drive is a disk image and goes with row 5.

### 4.4 Shared folder and clipboard

- **Remove.** First copy the results that the report needs from the guest to the host, never a memory dump (PD-133). Then remove the shared folder from the settings of the guest, then delete the folder on the host. Empty the clipboard with `pbcopy < /dev/null`.
- **Check.** The folder is gone, and `pbpaste` prints nothing.

### 4.5 The guest

- **Remove.** Do rows 1 to 4 first. Never delete a guest, a clone or a snapshot that holds a failing input which is not saved yet (start of section 4). A guest that holds a memory dump is deleted once the report is written. Delete the guest in the guest tool together with its data, then every clone, snapshot, saved state and copied disk image (QA/S-5 makes one), and empty the Trash.
- **Check.** The guest tool lists no guest. No path of a guest, copy, snapshot or disk image in the private note exists any more. Two searches show no guest and no disk image of the run, whatever its size: `find ~ /Users/Shared -size +1G -print`, and

  ```sh
  find ~ /Users/Shared \( -iname '*.utm' -o -iname '*.dmg' -o -iname '*.img' -o -iname '*.iso' -o -iname '*.raw' -o -iname '*.qcow2' -o -iname '*.vmdk' -o -iname '*.asif' -o -iname '*.sparseimage' -o -iname '*.sparsebundle' \) -print
  ```

  A restore image belongs to row 16.

### 4.6 Keys and keychain items

- **Remove.** Delete the keys with the delete function of the spike app that made them, before any app copy is removed, since another build may not be able to see them. If several builds made keys, use each of them. Then list and delete what the spike wrote to the login keychain, with `KEYCHAIN_ID` set to the keychain identifier of plan 2.1 "Identity values": `security find-generic-password -s "${KEYCHAIN_ID:?}"`, then `security delete-generic-password -s "${KEYCHAIN_ID:?}"`, and the same with `find-internet-password` and `delete-internet-password`, until nothing is found. Delete any login of the run that Keychain Access or Passwords saved on the host; a guest run can leave one too.
- **Check.** `ls -A ~/Library/Keychains` shows no file of the run, compared with the private note, the lookup function of the same app finds no key, and both `find` commands exit with status 44 (item not found, observed on 2026-12-13). If the app is already gone, this check cannot be made, and the answer for this row is no. If no spike app ran on the host, as in most guest runs, the lookup does not apply.
- **Limits.** `security` finding nothing is no proof: whether it sees every kind of keychain item is UNVERIFIED, and no tool is known that lists every Secure Enclave key. Whether a deleted key or a copied key blob can still be used is open (PRD OQ-104).
- **F1/SP-8.** This row damages the keychain of the test account on purpose. Put the keychain files back from the safety copies that the run made, then delete the copies. The keychain cannot be shown to be sound afterwards, so the answer for this row is no, and rule 8 applies.

### 4.7 Key blobs and captured ciphertext

- **Remove.** Delete each file at the path in the private note: `rm -- "<path>"`.
- **Check.** `ls -- "<path>"` finds none of them. A copy at a path that nobody wrote down is not found by this check.

### 4.8 Privacy permissions

- **Remove.** Do this while the apps still exist. For each spike bundle identifier: `tccutil reset All <bundle identifier>`. Then open every list in System Settings, Privacy & Security, and take away what the run added for Terminal, the guest tool or any other program. Some permissions hold for the whole Mac and ask for an administrator (rule 2).
- **Check.** Every list equals the private note.

### 4.9 Processes, launchd jobs and login items

- **Remove.** Quit the spike apps and the guest tool. For a job of the test account that the run added: `launchctl bootout "gui/$(id -u)/<label>"`, then delete its file in `~/Library/LaunchAgents`. For a spike label that `launchctl print-disabled "gui/$(id -u)"` lists as disabled: `launchctl enable "gui/$(id -u)/<label>"`. Then list what still runs with `ps -axwwo pid,user,command`, read the path, and end each process of the run with `kill <pid>`, never by name. Take added entries out of System Settings, General, Login Items & Extensions.
- **Check.** `verify-clean.sh` (section 5) finds no process and no job, the `ps` listing, read again, shows no process of the run (the script finds only what carries the spike prefix), and Login Items & Extensions equals the private note.

### 4.10 Spike apps and programs

- **Remove.** Do rows 6 to 9 first. Delete every copy: the genuine build, updated and older ones, the second app, unsigned ones, command-line programs, libraries (`.dylib`), and the copies in the build folder of Xcode (`~/Library/Developer/Xcode/DerivedData`). An app is a folder: `rm -R -- "<path>"`.
- **Check.** `find ~ /Applications /Users/Shared -name '*.app' -prune -print` shows no spike app, and no command-line program or library is left at a path of the private note.

### 4.11 Test software

- **Remove.** When the result of the spike is recorded, remove all test software that was installed for it, together with its data (PD-133): agent programs, Chrome, Bitwarden, cloud clients. Sign out first (row 1). Then remove the app, its entries in Keychain Access, and every part of it that the comparison (section 2) shows: folders in `~/Library`, hidden folders in the home, and background programs in the `LaunchAgents`, `LaunchDaemons` and `PrivilegedHelperTools` folders. An entry that a spike made in a program that was there before (for example an MCP server entry) is removed with that program's own command. A part in `/Applications` or `/Library` can need an administrator (rule 2). After a guest run there is nothing to remove unless something was installed on the host by mistake.
- **Check.** The comparison shows no app, folder, background program or receipt of test software, and Keychain Access lists no item that the private note does not name.

### 4.12 Certificates, identities and trust

- **Remove.** None may stay on the host. Delete a certificate that the plan row used, with its key, in Keychain Access. If the check finds one that the plan row does not name, write it down and raise it (rule 8) before it is deleted: spikes are ad hoc signed, and the test certificate authority is never in system trust on a production Mac (plan 2.2 item 5).
- **Check.** `security find-identity -p codesigning` lists no identity, the comparison shows no new trust setting of the account, the administrator (`-d`) or the system (`-s`), and Keychain Access shows no test certificate in the login and System keychains. On a clean Mac the first two print an error that says "No Trust Settings were found", which is the good result here. Read the listing of `security dump-trust-settings -d` itself as well: a test certificate from an earlier run is in both files of the comparison.

### 4.13 Settings

- **Remove.** Set each one back by hand to the value in the private note: fingerprints, the Touch ID switches and Apple Watch unlock (Touch ID & Password), sleep, the paired keyboard (Bluetooth), Remote Login (Sharing) and debugging without a password. Some ask for an administrator (rule 2).
- **Check.** Read each value again and compare: `bioutil -c` and `bioutil -r` for fingerprints and Touch ID, `pmset -g` and `pmset -g custom` for sleep, `DevToolsSecurity -status` for debugging, and System Settings for the rest.

### 4.14 Other files in the home

- **Remove.** Leave the folder `~/failing-input` where it is. Delete the build output, results and screenshots of the run once the report holds what it needs, its downloads (with any disk image still open), the settings and data folders of the spike apps in `~/Library`, the lines of the guest and test servers in the list of known SSH hosts (`ssh-keygen -R <address>`, then delete the copy `known_hosts.old` that it leaves beside the list), and the commands of the run in the shell history. Clear and close the Terminal windows that showed a guest password. Then empty the Trash. Delete each older folder `~/kexat-scripts.*` by its exact name: only the one that was fetched after the run is still used. A clone of this repository can stay if `git status --short --ignored` prints nothing in it but the report of the run.
- **Check.** A clone of this repository may stay only if `git status --short --ignored`, run in it now, prints nothing but the report of the run. Apart from such a clone and the folder `~/failing-input`, the comparison, run again now, leaves no line that belongs to the run, `find ~ -iname '*kexat*' -print` shows nothing but the folder of the scripts in use and crash reports (row 18), and Desktop, Documents and Downloads hold nothing of the run. The Trash holds nothing of the run, a clone included. A clone that may stay does not by itself make the answer for row 14 **no**, although the answer sheet says that Desktop, Documents and Downloads hold nothing of the run.

### 4.15 Files outside the home

- **Remove.** Delete what the run left in `/Users/Shared` and in the temporary folders. A `test-scripts.sh` that was stopped early leaves its folder in the temporary folder of the account that ran it, so look there too.
- **Check.** `find /Applications /Library /Users/Shared /private/tmp /private/var -user "$(id -un)" -print` shows nothing of the run. This covers the temporary, cache and data folders that macOS keeps for the account under `/private/var/folders`. macOS and other programs keep files there as well, so read the list. A folder of another user that `find` may not read can stay unread.

### 4.16 Tools

- **Remove.** Nothing. No record says when the tools of plan 2.2 item 6 are removed.
- **Check.** The report names each tool that stays on the Mac, with its version, and any restore image.

### 4.17 Paper and photos

- **Remove.** Destroy each paper and delete each photo that shows a guest password or a recovery key, also from the deleted photos.
- **Check.** The owner confirms it in the report.

### 4.18 System records

- **Remove.** Delete the reports about spike apps, the guest tool and test software in `~/Library/Logs/DiagnosticReports`. The system log, the system's own crash reports and the network records of guests stay and age out.
- **Check.** That folder holds no such report. The rest is not checked: a spike never logs a secret (AGENTS.md section 3 rule 4).

### 4.19 Content of deleted files

- **Remove.** Not possible. Deleted files can stay readable in free disk blocks, swap, local snapshots and a backup of the Mac.
- **Check.** Not possible. This is why the order of secrets in PD-46 (b) matters: generated throwaway values first. If the run used a real secret, the report says that its removal from the Mac could not be checked.

### 4.20 GitHub

- **Remove.** Everything that a run shows is public while the run exists, and "Run logs" in the table stands for all of it. Work outside the test account, in this order, soon after the run ends, because an artifact goes by itself when its retention ends. First read. For each run of the spike, and for every attempt of it, a failed or cancelled one too, read the log, the annotations and the job summary (`gh run view <id> --attempt <n> --log`, and the page of the attempt), and note what "Recording" in the ADR 0042 amendment of 2026-12-28 asks for. Then read the artifacts, and any test package or draft release, and list the caches (`gh cache list --limit 1000`). A spike run may make no cache (condition 7), so find out from the workflow and the log what each cache of the run held, and raise it (rule 8); if that cannot be found out, treat the cache as one that held a secret. If one of these holds a secret or anything else that condition 8 of that amendment keeps out, delete it and the whole run with its artifacts and caches at once, and raise it (rule 8). Only a failing input, with the corpus of its job, the crash text and the seed, is saved privately first (PD-131), outside every repository and in a folder that only the person who reads the run can open. Only then delete the other artifacts, once no later job of the chain needs them (the run page), the other caches of the run (`gh cache delete <id>`), and any test package or draft release. A run that holds nothing of the kind stays, because the report links to it. The report still lists a deleted run.
- **Check.** Every attempt of each run that stays was read and holds nothing of the kind, the artifacts were read before they were deleted, the content of each cache was found out before its deletion or, where nobody could find it out, the whole run was deleted, and the page of a deleted run no longer opens. The page of each attempt lists no artifact, `gh cache list --limit 1000` shows no cache of the run, and the release page shows no test package and no draft release. A public attestation cannot be removed; the report names it.

### 4.21 The report

- **Remove.** Three things are taken out: every secret, every name that section 2 keeps private, and what condition 8 of the ADR 0042 amendment of 2026-12-28 keeps out, such as a failing fuzz input, the corpus of its job, the seed and the crash text. Take them out of everything that the pull request publishes: each file of the spike's folder and its file name (code, tests and data), the report, the raw output, the branch name, the message of every commit, and the title and text of the pull request. The script below does not look for such an input, so a person does. What was public once cannot be taken back. Describe a picture or any other file that is not plain text in words; the file itself is not published. A report holds no encoded copy (hex, base64 or another code) of an environment, a home path or a user record.
- **Check.** This is the last check, made on the final text. Put everything that the pull request takes from the test account into the folder `~/Public/report`: the files of the spike's own folder at their path in the repository, which the script limits to `README.md` and plain text and code files that cannot be run (`chmod a-x <file>`), and `pull-request.txt` with the branch name, the message of every commit without its `Signed-off-by` line, which the reading before the push checks, and the title and text of the pull request. `~/private-names.txt` holds every name of section 2. The run can have changed the check script, so use the scripts that were fetched and compared after the run, as section 2 says; only exit status 0 is accepted there. If they were not, do that first.

  Then run this in the folder of the scripts, with the name of the spike's folder, such as `F1-SP-1`, for `<spike>`:

  ```sh
  /bin/sh ./check-report.sh <spike> ~/Public/report ~/private-names.txt
  ```

  | Exit status | Meaning | Accepted |
  |---|---|---|
  | 0 | Allowed files only, and no private name in plain text | Yes, if a checksum was printed |
  | 1 | A fault: a file, path or names file that is not allowed or cannot be read in full | No: correct it. A `.DS_Store` file, which Finder adds, is deleted |
  | 2 | The command was typed wrong | No |
  | 3 | A private name was found | Only if each line shown is an ordinary word and not the name |
  | 4 | No names file was given, so no name was searched | No |

  Then read the files, because the script finds no secret and nothing else that condition 8 keeps out, and decodes nothing: for each encoded block, check in the run where it came from, and take it out if that is not certain. Note the checksum that the script printed.
- **Publish.** Outside the test account, copy the folder with `cp -R "/Users/<test account>/Public/report" "<copy>"`. For `<copy>`, take a full path that does not exist yet and lies outside every clone. The other accounts of the Mac can read the folder (Apple, "Share files with others who use your Mac", read on 2026-12-24; not tried on the project's Mac). Open or run nothing in the copy, and leave the Finder away from it, because it can add a file.

  The check script does not run here, because AGENTS.md section 6 allows nothing from `experiments/` to run in this account. The line at the head of the script that names a run on the copy no longer applies. So compare the copy with this command, which uses only programs that are part of macOS. For `<checksum>`, put the checksum that the script printed in the test account:

  ```sh
  /usr/bin/env -i PATH=/usr/bin:/bin LC_ALL=C /bin/sh -c '
    cd "$1" && [ ! -L "$PWD" ] &&
    odd="$(find . ! -type d \( ! -type f -o -perm -100 -o -perm -010 -o -perm -001 \) \
      -o -name "*[!A-Za-z0-9._-]*")" && [ -z "$odd" ] &&
    paths="$(find .)" && paths="$(echo "$paths" | sort)" &&
    lines="$(echo "$paths" | while IFS= read -r path; do
      echo "$path"
      [ ! -f "$path" ] || shasum -a 256 < "$path" || exit 1
    done)" &&
    [ "$(echo "$lines" | shasum -a 256)" = "$2  -" ] && echo SAME || echo DIFFERENT
  ' sh "<copy>" "<checksum>"
  ```

  Only `SAME` is accepted. It means that the copy has the names, the folders, the hidden files and the content of the folder that was checked, and that it is no link and holds no link, no other entry that is neither a file nor a folder, no file that can be run and no name with a character that the check script refuses. The command also prints `DIFFERENT` when it cannot read something or one of its programs fails. With `DIFFERENT`, or with neither word, commit and push nothing: delete the copy and start step 4.21 again. If the second copy is not the same either, stop and raise it (rule 8).

  The command was not tried on macOS when it was written (2026-12-27). So whoever publishes the first report tries it on throwaway copies before the copy is used. A second copy must give `SAME`. Then make each of these changes on a new copy: rename a file, delete a file, add an empty file whose name starts with a dot, change one character in a file, move a file out of the copy and put a symbolic link to it in its place, give a file the right to be run (`chmod a+x <file>`), and take away your right to read a file (`chmod a-r <file>`). Each must give `DIFFERENT`. With any other result, publish nothing and raise it (rule 8). Delete these copies. When the pull request is open, say in a comment on it that this was done.

  The pull request is opened outside the test account, from a clone that is up to date with `main`: the commit takes the files of the spike's own folder from the compared copy unchanged, and other files, such as the table that lists the spike, are changed in that clone from what the report says. Before every push, whoever pushes reads the full raw commits with `git log --format=raw origin/main..HEAD -p --cc`, which also shows what a merge commit changed itself: the author and committer lines, the title and the trailers hold no name, e-mail address or computer name except the public name and address that commits on `main` already show. No commit, and no change in it, holds anything else that this step takes out, also when a later commit removes it. Anything else is corrected before the push, because after it the commit is public. The CI tests of spike code (PD-152) run for every pull request of this repository when it is opened, reopened, edited or pushed to, and for every push to `main`, and their logs are public too. When they end, whoever started them reads the log, the annotations and the job summary of every attempt: always for a change of spike code, and for any other change when a job with these tests failed. If one shows anything that this step takes out, a failing input is saved privately first (PD-131), as step 4.20 says, then the whole run is deleted with its artifacts and caches, and it is raised (rule 8). Whatever else is written in public, before or after, such as a ticket, a comment or a review, uses only what is already public or goes through this step again. A C run has no private names, so there only the reading applies. The reviewers of the pull request look for the same.

## 5. The end check

1. After a host run or a guest run, run the read-only check script in the test account, in the folder of the scripts that were fetched and compared after the run, as section 2 says; only exit status 0 is accepted there. If they were not, do that first. `host.sh after` runs the same check and writes its text into the answer sheet; its last run, after all removals, counts as this step if it saved the answer sheet.

   ```sh
   /bin/sh ./verify-clean.sh -p invalid.kexat.spike -r '/Library/Application Support/KexatSpike' -a _kxspike -a _kxspike-parse -a _kxspike-courier
   ```

   | Exit status | Meaning | Accepted |
   |---|---|---|
   | 1 | Something of a spike was found | No |
   | 2 | The command was typed wrong, or the prefix is missing or refused | No |
   | 3 | Nothing was found; the rows it names as manual were checked in section 4 | Yes |
   | 4 | A listing failed, or `-r` or `-a` is missing | No |

2. Read the lists of Privacy & Security once more: a search of the steps above can have added a permission for Terminal. Take it away (row 8).
3. A `FOUND` line for a system job, a role account, a group, an installer receipt or the install root means that a guest-only step ran on the host. This guide has no removal step for that: stop and raise it (rule 8). An account that the script lists under `REVIEW` and that nobody can explain is treated the same way.
4. Fill in "Cleanup done and verified" in the report: one line for each row of section 3 that names the place of the run. The answer is **yes** when the row's check held, **nothing there** when the check held and there was nothing to remove, and **no** otherwise. Where a row says that no check is possible, write that. "Not applicable" is not an answer.
5. Fill in the line of row 21. Then carry out step 4.21 on that final text.
6. If one answer is **no**, the next spike does not start, and the matter goes to maintainers (rule 8).
7. When the comparison of the copy in step 4.21 has printed `SAME`, delete `~/Public/report`, empty the Trash and log out of the test account: switching to another user is not enough, because its programs keep running.
8. Last of all, when the pull request has merged or is closed and maintainers have settled every **no**, delete the private note with its files and the folder of the scripts in the test account, but keep `~/failing-input` until the defect is fixed (PD-131), empty the Trash and log out again. Until then steps 4.21 and 5 can still need them. The next spike starts only after this, because it writes the same files.
