# F5/SP-6: age hybrid end to end with the age crate in the core, cross-checked against the pinned Go reference binary (ADR 0045). Re-scoped: it first tested the bundled reference binary as the production encryptor

Status: not run. The code and the method are ready; every field that only a run can fill says "empty until the run".

## Purpose

Kexat writes encrypted backups in the `age` file format (a public format for encrypted files). Each backup is locked to one key pair that is derived from the owner's recovery key (26 characters the owner writes down). The lock is a hybrid one: it combines a classic method (X25519) with a post-quantum one (ML-KEM-768), and age calls it `mlkem768x25519`. Kexat uses the Rust `age` crate. If Kexat is gone, the owner must still be able to open a backup with the original `age` program, written in Go, and a short published script. That opens the archive only: a restore depends on Kexat, because version 0.1 comes with no other program that can do one (PD-145). This experiment checks that the two programs understand each other's files and that both refuse damaged ones.

- **Question it answers:** Can the Rust `age` crate write and read backups for one `mlkem768x25519` recipient, does the Go reference `age` 1.4.x read them and write files the crate reads, and does the way through the derivation script work?
- **Why it matters:** It gates ADR 0015, ADR 0045, SA-D7, WP-8. If it fails, the work stops or takes the fallback of the row. Fallback cell: "The pinned Go reference binary runs as the age child as SA 3.10 and SA 4.11 describe, reading key material from a descriptor, with the same file format; this needs an ADR 0045 amendment. If the hybrid recipient itself fails, stop and escalate: ADR 0015 rejected the classic X25519 (B-2) and scrypt (B-3) recipients, so any other recipient needs a new ADR (ADR 0015 amendment of 2026-12-11, Proposed)"
- **Qualified ID (the ID of record, with its slash):** F5/SP-6
- **Aliases:** F2/S-7 (absorbed), TM/SP-18, TR/SP-18
- **Row type:** Gate; guest
- **Plan reference:** IMPLEMENTATION_PLAN section 2.4, row line 235 at the commit `e4e058b` of the plan used to prepare this run.

### Pass criteria

Copied exactly from the plan row, not widened or softened (AGENTS.md section 6; plan 2.1 "Outcome"):

> Seed, identity and recipient match pinned vectors; the Go reference decrypts what the crate writes and the crate decrypts what the Go reference writes; tampered, truncated and misaddressed files fail; exactly one `mlkem768x25519` stanza after encrypt; the identity never touches disk; vectors committed and checked in CI

The Method cell of the same row:

> Recovery key to seed to `AGE-SECRET-KEY-PQ-` identity to `age1pq` recipient; encrypt 100 MB from a stream; decrypt with stock age 1.4.x (the Go reference binary) and with the published derivation script; files written by the Go reference decrypted by the crate; tampered, truncated and misaddressed files; header check. Whether the age crate supports the `mlkem768x25519` hybrid recipient is UNVERIFIED and is recorded here

## Method

The recovery key is random, made in the guest for this run and never shown. The derivation script turns it into the age identity (the private key text, `AGE-SECRET-KEY-PQ-1...`). The Rust side and the Go reference each turn the identity into the recipient (the public key text, `age1pq1...`). Files are then written by one side and read by both.

