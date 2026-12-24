# F5/SP-1: SQLCipher builds into the Rust daemon with the right options

## Purpose

Why this experiment exists, in words a reader new to the project can follow.

- **Question it answers:** When SQLCipher (SQLite with encrypted pages) is built into a Rust program through `rusqlite` with `bundled-sqlcipher`, does it report the expected version and crypto provider inside a running launchd daemon, keep temporary data in memory whatever the connection asks for, use no system SQLite library, and leave a file that looks like random bytes to a reader without the key?
- **Why it matters:** It gates ADR 0013 (storage), ADR 0044 (Rust core) and WP-11. The row has no pre-approved fallback: if it fails, that work stops and the result is raised to maintainers.
- **Qualified ID (the ID of record, with its slash):** F5/SP-1
- **Aliases:** TM/SP-17 (build part), TR/SP-17 (build part)
- **Row type:** Gate, P0 gate; runs in a guest (PD-98)
- **Plan reference:** IMPLEMENTATION_PLAN section 2.4, row line 230 at the commit `e4e058b`, the plan this code was written against. Check both again before a run.

### Pass criteria

Copied exactly from the plan row, not widened or softened (AGENTS.md section 6; plan 2.1 "Outcome"):

> Inside the running daemon `PRAGMA cipher_version` and `cipher_provider` return the expected SQLCipher version and provider; `PRAGMA temp_store=FILE` has no effect; no system `libsqlite3` symbols resolve into Kexat code paths; a file opened without the key reads as random data

## Method

What was done, in enough detail that a maintainer can repeat the run.

### Code in this folder

- **Files:** the list below.
  - `.gitignore`: keeps a local `target/` build folder out of the repository.
  - `Cargo.toml`, `Cargo.lock`: the exact dependency versions. The manifest has no OpenSSL feature.
  - `src/main.rs`: the program. It creates an encrypted database with a random throwaway key and a plain one for comparison, tries to open the encrypted one with a second random key, measures, writes `name=value` lines to a findings file and, as a daemon, stays running. It judges nothing and never writes a key.
  - `run.sh`: the one entry command. It builds, runs the control, waits for the owner step, collects, and prints `PASS`, `FAIL` or `INCONCLUSIVE` with the evidence for each clause.
  - `admin-install.sh`, `admin-cleanup.sh`: the two owner steps that need root. Like `run.sh`, both refuse to run outside a guest. Every spike uses the same install root (PD-99), so the first writes a marker there that names this spike and its account. The second deletes nothing when that marker is missing or does not match.
  - `invalid.kexat.spike.sqlcipher.plist`: the LaunchDaemon definition.
  - `test-scripts.sh`: checks the three scripts above with stub commands in a temporary folder. `/bin/bash test-scripts.sh` runs as an ordinary user on any Mac, needs no guest and no build, and takes a few minutes.
- **How to build and run it:** `/bin/bash run.sh` in this folder, inside the guest. It builds with `cargo build --release --locked` and writes its output, the downloaded crates included, to a new folder in the home folder of the guest user, never to the repository. rustup itself can add `clippy` and `rustfmt` to `~/.rustup` during the run: the repository's `rust-toolchain.toml` names them, step 3 does not install them, and this spike does not use them. It does not start when this folder or a folder above it, such as the home folder, holds a Cargo configuration file (`.cargo/config.toml` or `.cargo/config`).
- **Imported by product code:** no. Nothing in `crates/` or `app/` depends on, builds or imports this folder (plan 2.1 "Throwaway code"). Once this report is written, the code stays here unchanged as the archive of what was run (ADR 0047, amendment of 2026-12-14).

#### What each check compares

