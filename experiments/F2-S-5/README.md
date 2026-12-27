# F2/S-5: The Rust dependency rule holds. Re-scoped for Rust (ADR 0044): it first measured the Swift build

## Purpose

Kexat admits very few third-party Rust crates, because every crate is code that runs beside the vault, and some crates also run code on the machine that builds it. This spike lays out the planned crates as empty shells, declares the admitted third-party crates, and lets Cargo and two checking tools show what that choice really brings in. This folder covers only the P0 part of the row, which runs before product work. The production part, on the real build, is not prepared here.

- **Question it answers:** With the planned crates laid out as the plan says, what is the real dependency tree, does every crate in it pass the licence, advisory, ban, source and audit checks, and which crates run code at build time?
- **Why it matters:** The row gates ADR 0044, ADR 0045 and M1 (PD-100: the P0 part before M1 entry, the production part at M1 exit). No fallback is pre-approved. If it fails, the dependency comparison is run again with the measured numbers, and the work stops and goes to maintainers.
- **Qualified ID (the ID of record, with its slash):** F2/S-5
- **Aliases:** TR/SP-37 (dependency count part)
- **Row type:** Gate; P0 then production (plan 2.1 "Two kinds of gate"). This folder holds the P0 part
- **Plan reference:** IMPLEMENTATION_PLAN section 2.4, row line 215 at the commit `e4e058b` of the plan used to prepare this folder. Commit used for the run, written down in step 5: `<short hash>`

### Pass criteria

Copied exactly from the plan row, not widened or softened (AGENTS.md section 6; plan 2.1 "Outcome"). The cell also holds the production part and a part proposed with ADR 0057, which this folder does not test:

> P0, on the throwaway workspace and its candidate crate set: runtime crates only from the ADR 0044 allowlist (the ADR 0045 crypto set, `rusqlite` with `bundled-sqlcipher`, `libc`) plus any crate admitted by its own ADR at M0 (the HTTP and TLS client; ADR 0055 and ADR 0056 admit no async runtime and no CBOR crate) or later (the passkey signing crate, ADR 0052 (k); a JSON crate for the bridge host if one is chosen, ADR 0052 (h)); the HTTP and TLS client crates resolve into the courier only and never into `kexatd` (ADR 0050); each pinned with reason, second reviewer and licence check; cargo-deny and cargo-vet pass; every `build.rs` and proc macro audited; no build-time code fetched from outside; the transitive crate count is recorded. Production, held by the M1 exit, on the M1 workspace as built: every P0 criterion above again (runtime crates only from that allowlist and the admitted crates, the HTTP and TLS client crates only in the courier and never in `kexatd`, each pinned with reason, second reviewer and licence check, cargo-deny and cargo-vet pass, every `build.rs` and proc macro audited, no build-time code fetched from outside, the transitive crate count recorded); and the Swift app uses no third-party package; and the release build works offline from vendored sources. Proposed with ADR 0057, pending maintainers, added for a cryptography provider with a build script that compiles C or assembly: the macOS arm64 courier build links no prebuilt object file of the provider, the pre-generated assembly files it compiles are listed by name, and the build fails if any override variable that the build scripts of the provider and its build dependencies read is set, the binding list being every such variable, recorded at the pin (for `aws-lc-sys`, for example, every `AWS_LC_SYS_` variable in its plain and its per-target form, and `CMAKE`, `CMAKE_GENERATOR`, `CMAKE_TOOLCHAIN_FILE` and `OECORE_NATIVE_SYSROOT`), with the compiler variables that `cc` reads set only by the build workflow and recorded

## Method

The Method cell of the row, word for word:

> P0: a throwaway workspace under `experiments/F2-S-5/` with the crate layout of section 3.2, declaring every runtime crate admitted at the time and the features this plan names, resolved with `Cargo.lock` only; run cargo-deny and cargo-vet; list every crate with a `build.rs` or a proc macro. Production: resolve the full Rust workspace with `Cargo.lock` only, plus the Swift app build; run cargo-deny and cargo-vet; list every crate with a `build.rs` or a proc macro

The layout follows IMPLEMENTATION_PLAN sections 3.2 and 3.3 in full, because the row asks for the layout of section 3.2 and every runtime crate admitted at the time. It is not the 0.1 workspace of plan section 3.6: for example `kexat-files`, new in 0.1, is absent. Counts are printed per executable. No printed count is a count for release 0.1, since the layout is not the 0.1 workspace; in particular, ADR 0059 gives `kexat` more work in 0.1 than plan 3.3 does (its items 12, 15 and 21), and the courier declares no client crate here (open point 1). No source file holds more than a comment, the line `#![forbid(unsafe_code)]` (left out in `kexat-sys`) and, in an executable, an empty `main`, so the result says nothing about how the crates behave when used.