| Clause of the pass criteria | Check in `run.sh` | What decides it |
|---|---|---|
| Seed, identity and recipient match pinned vectors | `derivation`, `control, seed comparison`, `pinned vectors` | The seed from the script equals the seed computed by the `hkdf` crate, and a wrong seed is refused. The Go reference does not derive the seed: its library only encodes the script's seed to Bech32 (the key's text form with a checksum), under a prefix used for this check, and gets the same text as the script. The crate and the Go reference both accept the identity and give the same recipient. Then the committed `vectors.tsv`: for each vector, the seed, the SHA-256 of the identity text and the recipient. PASS needs exactly the five vectors that `write-vectors.sh` writes, one for each synthetic key; when all vectors match but one of these is missing, repeated or replaced by another one, the line is INCONCLUSIVE. It is also INCONCLUSIVE when the file is missing, holds no vector or cannot be read, or when its bytes cannot be counted, and FAIL when it holds a byte that is not a tab, a line feed or printable ASCII. |
| Each side decrypts what the other writes | `stream of 104857600 bytes` | Random data is piped in, so the writer does not know its length. The decrypted output must be byte for byte equal. A reader that did not start (exit code 71, 126 or 127 and no output) is INCONCLUSIVE, here and in the next row. An encrypt call that fails is FAIL, also when the cause is outside the program, such as a full disk: the exit code does not tell the two apart for both writers, so read the error file that the line names first. When only the reading of the plaintext for that call fails, the line is INCONCLUSIVE. Peak memory is printed as evidence, not judged. |
| Tampered, truncated and misaddressed files fail | `tampered-...`, `truncated-...`, `misaddressed` | 14 kinds of damage and one file for another recipient, for both writers and both readers. Before each group, two controls must decrypt: the untouched file, and the other recipient's file with its own key. PASS needs the reader's own error and exit code. A crash, or the full plaintext coming out, is FAIL. |
| Exactly one `mlkem768x25519` stanza | `header` | A stanza is one entry in the file header that locks the file key to one recipient. The entries are counted in the raw header and again with `age-inspect`. See open point 1. |
| The identity never touches disk | `identity never on disk` | See below. |
| Vectors committed and checked in CI | always INCONCLUSIVE | Not decidable here: the script does not see CI. See open point 4. |

**How the identity check works.** Every program that reads a key, from the ones that make it to the disk scan, but not the shell that starts them, runs under a macOS sandbox profile that refuses to open any file for writing except `/dev/null`. A program can still write to a file that was open when it started, such as its error file; the disk scan reads those files. Before any key exists, the script proves that a write inside the sandbox fails and the same write outside succeeds; otherwise nothing runs. The recovery key, the seed and the identity reach these programs through pipes only, never as an argument or in the environment. Each encrypt and each decrypt call has its own error file, and each decrypt call has its own plaintext file, so no later call erases what an earlier one wrote there. The error text of every other program that reads a key goes to `raw.txt`. At the end, `scan-disk.py` searches the output directory, this folder, the temporary and cache directories and the shell history. It looks for both recovery keys and, for each of them, the seed (as text and as raw bytes), the identity, and the seed in its second Bech32 form. It must find a planted canary text and no key. A key that it finds makes this check FAIL, whatever else went wrong. Without such a find, a folder that cannot be listed makes this check INCONCLUSIVE, whatever its age, and so do a file that cannot be read and changed after the run started, a scan that fails, a missing canary and a missing text to look for. One exception: before the random recovery keys are made, the same scan runs over the same places, and its output is kept in `unlistable.txt` and printed. A folder that this first scan could not list, and the last one cannot list either, is counted as `unsearched` and not as unreadable. If the first scan fails, the run stops. A folder that is counted as `unsearched` was not searched, so a key in it would not be found: any such folder makes this check INCONCLUSIVE, and `raw.txt` names it. macOS keeps such folders in the user's cache directory (seen on macOS 27) and refuses to list them even to their owner, so this check cannot give PASS there while they stay closed to the scan. Step 7 therefore gives the guest's Terminal Full Disk Access first. The sandbox kept the programs of this run that read a key from opening any file for writing except `/dev/null`; that says nothing about any other program. The scan reads the content of files that belong to the guest user, not file names or extended attributes, and it does not follow symbolic links inside the folders. It does not search for the recipient, which is also derived from the recovery key. The recipient is the public key, and the writers receive it as a command argument, so other programs in the guest can see it. The check also does not cover memory that macOS swaps out (`vm.swapusage` is printed), a file that was deleted before the scan, or the shell, which holds the recovery keys and the identities made from them in variables.

