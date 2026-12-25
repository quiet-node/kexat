# QA/S-5: canary scanner

## Purpose

Several release gates end with "the scan found nothing". That sentence is worth something only if the same scan finds a secret that is really there. This experiment plants throwaway canaries (random marker strings) in three hard places of a disposable guest, then checks that a scanner reading raw bytes finds each one in every encoding.

- **Question it answers:** Does a scanner that reads the raw bytes of a guest's disk image find a planted canary in freed blocks (the disk space of a deleted file), in swap (memory pages the system wrote to disk) and in the unified log archive (the system log, collected into one folder), in every encoding the records list?
- **Why it matters:** The plan row gates "SC spill scans, RG gates that rely on them", before their work package. If it fails, the row names no pre-approved fallback: the work stops and is raised to maintainers.
- **Qualified ID (the ID of record, with its slash):** `QA/S-5`
- **Aliases:** none
- **Row type:** Gate: P0 gate (plan 2.1 "Two kinds of gate"), since a prototype answers it before the dependent work package starts; runs in a guest. Schedule in plan 2.8: gates 0.1 before its work package.
- **Plan reference:** IMPLEMENTATION_PLAN section 2.4, row line 259 at the commit `e4e058b` of the plan used to prepare this run.

### Pass criteria

Copied exactly from the plan row, not widened or softened (AGENTS.md section 6; plan 2.1 "Outcome"):

> As TESTING_STRATEGY 13.3

The text it points to, TESTING_STRATEGY section 13.3, row `QA/S-5`, copied exactly:

> The raw disk-image scanner finds a planted canary in freed blocks, swap and the unified log archive in every encoding, so a zero result means something

## Method

Two guests are used, because a running system changes its own disk and may refuse raw reads of its own boot disk. The **target** guest plants the canaries and is then forced off. The **scanner** guest, a clone made before planting, gets the target's disk image as a second, read-only drive and reads every byte of it. The log archive is scanned in the target, where TESTING_STRATEGY SC-01 step 3 collects it.

**Encodings.** "Every encoding" is read as the lists of TESTING_STRATEGY SC-01 and SC-10 together: raw, UTF-16 (both byte orders), base64 at all three byte alignments, lower and upper hex, percent-encoded, JSON-escaped, and an 8-byte fragment. That is 13 forms. The canary holds only letters, digits and a hyphen, which has three effects:

- Percent-encoding and JSON escaping that change only special characters leave it as it is, so they equal the raw form. The code therefore tests the versions that escape every byte (`%43` and `\u0043`), in both letter cases.
- base64url gives the same text as base64 for it, padded or not, so it is not a separate form here.
- For base64, the scanner searches the characters that do not depend on the neighbouring bytes, 30 per alignment, while the planted copy has random neighbours.

**How a freed block is told from a live one.** Two files are written, `live.bin` and `freed.bin`, each with its own canary. The guest asks the file system where each file lies on the device, then deletes `freed.bin`, flushes the deletion and checks that the name is gone and that no APFS snapshot exists that could still hold the blocks. In the image, the scanner finds `live.bin` (256 blocks in a row, a pattern nothing else has) and adds the distance between the two files. Only hits inside those 256 blocks count as freed. `live.bin` is also the positive control: if it cannot be found whole, the image is the wrong one or is not readable in clear, and the clauses freed and swap are both INCONCLUSIVE.

**How swap is proven.** One process writes more random, incompressible data than the guest has memory and stays alive, so part of it must be in swap. Seven of eight pages are such noise with one canary form each. The eighth is zeros with one form, the shape of an ordinary leak, which the system compresses first. Both kinds must be found.

**Controls against a hollow PASS.** One canary is generated and never planted: a single hit on it makes every verdict INCONCLUSIVE. The scanner first passes a self-test in memory, with each form split across the border of two read chunks at three places. The canaries are stored with the top bit of every byte flipped, so the stored copy cannot match a search pattern. A read error, a device that ends early or an empty input ends in INCONCLUSIVE.

**What each verdict means:**