| Clause | Evidence | Control that must hold |
|---|---|---|
| `version` | `PRAGMA cipher_version` in the daemon starts with `4.21.` (ADR 0013) | The findings carry the process ID that launchd shows as running |
| `provider` | `PRAGMA cipher_provider` is `commoncrypto` (ADR 0013), and `otool -L` lists no OpenSSL library | The same |
| `temp_store` | `PRAGMA compile_options` lists `TEMP_STORE=3`. After `PRAGMA temp_store=FILE`, a sort and a temporary table of about 24 MB each open no new file and leave the temporary folder unchanged | The same source built with the value 2 must open files in both workloads. A self-test must show that a file which is opened and unlinked at once is noticed |
| `symbols` | `dladdr` in the daemon places three SQLite functions in the program itself. `nm` lists them as defined and lists no undefined `sqlite3_` symbol. `otool -L` lists no `libsqlite3` | The image of the program itself must be known, `write` must resolve to another image, and `nm -u` and `otool -L` must list a known import |
| `random_data` | No SQLite header text and no marker text in the file, a chi-square byte statistic of 150 to 400 for the file and at most 500 for every 4096-byte page, and `SQLITE_NOTADB` (26) without a key and with a wrong key | The right key reads all rows, and the plain database fails the same byte checks |

`run.sh` builds with the value of `LIBSQLITE3_FLAGS` that ADR 0013 records for the core (its amendment of 2026-12-24 "conditions and checks for the SQLCipher pin", item 8) and prints that value, so that it stands in `run.log`. The control build has the same flags without the setting of `TEMP_STORE`, so it differs in that one option.

When the daemon stops at an error, or the findings are not from the running daemon of this build, or `PRAGMA compile_options` of either build does not show those flags, `run.sh` stops and judges nothing; `version` and `provider` have no other control. An error in one of the four attempts to read a database again (`open.` lines) does not stop the daemon: its code is a value that `random_data` judges. A missing value that a clause needs, or a failed control, never gives `PASS`. In `symbols` and `random_data` a failed control gives `INCONCLUSIVE`. In `temp_store`, once the daemon has recorded its `TEMP_STORE` option, a direct observation in the daemon is `FAIL` whatever the control or the self-test shows: another option value, a new open file or a changed temporary folder. The value that `PRAGMA temp_store` reads back is recorded only: it can read 1 in either build. Loaded images named `sqlite` are also recorded only, since a system framework can load the system library for its own use.

Limits: the byte statistic can reject a file that is not random but cannot prove encryption, and the thresholds are this spike's own. The two workloads do not cover statement journals, rollback journals or WAL, which belong to F5/SP-2.

#### Facts the code relies on

| Fact | Label |
|---|---|
| `libsqlite3-sys` 0.38.2 is the newest release that carries the SQLCipher source in the crate itself, and that source is SQLCipher 4.14.0 with SQLite 3.51.3 | VERIFIED (published crate files, 2026-12-22) |
| From `libsqlite3-sys` 0.39.0 the source comes from a separate crate, `sqlcipher-src`; `libsqlite3-sys` 0.41.0, used by `rusqlite` 0.44.0, takes SQLCipher 4.21.0 from it | VERIFIED (published crate files, 2026-12-22) |
| The 0.38.2 build script sets `SQLITE_TEMP_STORE=2`, then appends the flags of `LIBSQLITE3_FLAGS` | VERIFIED (its `build.rs`, 2026-12-22) |
| The 0.38.2 build script selects CommonCrypto on macOS when no OpenSSL variable is set; `run.sh` passes on no variable of the calling shell except `HOME` and `USER`, and lets no Cargo configuration file take part | VERIFIED (its `build.rs`, 2026-12-22) |
| The compiler keeps the value 3 when `-USQLITE_TEMP_STORE -DSQLITE_TEMP_STORE=3` follows the first definition | UNVERIFIED; the run shows it |
| `PRAGMA compile_options` reports `EXTRA_INIT_MUTEXED=` with its value, `OMIT_LOAD_EXTENSION`, and the names `ENABLE_LOAD_EXTENSION`, `ENABLE_FTS3`, `ENABLE_FTS3_PARENTHESIS`, `ENABLE_FTS5` and `ENABLE_RTREE` when they are set | VERIFIED (`sqlcipher.c` of `sqlcipher-src` 421.0.0, 2026-12-24) |