**A partial plaintext before the error is normal.** The age format is checked in pieces of 64 KiB. A reader can hand out checked pieces and find the damage later. The number of bytes released is recorded for each file, and they must equal the start of the real plaintext. A restore therefore must not use any output before the reader has ended without an error.

Facts used, with their source:

| Fact | Label |
|---|---|
| The Rust `age` crate 0.13.0 has public types for this recipient: `age::pq::Identity` and `age::pq::Recipient`. No cargo feature is needed. | VERIFIED (published source and changelog of the crate, 2026-12-22) |
| `age::pq::Identity` can be made from its Bech32 text only. No public function takes the 32 raw bytes. | VERIFIED (published source, 2026-12-22) |
| The crate adds one extra random stanza, with a type that ends in `-grease`, to every file that has no passphrase recipient. No public function turns it off. | VERIFIED (published source, `src/format.rs`, 2026-12-22) |
| The Go reference is `filippo.io/age` v1.4.0. Its checksum in `go-reference/go.sum` is the one of the Go checksum database. | VERIFIED (sum.golang.org, 2026-12-22) |
| The two implementations read each other's hybrid files. | UNVERIFIED until this spike has run |

### Code in this folder

- **Files:**
  - `run.sh`: the entry command, all checks.
  - `build.sh`: builds the Rust side and the Go tools in the guest, signs the five programs ad hoc under the spike identity, and records their versions and checksums.
  - `lib.sh`: the guest check, the sandbox and the derivation comparison, shared by the three scripts.
  - `write-vectors.sh`: writes the vectors again from the five synthetic recovery keys, only when the comparisons of the `derivation` check succeed for every key.
  - `vectors.tsv`: the committed vectors, one line for each synthetic key: recovery key, seed, SHA-256 of the identity text, recipient. The SHA-256 is over the 77 ASCII bytes of the identity as `derive-identity.py` prints it, in upper case and without the line feed at the end. It holds no identity text. The five keys are public and are never used for a real backup. Together they hold all 32 symbols; only the last one holds T, V, W, X and Y (PRD PD-142). `test-scripts.sh` checks S to Z in `derive-identity.py` as well.
  - `derive-identity.py`: a candidate for the published derivation script. Besides HKDF it holds its own Bech32 encoder with the checksum of BIP 173, because the Python standard library has none; that is an encoding, not cryptography. The repository holds no such script yet.
  - `mutate.py`: makes one damaged copy of a file.
  - `scan-disk.py`: searches files for key material.
  - `src/main.rs`, `Cargo.toml`, `Cargo.lock`: the Rust side, with `age` 0.13.0.
  - `tests/exit_codes.rs`: checks the exit codes of the Rust side with generated identities and the committed vectors. It has not run yet against the program: it first runs in the macOS guest, in step 8, after the checks.
  - `go-reference/`: `go.mod` and `go.sum` pin the stock Go tools `age`, `age-keygen` and `age-inspect`; `encodecheck/main.go` compares the script's Bech32 text with the Go library's.
  - `test-scripts.sh`: checks `derive-identity.py`, `scan-disk.py` and parts of the shell scripts with stub programs, among them the verdict rules of `run.sh` and that `build.sh`, `run.sh` and `write-vectors.sh` refuse to start outside their allowed environment, and runs the commands of step 9 below on stub files; needs no guest and no build, and is not part of a run.
  - `.gitignore`: keeps `target/` and `__pycache__/` out of the repository.
- **How to build and run it:** in this folder, in the guest only: `./build.sh`, then `./run.sh`. `build.sh`, `run.sh` and `write-vectors.sh` refuse to start outside a guest. The build goes to `target/`. Each run writes to a new directory `~/invalid.kexat.spike.f5-sp-6.XXXXXX`, with the raw output in `raw.txt`.
- **Imported by product code:** no. Nothing in `crates/` or `app/` depends on, builds or imports this folder (plan 2.1 "Throwaway code"). Once this report is written, the code stays here unchanged as the archive of what was run (ADR 0047, amendment of 2026-12-14).