| Clause | PASS | FAIL | INCONCLUSIVE |
|---|---|---|---|
| Freed blocks | All 13 forms found in the blocks of the deleted file | The live file was found, and in the blocks of the deleted file some forms are found and others not | The live file was not found whole (wrong image, or encrypted image), the blocks were erased or reused, or a snapshot exists |
| Swap | All 13 forms found from both kinds of page | The live file was found, swapping was proven and a form of the noise pages is missing | The live file was not found whole, swapping was not proven, or only forms of the zero-filled (sparse) pages are missing |
| Unified log archive | All 13 forms found in the raw bytes of the archive | Any form is missing | The archive could not be collected or does not show all planted events |

The row passes only with three PASS lines. An INCONCLUSIVE line is not a pass.

**Known before the run: the swap clause is likely to FAIL.** The XNU source encrypts every swap segment with a random key that stays in kernel memory (see the facts below). A raw disk scan then sees ciphertext, whatever the scanner does. The code does not work around this: when the live file is found and swapping was proven, it reports FAIL, and the row has no pre-approved fallback, so the finding goes to maintainers.

### Code in this folder

- **Files:**
  - `canary.c`: generates, plants, scans and judges. C with clang, because it needs the system log macros, the block-location call and memory mapping, and one small tool from Apple's command line tools builds it. No third-party code.
  - `run.sh`: the steps that need no administrator (`prepare`, `plant-log`, `plant-disk`).
  - `admin-log.sh`: target guest, root: collects the log archive and scans it.
  - `admin-scan-image.sh`: scanner guest, root: scans the target's disk image.
  - `test-scripts.sh`: checks `run.sh` and the two administrator scripts with stub programs, and the text of two refusals in `canary.c`; not part of a run.
  - `.gitignore`: keeps outputs and the built program out of the repository.
- **How to build and run it:** `./run.sh prepare` in this folder builds `canary` into `~/kxspike-QA-S-5` in the guest and runs its self-test. The other commands are in Steps. Every script of a run and the program refuse to start outside a virtual machine; `test-scripts.sh` uses stub programs and a few harmless system tools and needs macOS. [Where it may run](../README.md): PRD PD-98 and PD-152.
- **Where the outputs go:** `run.sh` writes to `~/kxspike-QA-S-5`. The two administrator scripts write to `/private/var/db/kxspike-QA-S-5`, a new folder that only root can change and everyone in the guest can read, so no program of the guest user can redirect what root writes. Both scripts still run `canary` from the guest user's folder as root, so a program of that user could replace it first. That is accepted here only because the guest is disposable and holds nothing but throwaway values.
- **Imported by product code:** no. Nothing in `crates/` or `app/` depends on, builds or imports this folder (plan 2.1 "Throwaway code"). Once this report is written, the code stays here unchanged as the archive of what was run (ADR 0047, amendment of 2026-12-14).

### Environment

Needed: a macOS guest on the newest version that can be installed now (PRD OQ-130). The plan row names no version, and the row stays open until it is rerun on the versions the records name. No clause has a time limit, so PRD OQ-107 does not apply. No socket path, keychain identifier or package receipt is used, so nothing here waits on PRD OQ-103.

- **Date of the run:**
- **macOS version and build:**
- **Hardware model:**
- **Keyboard:** not applicable
- **Where it ran:** two disposable local macOS guests run from the separate test account (PD-98). Guest tool and version, and the output of `csrutil status`:
- **Account and spike identity used:** the guest's own user account; identifier prefix `invalid.kexat.spike` (log subsystem and ad hoc code signature). Role accounts, install root, socket paths and keychain identifier: none used.
- **Guest created fresh and deleted after the run:**
- **State of the Mac noted before the run:**
- **Secrets used:** generated throwaway values only
- **Tests passed before any real secret was used:** not applicable, none used
- **Toolchain versions:**

### Steps

**Before step 1,** the owner writes the private note that [CLEANUP.md](../CLEANUP.md) section 2 describes. The checks after the run compare with it.

About 90 minutes, of which about 30 need a person. The minutes are estimates, not measurements. "Owner" means the project owner in person, who alone types the administrator password of the guest. Every guest is created, run and deleted from the separate test account of the host.

**A. Make the guest (owner, about 40 minutes, mostly waiting)**