#### Known difference from ADR 0013

The run waits for ticket #242: this spike does not run before the crate versions and the compile flags of ADR 0013 are both in this folder on `main`.

ADR 0013 expects SQLCipher 4.21.x, and its amendment of 2026-12-09 describes a source that ships inside `libsqlite3-sys`. No release found on 2026-12-22 gives both. This code pins the newest release that keeps the source in the crate, because `sqlcipher-src` is not on the dependency allowlist (ADR 0044, ADR 0045). From the source, `run.sh` is expected to print `FAIL` for `version`. Maintainers decide first, through the ADR flow, whether to admit `sqlcipher-src` or to accept another version. For the first choice the pin becomes `rusqlite` 0.44.0 with a new `Cargo.lock`, and the facts above are checked again for `libsqlite3-sys` 0.41.0.

`Cargo.lock` also holds crates that the allowlist does not name and that come with `rusqlite` and `libsqlite3-sys`: `bitflags`, `fallible-iterator`, `fallible-streaming-iterator` and `smallvec` in the program, and `cc`, `find-msvc-tools`, `shlex`, `pkg-config` and `vcpkg` at build time.

### Environment

- **Date of the run:**
- **macOS version and build:**
- **Hardware model:**
- **Keyboard:** not applicable
- **Where it ran:**
- **Account and spike identity used:** prefix `invalid.kexat.spike` (label and signing identifier `invalid.kexat.spike.sqlcipher`), role account `_kxspike`, install root `/Library/Application Support/KexatSpike/`, ad hoc signed (PD-47, PD-99). No socket and no keychain item is used (OQ-103).
- **Guest created fresh and deleted after the run:**
- **Secrets used:** generated throwaway values only: two random keys for each start of the program, one that encrypts and one that serves as the wrong key. A run starts it twice, as the control and as the daemon, so it uses four. They are held in memory and never written
- **Tests passed before any real secret was used:** not applicable, no real secret is used
- **Toolchain versions:**

### Steps

The exact commands, in order, with the working directory of each. The row needs macOS 15, 26 and 27 (plan 2.1 "Matrix"). A run on the newest version a guest can hold is recorded now, and the row stays open until the named versions are run (OQ-130). No criterion here is a timing criterion (OQ-107). The times are estimates.

1. Owner, in the host's separate test account: create a fresh macOS guest in UTM with network access and one administrator account with a neutral name such as `spike`, since the name appears in the raw output (30 to 60 minutes, mostly waiting).
2. Owner, in the guest's Terminal, home folder: `xcode-select --install`, then accept the dialog. This gives `git`, `clang`, `nm`, `otool` and `codesign` (10 minutes).
3. Tester, in the guest, home folder: install Rust 1.100.1, the version in `rust-toolchain.toml`, with the installer of rustup 1.29.4. Its SHA-256 is the one that `static.rust-lang.org` publishes beside the file, read on 2026-12-22. The commands stop at the first failure, so an incomplete download or an installer with another checksum never runs. After a failure, paste the whole block again: a new download replaces the old file. It must print `rustup-init: OK`, then `rustc 1.100.1` (5 minutes).

   ```bash
   mkdir -p "$HOME/tools" && cd "$HOME/tools" &&
     curl --fail --location --remote-name https://static.rust-lang.org/rustup/archive/1.29.4/aarch64-apple-darwin/rustup-init &&
     echo "217d1f3386b158fa54c14e234bf59b060abfb955d511e2603e94ace0467796f8  rustup-init" | shasum -a 256 -c - &&
     chmod +x rustup-init && ./rustup-init -y --profile minimal --default-toolchain 1.100.1 &&
     "$HOME/.cargo/bin/rustc" --version
   ```