### Environment

The row names no macOS version, and it touches nothing the version matrix of plan 2.1 is about. Use the newest guest the host can run and record its version (PRD OQ-130). The row has no timing criterion; the memory and time figures of a guest are evidence only (PRD OQ-107).

- **Date of the run:** empty until the run
- **macOS version and build:** empty until the run
- **Hardware model:** empty until the run
- **Keyboard:** not applicable
- **Where it ran:** guest, as the plan row is marked (PD-98). Guest tool and version, and output of `csrutil status`: empty until the run
- **Full Disk Access in the guest:** given by the owner, by hand, to the guest's Terminal app in step 7 (yes or no): empty until the run. `run.sh` starts the programs under test and the disk scan from the same Terminal, because the keys exist only in that one run, so the programs under test had this access too
- **Account and spike identity used:** the guest's own user account. Spike identifier prefix `invalid.kexat.spike`; `build.sh` signs each of the five programs ad hoc as `invalid.kexat.spike.<program name>` (PD-47, PD-99). Role accounts, install root, socket paths, keychain identifier: none used.
- **Guest created fresh and deleted after the run:** empty until the run
- **State of the Mac noted before the run:** empty until the run
- **Secrets used:** generated throwaway values only
- **Tests passed before any real secret was used:** not applicable, none used
- **Toolchain versions:** Rust 1.100.1 and Go 1.27.5; `build.sh` accepts no other. Xcode and Swift: not applicable. Command Line Tools, their Python and the guest tool: empty until the run

### Steps

**Before step 1,** the owner writes the private note that [CLEANUP.md](../CLEANUP.md) section 2 describes. The checks after the run compare with it.

Times are estimates. Steps 1 and 12 and the host part of step 10 need the person who holds the host's separate test account. The first part of step 7 is an administrator step inside the guest, so the owner does it in person. The others can be done by anyone at the guest's Terminal. No step uses `sudo`.