1. In the guest tool, create one macOS guest: 4 GB to 8 GB of memory, a disk of at least 80 GB in **raw** format (in UTM, untick the ASIF option), no shared folder. The host needs about 100 GB free for both guests.
2. Generate the password of the guest's administrator account in the Terminal of the test account with `echo "throwaway-$(openssl rand -hex 6)"`, and use exactly that password, not one of your own. In the macOS setup assistant, leave **FileVault off** and skip the Apple Account. With FileVault on, `run.sh prepare` stops.
3. In the guest's Terminal, install the compiler and `git`: `xcode-select --install`.

**B. Prepare, then clone (anyone in the guest, about 10 minutes)**

4. Fetch this folder without a shared folder, with the full commit hash of the version under test in place of `COMMIT`:

   ```bash
   git clone https://github.com/quiet-node/kexat.git ~/kexat && git -C ~/kexat checkout --detach COMMIT && cd ~/kexat/experiments/QA-S-5
   ```

5. Run `./run.sh prepare`. Expect `SELFTEST OK` and, last, `PREPARED`. If it stops, delete `~/kxspike-QA-S-5` before a second try.
6. Shut the guest down normally. In the guest tool, clone it. Name the original **target** and the clone **scanner**. Do not start the scanner yet.

**C. Target guest: the log (about 5 minutes)**

7. Start the target, go to the same folder and run `./run.sh plant-log`. Expect `LOG_EVENTS 39` after about 15 seconds. It runs once per guest: a second try is refused, also after a failed one, because the scan could not tell the two apart.
8. Within 10 minutes, the owner runs `sudo ./admin-log.sh "$HOME/kxspike-QA-S-5"`. Expect one line that starts with `PASS log`, `FAIL log` or `INCONCLUSIVE log`. Copy `~/kxspike-QA-S-5/plant-log.txt` and `/private/var/db/kxspike-QA-S-5/log-scan.txt` into Raw outcome now, without the guest user's name: after step 10 this guest is not started again.

**D. Target guest: swap and files (anyone in the guest, about 15 minutes)**

9. Run `./run.sh plant-disk` and leave the window open. The guest becomes slow. Expect `SWAP_PROVEN 1`, then a line `HAND-OVER:` with five numbers. Write the five numbers down. Before step 10, also take a screenshot of the whole output of this command on the host, which writes nothing to the target's disk: the swap amounts, the encrypted flag and the reason for a `SWAP_PROVEN 0` are otherwise only in `swap.txt` on the target's disk, and the target is not started again. Copy its text into Raw outcome after step 10, without the guest user's name.
10. Right after the screenshot, **force** the target off from the guest tool (in UTM, "Force shut down"). A normal shutdown may erase swap and the freed blocks. Do not start the target again: starting it changes the evidence.

**E. Scanner guest: the image (owner, about 20 minutes)**

11. In the guest tool, add an empty **removable, read-only** drive to the scanner. Start the scanner, then choose the target's disk image file for that drive. If the file picker cannot enter the target's bundle, open the bundle in Finder with Show Package Contents, duplicate the image file to the test account's Desktop and choose the copy. Attaching it only after the start matters: the clone has the same disk identifiers as the target, and the scanner must start from its own disk.
12. In the scanner, run `diskutil list` and note the new whole disk, for example `disk4`: the one marked `GUID_partition_scheme`, not the `synthesized` one. If macOS offers to initialise or repair a disk, choose Ignore.
13. In the same folder as before, run the line below with the disk and the five numbers of step 9 in their order. The script refuses a mistyped number, a writable disk and the disk the guest runs from.

    ```bash
    sudo ./admin-scan-image.sh "$HOME/kxspike-QA-S-5" disk4 LIVE FREED SWAP SNAPSHOTS CHECK
    ```

    If the output says that the scan did not finish, or the wrong image was attached, first copy the output into Raw outcome. Then, in the scanner, delete exactly this folder with `sudo rm -r /private/var/db/kxspike-QA-S-5` and scan again. The results of the first scan cannot reach the second one: they are on the scanner's own disk, and the scan reads only the target's image, which is attached read-only.

14. Expect one verdict line for `freed` and one for `swap`. Copy `/private/var/db/kxspike-QA-S-5/image-scan.txt` and `~/kxspike-QA-S-5/prepare.txt` into Raw outcome, without the guest user's name. They hold system facts, offsets, counts and form names, never a canary.

**F. Clean up (owner, about 5 minutes for the deletion; the other rows are not estimated)**