4. Tester, in the guest: `cd "$HOME" && git clone https://github.com/quiet-node/kexat.git && git -C kexat checkout COMMIT`, where `COMMIT` is the published commit under test. No shared folder is used (1 minute).
5. Tester, in `~/kexat/experiments/F5-SP-1`: `/bin/bash run.sh`. It prints the environment, two builds and the control findings, then one line that starts with `sudo /bin/bash` (5 to 10 minutes).
6. Owner, in person, in a second Terminal window of the guest: type that line and the administrator password. Its last line must start with `INSTALLED:`. What this window prints is not in `run.log`; step 8 saves it. The first window waits up to 30 minutes for the findings of the daemon, also when this window shows a `STOP:` (2 minutes).
7. Tester: the first window goes on by itself and prints one line for each of `version`, `provider`, `temp_store`, `symbols` and `random_data`, then the output folder. The exit status is 0 when all five lines say `PASS`, 1 when at least one says `FAIL`, and 2 otherwise. `STOP: the daemon wrote no complete findings in time` means that 30 minutes have passed: the reason is in the output of step 6 or in what `run.sh` prints before that line, which is the findings so far, the error output of the daemon and the state that launchd shows. `run.sh` prints the same three before every other `STOP:` that comes after the `sudo` line. Any other `STOP:` names its reason or follows the output of the command that failed. After a `STOP:` the exit status is 2 and the five lines are missing. The line `Raw output:` before it gives the output folder; without that line there is none (1 minute).
8. Tester, in the guest, then owner, on the host: copy `run.log` and the output of step 6 out of the guest, also after a `STOP:`. Neither holds a key: the program writes none to its findings or its error output. When step 6 was done, select all that its window shows, press Command-C, and type in the output folder `pbpaste > step-6.txt`. After a `STOP:` that left no `run.log`, copy only the `STOP:` line and the line before it, by hand, and go on with step 9. In the guest, in the output folder: `shasum -a 256 run.log step-6.txt`, then `ipconfig getifaddr en0`, which prints the address of the guest, then `python3 -m http.server 8000 --bind "$(ipconfig getifaddr en0)"`. On the host, in the separate test account, in a new folder: `curl -fO http://ADDRESS:8000/run.log` and `curl -fO http://ADDRESS:8000/step-6.txt`, where `ADDRESS` is the address of the guest, then `shasum -a 256 run.log step-6.txt`. The checksums must equal those in the guest. Without step 6, leave `step-6.txt` out. Then press Control-C in the guest. That the host reaches the guest this way is UNVERIFIED; if it does not, keep the guest until the files are out by another way (5 minutes).
9. Tester, on the host: fill in the copy of this report that is in a clone on the host, never the one in the guest, which is deleted with it. Put the text of the copied `run.log` and `step-6.txt` into "Raw outcome", and check there that the text of `run.log` ends with the five lines and the `Raw output:` line, or with the `STOP:` line, that the guest showed, and that the text of `step-6.txt` shows the `INSTALLED:` or `STOP:` line of step 6. Without a `run.log`, that `STOP:` line and the line before it are the raw outcome (5 minutes).
10. Owner, only after the check of step 9: delete the guest, which is the cleanup (PD-98). To repeat the run in the same guest instead, type `sudo /bin/bash "$HOME/kexat/experiments/F5-SP-1/admin-cleanup.sh"`, whose last line must start with `CLEAN:`. If it prints `STOP:` or `LEFT:` instead, delete the guest (2 minutes).

## Result

What happened, first as observed, then as judged against the pass criteria.

### Raw outcome

The raw results of each step and of each attempt count the criteria ask for (for example "0 uses in 20 attempts"), as observed, before any judgment:

### Outcome

- **Result:**
- **Fallback taken:**
- **ADR amendment accepted (by the maintainers or, for an engineering matter, the CTO session) before the dependent work package starts:**
- **Pre-approved by:**
- **Cleanup done and verified:**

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

- **Regression case ID:** REG-STORE
- **Owner:** Storage and backup