1. A person, on the host's separate test account: create a fresh macOS guest with UTM, at least 8 GB of memory and 60 GB of disk, with UTM's shared network. Name the guest's user account `kxguest`, never after a person. In the guest run `xcode-select --install` and accept the dialog. This installs `git`, `python3` and the linker. (Guest creation time, then about 10 minutes.)
2. In the guest: `git clone https://github.com/quiet-node/kexat.git ~/kexat`, then `git -C ~/kexat checkout <commit of this folder>`. Nothing is shared from the host. (1 minute.)
3. In the guest, download the two toolchains: `mkdir -p ~/kexat-tools/download && cd ~/kexat-tools/download`, then `curl -fO https://static.rust-lang.org/dist/rust-1.100.1-aarch64-apple-darwin.tar.xz`, then `curl -fO https://dl.google.com/go/go1.27.5.darwin-arm64.tar.gz`. (5 minutes.)
4. In the same directory, check them: `echo 'd3ef86b9c27587497485824d8d485146c6759041c6f343e81f962213b3ea6752  rust-1.100.1-aarch64-apple-darwin.tar.xz' | shasum -a 256 -c`, then `echo 'fc3e42ad253316ca380b8c79650e5949a2070035240bcba14020400eef19d2b0  go1.27.5.darwin-arm64.tar.gz' | shasum -a 256 -c`. Each must print `OK`. If one does not, stop. (1 minute.)
5. In the same directory, unpack them: `tar -xzf go1.27.5.darwin-arm64.tar.gz -C ~/kexat-tools`, then `tar -xJf rust-1.100.1-aarch64-apple-darwin.tar.xz`, then `./rust-1.100.1-aarch64-apple-darwin/install.sh --prefix="$HOME/kexat-tools/rust" --components=rustc,cargo,rust-std-aarch64-apple-darwin --disable-ldconfig`. (3 minutes.)
6. `cd ~/kexat/experiments/F5-SP-6 && ./build.sh`. It ends with `Built. Next: run.sh`. (5 minutes.)
7. Administrator step, done by the owner in person: in the guest, in System Settings, Privacy & Security, Full Disk Access, turn on Terminal. On macOS 27.3 or later choose the full grant ("Bypass System Protections", then "Turn On Full Disk Access"), not "Choose Folder". Then quit Terminal and open it again. This setting belongs to the guest alone: the privacy settings of the host stay as they are, and no script changes it. It is there so that the disk scan can list the folders that macOS closes even to their owner; that it opens them is UNVERIFIED. (2 minutes.) Then `cd ~/kexat/experiments/F5-SP-6 && ./run.sh`. The tester sees the macOS version, the versions of the programs, `sandbox control: a write succeeds outside and is blocked inside`, one line for each check, and a last line that counts PASS, FAIL and INCONCLUSIVE. Exit code 1 means at least one FAIL (if the line names an error file, read that file first), 3 means no FAIL but at least one INCONCLUSIVE, 2 means the checks did not run to the end or `raw.txt` could not be written. If the two sides do not agree on the random key, the tester sees `FAIL | derivation, random key` and then `INCONCLUSIVE | setup | no second recipient` or `INCONCLUSIVE | setup | no recipient`. The run stops there with exit code 2, without the count line and without the disk scan. If that comparison could not be made, the first line is `INCONCLUSIVE | derivation, random key` instead, and the run stops in the same way when the comparison fails again. A FAIL line that was printed counts as a FAIL then too. Go on with step 8. If `identity never on disk` is INCONCLUSIVE because a folder stayed closed, the spike row stays INCONCLUSIVE: copy the lines `unreadable folder:` from `raw.txt` into "Raw outcome" and ask for a new ruling with those names. The next methods to consider are a scan as root inside the guest, or reading the guest's disk from outside while the guest is off; neither is used without that ruling. Nobody judges such a run by hand, and no folder is left out of the search. The CI clause is always INCONCLUSIVE here, so 3 is the best possible result. (About 5 minutes.)
8. `./write-vectors.sh`. It prints the path of a `vectors.tsv` made from synthetic keys. If it stops with a line that starts with `INCONCLUSIVE | setup`, for example because the implementations do not agree, there is no vectors file: note that line for "Raw outcome" and go on with the tests below and then step 9 without that file. (1 minute.) Then the tests of the Rust program, in the same directory: `PATH="$HOME/kexat-tools/rust/bin:$PATH" CARGO_HOME="$PWD/target/cargo-home" CARGO_TARGET_DIR="$PWD/target/cargo" "$HOME/kexat-tools/rust/bin/cargo" test --locked --offline --release --test exit_codes`. They use the toolchain, the lock file and the downloaded crates of `build.sh`, and `--offline` lets Cargo download nothing. Note the line that starts with `test result:`, or the error, under "Raw outcome". (How long they take is not known yet.)
9. In the guest, collect the files without the account name, which `raw.txt` and the error files hold in file paths. First `out='<output directory of step 7>'`. The next command makes the folder `~/f5-sp-6-out`, goes into it, and copies the verdicts without their evidence. Then it copies `raw.txt` and each error file that a FAIL or INCONCLUSIVE line names, except a file that may hold a key: `mkdir ~/f5-sp-6-out && cd ~/f5-sp-6-out && { grep -oE '^(INCONCLUSIVE \| setup \| .*|(PASS|FAIL|INCONCLUSIVE) \| [^|]*)' "$out/raw.txt" > verdicts.txt; for file in raw.txt $(grep -E '^(FAIL|INCONCLUSIVE) ' "$out/raw.txt" | grep -oE 'stderr\.[0-9]+\.txt' | sort -u); do if grep -q '^texts=9 .* canary=1 ' "$out/raw.txt" && [ "$(grep -cE "^(key material found in|unreadable file): .*/$file'?\$" "$out/raw.txt")" = 0 ] && [ "$(grep -cE '^(goroutine|runtime stack)' "$out/$file")" = 0 ]; then sed "s|$(id -un)|GUEST_USER|g" "$out/$file" > "$file"; else echo "not copied: $file"; fi; done; }`. If it prints `File exists`, an earlier try left the folder, and this try copied nothing: run `rm -r ~/f5-sp-6-out`, then the same command again. Do not go on before it has worked. A file that it reports as `not copied` has one of four reasons: the last disk scan did not search the output directory to the end, or did not get all 9 texts, as after a run that stopped early or a failed derivation; the scan found a key in the file or could not read it; the file holds the crash trace of a Go program, which prints the arguments of its functions as numbers and could hold key bytes; or the error file is missing, and `No such file or directory` stands above the line. If `raw.txt` itself is missing, `verdicts.txt` is empty and no result has been collected: `out` is not the directory of step 7, so set it again, run `rm -r ~/f5-sp-6-out`, then the same command again. If `out` is right, step 7 could not write `raw.txt` and there is no result: run step 7 again. Never copy such a file by hand. Write its name and the reason into "Raw outcome"; for `raw.txt`, `verdicts.txt` takes its place. If step 8 wrote a vectors file: `cp '<path printed in step 8>' vectors.tsv`. It holds synthetic keys only. Then `grep -c "$(id -un)" *` must print 0 for every file. (2 minutes.)
10. Copy the files of step 9 out of the guest. In the guest, in the same directory: `shasum -a 256 *`, which lists every file to copy, then `ipconfig getifaddr en0`, which prints the guest's address, then `python3 -m http.server 8000 --bind "$(ipconfig getifaddr en0)"`. The person of step 1, on the host's separate test account, in a new directory: `curl -fO http://<guest address>:8000/<file name>` for each file in that list, then `shasum -a 256 *`. The list must be the same as the one in the guest, with the same files and the same checksums. Then press Control-C in the guest. That the host reaches the guest this way is UNVERIFIED; if it does not, keep the guest until the files are out. (3 minutes.)
11. Put the copied error files and `raw.txt`, or `verdicts.txt` if `raw.txt` was not copied, into "Raw outcome" below and compare the `vectors.tsv` of step 8, if there is one, with the committed file of this folder: they must be the same byte for byte. Write a difference into "Raw outcome" and leave the committed file as it is.
12. The owner, only after the two lists of step 10 were the same, cleans up: rows 1 to 4 of [CLEANUP.md](../CLEANUP.md) section 3 first, then shut the guest down and delete it (row 5), then the other rows that name a guest run, and last its section 5. Deleting the guest removes only what the run made inside it.