15. Clean up: rows 1 to 4 of [CLEANUP.md](../CLEANUP.md) section 3 first, then shut the scanner down and delete both guests (row 5), then the other rows that name a guest run, and last its section 5. Deleting the guests removes only what the run made inside them. Row 5 includes their disk images, and the Desktop copy of the image if step 11 made one. Nothing was installed on the host for this row other than the guest tool.

### Facts this spike relies on

| Fact | Label |
|---|---|
| The kernel encrypts each swap segment before it writes it, with a key generated at run time (`vm_swap_encrypt`, `swap_crypt_initialize`), and the macOS arm64 configuration lists `encrypted_swap` | VERIFIED (source of XNU, `osfmk/vm/vm_compressor_backing_store.c`, `config/MASTER`, `config/MASTER.arm64.MacOSX`, 2026-12-22). `sysctl vm.swapusage` on macOS 27.0.1 also prints `(encrypted)`. That a guest behaves the same is UNVERIFIED until the run |
| Pages are compressed before they are swapped; a page that cannot be compressed is stored as it is | VERIFIED (source of XNU, `osfmk/vm/vm_compressor.c`, 2026-12-22) |
| `fcntl` with `F_LOG2PHYS_EXT` gives the device offset of a file range, and is "subject to change" | VERIFIED (`man 2 fcntl`, 2026-12-22). What the offset is relative to on APFS is UNVERIFIED; the method uses only the difference of two offsets |
| On Macs with hardware encryption, local volumes are encrypted on disk even with FileVault off | VERIFIED (`man diskutil`, 2026-12-22). Whether that holds inside a guest is UNVERIFIED; the live control file shows it |
| Root cannot read the raw boot disk while System Integrity Protection is on | UNVERIFIED (developer forum reports only). `admin-log.sh` prints what the guest does, outside the verdict |
| The files of a log archive hold compressed parts, so raw bytes may miss some forms | UNVERIFIED. The log clause measures it |
| UTM can untick ASIF to get a raw image, keeps the image of a removable drive outside the virtual machine, and offers "Force shut down" | VERIFIED (docs.getutm.app and UTM source, 2026-12-22) |
| A removable drive of a macOS guest can be attached while the guest runs, two disks with equal identifiers can be present, and the target's image file can be selected from inside its virtual machine bundle | UNVERIFIED. If it does not work, clauses freed and swap stay without a verdict |
| APFS or the guest tool erases freed blocks at once (trim) | UNVERIFIED. The scan prints how many freed blocks read as zeros |

### Open points

- **Swap.** If the swap clause fails because of encryption, maintainers decide what a swap scan can mean. Nothing in the records approves another method.
- **Log text.** `admin-log.sh` also searches the text that `log show` prints. The criterion speaks of the raw scanner, so this search is information only. If raw bytes miss forms that the text shows, whether a decoded search may count is a question for maintainers. `log show` prints the two UTF-16 events as hex, so they are not expected there.
- **Limits of the swap proof.** That noise pages were swapped follows from the amounts. That the sparse pages were swapped too is expected, not proven: when only sparse forms are missing, the clause is INCONCLUSIVE, and a PASS still needs both kinds. The scan counts swap canaries over the whole image and does not show that a hit lies inside a swap file.

## Result

What happened, first as observed, then as judged against the pass criteria.

### Raw outcome

The raw results of each step, as observed, before any judgment:

### Outcome

- **Result:**
- **Fallback taken:**
- **ADR amendment accepted (by the maintainers or, for an engineering matter, the CTO session) before the dependent work package starts:**
- **Pre-approved by:**
- **Cleanup done and verified:** the answer, the exit status of `verify-clean.sh` and the table with one line per row, as [TEMPLATE.md](../TEMPLATE.md) asks under "Cleanup done and verified"

## Impact

What this result confirms or changes in the design, and where the records now say so.

- **What it means for the design:**

### Facts re-labelled

UNVERIFIED facts that this spike resolves become VERIFIED with the date (AGENTS.md section 6):

| Fact | Document and section | Was | Now | Date |
|---|---|---|---|---|

### Claims affected

The claims in SEC section 11 that depend on this spike, and what happens to each (a claim is written only after the spike passes, AGENTS.md section 6):

| Claim in SEC 11 | Effect of this result |
|---|---|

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

- **Regression case ID:**
- **Owner:**