How each part of the P0 criteria is checked. A check prints `PASS`, `FAIL` or `INCONCLUSIVE`; `NOTE` lines are the evidence.

| Part of the criteria | Check | What the script decides, and what it leaves to people |
|---|---|---|
| Runtime crates only from the allowlist | a1, a2, a3 | a1 and a2 decide the direct crates as the planned crates declare them: names, exact versions, features and source. A feature that another third-party crate turns on in a direct crate is not decided. a1 also fails when a local package is not one of the packages of plan 3.2, declares a feature, or declares a dependency only for builds, for tests or for one platform. So that copied third-party code cannot pass as a planned crate, a1 fails when the folder of a local package holds any file besides its `Cargo.toml`, `src/lib.rs` and `src/main.rs`, when one of these two holds any other text than the empty one of this folder, and when Cargo would build a file from another place. a3 lists every resolved crate that is not on the list and stays INCONCLUSIVE on them (open point 4) |
| HTTP and TLS client crates resolve into the courier only | b1, b2 | b1 stays INCONCLUSIVE while no client is declared (open point 1). b2 checks the "Must never link" lists of plan 3.3 for every executable on macOS arm64; the client crates among them are left to b1 |
| Each pinned with reason, second reviewer and licence check | c1, c2 | c1 decides that every locked crate names exactly the crates.io address as its source and has a checksum, and that the lock file and the graph hold the same crates. c2 lists each declared licence; the reason, the reviewer and the sign-off are people's work |
| `cargo-deny` and `cargo-vet` pass | d0 to d6 | d1 to d4 are the four `cargo-deny` checks, d6 is `cargo-vet`. d1 is INCONCLUSIVE when `cargo-deny` warns that it is "unable to check for yanked crates", because the tool still calls the check ok then. A result that may rest on an exemption is INCONCLUSIVE, never PASS. For d1 to d4, an exemption is any difference between `deny.toml` and the text whose SHA-256 is written in `run.sh`, even in a comment: `cargo-deny` has many keys that remove a crate from a check or lower a check (for example `ignore`, `exclude`, `bypass`, `skip`, `clarify`, `wrappers`, `allow-git`, a shorter `targets` or `deny` list, or `warn` in place of `deny`), and a later version can add more. For d6, it is every line of the store that is neither empty, a comment, the store version nor part of an audit entry (a policy, another default requirement, own criteria, an exemption, an import, a trusted publisher or a wildcard audit), each printed as a NOTE |
| Every `build.rs` and proc macro audited | e1 | Lists, with the path of its `Cargo.toml`, every crate, local ones included, that has a build script, every proc macro, and every crate that runs at build time only because one of those uses it: each build dependency and each dependency of a proc macro, transitively. Each line says whether that holds on macOS arm64 or on other platforms only. The macOS part comes from `cargo metadata --filter-platform`, which joins the features of build-time and run-time use, so it can name a few crates too many. The audit is people's work |
| No build-time code fetched from outside | f1, f2 | f1 builds the workspace in a sandbox that denies the network and every file write outside the target folder. The sandbox limits nothing else: build-time code can still read files and ask another process to act for it. f2 is people's work: build-time code that would fetch when it can, and copes when it cannot, still passes f1 |
| Transitive crate count recorded | g1 | Records the counts for all platforms, for macOS arm64 and, on macOS arm64, per executable. It is INCONCLUSIVE when the figures do not fit together. The row and the ADRs name no limit, so none is applied |

Positive controls, so that an empty or green answer means something:

- **`cargo-deny` (d0):** a second policy forbids `libc`, every licence and every registry. The tool must report exactly the bans, licences and sources checks as FAILED under it, or d1 to d4 cannot pass. This control does not cover the advisories check.
- **Trees (b1, b2, g1):** each saved tree must hold its own package and the direct dependencies of that package, or `analyse.py` stops and a0 is INCONCLUSIVE.
- **Client names (b1):** the name filter must match known client crates and must not match known other crates. For b1 and b2 the `kexatd` tree must show `libsqlite3-sys`.
- **Build-time code (e1):** the list must hold the build script of `libsqlite3-sys`, the proc macro `i18n-embed-fl`, and `cc`, which has no build script and runs only because the build script of `libsqlite3-sys` uses it.
- **Network (f1):** a request to the crates.io index must succeed in the sandbox with the network allowed and fail with it denied, and a file write outside the target folder must fail.