### Open points

1. **The one-stanza rule and the Rust crate do not fit together as written.** The crate always adds a random `-grease` stanza, so a file it writes has two stanzas: one `mlkem768x25519` and one random. The pass criterion can be read as "one stanza of this type", which such a file meets, or as "one stanza in total", which it does not. The system architecture asks for exactly one stanza, of this type, so a check built from that text would refuse every backup the crate writes. `run.sh` prints both counts and says INCONCLUSIVE for this case. It waits on a ruling by the maintainers before the result is judged.
2. **The bytes of the HKDF label.** Decided: `backup-age-identity/v1` and then one zero byte (ADR 0016, amendment of 2026-12-24). Every derivation here uses these 23 bytes. The label without its zero byte is used in one place only, to make the wrong seed of `control, seed comparison`.
3. **Text form of the key in the product.** The crate takes the identity as Bech32 text only. In this spike the derivation script writes that text, and both implementations check it. The product needs its own way: a direct dependency on `age-core` and `bech32`, which are not on the allowlist of ADR 0045, or a small encoder of its own. This waits on a decision by the maintainers.
4. **Vectors in CI.** `vectors.tsv` is committed. A file that holds the text of an identity is not committed (PRD PD-138). Its values come from two programs that were written for this purpose and are not in the repository: one is a Python program that takes SHA-256, SHAKE and SHA-3 from the interpreter's built-in modules `_sha2` and `_sha3`, which do not use OpenSSL, and has code of its own for every other step; the other uses the OpenSSL 3.5.5 command line for HKDF, SHAKE256 and the two public keys, `bc` for the number of the recovery key, and Bech32 code of its own in Node.js. So the two have no hash, HKDF, ML-KEM, X25519 or Bech32 code in common. The recipient values are UNVERIFIED until a run of this spike confirms them with the age crate and the Go reference. The check in CI is a separate change to the harness (ticket #235); it computes the seed and the SHA-256 of the identity text again and does not check the value of the recipient. `run.sh` does not see CI, so its line for this clause stays INCONCLUSIVE and whoever judges the result looks at CI.
5. **The published script.** `derive-identity.py` needs Python 3, which macOS does not include without the Command Line Tools. The published script is one Python 3 file that uses the standard library only and refuses to run without `python3 -I -S` (PRD PD-139 and PD-143; ADR 0015, amendments of 2026-12-24); the work package that writes it is WP-8. How it reads a typed key follows the ADR 0016 amendment of 2026-12-24: a text over 64 bytes is refused, hyphens are dropped, letters are read in either case, O is read as 0 and I and L as 1, and every other character and any count other than 26 symbols is refused. The item "Byte form of RK" of the amendment of 2026-12-22 gives the same reading for every use of the recovery key and is still Proposed; for this derivation the amendment of 2026-12-24 decides. The run itself uses keys in the plain form only: 26 upper-case symbols, no hyphens.
6. **Wider list in the security documents.** The security architecture and the regression case also name the CCTV vectors (a public set of age test files, with bad ones). The pass criteria of the plan row do not, and this code does not run them.
7. **Crates that `age` brings in.** `age` 0.13.0 pulls in many further crates (`Cargo.lock` lists them). Their audit is work for `cargo-vet` (ADR 0045), not for this spike.
8. **Folders that no scan could list.** The check `identity never on disk` is INCONCLUSIVE when a folder could not be searched, and `raw.txt` names the folders. This is the stricter reading of the criterion "the identity never touches disk"; the question is PRD OQ-180.