Third-party crates declared. Reasons are taken from the admitting record; the second reviewer is empty until a person fills it:

| Crate | Exact version | Features (upstream defaults off) | Declared by | Admitted by | Reason | Second reviewer |
|---|---|---|---|---|---|---|
| `age` | 0.13.0 | none | `kexat-backup` | ADR 0045 | The age file format of backups | |
| `chacha20poly1305` | 0.11.0 | `alloc`, `zeroize` | `kexat-crypto` | ADR 0045 | Authenticated encryption | |
| `ed25519-dalek` | 3.0.0 | `fast`, `zeroize` | `kexat-crypto` | ADR 0045 | Ed25519 signatures, `verify_strict` | |
| `getrandom` | 0.4.4 | none | `kexat-crypto` | ADR 0045 | Random bytes from the system | |
| `hkdf` | 0.13.0 | none | `kexat-crypto` | ADR 0045 | Key derivation | |
| `hpke` | 0.15.3 | `chacha`, `getrandom`, `x25519` | `kexat-crypto` | ADR 0045 | Public-key encryption of wraps | |
| `libc` | 0.2.192 | none | `kexat-sys` | ADR 0044 | System calls | |
| `p256` | 0.14.0 | `ecdsa` | `kexat-crypto` | ADR 0045 | Verification of P-256 signatures, public data only | |
| `rusqlite` | 0.44.0 | `bundled-sqlcipher`, `serialize` | `kexat-store` | ADR 0044 | The encrypted database | |
| `sha2` | 0.11.3 | `zeroize` | `kexat-crypto` | ADR 0045 | SHA-256 | |
| `subtle` | 2.6.1 | none | `kexat-crypto` | ADR 0045 | Constant-time comparison | |
| `x25519-dalek` | 3.0.0 | `precomputed-tables`, `zeroize` | `kexat-crypto` | ADR 0045 | X25519 key agreement | |
| `zeroize` | 1.9.2 | `alloc` | `kexat-crypto`, `kexat-sys` | ADR 0045 | Wiping of secret memory | |

Choices of this folder that no record fixes:

- **Internal crate edges:** they are read from the "Links" column of plan 3.3 and the crate contents of plan 3.2. These two sections give no edge list. The courier and the bridge host keep their executable in the same package as their library.
- **Features:** the plan names only some of them. `serialize` of `rusqlite` is on because SA 5.4 and ADR 0013 use `sqlite3_serialize`. The two `dalek` crates carry their upstream default features, written out. No record names a feature of `age`.
- **`deny.toml`:** the licence list is the one of ADR 0032 in SPDX identifiers (BSD as the 2-clause and 3-clause texts, Unicode as `Unicode-3.0` and `Unicode-DFS-2016`). Two versions of one crate, a yanked crate and any unmaintained or unsound crate fail the check. It looks at two targets: `aarch64-apple-darwin`, and `x86_64-unknown-linux-gnu` for the T1 tests. A crate that only another platform uses is therefore in none of the four checks, although a3 and c1 list or count it, and the licence check skips the local packages. If a check fails, the policy is not loosened to make it pass: the failure is the result.
- **Changing `deny.toml` on purpose:** a change that exempts no crate and lowers no check (a stricter rule, or a licence or crate that a record admits) puts the new value of `shasum -a 256 <deny.toml` into `run.sh` in the same commit. The SHA-256 of a policy that exempts a crate or lowers a check is never written there, so d1 to d4 cannot be PASS with it.
- **`supply-chain/`:** the `cargo-vet` store is empty: no audit, no exemption, no import. The run uses a copy in the output directory. `cargo-vet` therefore reports each crate that nobody has audited, by design. Auditing (`cargo vet certify`) and any exemption with its reason are people's work and are never added to turn the check green.

Open points:

1. **HTTP and TLS client.** ADR 0057 is Proposed, so the courier declares no client. Left out: `rustls`, `rustls-pki-types`, `rustls-webpki`, `once_cell`, one provider (`aws-lc-rs` with `aws-lc-sys`, or `ring`; PRD OQ-111), and `security-framework` with `bitflags`, `core-foundation`, `core-foundation-sys` and `security-framework-sys`. Once the ADR is accepted, the crates are added to the courier, `Cargo.lock`, `analyse.py`, `deny.toml` and its SHA-256 in `run.sh` are updated, and the row is run again. Until then the client part of the criteria is not decided.
2. **One-time codes.** The ADR 0045 amendment of 2026-12-22, which admits `hmac` as its own entry and adds `sha1`, is Proposed, so `kexat-crypto` declares neither. Left out: `hmac` and `sha1`. The amendment waits on the internal cryptography review (ADR 0042) and on maintainers. Once it is accepted, the two crates are added to `kexat-crypto`, `Cargo.lock` and `analyse.py` are updated, and the row is run again. `hmac` can still resolve as a dependency of `hkdf`; check a3 then lists it like any other transitive crate.
3. **Gaps of ADR 0045.** Nothing is declared for AES, PBKDF2 and Argon2 in `kexat-import`, the outer seal of recovery slot D, ECDSA SSH signing or passkey signing, because no record admits a crate for them. Each will change the tree.
4. **Transitive crates.** TESTING_STRATEGY and the plan ask that only allowed crates resolve, and the allowlist names only direct crates. Maintainers decide whether a crate that an admitted crate brings in is admitted with it.
5. **Audit imports.** No record says whether audits published by other organisations may be imported into `cargo-vet`. Waits on maintainers.
6. **macOS version.** The matrix of plan 2.1 is for rows that touch the system, which this row does not. PRD OQ-130 still applies: the run uses the newest guest possible, records its version, and the row stays open until it is rerun on a named version if maintainers name one. The row has no timing criterion, so PRD OQ-107 does not affect it.

Facts relied on:

- Versions, features and licences of the direct crates: VERIFIED (crates.io, 2026-12-22).
- Command lines, output words, exit codes and store format of `cargo-deny` 0.22.3 and `cargo-vet` 0.10.5: VERIFIED (their source and documentation at the release tag, 2026-12-22). Not yet seen in a run.
- With `bundled-sqlcipher` and no OpenSSL variable set, `libsqlite3-sys` 0.41.0 builds SQLCipher on CommonCrypto: VERIFIED (its `build.rs`, 2026-12-22). The script clears every variable of the caller except `HOME`, sets `PATH` itself, and stops if one cannot be cleared.
- `sandbox-exec` exists and is marked deprecated: VERIFIED (manual page on macOS 27, 2026-12-22). That `(deny network*)` and `(deny file-write*)` stop a build script on the guest's version: UNVERIFIED, which is why f1 has controls.
- `kern.hv_vmm_present` is 1 in a macOS guest: UNVERIFIED on the guest's version. If it is not, the script stops.

### Code in this folder

- **Files:**
  - `run.sh`: the one command of the spike. It checks the guest and the tools, resolves the tree, runs the checks and the build, prints the results and saves them.
  - `analyse.py`: reads the saved Cargo output and prints checks a, b, c, d6, e and g1, and notes marked x1 on what `kexat-crypto` resolves on Linux (plan 3.2). Standard library only.
  - `test_analyse.py`: tests of `analyse.py` on made-up Cargo output and the empty crates of this folder.
  - `test-scripts.sh`: tests of `run.sh` with stub commands in a temporary folder.
  - `Cargo.toml`, `Cargo.lock`: the throwaway workspace and its resolved versions. The workspace belongs to no other workspace.
  - `crates/`: the library crates of plan 3.2, all empty; the courier and the bridge host also hold their empty executable.
  - `bins/`: the empty executables `kexatd`, `kexat-parse`, `kexat` and `kexat-uninstall`.
  - `deny.toml`, `supply-chain/`: the `cargo-deny` policy and the `cargo-vet` store of this spike. They are not the product files of the same names, which live at the root of the repository from M1.
  - `.gitignore`: keeps build output out of the repository.
- **How to build and run it:** in the guest, in this folder: `./run.sh`. It also builds; there is no separate build command. It writes only to a new directory `F2-S-5-<date>-<time>-<random>` in the home of the guest user. It stops if this folder or a parent holds a Cargo config file (`.cargo/config` or `.cargo/config.toml`) or a `cargo-deny` exceptions file, because either could change the run unseen.
- **How to test the scripts:** on macOS, with no root, in this folder: `python3 -I -B test_analyse.py` and `./test-scripts.sh`. They need no guest, no network and no Rust tools. [Where they may run](../README.md): PRD PD-98 and PD-152.
- **Imported by product code:** no. Nothing in `crates/` or `app/` depends on, builds or imports this folder (plan 2.1 "Throwaway code"). Once this report is written, the code stays here unchanged as the archive of what was run (ADR 0047, amendment of 2026-12-14).

### Environment

- **Date of the run:** `<YYYY-MM-DD>`
- **macOS version and build:** `<printed by run.sh>`
- **Hardware model:** `<host model, and the guest model printed by run.sh>`
- **Keyboard:** not applicable
- **Where it ran:** guest (a disposable local macOS guest, PD-98). `<guest tool and version, output of csrutil status>`
- **Account and spike identity used:** `<guest user name, and its type: Administrator if the last line of terminal.txt that step 6 printed names the group admin, otherwise Standard>`. The row installs nothing under the spike identity: no prefix, role account, install root, socket path or keychain identifier is used, so PRD OQ-103 does not block it.
- **Guest created fresh and deleted after the run:** `<yes, with both dates>`
- **State of the Mac noted before the run:** `<yes, with the date: the private note was written before the run>`
- **Secrets used:** none
- **Tests passed before any real secret was used:** not applicable
- **Toolchain versions:** required: Rust 1.100.1, `cargo-deny` 0.22.3, `cargo-vet` 0.10.5 (ADR 0054). `<versions of cargo, rustc, cargo-deny, cargo-vet, python3, git, cc and rustup, from terminal.txt>`

### Steps

**Before step 1,** the owner writes the private note that [CLEANUP.md](../CLEANUP.md) section 2 describes. The checks after the run compare with it.

Times are estimates, not measurements. The guest needs network access to GitHub, crates.io and the Rust distribution server, and about 10 GB of free disk space. No step uses `sudo`.

1. From the separate test account on the host, create a fresh macOS guest and log in to it. Person, 10 minutes once the guest image exists. See: the guest desktop.
2. In the guest, install the Apple Command Line Tools (`cc`, `git`, `python3`). Person, because macOS may ask for the guest's administrator password; 10 minutes. See: `xcode-select -p` prints a path.

   ```bash
   xcode-select --install
   ```

3. In the guest, install Rust 1.100.1 with the installer of rustup 1.29.4. Its SHA-256 is the one that `static.rust-lang.org` publishes beside the file, read on 2026-12-22. Anyone in the guest, 5 minutes. The commands stop at the first failure, so an installer with another checksum never runs. See: `rustup-init: OK`, then `rustc 1.100.1`.

   ```bash
   mkdir -p "$HOME/tools" && cd "$HOME/tools" &&
     curl --fail --location --remote-name https://static.rust-lang.org/rustup/archive/1.29.4/aarch64-apple-darwin/rustup-init &&
     echo "217d1f3386b158fa54c14e234bf59b060abfb955d511e2603e94ace0467796f8  rustup-init" | shasum -a 256 -c - &&
     chmod +x rustup-init && ./rustup-init -y --profile minimal --default-toolchain 1.100.1 &&
     "$HOME/.cargo/bin/rustc" --version
   ```

4. In the guest, install the two checking tools from their release files. Anyone in the guest, 3 minutes. The commands stop at the first failure, so nothing is unpacked or installed unless both checksums match. See: two lines that end in `OK`, then `installed`.

   ```bash
   cd "$HOME/tools" &&
     curl --fail --location --remote-name https://github.com/EmbarkStudios/cargo-deny/releases/download/0.22.3/cargo-deny-0.22.3-aarch64-apple-darwin.tar.gz &&
     curl --fail --location --remote-name https://github.com/mozilla/cargo-vet/releases/download/v0.10.5/cargo-vet-aarch64-apple-darwin.tar.xz &&
     echo "be9bf38764d7b87998a27cd1897e507161bd6ac18fca12609cb292b6853ba4c9  cargo-deny-0.22.3-aarch64-apple-darwin.tar.gz" | shasum -a 256 -c - &&
     echo "fdbd9cdff575bb3f326482d9e899c13236c90714291fce623c2afee0832d81da  cargo-vet-aarch64-apple-darwin.tar.xz" | shasum -a 256 -c - &&
     tar -xf cargo-deny-0.22.3-aarch64-apple-darwin.tar.gz &&
     tar -xf cargo-vet-aarch64-apple-darwin.tar.xz &&
     cp cargo-deny-0.22.3-aarch64-apple-darwin/cargo-deny cargo-vet-aarch64-apple-darwin/cargo-vet "$HOME/.cargo/bin/" &&
     echo installed
   ```