## Result

What happened, first as observed, then as judged against the pass criteria.

### Raw outcome

The raw results of each step and of each attempt count the criteria ask for, as observed, before any judgment:

Empty until the run.

- **Tests of the Rust program (step 8), the `test result:` line, or "not run" with the reason:** empty until the run

### Outcome

- **Result:** empty until the run. The pass criteria stay as they are. They are judged with the Rust program, so if one of its tests (step 8) fails, no pass is recorded until the cause is known: a wrong label or argument in the program would put the comparison itself in doubt.
- **Fallback taken:** empty until the run
- **ADR amendment accepted by maintainers before the dependent work package starts:** empty until the run
- **Pre-approved by:** empty until the run
- **Cleanup done and verified:** empty until the run; then the answer, the exit status of `verify-clean.sh` and the table with one line per row, as [TEMPLATE.md](../TEMPLATE.md) asks under "Cleanup done and verified"

## Impact

What this result confirms or changes in the design, and where the records now say so.

- **What it means for the design:** empty until the run

### Facts re-labelled

UNVERIFIED facts that this spike resolves become VERIFIED with the date (AGENTS.md section 6):

| Fact | Document and section | Was | Now | Date |
|---|---|---|---|---|
| The two implementations read each other's hybrid files. | This report, "Facts used" | UNVERIFIED | empty until the run | empty until the run |

### Claims affected

The claims in SEC section 11 that depend on this spike, and what happens to each (a claim is written only after the spike passes, AGENTS.md section 6):

| Claim in SEC 11 | Effect of this result |
|---|---|
| "Backups are encrypted to a key derived from your recovery key; without it, a copied backup is unreadable." | empty until the run |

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

- **Regression case ID:** REG-AGE
- **Owner:** Storage and backup