5. In the guest, get this folder from the public repository, without a shared folder. Anyone in the guest, 1 minute. Use the commit that the maintainers name for the run, and write the printed hash under "Plan reference". See: the full hash. To repeat this step, first run `cd "$HOME" && rm -rf "$HOME/kexat"`.

   ```bash
   git clone https://github.com/quiet-node/kexat.git "$HOME/kexat" &&
     cd "$HOME/kexat" && git checkout --detach <commit> &&
     git rev-parse HEAD
   ```

6. In the guest, run the spike. Anyone in the guest, 10 to 20 minutes, most of it the build. See: the sections `environment`, `resolve`, `cargo-deny`, `cargo-vet`, `judge the graph`, `build with the network denied` and `summary`, then the path of `results.txt`. The file is written at the end, so a run that stops early leaves none.

   ```bash
   . "$HOME/.cargo/env" && cd "$HOME/kexat/experiments/F2-S-5" && ./run.sh; echo "exit code $?"; rustup --version; id -Gn
   ```

   Exit code 0: every check is PASS. 1: at least one FAIL. 2: no FAIL and at least one INCONCLUSIVE. 3: the run did not start or stopped early. Code 0 cannot happen with this version of the folder, because checks c2, e1 and f2 always wait for people.
7. Save what step 6 printed, because the versions of macOS and of the tools, and the exit code, stand in the Terminal only. In the same Terminal window press Command-A, then Command-C, then type `pbpaste > "$HOME/terminal.txt"`. Check with `grep -c -e '^== environment' -e '^exit code' -e '^rustup ' "$HOME/terminal.txt"`: it must print 3 or more, unless the run stopped before `== environment`. Copy `terminal.txt`, `results.txt` and the other files at the top of the output directory out of the guest by the guest tool's own copy command or by selecting the text; leave the folders of the output directory behind. Anyone in the guest, 5 minutes. See: the files on the host's test account. Do not go on to step 9 before they are there.
8. People complete the parts the script leaves open: read each build script, proc macro and other build-time crate listed under e1 (this also answers f2), fill the second reviewer for each crate, and rule on the open points. The time depends on the list and is not estimated.
9. The owner cleans up: rows 1 to 4 of [CLEANUP.md](../CLEANUP.md) section 3 first, then shut the guest down and delete it (row 5), then the other rows that name a guest run, and last its section 5. Deleting the guest removes only what the run made inside it. The deletion takes 2 minutes; the other rows are not estimated. See: the guest tool no longer lists the guest, and each row has its answer.

## Result

Not run.

### Raw outcome

`<results.txt, the environment section and the exit code from terminal.txt, and the parts of the logs that explain each FAIL and INCONCLUSIVE>`

### Outcome

- **Result:** `<pass, or fail, stop and escalate>`
- **Fallback taken:** `<none is pre-approved for this row>`
- **ADR amendment accepted (by the maintainers or, for an engineering matter, the CTO session) before the dependent work package starts:** `<not applicable, or the ADR, amendment date and acceptance>`
- **Pre-approved by:** `<not applicable, or the ADR or PRD section 21 entry raised>`
- **Cleanup done and verified:** `<the answer, the exit status of verify-clean.sh and the table with one line per row, as experiments/TEMPLATE.md asks under "Cleanup done and verified">`

## Impact

Filled after the run.

- **What it means for the design:** `<in plain words>`

### Facts re-labelled

| Fact | Document and section | Was | Now | Date |
|---|---|---|---|---|
| `<fact>` | `<document and section>` | UNVERIFIED | VERIFIED | `<YYYY-MM-DD>` |

### Claims affected

| Claim in SEC 11 | Effect of this result |
|---|---|
| `<claim, or none>` | `<kept, narrowed or still not made>` |

### Documents updated

- [ ] The spike's row in IMPLEMENTATION_PLAN section 2 (status no longer "not run"), and any other table that lists it
- [ ] SA (section 14 and the affected section)
- [ ] SEC, and SEC 11 first if a claim is narrowed (AGENTS.md section 6)
- [ ] TM rows
- [ ] ADRs: the dated amendment, if a fallback was taken (plan 2.1 "Outcome")
- [ ] PRD, RISK_REGISTER, and PRD section 21 if the result is raised to maintainers

### Regression owner

- **Regression case ID:** REG-DEPS
- **Owner:** Release
