# ADR 0054: CI toolchain and tool set

## Status

Accepted 2026-12-13 (maintainers; PRD PD-101); proposed 2026-12-13. Admits, from its acceptance, the CI tools that ADR 0047 item 9 left to their own ADR: the toolchains, the coverage tool, the fuzzing tool and its test-only crates, the dependency policy tools, the GitHub Actions and how each tool is installed, and records which tools are not admitted. Pending spikes QA/S-2 (fuzz toolchain) and TM/SP-23 (reproducible builds) for the parts they gate. Where the 24-hour fuzz runs happen stays open in PRD OQ-57, and where T2 runs on macOS 27 is open in PRD OQ-97; this ADR decides neither. Carries a dated amendment of 2026-12-13 to ADR 0047 (item 9 points here), proposed with this ADR and accepted with it on 2026-12-13. The owed follow-ups listed in Consequences stay owed, each in its own pull request. Amended 2026-12-13 (see Amendment, acceptance): accepted with its pending conditions; further changes go in dated amendments. Amended 2026-12-20 (see Amendment, Keel check job; accepted with ADR 0058 on 2026-12-20, PRD PD-102): for the Keel pull request check job only, admits the pinned Keel reusable workflow, the actions it pins, the image programs `git` and `gh` for that job, and the `ubuntu-latest` label, and records the repository settings `/keel:setup` makes. No new security claim (SEC 11 unchanged). Amendment of 2026-12-20, Keel v0.2.0 (accepted by the maintainers on 2026-12-21): admits the Keel reusable workflow at commit `6420b50182222fd728dd08bf806211a75d10b565` in place of the old commit, from the merge of the pin move, and replaces the allowed-actions pattern with it. Amendment of 2026-12-21, Keel pin follows /keel:upgrade (accepted by the maintainers, PRD PD-107): the Keel check job's reusable workflow is at the commit that the `/keel:upgrade` pull request sets, with no amendment naming it, and the allowed-actions setting admits exactly the pattern `quiet-node/keel/.github/workflows/pr-check.yml@*`. Amendment of 2026-12-24, 24-hour fuzz runs and T2 on macOS 27 on hosted runners (accepted by the maintainers, PRD PD-131 and PD-132): the 24-hour fuzz gate runs as chained jobs on GitHub-hosted runners, the macOS 27 leg of T2 runs on the label `xcode-27`, and the owner's Mac is a fallback for neither. Where an earlier entry calls PRD OQ-57 or OQ-97 open, read: decided (PRD PD-131 and PD-132). Amendment of 2026-12-24, failing fuzz inputs, hosted corpora and the growth margin (accepted by the CTO session with its approval comment on the pull request that adds it, Proposed until then): the rule that failing inputs stay out of public logs, artifacts and caches holds for every hosted fuzz run and every other public place, the repository included, until the defect counts as fixed, which the amendment defines (the one exception is the pull request that fixes it, once the amendment allows it to be opened; how a defect of a released version of Kexat is fixed in private stays open in PRD OQ-188), hosted corpora hold only generated throwaway values and published test vectors of specifications, and the growth margin has a place of record. Amendment of 2026-12-24, extended on 2026-12-25, stub script tests of the spike folders (proposed; accepted with the CTO session's approval comment that names the head commit of its pull request, PRD PD-112): for one CI job on `macos-26` only, admits the image programs that the script tests of `F5-SP-6`, `F5-SP-1`, `QA-S-1`, `QA-S-5` and `TM-SP-27` call, each for its named use; `F3-S3` and `F2-S-5` stay out; admits the C compiler that the image ships as the linker of the pinned Rust toolchain on Linux. Amendment of 2026-12-25, tests of experiment code on Linux (proposed; accepted with the CTO session's approval comment that names the head commit of its pull request, PRD PD-112): for one CI job on `ubuntu-24.04`, admits `bash`, `python3` with its standard library, `perl`, `tar`, `gzip`, `truncate`, `sha256sum` and `shasum`, each for its named use in the script tests and the Python tests under `experiments/`; admits no `cargo` and no crate for it. Amendment of 2026-12-24, programs for the SQLCipher source comparison (accepted 2026-12-24 by the CTO session; it takes effect with the approval comment that names the head commit of the pull request that adds it): for the manual workflow of ticket #228 and the test of its checks only, admits the image programs `gpg` with `gpg-agent`, `gpgconf` with `gpg-connect-agent`, `make`, `cc`, `git`, `curl`, `tar` with `gzip`, and `sha256sum`, each for its named use. Amendment of 2026-12-25, `cargo` for the experiment crates of F2/S-6 and SA/S-12 (proposed; accepted with the CTO session's approval comment that names the head commit of its pull request, PRD PD-112): admits the `cargo` commands that write a lock file, fetch, build and test in two hosted jobs of their own, on `ubuntu-24.04` and `macos-26`, with the image programs `cc`, `ar`, `ranlib`, `xcrun`, `readelf` and `otool`, each for its named use; names `.github/experiment-crates.toml` on `main` as the file that admits a lock file, and sets the checks before each fetch and build; admits no package, which ADR 0044 does. Amendment of 2026-12-27, toolchain variable, order, advisories, folder names and macOS runner for the experiment crates of F2/S-6 and SA/S-12 (proposed; accepted with the CTO session's approval comment that names the head commit of its pull request, PRD PD-112): says how `RUSTUP_TOOLCHAIN` fits the variable rule of ADR 0044, holds the lock files and the entries to ADR 0044 where it is stricter, lets `{home}` and `{temp}` stand for two folders in the record of the reading, and takes a macOS runner only when a workspace is admitted. Amendment of 2026-12-27, `bash` for the test of the host script in the Linux job (proposed; accepted with the CTO session's approval comment that names the head commit of its pull request, PRD PD-112): adds that one use, so that the test can stop on a name with no stand-in. Amendment of 2026-12-27, script tests of F3-S3 and of the host scripts on macOS (proposed; accepted with the CTO session's approval comment that names the head commit of its pull request, PRD PD-112): shows for each of three tests the conditions of the ADR 0042 amendment of 2026-12-25, admits bash, perl, shasum, stat, seq and uuidgen of the macOS image for them, pins by checksum the scripts that they start, admits programs in the Linux job, among them `shasum` for the cases that pull request #323 adds to `test-check-report.sh`, withdraws `tar`, `gzip` and `truncate` from the tests of the Linux job that name them and do not call them, keeps `test-scripts.sh` out of the macOS job until a run on Linux stops it on a call with no stand-in, and runs all three in one macOS job with the stub script tests, on every pull request; no result is a spike result. Amendment of 2026-12-29, programs for the experiment SA/S-32: Proposed until the CTO session accepts it with an approval comment. Amendment of 2026-12-30, the linker of Rust programs on macOS (Proposed until the CTO session accepts it with an approval comment): `cc`, with the assembler and the linker that it calls, and `xcrun`, for the pinned toolchains in any job that this ADR allows to build Rust code, and two words of the amendment of 2026-12-29. Amendment of 2026-12-30, the package check (accepted by the maintainers, PRD PD-176): one job runs `cargo-deny` and `cargo-vet` before any job that compiles an outside package; sets the settings of both tools and a waiting time of 21 days for new versions, and lists what the check cannot find. Amendment of 2026-12-30, the lock-file job no longer takes the crate list (accepted by the maintainers): withdraws the amendment of 2026-12-27 on that list, and the folder `third_party/crypto-crates/lock/` is to be deleted in the next pull request. Amendment of 2026-12-31, libsodium for the check of the two seals (Proposed until the maintainers' approval is recorded on the pull request that adds it): one pinned Ubuntu package, unpacked and not installed, with `curl`, `sha256sum`, `dpkg-deb` and the `tar` that it starts, for one job of the harness workflow. Amendment of 2026-12-31, corrections to the libsodium amendment (Proposed until the CTO session accepts it with an approval comment): the script loads the unpacked file by its full path and only with its own pinned hash, the Wycheproof file is a part of the check, the canary item is covered, and what a green job shows is stated more narrowly. Read with the ADR 0044 amendment of 2026-12-31, packages are fetched by checksum (PRD PD-182): wherever this ADR, its main text included, speaks of vendored Rust packages, of `vendor/` or of its comparison, a fetch by checksum takes the place. Amended 2027-01-01 (see Amendment, the tools that read the built programs; Proposed until the CTO session's approval comment, PRD PD-112): `nm`, `otool`, `xcrun` and other programs of the image for the job `programs`. Amended 2027-01-01 (see Amendment, a second SQLCipher for the known-answer file; accepted 2027-01-01 by the maintainers): two packages of Ubuntu 24.04 for one run, which may be repeated only after a technical failure. Amendment of 2027-01-01, programs for the release and the installer of Kexat 0.0.1 (Proposed until the CTO session accepts it with an approval comment). Amendment of 2027-01-01, a typed password in the jobs that make a vault (Proposed until the CTO session accepts it with an approval comment). Amendment of 2027-01-02, a nightly compiler for the item check (Proposed until the CTO session accepts it with an approval comment). Amendment of 2027-01-02, the package files of a release (Proposed in the same way).

## Date

2026-12-13

## Context and problem

The test plan sets gates that need tools: coverage floors of 95 percent for decision logic and 85 percent elsewhere (PD-54 (b)), measured as line and branch coverage (TESTING_STRATEGY RG-01); fuzzing on every pull request, nightly, weekly and per release candidate (TESTING_STRATEGY section 2 cadence, RG-04); dependency and licence policy (ADR 0044, IMPLEMENTATION_PLAN 3.4 and 9.2); secret-leak scans (PD-54); and a reproducible-build comparison (ADR 0027, RG-09, IMPLEMENTATION_PLAN 9.3). None of these records names a tool beyond `cargo-fuzz`, `cargo-deny` and `cargo-vet`, and ADR 0047 item 9 says each CI tool is admitted by its own ADR when first needed (AGENTS.md section 3 rule 5).

One gate cannot be met on the stable Rust toolchain: no tool measures branch coverage on stable Rust, and `cargo-fuzz` needs a nightly compiler (Evidence). Without a record, each CI change would pick its tools and their install method on its own, which rule 5 does not allow. This ADR names the tool set once, with the reason, version, licence and install method of each, so that the M1 CI work builds on a decision.

## Requirements and constraints

- AGENTS.md section 3 rule 5: no third-party build-time code beyond audited dependency build scripts and proc macros; every admitted item has a pinned version, a written reason, a second reviewer and a licence check; adding to an allowlist is an ADR. ADR 0044: the runtime crate allowlist, `cargo-deny` and `cargo-vet`, audited `build.rs` and proc macros, offline builds from vendored sources.
- PD-46 and ADR 0042: zero budget; free hosted runners on the public repository (PD-96). PD-54: coverage of at least 95 percent for decision logic and 85 percent elsewhere, fuzzing with `cargo-fuzz` and a 24-hour zero-crash gate, secret-leak scans, reproducible builds, no silent exceptions.
- TESTING_STRATEGY: RG-01 (line and branch coverage), RG-04 (24 hours per target group in two runs, host and schedule PRD OQ-57), RG-09 and RG-10 (fuzz and test tools never in a release artifact), the cadence table of section 2 (5 minutes per target on pull requests, 1 hour per target nightly, 8 hours per target group weekly, 24 hours per target group per release candidate).
- IMPLEMENTATION_PLAN 3.4 and 3.5: dependency rules and the build flags; 9.2: checks on every pull request; 9.3: two CI builds of the tag compared unsigned; 10.2: the T2 matrix on macOS 15, 26 and 27.
- ADR 0027: third-party actions pinned by commit SHA; releases built from a tag; unsigned outputs of two CI builds compared. ADR 0047: harness paths (item 7), maintainer approval for harness paths, the one-concern rule, the single required aggregator check (item 1).
- AGENTS.md section 7.5: Swift 6 language mode with strict concurrency checking; no force unwraps or `try!` on decoded data; no `print`-family calls on secret-bearing values. IMPLEMENTATION_PLAN DP-11: the extension is plain JavaScript with no npm, no bundler and no build-time code.
- PD-58: no personal names and no working notes in the repository.

## Options considered

1. **A pinned stable toolchain for everything that builds or ships, a separately pinned dated nightly for branch coverage and fuzzing only, a small set of tools installed from verified release binaries (or, for `cargo-fuzz` alone, built with `cargo install --locked`), and in-house checks where a tool would add third-party code for little gain (chosen).**
2. **Stable only, with region coverage instead of branch coverage:** no nightly at all, but RG-01 names branch coverage and `cargo-fuzz` needs nightly, so this lowers one gate and drops another. Rejected.
3. **Nightly for all builds and tests:** one toolchain, but release artifacts would be built by an unstable compiler, and every nightly bump would touch the shipped code. Rejected.
4. **Tools installed through `taiki-e/install-action` and vendor actions such as `EmbarkStudios/cargo-deny-action`:** less setup, checksum checks built in, but third-party code runs inside the gate on every job, and the action's manifests lag upstream releases (Evidence). Rejected.

## Trade-off analysis

The nightly is the cost of meeting RG-01 and the fuzz gate as written. Confining it to two measuring jobs keeps every shipped artifact on the stable compiler. It does not make the nightly harmless: a nightly defect, or a difference between how the nightly and the stable compiler build the same source, can give a coverage number or a fuzz result that does not hold for the shipped build, and so let a defect ship. This residual is recorded in the risk register (R-96).

Installing tools from upstream release binaries with a committed SHA-256 costs a little setup per tool and a manual step at each version bump, and it keeps the third-party code in a CI job to the tool itself. Where upstream publishes no checksum, a hash computed at admission is trust on first use: it proves the file has not changed since admission, not that the file at admission was genuine. Building with `cargo install --locked` runs the tool's dependency build scripts on the CI runner; it is used for `cargo-fuzz` only. In-house checks (the per-crate coverage threshold, the Swift `print` check, the extension checks, the added-lines secret scan) need their own tests, but each is a small standard-library script under the project's own review, against a third-party tool that would bring its own release and supply-chain surface.

## Security and operational implications

### 1. Scope: what a CI tool is

- **CI tool.** A program that a workflow installs onto a runner beyond what the pinned runner image provides, plus every GitHub Action a workflow uses and every third-party crate that only the test-only `fuzz/` crate links. Each one is admitted by this ADR (item 12), once it is accepted, or by an amendment of it or its own ADR.
- **Image programs.** Only the programs of the pinned runner image named here, and in the table of item 12, are admitted, each for the use given: `git` (checkout, history reads by the harness checks, and the repositories the hook tests build); `bash` (workflow steps, `.claude/hooks/test-hooks.sh` and the hooks it runs); `jq` (the `required` aggregator job of `.github/workflows/harness.yml`; reading the hook input and writing the hook reply in `.claude/hooks/commit-checks.sh` and `.claude/hooks/stop-checks.sh`, and reading `cargo metadata` output in the stop hook; building hook inputs and reading hook replies in `test-hooks.sh`); `python3` with its standard library only (the harness checks under `.github/scripts/` and their tests, and the in-house scripts of this ADR); `rustup` with `cargo`, as the bootstrap that installs the pinned toolchains of item 2, and `cargo` also for the calls the hook tests make on `main` today: `cargo generate-lockfile` and `cargo fmt` in `test-hooks.sh`, and, through the hooks it runs, `cargo fmt --all --check` and `cargo check --workspace --all-targets --locked` (commit hook) and `cargo metadata --no-deps --format-version 1 --locked`, `cargo clippy --workspace --all-targets --locked` and `cargo test --workspace --locked` (stop hook); the base utilities the image ships, as one named group: the POSIX shell utilities (for example `cat`, `mkdir`, `ln`, `grep`, `sed`, `awk`, `mktemp`; on `main` today the hook tests and hooks also call `sh`, `chmod`, `cksum`, `cmp`, `cp`, `dirname`, `env`, `find`, `fold`, `head`, `iconv`, `ls`, `od`, `rm`, `sleep`, `sort`, `tail`, `tr` and `wc`) plus `base64`, `pgrep` and `pkill`, which `test-hooks.sh` calls and POSIX does not define; `curl`, `tar` and `sha256sum` (Linux) or `shasum` (macOS) to download, unpack and check the tools of item 6; a C and C++ compiler, for the two build-time code paths of item 4 and for the dependency build scripts that rule 5 already allows (for example the bundled SQLCipher build); and, on macOS images, `xcodebuild` with the Swift toolchain it carries and `swift-format` as bundled (item 9). Any other image program used by a workflow (for example `gh`, `node`, `npm` or `docker`) needs an amendment of this ADR first.
- **Versions are not pinned.** The versions of these programs come with the image build, and a label does not pin the image build (item 11), so a program can change version under a job without any change in the repository. The risk is a check or build that silently behaves differently, or a regression in the program itself. A gate that depends on a version guards itself: the Rust toolchains by their pin files, which `rustup` installs exactly; every other program by a version assertion step in the workflow that fails closed on a mismatch with a committed expected value (for example the Xcode version that IMPLEMENTATION_PLAN 3.5 pins, or the `python3` minimum the harness scripts need). The image build is recorded in each run's log by GitHub.
- **Go for the age cross-check.** The test build of the pinned Go age reference binary (ADR 0045, IMPLEMENTATION_PLAN 3.1) needs a Go toolchain, which this ADR does not admit. The change that writes the age cross-check job amends this ADR to name Go, either as an image program or as a CI tool installed under item 6.

### 2. Toolchains

- **Stable.** The pinned stable toolchain in `rust-toolchain.toml` (a harness path, ADR 0047 item 7) builds and tests every crate and is the only toolchain that ever produces a release artifact. The release builds of IMPLEMENTATION_PLAN 9.3 read only that file.
- **Nightly.** A second, separately pinned, dated nightly toolchain is admitted for exactly two uses: branch-coverage measurement (item 3) and fuzzing (item 4). It never builds anything that ships. Its date is pinned in one file under an existing harness path of ADR 0047 item 7, so a bump is a harness pull request that changes nothing else and needs maintainer approval. The date and the components it lists are set by the harness change that first needs it: the fuzz spikes of M0 (QA/S-2, F2/S-1), or at the latest the CI change at M1.
- **Install.** Both toolchains are installed by `rustup` from the official Rust distribution, reading the pinned files. Whether the hosted runner images ship `rustup` is UNVERIFIED and is checked when the workflow is written; if they do not, installing `rustup` itself needs an amendment of this ADR.
- **Failure.** A pinned nightly that no longer installs or no longer builds fails the coverage and fuzz jobs closed; the aggregator check of ADR 0047 then blocks every merge. The recovery is a harness pull request that moves the pin to a working date. No job falls back to an unpinned or newer toolchain.

### 3. Coverage (RG-01, PD-54)

- **Tool.** `cargo-llvm-cov` with branch coverage, run on the pinned nightly, because branch coverage requires nightly (Evidence).
- **Thresholds.** PD-54 (b) sets 95 percent for decision logic and 85 percent elsewhere; RG-01 applies them to line and branch coverage. Enforcing them per crate is this ADR's method: any crate that contains decision logic takes the 95 percent floor for its whole line and branch count, and a crate that mixes decision logic with other code is never treated as "elsewhere". The tool has threshold flags for lines, functions and regions but none for branches, so an in-house script that uses only its language's standard library reads the exported JSON per crate and fails the job below the floor. The script and its tests live under an existing harness path. The map that marks each crate as containing decision logic or not does not exist yet; it is written with the Cargo workspace at M1 and is itself gate evidence (ADR 0047 item 6).
- **Exclusions.** Any excluded file is listed with a written reason that reviewers see (PD-54 (d)); the exclusion list sits beside the script.
- **Not admitted.** `cargo-tarpaulin`: branch coverage is not implemented, and its default Linux engine is x86_64 only. `grcov`: it converts coverage data and adds no measurement over what `cargo-llvm-cov` already exports.

### 4. Fuzzing (RG-04, F2/S-1, QA/S-2)

- **Tool.** `cargo-fuzz` with `libfuzzer-sys` on the pinned nightly. All fuzz targets live in the `fuzz/` crate (IMPLEMENTATION_PLAN 3.1), which is test-only and never linked into a product binary; RG-10 scans release artifacts for fuzz tools.
- **Test-only crates.** `libfuzzer-sys`, its non-optional dependency `arbitrary`, its build dependency `cc` and their transitive crates are admitted for `fuzz/` only. The `arbitrary-derive` feature is not enabled, so no proc macro enters through `arbitrary`. The fuzz tree gets the same supply-chain handling as the product tree: locked and built offline from vendored sources as IMPLEMENTATION_PLAN 3.5 sets for every build, covered by `cargo-deny`, `cargo-vet` and the allowlist check, and recorded in a clearly separate test-only list in the allowlist files (ADR 0044). `libfuzzer-sys` and the libFuzzer sources never appear in the dependency graph of a product crate (`check-deps`, IMPLEMENTATION_PLAN 3.4). A crate of this tree that the product tree also uses (for example `libc`, on the ADR 0044 allowlist, or `cc` if the bundled SQLCipher build uses it, UNVERIFIED) follows the product rules there: this ADR admits crates for `fuzz/` only and admits nothing for the product. The resolved versions of `arbitrary`, `cc` and the tree are UNVERIFIED until that audit.
- **Build-time code paths admitted.** Exactly two, each with its audit:
  - *The `libfuzzer-sys` build script and the `cc` tree, inside `fuzz/`.* The build script compiles the vendored libFuzzer C++ sources with `cc`. The `build.rs` of `libfuzzer-sys` and of every crate in its tree is audited before the pin is accepted, as ADR 0044 requires for every dependency build script; nothing in the tree fetches code at build time. `CUSTOM_LIBFUZZER_PATH` is forbidden in every job (the fuzz workflow fails if it is set), because it makes the build script link a prebuilt library from outside the vendored sources. For product builds, the statement of ADR 0045 and ADR 0027 that SQLCipher is the only C compiled at build time is unchanged.
  - *The dependency build scripts run by `cargo install --locked cargo-fuzz` on a runner.* They run in a job that builds no release artifact, and their output is the `cargo-fuzz` binary, which builds and runs fuzz targets only. Audit: `cargo-fuzz`'s own lock file is used as published at the pinned version; its tree is not audited by `cargo-vet` (stated residual, item 6).
- **Sanitizers.** Which sanitizers each fuzz run uses is not set here; QA/S-2 confirms what works on each runner, and the fuzz workflow records it.
- **Schedule on hosted runners.** A hosted job runs at most 6 hours (Evidence). 5 minutes per target on pull requests and 1 hour per target nightly fit in one job each. The weekly run of 8 hours per target group exceeds the cap and is split into chained jobs (for example two of 4 hours), with the corpus handed over between segments by `actions/upload-artifact` and `actions/download-artifact` (item 6). `actions/cache` may keep the corpus between runs of fuzz jobs. Cache entries unused for 7 days are removed and a repository holds 10 GB by default (Evidence).
- **Missed scheduled runs.** A scheduled job that does not run, because it was dropped under load or because scheduled workflows were disabled after 60 days without repository activity, must be detectable: the pull-request workflow fails when the last successful scheduled fuzz run is older than a stated age. The age and the check are designed in the fuzz workflow change.
- **24-hour release-candidate runs (PRD OQ-57, not decided here).** RG-04 asks for 24 hours per target group in two runs: (a) in process with `cargo-fuzz` and sanitizers, and (b) in T2 against the candidate's binaries over their real sockets. Two options, for OQ-57 to choose between:
  - *Hosted.* Each target group runs as at least 5 chained segments of under 6 hours with the corpus handed over. For the 15 target groups of RG-04 (FZ-01 to FZ-11 and FZ-13 to FZ-16) run (a) is about 360 job-hours; run in parallel it holds 15 of the 20 job slots for about 25 hours of wall time, leaving 5 for pull-request CI. Run (b) needs macOS runners, of which at most 5 run at once, so 15 target groups take at least about 72 hours of wall time and hold every macOS slot. This arithmetic is derived from the limits in the Evidence, not measured.
  - *Local.* The runs happen on the project's one Mac in the separate test account (PD-46), which also hosts T3, the spikes and daily use, as the OQ-57 text describes.
- **Install.** `cargo-fuzz` publishes no checksum and no Apple-silicon binary, so it is built with `cargo install --locked` at the pinned version on every runner.

### 5. Dependency policy

`cargo-deny` (licences, advisories, sources, duplicate and banned crates) and `cargo-vet` (every crate audited or exempted with a reason) run on every pull request, over the product tree and the fuzz tree, as ADR 0044 and IMPLEMENTATION_PLAN 9.2 item 4 require. Both are installed from upstream release binaries checked against the SHA-256 files upstream publishes. The vendor action `EmbarkStudios/cargo-deny-action` is not admitted (item 6).

### 6. Installing tools

- **Actions.** First-party `actions/*` actions only, each named in the table of item 12: `actions/checkout`, `actions/cache`, `actions/upload-artifact` and `actions/download-artifact`, each pinned by full commit SHA (ADR 0027). No third-party GitHub Action is admitted. Any other action, first-party included (for example an attestation action that the release workflow of ADR 0027 may need), is admitted by an amendment of this ADR when first needed.
- **No cache in release jobs.** `actions/cache` is never used in a job that builds a release artifact, because a cache entry can be written by another job, including one that ran third-party build scripts, and would then feed the release build.
- **Release binaries.** Each tool is downloaded from its upstream release at a pinned version and checked against a SHA-256 committed in the repository, under an existing harness path; a mismatch fails the job. At admission, the committed value is checked against what upstream publishes, in this order of preference: an artifact attestation (verified, for example, with `gh attestation verify` against the upstream repository), then the asset digest GitHub shows for the release, then an upstream checksum file. Where upstream publishes none of these, the hash is computed once at admission from the downloaded file and committed; that is trust on first use, a stated residual.
- **`cargo install --locked`.** Allowed for `cargo-fuzz` only, the one tool with no binary for every runner (item 4).
- **Failure.** A release asset that is missing, or whose hash does not match, fails the affected job closed; the aggregator check of ADR 0047 then blocks merges. The recovery is a harness pull request that bumps the pin and the hash. No job falls back to another version or another source.
- **Not admitted.** `taiki-e/install-action` and vendor actions: they put third-party code inside the gate on every job, and the install action's manifests lag upstream (on 2026-12-13 it listed `cargo-vet` 0.10.4 against upstream 0.10.5, and it does not list `cargo-fuzz`).

### 7. Secret scanning

- **Controls now.** The in-house added-lines scan of the harness CI workflow (`.github/scripts/check_secrets.py`, standard library only), plus GitHub secret scanning and push protection switched on with the going-public checklist (ADR 0047 item 10). Secret scanning runs free on public repositories (VERIFIED in ADR 0047); push protection on a public Free repository is UNVERIFIED (Evidence). That is resolved when push protection is switched on with the checklist; if it is not available, the added-lines scan and secret scanning remain the controls and this ADR is amended to say so.
- **Not admitted.** `gitleaks`: its upstream states it is feature complete and that future releases are security patches only. Its successor, `Betterleaks`, has not been checked in detail (rule format, allowlists, compatibility), so it is UNVERIFIED. `trufflehog`: AGPL-3.0, with a commercial edition sold by its vendor, and a verification step that calls third-party services (`--no-verification` turns it off; whether it is on by default is UNVERIFIED).
- **Limit.** A pattern scan misses secrets with no known pattern, encoded or split values and secrets in binary files. The plaintext-spill scans of TESTING_STRATEGY (SC-01) are separate and unchanged.

### 8. Reproducible builds (ADR 0027, RG-09, TM/SP-23)

- **Method.** The flags already in IMPLEMENTATION_PLAN 3.5 and 9.3: `--remap-path-prefix`, a fixed `SOURCE_DATE_EPOCH`, `cargo build --locked --offline` from `vendor/`, and the same pinned stable toolchain for both builds, with no `actions/cache` (item 6). The two builds are separate CI runs of the same tag; their unsigned outputs are compared by SHA-256, and a mismatch stops the release (IMPLEMENTATION_PLAN 9.3). Cargo's `trim-paths` option is unstable and is not used, since release builds use stable only.
- **Not admitted.** `diffoscope`: a debugging aid for finding why two outputs differ, licensed GPL-3+, and not needed for the pass or fail decision, which is the hash comparison.
- **macOS.** Which steps of a macOS build are nondeterministic (for example linker identifiers, code signatures, timestamps, debug-symbol bundles) is UNVERIFIED and is resolved by TM/SP-23.

### 9. Swift app

- **Lint.** `swift-format` as bundled with the pinned Xcode toolchain (run as `swift format lint`), with the opt-in rules `NeverForceUnwrap` and `NeverUseForceTry` enabled in the repository's `.swift-format` configuration. Neither rule applies to test code. `NeverForceUnwrap` raises a warning, not an error, and lint warnings do not fail a run by default, so the lint runs with `--strict`, which upstream documents as making warnings exit non-zero (Evidence). Whether the swift-format bundled with the pinned Xcode has the same flag is UNVERIFIED and is confirmed when the Swift workflow is written; if it does not, the job fails on any lint finding in the tool's output.
- **`print` family.** swift-format has no rule against `print`, so an in-house check fails on `print`, `NSLog`, `dump` and `debugPrint` in app sources (AGENTS.md section 7.5).
- **Not covered by a tool.** `as!`, `fatalError` and `precondition` on decoded data (AGENTS.md section 7.5) stay with review and tests; no tool admitted here checks them.
- **Strict concurrency.** Swift 6 language mode with strict concurrency checking, with warnings treated as errors, set through the Xcode build settings. The exact setting names are UNVERIFIED and are confirmed when the app project is created.
- **Not admitted.** `SwiftLint`: third-party code whose only use here would be a `print` ban that the in-house check covers; its releases publish no checksum except for the Bazel archive.

### 10. Chrome extension

No third-party JavaScript tool is admitted now. In-house checks cover the stated rules of DP-11 and ADR 0052: the manifest's permissions match an allowlist, and the extension tree holds no `package.json`, no `node_modules`, no minified script and no third-party script. Whether a linter (for example Biome or Deno) is admitted is decided when the extension work package (WP-6) starts.

### 11. Runners

- **Labels.** Jobs use pinned image labels, never `-latest`: `ubuntu-24.04` and `macos-26` (Apple silicon) for build, T1 and tool jobs, and the hosted label of each macOS version the T2 matrix runs on hosted runners (`macos-15`, `macos-26`).
- **Stated limit, macOS 27.** Hosted runners offer no macOS 27 image today (Evidence), so hosted jobs cannot cover the macOS 27 leg of the T2 matrix (IMPLEMENTATION_PLAN 10.2, M2). Where T2 on macOS 27 runs is not decided here; it is PRD OQ-97. The matrix is unchanged. T3 is not a hosted tier (PD-54).
- **Limit of a label.** A label pins the operating system's major version, not the image build; the image changes underneath it. How the release builds meet the "pinned images" of IMPLEMENTATION_PLAN 9.3 is part of TM/SP-23.
- **Free plan limits.** Standard hosted runners are free on public repositories; at most 20 concurrent jobs, of which at most 5 are macOS; 6 hours per job and 35 days per workflow run. Scheduled workflows run only from the default branch and are disabled after 60 days without repository activity (item 4 requires that a missed scheduled fuzz run is detected).

### 12. Tool table

The last column records the admission checks of AGENTS.md section 3 rule 5: a pinned version (with a committed SHA-256 for a downloaded binary), the written reason (the item of this ADR), the licence check (every tool runs in CI and is never linked into a shipped artifact, so its licence places no term on Kexat's AGPL-3.0 distribution) and the second reviewer, which applies when the pull request that carries this ADR, or a later pin bump, is reviewed.

| Tool | Version | Licence | Used for | Runs on | Install method | Rule 5 checks |
|---|---|---|---|---|---|---|
| Runner image programs: `git`, `bash`, `jq`, `python3` (standard library only), `rustup` with `cargo`, the base utilities group (POSIX shell utilities plus `base64`, `pgrep`, `pkill`), `curl`, `tar`, `sha256sum` or `shasum`, a C and C++ compiler; on macOS, `xcodebuild` with its Swift toolchain and the bundled `swift-format` | Not pinned: each comes with the image build, which the label does not pin (item 1) | Per program as shipped in the image; none is linked into a shipped artifact, while the compilers and the Xcode toolchain build the product | Each for the use item 1 gives it, and no other | The jobs that need it | Provided by the image | Named with its use in item 1; version asserted by a fail-closed workflow step where a gate depends on it (item 1); any other image program needs an amendment; second reviewer at review |
| Rust stable toolchain | As pinned in `rust-toolchain.toml` (1.100.1 on 2026-12-13) | MIT OR Apache-2.0 (UNVERIFIED, recalled) | Every build and test; the only toolchain for release artifacts | Linux and macOS runners, developer machines | `rustup` from the official Rust distribution | Pinned in `rust-toolchain.toml`; reason: item 2; licence checked at admission; second reviewer at review |
| Rust nightly toolchain | One dated nightly, pinned in one harness-path file (date set by the first change that needs it) | MIT OR Apache-2.0 (UNVERIFIED, recalled) | Branch coverage and fuzzing only | Linux and macOS runners | `rustup` from the official Rust distribution | Pinned by date; reason: item 2; never builds a shipped artifact; second reviewer at review |
| `cargo-llvm-cov` | 0.9.4 | Apache-2.0 OR MIT | Line and branch coverage per crate, exported as JSON | Linux and macOS runners | Upstream release binary; committed SHA-256 checked at admission against the release's artifact attestation | Pinned 0.9.4 plus committed SHA-256; reason: item 3; permissive, CI only; second reviewer at review |
| `cargo-fuzz` | 0.13.2 | MIT OR Apache-2.0 | Builds and runs the fuzz targets | Linux x86_64 and macOS Apple-silicon runners | `cargo install --locked` at the pinned version (no Apple-silicon binary, no checksum file) | Pinned 0.13.2 with `--locked`; reason: item 4; permissive, CI only; second reviewer at review |
| `libfuzzer-sys` | 0.4.13 (version on the upstream main branch; the resolved release is pinned in the fuzz lock file at admission) | (MIT OR Apache-2.0) AND NCSA | libFuzzer engine linked into fuzz targets only; build script of item 4 | Fuzz jobs only | Cargo, locked and offline from vendored sources | Pinned in the fuzz lock file; reason: item 4; permissive, linked only into fuzz targets that are never distributed; `build.rs` audit; second reviewer at review |
| `arbitrary` (dependency of `libfuzzer-sys`) | Requirement 1 (1.5.0 on the upstream main branch); resolved version pinned at admission; `derive` feature off | MIT OR Apache-2.0 | Structured fuzz input for fuzz targets | Fuzz jobs only | Cargo, locked and offline from vendored sources | Pinned in the fuzz lock file; reason: item 4; permissive; audited by `cargo-vet`; second reviewer at review |
| `cc` (build dependency of `libfuzzer-sys`) | Requirement 1.0.83 or later with feature `parallel`; resolved version pinned at admission | MIT OR Apache-2.0 | Compiles the vendored libFuzzer C++ in the `libfuzzer-sys` build script | Fuzz jobs only | Cargo, locked and offline from vendored sources | Pinned in the fuzz lock file; reason: item 4; permissive; audited with its tree by `cargo-vet`; second reviewer at review |
| `cargo-deny` | 0.22.3 | MIT OR Apache-2.0 | Licences, advisories, sources, bans | Linux (`x86_64-unknown-linux-musl`) and macOS (`aarch64-apple-darwin`) runners | Upstream release binary checked against the published `.sha256` | Pinned 0.22.3 plus committed SHA-256 matched to upstream; reason: item 5; permissive, CI only; second reviewer at review |
| `cargo-vet` | 0.10.5 | Apache-2.0/MIT | Audit or exemption of every crate | Linux (`x86_64-unknown-linux-gnu`) and macOS (`aarch64-apple-darwin`) runners | Upstream release binary checked against the published `.sha256` | Pinned 0.10.5 plus committed SHA-256 matched to upstream; reason: item 5; permissive, CI only; second reviewer at review |
| `swift-format` | As bundled with the pinned Xcode (Xcode 26.6 is the `macos-26` image default; the bundled swift-format version is recorded at M1, UNVERIFIED) | Apache-2.0 | Swift lint with `NeverForceUnwrap` and `NeverUseForceTry`, in strict mode | macOS runners | Bundled with the Xcode toolchain; no download | Pinned with the Xcode version; reason: item 9; permissive, CI only; second reviewer at review |
| `actions/checkout`, `actions/cache`, `actions/upload-artifact`, `actions/download-artifact` | Pinned by full commit SHA at admission | MIT | Checkout; caching outside release jobs; corpus hand-over between fuzz segments | Every job (cache never in a release job) | Referenced by commit SHA in the workflows | Pinned by commit SHA; reason: item 6; MIT, CI only; second reviewer at review |

## Evidence

All facts below were read from the cited primary source on 2026-12-13 unless marked otherwise.

- `cargo-llvm-cov` 0.9.4, released 2026-12-06. The README says branch coverage "is currently optional and requires nightly" and marks `--branch` unstable; tracking issue 8 is open. It has `--fail-under-lines`, `--fail-under-functions`, `--fail-under-regions` and `--fail-under-file-lines` and no branch threshold flag; per-crate runs with `-p`, export with `--json` or `--lcov`, and `--ignore-filename-regex` exist. Prebuilt binaries for Linux and macOS are published; no checksum file is in the asset list. VERIFIED 2026-12-13, https://github.com/taiki-e/cargo-llvm-cov
- `cargo-llvm-cov` licence "Apache-2.0 OR MIT" (package manifest). VERIFIED 2026-12-13, https://raw.githubusercontent.com/taiki-e/cargo-llvm-cov/main/Cargo.toml . The 0.9.4 release is marked immutable, the GitHub API lists a SHA-256 digest for each asset, and two artifact attestations exist for the `aarch64-apple-darwin` asset's digest. VERIFIED 2026-12-13 through the GitHub REST API (`repos/taiki-e/cargo-llvm-cov/releases/tags/v0.9.4` and `repos/taiki-e/cargo-llvm-cov/attestations/sha256:<digest>`). That every asset needed here carries an attestation: UNVERIFIED, checked at admission.
- Rust branch coverage uses `-C instrument-coverage` with `-Zcoverage-options=branch`, an unstable flag, so nightly; the default level is `block`. VERIFIED 2026-12-13, https://github.com/rust-lang/rust/blob/master/src/doc/unstable-book/src/compiler-flags/coverage-options.md . No tool gives branch coverage on stable Rust: VERIFIED 2026-12-13 against the sources in this list.
- `cargo-tarpaulin` 0.38.1, released 2026-12-07, Apache-2.0: help text `-b, --branch  Branch coverage: NOT IMPLEMENTED`; default Linux engine ptrace, x86_64 only. VERIFIED 2026-12-13, https://github.com/xd009642/tarpaulin
- `grcov` 0.10.9, released 2026-11-24, MPL-2.0: a `--branch` flag parses branch data; it converts data and does not instrument. VERIFIED 2026-12-13, https://github.com/mozilla/grcov . That it adds nothing over `cargo-llvm-cov` here is an inference, not a fetched fact.
- `cargo-fuzz` 0.13.2, released 2026-06-09. The README says libFuzzer works only on x86-64 and AArch64 on Unix-like systems, "also needs a nightly compiler" and needs a C++11 compiler. The Rust Fuzz book lists x86-64 Linux, x86-64 macOS and Apple-silicon macOS. Release assets are x86_64 Linux (musl), x86_64 macOS and x86_64 Windows only, with no checksum file. VERIFIED 2026-12-13, https://github.com/rust-fuzz/cargo-fuzz and https://rust-fuzz.github.io/book/cargo-fuzz/setup.html . Licence "MIT OR Apache-2.0" (package manifest). VERIFIED 2026-12-13, https://raw.githubusercontent.com/rust-fuzz/cargo-fuzz/main/Cargo.toml . Running the x86_64 macOS binary under Rosetta: UNVERIFIED.
- `libfuzzer-sys` 0.4.13 on the main branch, licence "(MIT OR Apache-2.0) AND NCSA"; dependency `arbitrary` version "1", not optional; build dependency `cc` 1.0.83 with feature `parallel`; feature `arbitrary-derive` enables `arbitrary/derive`. Its `build.rs` compiles the vendored libFuzzer sources with `cc`, fetches nothing from the network, and, when `CUSTOM_LIBFUZZER_PATH` is set, links a prebuilt libFuzzer from that path instead (with `CUSTOM_LIBFUZZER_STD_CXX` choosing the C++ library). VERIFIED 2026-12-13, https://raw.githubusercontent.com/rust-fuzz/libfuzzer/main/Cargo.toml and https://raw.githubusercontent.com/rust-fuzz/libfuzzer/main/build.rs
- `arbitrary` 1.5.0 on the main branch, licence "MIT OR Apache-2.0"; its only dependency, `derive_arbitrary`, is optional behind the `derive` feature. VERIFIED 2026-12-13, https://raw.githubusercontent.com/rust-fuzz/arbitrary/main/Cargo.toml
- `cc` licence "MIT OR Apache-2.0" (workspace licence in the upstream main-branch manifest). VERIFIED 2026-12-13, https://raw.githubusercontent.com/rust-lang/cc-rs/main/Cargo.toml . The versions that resolve for `arbitrary`, `cc` and the transitive tree, and whether the bundled SQLCipher build also uses `cc`: UNVERIFIED until the M1 audit.
- Stable-toolchain fuzzing alternatives, not chosen: `afl.rs` (Apache-2.0; whether it needs nightly UNVERIFIED); `bolero` 0.13.7 (MIT; which engines work on stable UNVERIFIED); `proptest` complements fuzzing but is not coverage-guided (UNVERIFIED, recalled). Source for `afl.rs`: https://github.com/rust-fuzz/afl.rs . None of these points is relied on.
- Whether libFuzzer can use several cores in one job (`-jobs`, `-workers`): UNVERIFIED (recalled); the hosted arithmetic of item 4 does not rely on it.
- Hosted runners: "Use of the standard GitHub-hosted runners is free and unlimited on public repositories"; 6 hours per job, 35 days per workflow run; Free plan, 20 concurrent jobs of which at most 5 macOS; labels `ubuntu-24.04`, `ubuntu-22.04`, `ubuntu-26.04`, `macos-15`, `macos-26` (Apple silicon, M1, 3 cores, 7 GB), `macos-15-intel`, `macos-26-intel`; `macos-latest` maps to macOS 26 arm64. VERIFIED 2026-12-13, https://docs.github.com/en/actions/reference/limits , https://docs.github.com/en/actions/reference/runners/github-hosted-runners , https://github.com/actions/runner-images
- No macOS 27 label in the hosted runner label list (labels listed: `macos-latest`, `macos-15`, `macos-26`, `macos-15-intel`, `macos-26-intel`). VERIFIED 2026-12-13 by absence, https://docs.github.com/en/actions/reference/runners/github-hosted-runners . When a hosted macOS 27 image will exist: UNVERIFIED.
- macOS 26 arm64 image: Xcode 26.6 default. VERIFIED 2026-12-13, https://raw.githubusercontent.com/actions/runner-images/main/images/macos/macos-26-arm64-Readme.md . The Swift compiler version inside each Xcode: UNVERIFIED.
- Which of the image programs named in item 1 each pinned image provides, `rustup` included, and in which versions: UNVERIFIED, checked when each workflow is written (items 1 and 2). The harness workflow on `main` already runs `python3` and `jq` from the image and calls no `gh` command. Go is not admitted (item 1).
- Scheduled workflows: "In a public repository, scheduled workflows are automatically disabled when no repository activity has occurred in 60 days"; they run from the default branch only. VERIFIED 2026-12-13, https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows
- Caches: entries not accessed for 7 days are removed; 10 GB per repository by default. VERIFIED 2026-12-13, https://docs.github.com/en/actions/reference/workflows-and-actions/dependency-caching
- Third-party actions should be pinned to a full-length commit SHA. VERIFIED 2026-12-13, https://docs.github.com/en/actions/reference/security/secure-use
- `actions/checkout`, `actions/cache`, `actions/upload-artifact` and `actions/download-artifact` are each under "The MIT License (MIT)". VERIFIED 2026-12-13, the `LICENSE` file on the main branch of each repository (https://github.com/actions/checkout , https://github.com/actions/cache , https://github.com/actions/upload-artifact , https://github.com/actions/download-artifact).
- `cargo-deny` 0.22.3, released 2026-12-03; assets for `aarch64-apple-darwin`, `aarch64-unknown-linux-musl`, `x86_64-unknown-linux-musl` and Windows, each with a `.sha256`; no `x86_64-apple-darwin` asset. `EmbarkStudios/cargo-deny-action` v2.1.5 exists. VERIFIED 2026-12-13, https://github.com/EmbarkStudios/cargo-deny and https://github.com/EmbarkStudios/cargo-deny-action . Licence "MIT OR Apache-2.0" (package manifest). VERIFIED 2026-12-13, https://raw.githubusercontent.com/EmbarkStudios/cargo-deny/main/Cargo.toml
- `cargo-vet` 0.10.5, released 2026-12-11; assets for `x86_64-unknown-linux-gnu`, `aarch64-apple-darwin`, `x86_64-apple-darwin` and Windows, each with a `.sha256`, plus `sha256.sum`; documented install `cargo install --locked cargo-vet`. VERIFIED 2026-12-13, https://github.com/mozilla/cargo-vet and https://raw.githubusercontent.com/mozilla/cargo-vet/main/book/src/install.md . Licence "Apache-2.0/MIT" (package manifest). VERIFIED 2026-12-13, https://raw.githubusercontent.com/mozilla/cargo-vet/main/Cargo.toml
- `taiki-e/install-action` v2.91.1, Apache-2.0: verifies SHA-256 checksums by default; its manifests list `cargo-vet` 0.10.4 and do not list `cargo-fuzz`. VERIFIED 2026-12-13, https://github.com/taiki-e/install-action
- `gitleaks` v8.30.1, MIT: the README says it is "feature complete", that "Future releases will be security patches only", and that its author's focus moves to Betterleaks. VERIFIED 2026-12-13, https://github.com/gitleaks/gitleaks
- `Betterleaks` v1.10.1, MIT per the GitHub API, with `checksums.txt` and a Sigstore bundle. VERIFIED 2026-12-13, https://github.com/betterleaks/betterleaks . Its rule format, allowlists and compatibility with gitleaks configurations: UNVERIFIED.
- `trufflehog` v3.100.1, AGPL-3.0; the vendor sells TruffleHog Enterprise; verification calls out to third-party services and `--no-verification` disables it. VERIFIED 2026-12-13, https://github.com/trufflesecurity/trufflehog . Its default verification behaviour in CI and any AGPL obligation from CI-only use: UNVERIFIED.
- Push protection for a repository "Requires GitHub Secret Protection to be enabled" and is disabled by default. VERIFIED 2026-12-13, https://docs.github.com/en/code-security/secret-scanning/introduction/about-push-protection . Whether it is available free on a public repository on the Free plan: UNVERIFIED (that page and https://docs.github.com/en/code-security/secret-scanning/enabling-secret-scanning-features/enabling-push-protection-for-your-repository do not say); resolved as item 7 states.
- The in-house added-lines scan is `.github/scripts/check_secrets.py` on `main`, run by `.github/workflows/harness.yml`. VERIFIED 2026-12-13 from the repository.
- `--remap-path-prefix FROM=TO` remaps source paths in all output, including debug information. VERIFIED 2026-12-13, https://doc.rust-lang.org/rustc/command-line-arguments.html . `SOURCE_DATE_EPOCH` is the standard build-timestamp variable. VERIFIED 2026-12-13, https://reproducible-builds.org/docs/source-date-epoch/ . Cargo's `trim-paths` is unstable (tracking issue rust-lang/cargo#12137). VERIFIED 2026-12-13, https://doc.rust-lang.org/cargo/reference/unstable.html
- Which further settings a byte-identical Rust build needs (for example `codegen-units = 1`) and which macOS build steps are nondeterministic: UNVERIFIED (recalled), resolved by TM/SP-23.
- `diffoscope`: "License: GPL-3+". VERIFIED 2026-12-13, https://salsa.debian.org/reproducible-builds/diffoscope/-/raw/master/debian/copyright
- `swift-format`, Apache-2.0: "Swift 6 (included with Xcode 16) and above include swift-format in the toolchain", run as `swift format`; latest upstream tag 604.0.0. The `lint` subcommand prints diagnostics; "By default, lint warnings do not prevent a successful exit"; `-s/--strict` makes lint warnings exit non-zero. VERIFIED 2026-12-13, https://raw.githubusercontent.com/swiftlang/swift-format/main/README.md . `NeverForceUnwrap` ("a lint warning is raised") and `NeverUseForceTry` ("results in a lint error") are opt-in, linter-only rules that do not apply to test code; no rule bans `print`. VERIFIED 2026-12-13, https://raw.githubusercontent.com/swiftlang/swift-format/main/Documentation/RuleDocumentation.md . The version bundled with the pinned Xcode, and whether it has `--strict`: UNVERIFIED, confirmed when the Swift workflow is written (item 9).
- `SwiftLint` 0.65.1, MIT; supports regex `custom_rules`; the only checksum in its release assets is for the Bazel archive. VERIFIED 2026-12-13, https://github.com/realm/SwiftLint
- Strict concurrency as errors in an Xcode project: the setting names (recalled: `SWIFT_VERSION = 6`, `SWIFT_STRICT_CONCURRENCY = complete`, `SWIFT_TREAT_WARNINGS_AS_ERRORS = YES`) are UNVERIFIED; the swift.org and Apple pages tried did not state them; confirmed when the app project is created (item 9).
- Biome 2.6.11 and Deno 2.9.9 exist as standalone JavaScript linters (Biome's licence and publication of checksums only partly confirmed; Deno MIT). VERIFIED in part 2026-12-13, https://biomejs.dev/linter/ and https://github.com/denoland/deno ; not relied on, since no linter is admitted.
- No official Chrome manifest validator was found on https://developer.chrome.com/docs/extensions/reference/manifest ; that none exists elsewhere is UNVERIFIED and not relied on.
- Licence of the Rust toolchain: UNVERIFIED (recalled), checked at admission.
- Whether the hosted runner images ship `rustup`: UNVERIFIED, checked when the workflow is written (item 2).

## Decision

Each decision takes effect only once this ADR is accepted.

1. **Scope.** A CI tool is a program a workflow installs onto a runner beyond what the pinned runner image provides, every GitHub Action, and every third-party crate only `fuzz/` links. Of the image's own programs, only those named in item 1 (the base utilities as one named group), each for its stated use, are admitted; their versions come with the image build and are not pinned, and a gate that depends on a version asserts it in a fail-closed step. Any other image program needs an amendment of this ADR.
2. **Toolchains.** The pinned stable toolchain of `rust-toolchain.toml` builds and tests everything and is the only toolchain that produces a release artifact. A separately pinned, dated nightly is admitted for branch coverage and fuzzing only; it never builds anything that ships; its date lives in one harness-path file and changes only by a harness pull request.
3. **Coverage.** `cargo-llvm-cov` with branch coverage on the pinned nightly. The PD-54 floors, applied to line and branch coverage as RG-01 says, are enforced per crate by an in-house standard-library script over the exported JSON; any crate that contains decision logic takes the 95 percent floor. `cargo-tarpaulin` and `grcov` are not admitted.
4. **Fuzzing.** `cargo-fuzz` with `libfuzzer-sys`, `arbitrary` and `cc`, confined to the test-only `fuzz/` crate, never linked into a product binary, with the fuzz tree under the same supply-chain handling as the product tree. The build-time code paths admitted are exactly the two of item 4, each with its audit; `CUSTOM_LIBFUZZER_PATH` is forbidden. Pull-request and nightly runs fit one hosted job; the weekly run is split into chained jobs with the corpus handed over by the artifact actions of decision 6; a missed scheduled run is detected. The host of the 24-hour runs stays with PRD OQ-57.
5. **Dependency policy.** `cargo-deny` and `cargo-vet`, over the product and the fuzz trees.
6. **Installing tools.** First-party `actions/*` actions only, each named in the table of item 12 (`actions/checkout`, `actions/cache`, `actions/upload-artifact`, `actions/download-artifact`), pinned by full commit SHA; no third-party GitHub Action; no `actions/cache` in a job that builds a release artifact. Tools come from upstream release binaries checked against a committed SHA-256, verified at admission against an attestation, a GitHub asset digest or an upstream checksum where one exists, or else computed at admission (trust on first use). `cargo install --locked` is allowed for `cargo-fuzz` only. A missing or mismatched asset fails closed. `taiki-e/install-action` and vendor actions are not admitted.
7. **Secret scanning.** The in-house added-lines scan of the harness CI workflow plus GitHub secret scanning and push protection. No third-party scanner is admitted.
8. **Reproducible builds.** The documented flags and the same pinned stable toolchain; two separate CI runs of the tag compared by SHA-256 of their unsigned outputs (ADR 0027). `diffoscope` is not admitted. macOS nondeterminism is resolved by TM/SP-23.
9. **Swift.** Bundled `swift-format` in strict lint mode with `NeverForceUnwrap` and `NeverUseForceTry`; an in-house `print`-family check; strict concurrency as errors through build settings whose names are confirmed when the app project is created. `SwiftLint` is not admitted.
10. **Chrome extension.** No third-party JavaScript tool now; in-house manifest and tree checks; a linter is decided when WP-6 starts.
11. **Runners.** Pinned labels (`ubuntu-24.04`, `macos-26`, and each hosted T2 version's own label), never `-latest`, within the Free plan limits of item 11. Hosted runners offer no macOS 27 image today; where T2 on macOS 27 runs is PRD OQ-97.

Any CI tool outside the table of item 12 needs an amendment of this ADR or its own ADR before use.

## Consequences and accepted compromises

- Two Rust toolchains are maintained. A nightly bump can break coverage or fuzz jobs, which blocks merges until a harness pull request fixes the pin; a wrong coverage or fuzz result on the nightly can let a defect ship (RISK_REGISTER R-96).
- `fuzz/` compiles third-party C++ at build time. It is bounded to test-only fuzz builds and audited, and `libfuzzer-sys` stays out of every product graph; the product's build-time C stays SQLCipher only.
- The `cargo-fuzz` binary is built on CI runners from its published lock file, which runs its dependencies' build scripts there without a `cargo-vet` audit of that tree.
- A hash computed at admission for a tool with no attestation, digest or checksum is trust on first use.
- Tool pins are bumped by hand: a new upstream version means a new hash and a harness pull request.
- Without a third-party scanner, secrets with no known pattern can pass the added-lines scan; GitHub's scanning is the second layer, and push protection on the Free plan is UNVERIFIED.
- The in-house scripts (coverage thresholds, Swift `print` check, extension checks, missed-run check) need their own tests, run in CI.
- The 24-hour release-candidate runs, if hosted, hold most job slots for at least a day, and the T2 run takes every macOS slot for about three days; if local, they compete with T3 and daily use on the one Mac. OQ-57 decides.
- QA/S-2, and any spike that needs the nightly toolchain or `cargo-fuzz`, starts only after this ADR is accepted.
- **Owed follow-ups**, each its own pull request after acceptance:
  - The comment in `rust-toolchain.toml` that calls the coverage tool and the nightly undecided is updated by its own harness pull request, since that file travels alone (ADR 0047 item 7).
  - TESTING_STRATEGY RG-01 wording: measured on the pinned nightly (ADR 0054).
  - The harness workflow `.github/workflows/harness.yml` runs on `ubuntu-latest`; it moves to the pinned label of item 11 by a harness pull request.

## Not decided by this ADR, and where each is decided

- Host and schedule of the 24-hour runs: PRD OQ-57.
- Where T2 on macOS 27 runs while no hosted macOS 27 image exists, and whether the matrix changes: PRD OQ-97.
- The nightly's date, its components and the file that pins it: the harness change that first needs it (the fuzz spikes of M0, at the latest the CI change at M1).
- The sanitizers each fuzz run uses: QA/S-2 and the fuzz workflow.
- The age of a scheduled fuzz run that counts as missed: the fuzz workflow change.
- How Go for the age cross-check is obtained: the change that writes the age cross-check job.
- The crate map of decision logic for the coverage floors: the Cargo workspace change at M1.
- The Swift build setting names for strict concurrency: the change that creates the app project.
- An extension linter: the start of WP-6.
- macOS reproducibility and how pinned images are met: TM/SP-23.

## Revisit conditions

- Branch coverage becomes available on stable Rust (the unstable flag is stabilised or `cargo-llvm-cov` issue 8 closes): move coverage to stable.
- `cargo-fuzz` or another coverage-guided fuzzer works on stable: drop the nightly for fuzzing, which removes the nightly entirely if coverage has moved too.
- `cargo-llvm-cov` adds a branch threshold flag: the script may use it, keeping per-crate enforcement.
- A tool in the table starts or stops publishing attestations, asset digests or checksums: re-check its committed hash against what is published, and prefer the strongest available.
- A tool in the table becomes unmaintained, changes licence, or has an advisory.
- A third-party secret scanner is verified to fit (for example Betterleaks, once its rules and allowlists are checked), or a leaked secret is found that the added-lines scan missed.
- GitHub changes the job time cap, the Free plan concurrency limits, or retires a pinned label; a hosted macOS 27 image appears.
- A nightly bump changes a coverage number or a fuzz result in a way not explained by the source.

## Amendment (2026-12-13): acceptance

- The maintainers accepted this ADR on 2026-12-13 (PRD PD-101). Where the text above calls this ADR proposed, or says "once accepted" or "once this ADR is accepted", read: accepted on 2026-12-13; its decisions take effect from that date. Further changes go in dated amendments.
- **Still pending.** QA/S-2 (fuzz toolchain) and TM/SP-23 (reproducible builds) for the parts they gate; the host and schedule of the 24-hour fuzz runs (PRD OQ-57); where T2 runs on macOS 27 (PRD OQ-97); and each item of "Not decided by this ADR", where that section places it. The owed follow-ups of Consequences stay owed, each in its own pull request.
- **ADR 0047.** The amendment of 2026-12-13 to ADR 0047 item 9, proposed with this ADR and accepted only with it, is accepted with it.

## Amendment (2026-12-20): Keel check job

Accepted with ADR 0058 on 2026-12-20 (PRD PD-102). This amendment admits CI tools for one job only: the job `check` of the reusable workflow that the caller `.github/workflows/keel-pr-check.yml` calls, reported as `pr-check / check` (ADR 0058). Every item above stays as written for every other job, and is read with this amendment.

### Admitted for the Keel check job only

| Tool | Version | Licence | Used for | Runs on | Install method | Rule 5 checks |
|---|---|---|---|---|---|---|
| Reusable workflow `quiet-node/keel/.github/workflows/pr-check.yml` with Keel's `skills/pr-check/check_pr.py` and its `shared/` modules | Commit `5d5dde27355c46c27100e84824ca8e6a03a27d4b`, the full SHA in the caller's `uses:` line, equal to the `ref` in `.claude/settings.json` | MIT | Checks the ticket reference, branch, title and rules paths of a pull request (ADR 0058) | `ubuntu-latest`, as the reusable workflow sets it | Called by full commit SHA; the workflow checks Keel out at `job.workflow_sha` | Pinned by full SHA; reason: ADR 0058; MIT, CI only, never linked into a shipped artifact; the pin moves only by a rules pull request with maintainer approval; second reviewer at review |
| `actions/checkout` | `3d3c42e5aac5ba805825da76410c181273ba90b1` (v7.0.1), the commit this ADR's table already admits | MIT | Checks out Keel, the base commit and the head commit, each with `persist-credentials: false` | The Keel check job | Pinned by SHA inside the reusable workflow | As in item 12 |
| `actions/setup-python` | `6d4fd22b20465ccc0f7354476588e8df7c9ca0e0` (v7.1.0), as pinned inside the reusable workflow | MIT | Installs Python 3.13 for `check_pr.py` | The Keel check job | Pinned by SHA inside the reusable workflow; installs the Python that `python-version: "3.13"` resolves to (line 43), with no hash committed in this repository | Pinned by SHA; reason: ADR 0058; MIT, CI only; second reviewer at review |
| Image program `gh` | Not pinned: comes with the image build | MIT | One call, `gh api repos/$GITHUB_REPOSITORY/issues/$n`, that fetches the ticket the pull request names | The Keel check job | Provided by the image | Named with its one use here; any other use of `gh` in a workflow still needs an amendment (item 1) |
| Image program `git` | Not pinned: comes with the image build; Keel needs 2.40 or later, which is not asserted (Exceptions below) | GPL-2.0 (UNVERIFIED, recalled; the GitHub licence API reports `NOASSERTION` for `git/git`), as shipped in the image | The git work of `actions/checkout` for the three checkouts; `git -C base fetch --no-tags ../head HEAD` (reusable workflow line 44), which copies the head objects into the job's `base/` clone; and the `git -C <dir>` calls that `check_pr.py` makes through `shared/keel_config.py`, among them `rev-parse --verify`, history reads and `merge-tree --write-tree --no-messages`, which writes the squash-merge tree's objects into that clone only | The Keel check job | Provided by the image | Named with these uses here, for this job only; item 1's admission of `git` for other jobs is unchanged; not linked into any artifact |

### Exceptions, for this job only

- **Runner label.** The reusable workflow sets `runs-on: ubuntu-latest`, and the project cannot change it without changing Keel. This is an exception to item 11 ("never `-latest`") for this job only. The image can change under the job without any change in either repository.
- **Python.** The reusable workflow asks `actions/setup-python` for `python-version: "3.13"`, which names no patch release, so the patch version is not pinned; which release it resolves to is UNVERIFIED. When the action downloads a build, its default source is the `mirror` input `https://raw.githubusercontent.com/actions/python-versions/main` (VERIFIED 2026-12-20 from the action's `action.yml` at the pinned commit). No SHA-256 for it is committed in this repository. This is an exception to item 6 (release binaries checked against a committed SHA-256) for this job only.
- **Version assertions.** Item 1 asks a gate that depends on a program version to assert it in a fail-closed step. Keel needs git 2.40 or later (Keel README, "Pull request rules"), and the project cannot add a step to Keel's job, so the git and `gh` versions of this job are not asserted.
- **Cache scope.** The job runs on `pull_request_target` in the default branch's context, so code in it can write cache entries in the default branch's cache scope (ADR 0058, Security and operational implications 2; UNVERIFIED, recalled GitHub behaviour). The change that first adds a cache restore to any workflow, the fuzz corpus cache of items 4 and 6 included, amends this ADR to record why an entry the Keel job could write cannot change a gate result.
- **Reusable workflow from another repository.** Item 6 admits first-party `actions/*` actions only and no third-party GitHub Action. The Keel reusable workflow is a workflow of another repository of the same owner, not an action; it is admitted here by name and full SHA, for this job only.

### Permissions and token

The caller sets `permissions: {}` and gives its job `contents: read` and `issues: read`; the reusable workflow sets `permissions: {}` and gives its job the same two. The caller passes no `secrets:`. The only credential is the automatic `GITHUB_TOKEN` with those two permissions. No step of the reusable workflow sets a `token:` input, so the three `actions/checkout` steps receive it as their default `token` input (`${{ github.token }}`) and the `actions/setup-python` step as its default `token` input (`github.token` on github.com; by the action's own input description, it is used to fetch Python builds and sent only to GitHub-owned hosts, which this project has not checked), both defaults VERIFIED 2026-12-20 from each action's `action.yml` at the pinned commit; the ticket-fetch step receives it as `GH_TOKEN`. No checkout persists it (`persist-credentials: false` on all three). No repository or environment secret is used (SEC 8).

### Repository settings made by `/keel:setup`

Recorded here because they govern this job; made by the maintainer through `/keel:setup` after the settings pin and `.claude/keel.toml` are on `main` (ADR 0058), and not live when this amendment is accepted:

- An Actions policy that allows the `pull_request_target` event for `.github/workflows/keel-pr-check.yml` only.
- A ruleset on `main` that requires the status check `pr-check / check` from GitHub Actions and has a `pull_request` rule with `required_review_thread_resolution: true` and `required_approving_review_count: 0`, which also blocks direct pushes to `main`. The existing ruleset, with the required check `required`, stays.
- The allowed-actions setting stays `selected` with GitHub-owned actions and full-SHA pinning required; ADR 0058 adds exactly one pattern, `quiet-node/keel/.github/workflows/pr-check.yml@5d5dde27355c46c27100e84824ca8e6a03a27d4b`, so the Keel reusable workflow can start. No other pattern is admitted; a move of the Keel pin replaces this pattern in the same rules change.

### Evidence

- The reusable workflow and the caller at the pinned commit, with the line numbers ADR 0058 cites; the tag-to-commit mapping of `actions/checkout` v7.0.1 and `actions/setup-python` v7.1.0; the MIT licence of Keel and of `actions/setup-python`; this repository's Actions settings. VERIFIED 2026-12-20 (ADR 0058, Evidence).
- The default `token` inputs of `actions/checkout` at `3d3c42e5aac5ba805825da76410c181273ba90b1` and of `actions/setup-python` at `6d4fd22b20465ccc0f7354476588e8df7c9ca0e0`, and the `mirror` default of the latter. VERIFIED 2026-12-20 by reading each `action.yml` at that commit through the contents API.
- The `git -C <dir>` calls of `shared/keel_config.py` at the Keel pin, `merge-tree --write-tree --no-messages` included. VERIFIED 2026-12-20 through the contents API at that ref.
- The licence of `gh` (repository `cli/cli`) is MIT. VERIFIED 2026-12-20 from the GitHub REST API (`GET /repos/cli/cli`). `gh` is not linked into or shipped with any artifact.

## Amendment (2026-12-20): Keel v0.2.0

Accepted 2026-12-21 by the maintainers, with the ADR 0058 amendment of the same title; proposed 2026-12-20. Everything above stays as written and is read with this amendment.

- **Admitted for the Keel check job only.** In the row of the reusable workflow `quiet-node/keel/.github/workflows/pr-check.yml`, from the merge of the pin move read the version as commit `6420b50182222fd728dd08bf806211a75d10b565` (Keel v0.2.0), the full SHA in the caller's `uses:` line, equal to the `ref` in `.claude/settings.json`, in place of commit `5d5dde27355c46c27100e84824ca8e6a03a27d4b`. Every other cell of that row, and every other row, exception and setting of the amendment "Keel check job", stays as written.
- **Repository settings.** The one pattern the allowed-actions setting admits becomes `quiet-node/keel/.github/workflows/pr-check.yml@6420b50182222fd728dd08bf806211a75d10b565`, replaced right after the pin move merges.
- **Evidence.** At the new commit the reusable workflow is byte-identical to the one at the old commit, so the actions it pins, their default `token` inputs, its permissions and its runner label are unchanged, and the `git -C <dir>` calls of `shared/keel_config.py` keep their argument-list form. VERIFIED 2026-12-20 (ADR 0058, amendment "Keel v0.2.0", Evidence).

## Amendment (2026-12-21): Keel pin follows /keel:upgrade

Accepted 2026-12-21 by the maintainers (PRD PD-107), with the ADR 0058 amendment of the same title, which sets the rule and its revisit condition. Everything above stays as written and is read with this amendment.

- **Keel check job row.** In the row of the reusable workflow `quiet-node/keel/.github/workflows/pr-check.yml`, the version is the full commit in the caller's `uses:` line, equal to the `ref` in `.claude/settings.json`, which is the commit of a Keel release tag on Keel's `main` and moves only by the pull request that `/keel:upgrade` opens (ADR 0058, amendment "Keel pin follows /keel:upgrade"). No amendment of this ADR names it. The commits named by the amendments "Keel v0.2.0" are history. Every other cell of that row, and every other row, exception and setting of the amendment "Keel check job", stays as written.
- **Repository settings.** The allowed-actions setting admits exactly the one pattern `quiet-node/keel/.github/workflows/pr-check.yml@*`, replacing the pattern with a commit that the amendment "Keel v0.2.0" sets. The caller still pins a full commit hash, so the workflow that runs is fixed by the reviewed pin. No other pattern is admitted.

## Amendment (2026-12-24, PD-131 and PD-132): 24-hour fuzz runs and T2 on macOS 27 on hosted runners

Accepted by the maintainers (PRD PD-131 and PD-132); it takes effect with the merge of the pull request that adds it. Everything above stays as written and is read with this amendment. Where the text above leaves PRD OQ-57 or OQ-97 open, or lists a choice that waits for them, this amendment is the answer.

**24-hour fuzz runs (PRD PD-131).**

- **Hosted.** Of the two options for the 24-hour release-candidate runs, the hosted one is chosen for both runs of RG-04, and the local one is dropped. Each target group runs as a chain of at least 5 jobs of under 6 hours each, on one commit or, for run (b), on one set of candidate binaries, with the corpus handed from job to job.
- **What counts.** Only fuzzing time counts. A group passes at 24 counted hours with every zero condition of RG-04 met in every job. A failure in any job fails the group, and a new candidate starts every group at zero hours. A job lost to a runner fault adds no time and is run again, with its log kept.
- **Growth.** Each job records the memory and the open files of the programs under test and fails when either keeps growing beyond a margin that is fixed before the first counted run.
- **Failing inputs.** An input that makes a job fail (a crash, a trap, a hang, a cap violation, or growth of memory or open files) and the corpus of a failed job stay out of public logs, artifacts and caches until the defect is fixed. Only the corpus of a job that found no failure is handed on through them. How a failing input is handed over is chosen in the work package that builds the job.
- **Stated limit.** No unbroken 24-hour run is done, so a fault that needs one input type for longer than one job is not excluded. The published list of PRD PD-130 says so.
- **No fallback.** If GitHub's machines cannot do a run, for example because a hosted runner cannot hold the 0.1 install (QA/S-1), the question goes back to the owner through PRD section 21. How run (b) is met for `kexat` stays with PRD OQ-176.

**T2 on macOS 27 (PRD PD-132).**

- **Label.** `xcode-27` joins the pinned labels, for the macOS 27 leg of the T2 matrix. The stated limit that hosted runners offer no macOS 27 image no longer holds. The matrix of macOS 15, 26 and 27 is unchanged.
- **Version check.** The label names an Xcode version, so every T2 job checks that the macOS major version of its runner is the one its leg names, fails otherwise, and records the version and build.
- **No fallback.** A T2 job that this runner cannot do, and a T2 test that names a macOS version newer than its image, go back to the owner as a new question in PRD section 21. No guest on the owner's Mac takes them over. A leg that did not run is recorded as not run and never counts as passed.

**Unchanged.** The admitted tools, the schedule of the pull request, nightly and weekly runs, the ban on `-latest` labels, and the pending spikes QA/S-2 and TM/SP-23.

**Evidence.**

- The owner's decisions in chat on 2026-12-24 (PRD PD-131 and PD-132). UNVERIFIED in the repository, since the chat is not in it.
- The hosted image with the label `xcode-27` runs macOS 27, and each such image supports one major Xcode version rather than a macOS version: VERIFIED 2026-12-24 (https://github.blog/changelog/2026-10-15-xcode-27-runner-image-generally-available/). This replaces the evidence of 2026-12-13, which looked for a macOS 27 label.
- That image is macOS 27.0.1 (26A434), image version 20261216.0451.1: VERIFIED 2026-12-24 (https://github.com/actions/runner-images/blob/main/images/macos/xcode-27-arm64-Readme.md).
- `xcode-27` is a standard runner, and standard runners are free and unlimited on public repositories: VERIFIED 2026-12-24 (https://docs.github.com/en/actions/reference/runners/github-hosted-runners).
- A hosted job ends after 6 hours, and the Free plan runs 20 jobs at once, 5 of them on macOS: VERIFIED 2026-12-24 (https://docs.github.com/en/actions/reference/limits).
- Whether a hosted macOS runner can hold the 0.1 install, with FileVault on and automatic login off: UNVERIFIED until QA/S-1 runs.

## Amendment (2026-12-24): failing fuzz inputs, hosted corpora and the growth margin

Proposed until the CTO session accepts it under PRD PD-112, with an approval comment that names the head commit of the pull request that adds this section; accepted with that comment. Everything above stays as written and is read with this amendment.

- **Failing inputs, every hosted run and every public place.** The rule on failing inputs of the amendment "24-hour fuzz runs and T2 on macOS 27 on hosted runners" holds for the pull request, nightly and weekly fuzz runs too. It covers the input that makes a job fail, the corpus of a failed job, and the crash text (panic message, stack trace, the summary of the fuzz tool). All of these stay out of every public place until the defect is fixed: logs, artifacts and caches, and the repository with all its branches, pull requests and issues. One exception exists: the pull request that fixes the defect, with its branch, from the moment the next item allows it to be opened. Logs, artifacts and caches have no exception. The fuzz tool prints a failing input to its log by default (UNVERIFIED, recalled behaviour of `libFuzzer`), so the work package that builds these jobs keeps that output out of the public log and tests that it does.
- **When a defect counts as fixed.** This definition holds for this section and for the words "until the defect is fixed" in the earlier amendment. A defect counts as fixed when the pull request that fixes it, or that takes the fix of others, has merged. That pull request carries the corpus entry and the regression test, as AGENTS.md section 8 asks for class S2. When it may be opened depends on which released code has the defect. Where it is in doubt whether a released version has the defect, that version counts as having it.
  - **No released version, of Kexat or of others.** The pull request may be opened at once.
  - **A released version of code that others make.** Others run that code already, whatever Kexat has released, so the defect is reported privately to the makers first. The pull request may be opened, and public text about the defect written, from the earliest of three moments: the makers have released a fix; the makers, or anyone else outside this project, have published the defect; 90 days have passed since the report, which covers a refusal and silence. The cost: the input becomes public with the pull request, and other users of that code may still be without a fix then. Kexat's own users come first once the defect is known or the time is over.
  - **A released version of Kexat.** The defect is handled as a private report under [SECURITY.md](../../SECURITY.md), and no pull request is opened for it until PRD OQ-188 is answered; from then on the answer says when. That question asks how such a fix is reviewed, checked and merged, because a release is built from a tag whose commit is on the public `main` branch (ADR 0027), and AGENTS.md sections 8 and 10 ask for a public ticket, a public review, and the corpus update in the fix itself. It is due before the first release. No released version exists today, and this section changes none of those rules.
  - **Both.** Both conditions hold.
- **What a failed run shows.** The run itself cannot be hidden: the repository is public, so anyone can see that a fuzz job failed, its name, its commit and its time. This section promises no secrecy for that.
- **Hosted corpora.** A corpus, a seed or a fixture that a hosted run reads or writes holds only generated throwaway values and published test vectors of specifications, never a real key, credential or vault file.
- **Growth margin.** The margin for growth of memory and of open files is recorded in row RG-04 of TESTING_STRATEGY, with the measurement it rests on, before the first counted run. A pull request of its own records it, because the pull request that adds the 24-hour jobs touches a harness path and changes nothing else (AGENTS.md section 12). Widening it afterwards loosens a gate and needs maintainer approval.

**Security implications.** This tightens the handling of failing inputs. No gate is loosened and no security claim is added.

**Evidence.**

- The behaviour of the fuzz tool is UNVERIFIED and is checked by the work package named above.
- The 90 days follow the practice of coordinated disclosure: Google Project Zero publishes a defect 90 days after its report to the makers, fixed or not, and plans 60 days from 2027-02-02 and 30 days from 2028-01-03. VERIFIED 2026-12-24 at https://projectzero.google/vulnerability-disclosure-policy.html.
- Any GitHub account can view the workflow runs of a public repository, and whoever can open a pull request can read the caches of its base branch. VERIFIED 2026-12-24 at https://docs.github.com/en/actions/how-tos/monitor-workflows/use-workflow-run-logs and https://docs.github.com/en/actions/reference/workflows-and-actions/dependency-caching.
- The GitHub API gives the name, result, commit and start time of a job of this repository without a login. VERIFIED 2026-12-24 by a request for one run.

## Amendment (2026-12-24): stub script tests of the spike folders, and the linker for Rust on Linux

Proposed 2026-12-24 and extended on 2026-12-25, before its acceptance, by the link to PRD PD-152, the condition on stand-ins, the run on every pull request and the linker. It is accepted under PRD PD-112 with the CTO session's approval comment that names the head commit of the pull request that adds this section, and has no effect before that. Everything above stays as written and is read with this amendment.

A spike folder can hold a script test, `experiments/<row-id>/test-scripts.sh`. It runs the scripts of its own folder, or parts of them, as an ordinary user on files in a temporary folder, with stub programs in place of the programs that would change the system and of most that would measure it. The programs that run for real are listed below. The scripts are written for macOS, and no CI job runs these tests today, so a fault in them would first show when the spike runs. This amendment allows a CI job for five of them. The job stands under the ADR 0042 amendment of 2026-12-25 (PRD PD-152), which lets tests of spike code run on a hosted runner and sets the conditions for it; the ones below come on top. The last part of this amendment is separate and names one more use of the C compiler.

- **Folders.** `F5-SP-6` first. `F5-SP-1`, `QA-S-1`, `QA-S-5` and `TM-SP-27` follow once the job for `F5-SP-6` has been green on `main`.
- **Not covered.** `F3-S3`, because its test also runs the spike's own probe, `probe.pl`, for real; and `F2-S-5`, because two of its tests start the real `sandbox-exec`. Each needs its own look at PRD PD-98 and its own amendment. The same holds for every folder not named here, and for a test of a named folder that comes to do either.
- **Not a spike run.** The job starts only `test-scripts.sh`. The scripts `run.sh` and `admin-*.sh` run only as that test runs them, in parts or as copies, never as the spike does. The job compiles nothing and gives no result for a spike row. PRD PD-98 still decides where a spike runs.

### Image programs admitted for this job only

Item 1 admits the POSIX shell utilities as a group, and `mktemp` by name. The tests use them, `getconf`, `id` and `mkfifo` among them, and they need no further admission here. Each program below is provided by the image, is not pinned (item 1), and is admitted for the use named here and no other.

| Image program | Folder | Used for |
|---|---|---|
| `bash` | All five | Runs `test-scripts.sh` and the scripts, or parts of scripts, that it tests |
| `zsh` | `F5-SP-6` | Runs the collecting commands of step 9 of the folder's `README.md`, which the test also runs in `bash` |
| `python3`, standard library only | `F5-SP-6` | Runs the folder's `derive-identity.py` and `scan-disk.py` on synthetic values and temporary files; the one-line program in `run.sh` that reads the JSON output of a stub `age-inspect`; and short programs written in the test |
| `shasum` | `F5-SP-6`, `QA-S-1` | SHA-256 of test values and test files, in the test and in the scripts it runs |
| `xxd` | `F5-SP-6`, `TM-SP-27` | Turns bytes into hexadecimal text and back |
| `time` with its macOS option `-l` | `F5-SP-6` | Starts a stub program the way `run.sh` starts the real one |
| `sysctl` | `F5-SP-6` | Reads the swap use of the runner, once; it sets nothing |
| `perl` | `QA-S-1` | Runs the inline copy program of `admin-setup.sh`, which first takes the user and group numbers it is given: with the numbers of the test's own user, and with a user or a group number that is not its own. The second kind must fail and copy nothing, since the test does not run as root |
| `openssl` | `QA-S-1` | `openssl rand` only: a random value for an account that a stub pretends to make |
| `uuidgen` | `QA-S-1` | A random marker that the test and `run.sh` write to a temporary file |
| `seq` | `QA-S-1` | A list of numbers |

### Conditions of the job

- **Runner.** The label `macos-26` of item 11, a standard GitHub-hosted runner, never a larger one, with a time limit of at most 15 minutes.
- **Reach.** A read-only token, no secret, no artifact and no cache. The job installs nothing and uses no action other than the pinned `actions/checkout`, which does not keep its credentials.
- **No root.** The test runs as the runner's own user, which is not root. The runner does not enforce this: it gives every job `sudo` without a password. So it is a rule for the job: neither the job nor any script that it starts calls `sudo` or gets root rights in another way.
- **Stand-ins.** Before the step of a folder is added, its test is checked against condition 1 of that ADR 0042 amendment: a script under test must not be able to reach a real program that changes the machine, and a missing stand-in must fail the test. A test that does not meet this is changed first.
- **No silent gap.** A test that cannot run on the runner fails the job or is named in its output. It is never left out without a word.
- **Versions.** The job prints the version of `bash`; GitHub records the image build in the log of each run (item 1). It asserts no version of the programs above: a program that behaves differently after a change of the image makes a test fail or shows a fault of a script, and no result of a spike rests on this job.
- **Always reported.** The job is one of the jobs that the required aggregator counts (ADR 0047), so it runs its tests on every pull request, with no filter on the changed paths, and a skipped job fails the aggregator.

### The C compiler as the linker of Rust programs on Linux

Item 1 and the table of item 12 admit the C compiler of the image for the build-time code of item 4 and for dependency build scripts. On Linux the Rust compiler also needs it to link: it calls `cc` for every program and test program that it builds. This use is admitted too, for the pinned toolchains of item 2, in any CI job that this ADR allows to build Rust code. No new program is admitted.

### Evidence

- **The programs.** VERIFIED 2026-12-24 by recording every program that the five tests started on a Linux server (`strace`, `execve` calls) and by reading the five tests, and the scripts they run, for programs that Linux does not have. The uses in the table were checked against the arguments of each recorded start. Commands that exist only as stubs in the tests are not listed. Whether the same list is complete on macOS is UNVERIFIED until the job has run. The recorded runs were made on that server before PRD PD-152, which does not allow such tests there; they are named here as the source of the list and give no result for a spike row.
- **The image.** The software list of `macos-26`, image version 20261215.0569.1, macOS 26.7.3, names Bash 3.2.57, Perl 5.44.0, Python 3.15.3 and OpenSSL 4.1.1: VERIFIED 2026-12-24 (`actions/runner-images`, `images/macos/macos-26-arm64-Readme.md`). It does not name `zsh`, `xxd`, `shasum`, `uuidgen`, `seq`, `sysctl` or `time`; that macOS brings them, and that its `time` takes `-l`, is UNVERIFIED, and a missing one fails the job.
- **Cost.** "Use of the standard GitHub-hosted runners is free and unlimited on public repositories." VERIFIED 2026-12-24 (https://docs.github.com/en/actions/reference/runners/github-hosted-runners).
- **Root rights.** "The Linux and macOS virtual machines both run using passwordless `sudo`." VERIFIED 2026-12-24 (https://docs.github.com/en/actions/reference/runners/github-hosted-runners). None of the five tests started `sudo` in the recorded runs on Linux, and none of the scripts in the five folders calls it: some name it in a comment, in a message or in a command line they print for a person, and the test of `QA-S-1` replaces it by a function that refuses. VERIFIED 2026-12-24 by the same record and by reading the scripts.
- **What the tests do.** The test of `F3-S3` says that it runs `probe.pl` for real, and the test of `F2-S-5` calls `/usr/bin/sandbox-exec` in two checks: VERIFIED 2026-12-24 by reading both files.
- **The linker.** `rustc` 1.100.1 calls `cc` when neither the target nor an option names another linker: VERIFIED 2026-12-25 (`rust-lang/rust`, tag `1.100.1`, `compiler/rustc_codegen_ssa/src/back/link.rs`). The software list of `ubuntu-24.04`, image version 20261129.29.1, names GNU C++ 12.4.0, 13.3.0 and 14.2.0, Clang 16.0.6, 17.0.6 and 18.1.3, Rustup 1.29.3 and Cargo and Rust 1.100.1: VERIFIED 2026-12-25 (`actions/runner-images`, `images/ubuntu/Ubuntu2404-Readme.md`). This settles for `ubuntu-24.04` whether the image ships `rustup`, which the evidence of 2026-12-13 left open; the macOS images were not checked for it.

## Amendment (2026-12-25): tests of experiment code on Linux

Proposed 2026-12-25. It is accepted under PRD PD-112 with the CTO session's approval comment that names the head commit of the pull request that adds this section, and has no effect before that. Everything above stays as written and is read with this amendment.

The amendment "stub script tests of the spike folders" covers one job on macOS. Other tests of the code under `experiments/` need no macOS, because stand-ins take the place of the macOS programs. This amendment admits what one CI job on Linux needs to run them. The job stands under the ADR 0042 amendment of 2026-12-25 (PRD PD-152) and its conditions; the ones below come on top. It never gives a result for a spike row.

### What the job runs

- **Script tests.** The files `test-*.sh` under `experiments/`, except the `test-scripts.sh` of the folders `F2-S-5`, `F3-S3`, `F5-SP-1`, `F5-SP-6`, `QA-S-1`, `QA-S-5` and `TM-SP-27`. Those are written for macOS; the amendment named above covers five of them.
- **Python tests.** The files `test_*.py` under `experiments/`. Each one runs as a program of its own. It can import the standard library and the files of its own folder, and no other package of the image.
- **Found by name.** A script of the harness, `.github/scripts/run_experiment_tests.py`, finds the tests by these names. `python3` runs it and `git` lists the files for it, both under item 1.

### Image programs admitted for this job only

The tests also use the POSIX shell utilities, `locale` and `ps` among them, which item 1 admits as a group. Each program below is provided by the image, is not pinned (item 1), and is admitted for the use named here and no other.

| Image program | Test | Used for |
|---|---|---|
| `bash` | `F3-S3/test-guest.sh`, `SA-S-12/test-scripts.sh` | Runs the test and the scripts of the folder that it tests |
| `python3`, standard library only | every `test_*.py`; `SA-S-12/test-scripts.sh` | Runs the tests of the Python programs that judge an experiment, and those programs; reads the property lists of the spike in the shell test |
| `perl`, the modules it comes with only | `SA-S-12/test-scripts.sh` | Runs the part of a script under test that starts short processes until one gets a wanted process id |
| `tar` | `F3-S3/test-guest.sh`, `test-host.sh` | Packs, lists and unpacks archives of made-up files in the temporary folder of the test |
| `gzip` | `F3-S3/test-guest.sh`, `test-host.sh` | Compresses and expands those archives |
| `truncate` | `test-host.sh` | Makes one file above the size of 1 GB that a script under test looks for; the file takes almost no space on the disk |
| `sha256sum` | `test-verify-clean.sh` | SHA-256 of the check scripts, compared with the values in the cleanup guide |
| `shasum` | `test-check-report.sh` | SHA-256 of made-up report files, in the script under test; it is a Perl program, so the `perl` of the image runs it, admitted for that too |

### Conditions of the job

- **Runner.** The label `ubuntu-24.04` of item 11, a standard GitHub-hosted runner, with a time limit of at most 15 minutes.
- **Reach.** The workflow gives the job a read-only token, names no secret and keeps no artifact and no cache. The job uses no action other than the pinned `actions/checkout`, which does not keep its credentials. It installs nothing.
- **No outside package.** The job fetches and builds no outside package until another accepted record admits it with its own conditions. It does not start `cargo`.
- **What a pull request can change.** A pull request runs its own version of the workflow, of the script and of the tests, before anyone has reviewed it. So the conditions of this section are rules for the review; they do not hold back a pull request that breaks them. What it cannot change is this. From a fork, GitHub gives the run a read-only token and no secret, and only a setting of an administrator changes that. From a branch of this repository, the run can raise the rights of its token, but only an account with write access can push such a branch, and the repository holds no secret to read. A secret in this repository, or one more account with write access, is a reason to look at this job again.
- **No root.** The runner gives every job `sudo` without a password. Neither the job nor anything that it starts uses it.
- **Stand-ins.** A test is added to `experiments/` only when it meets condition 1 of that ADR 0042 amendment. Its review checks this, since the job starts the test by its name alone.
- **No silent gap.** The job prints each test that it runs, and each one that it does not run with the reason. It also prints by name each Cargo workspace under `experiments/`, with the reason why its tests do not run, so that a green job is not read as tested Rust code; this print does not fail the job. A test that was there where the branch left its base, and that the pull request lacks, fails the job. So does a run that finds no script test, and a Python test that holds no test or skips every one.
- **Another program.** A test that needs a program that neither item 1 nor this table names waits for an amendment that admits it.
- **Always reported.** The job is one of the jobs that the required aggregator counts (ADR 0047). It runs on every pull request, with no filter on the changed paths.

### Evidence

- **The programs.** VERIFIED 2026-12-25 by reading the tests and the scripts that they run; none of them was started for this list. Some of them are not on `main` on that date and were read in the change that adds them: `F3-S3/test-guest.sh` and `test-host.sh` come with ticket #291, and the tests of `SA-S-12` with ticket #292. The use of `sha256sum` in `test-verify-clean.sh` is planned in ticket #291 and not written yet, so it is UNVERIFIED. The uses that the table names for these tests do not arise in the job before the tests are on `main`. Whether the list is complete is UNVERIFIED until the job has run.
- **The Python tests.** `F2-S-5/test_analyse.py` meets condition 1 of that ADR 0042 amendment: it starts no program, opens no network connection, writes only in a temporary folder, and its values are made up. `SA-S-12/test_judge.py` does the same. VERIFIED 2026-12-25 by reading both and the programs that they test.
- **The image.** The software list of `ubuntu-24.04`, image version 20261129.29.1, names Bash 5.2.21, Python 3.12.3, Perl 5.38.2, `coreutils` 9.4 and `tar` 1.35: VERIFIED 2026-12-25 (`actions/runner-images`, `images/ubuntu/Ubuntu2404-Readme.md`). It does not name `gzip` or `shasum`; that the image has them is UNVERIFIED, and a missing one fails the job.
- **Bash 3.2.** The `bash` of this image is newer than the Bash 3.2.57 of macOS. So a green run on Linux does not show that a script works on macOS.
- **Token and secrets.** A `pull_request` run uses the workflow file of the pull request's own merge commit, and that file can add rights to the token. A run from a fork gets a read-only token and no secret; an administrator's setting can send it a write token. Anyone with write access can read the secrets of the repository. VERIFIED 2026-12-25 (docs.github.com: workflow syntax, `permissions`; events that trigger workflows; secure use reference; securely using `pull_request_target`). This repository is public, holds no Actions secret, no Dependabot secret and no environment, and one account has write access: VERIFIED 2026-12-25 (its settings, read through the GitHub API).
- **Cost and root rights.** As in the evidence of the amendment on stub script tests.

## Amendment (2026-12-24): programs for the SQLCipher source comparison (Accepted 2026-12-24 by the CTO session; it takes effect with the approval comment that names the head commit of the pull request that adds it)

Accepted 2026-12-24 by the CTO session; it takes effect with the approval comment that names the head commit of the pull request that adds it. This amendment admits image programs for two uses only. The first is the manual workflow that compares the SQLCipher source in the pinned crate `sqlcipher-src` with the source that the signed SQLCipher release of the pinned version generates (ADR 0013, amendment "the SQLCipher version and its source crate", item 2). The second is the test of that workflow, which runs its checks on made-up data in the job of `harness.yml` that tests the check scripts. The workflow, its key file and its test stay in the repository, because ADR 0013 asks for the same comparison whenever the pin moves. Every item above stays as written for every other use, and is read with this amendment.

### Admitted for the SQLCipher source comparison only

Each program is provided by the image `ubuntu-24.04`, is not pinned (item 1), and is admitted for the use named here and no other. In the test each program does the same work on the made-up data, `curl` reads it from disk, and `gpg` and `git` also make part of it: `gpg` makes the keys and signs, `git` makes the repository and its tag. The shell and the base utilities keep the use that item 1 gives them. Licences are UNVERIFIED (recalled).

| Image program | Licence | Used for |
|---|---|---|
| `gpg` (GnuPG), with the `gpg-agent` it starts, and `gpgconf`, with the `gpg-connect-agent` it starts | GPL-3.0-or-later | `gpg` imports the SQLCipher release key into an empty keyring made for the run, lists its fingerprints and dates, and checks the signature of the release tag through `git verify-tag`. `gpg-agent` holds the made-up private keys of the test, and `gpgconf` stops it through `gpg-connect-agent` when the test ends; the workflow has no private key |
| `make` (GNU make) | GPL-3.0-or-later | Runs the release's own makefile for the one target `sqlite3.c`, which also writes `sqlite3.h` and `sqlite3ext.h` |
| `cc`, the C compiler of the image, with the assembler and linker it calls | GPL-3.0-or-later with the GCC runtime exception | Compiles the test programs of the release's `configure` script and the release's own helper programs (below). It does not compile `sqlite3.c` |
| `git` | GPL-2.0 | Fetches the release tag, checks it with `git verify-tag`, and exports the tree of its commit |
| `curl`, `tar` with the `gzip` it calls, and `sha256sum` | curl licence; GPL-3.0-or-later | `curl` downloads the crate file. `tar` unpacks it and the exported tree. `sha256sum` checks the key file and the crate file, and hashes the compared files and every file of the crate for the log |

**Helper programs of the release.** The run builds and runs `jimsh` (a small Tcl interpreter, first as `jimsh0` for `configure`), `lemon`, `mkkeywordhash`, `mksourceid` and `src-verify`, from the source files inside the release. They are not CI tools: item 1 defines a CI tool as a program that a workflow installs beyond the image, and these are never installed, exist only in the working folder of the run, and are fixed by the signed tag and its commit. To generate the file with them is the comparison itself. Item 6 stays unchanged for every tool.

**Tcl.** `tclsh` is not admitted, and the run does not use it. The release brings its own Tcl interpreter, and the workflow forces it: it builds `jimsh0` from the release's `autosetup/jimsh0.c` before `configure` starts, because the start script of `configure` tries `./jimsh0` first; it passes `--disable-tcl`, so that `configure` does not look for a Tcl shell on the image; and it stops unless the makefile that `configure` writes names the release's `jimsh` as the shell for code generation.

### Conditions

- **Checks first.** The recorded values are those of ADR 0013 (amendments "the SQLCipher version and its source crate", items 1 and 2, and "conditions and checks for the SQLCipher pin", item 3 and its evidence). No file of the release is unpacked, configured, built or run before all of this holds: the key file has the recorded SHA-256; the tag is the recorded tag object and points to the recorded commit; its signature is good and made by the recorded signing subkey of the recorded primary key, both compared by full fingerprint; the time of the signature lies inside the validity of both keys as the key file states them; and the key file revokes neither. A key that expired after it signed does not fail the check. No file of the crate is unpacked before the crate file has the recorded SHA-256. Anything else fails the run, also a missing file and a signature output that the workflow does not recognise.
- **Nothing is installed.** The workflow installs no package and no tool, and uses no action other than `actions/checkout`.
- **No reach.** The workflow starts by hand only, has `contents: read`, no secret and no cache, and `actions/checkout` does not keep its credentials.
- **The generator does not decide.** The job that runs files of the release hands over three SHA-256 values and nothing else. A second job on a fresh machine, which never fetches or runs a file of the release, checks the crate and decides the result.
- **No product use.** No output of a run reaches a build, a cache, an artifact or a release of Kexat. The result is the log and its record on the ticket of the run (#228 for the first).
- **The test uses made-up data only.** It makes its own key, release and crate, needs no network, and touches no file of SQLCipher except the maker's public key file, whose hash and fingerprints it compares with the same recorded values. It fails, and does not skip, when the workflow, the key file or a program is missing.
- **Versions.** The log of the workflow records the image version and the version of each program in the table. No version is asserted, because no version can turn a difference into a match: the outcome is a byte-for-byte comparison, and a signature output that the workflow does not recognise fails the run (item 1).
- **Runs.** The maintainers agreed on 2026-12-24 to the first run only, for the crate 421.0.0 and the release v4.21.0, on a GitHub-hosted runner, after the workflow is written and reviewed. It starts from `main`, after the workflow has merged and the CTO session has given the word on ticket #228. Any later run needs a change of the pin through the ADR flow and an approval for that run, recorded on its ticket.
- **Not covered.** The check `check-sqlcipher-source` that IMPLEMENTATION_PLAN section 9.2 plans for every pull request: the change that writes it brings its own amendment for any program it needs.

### Evidence

- **The programs that the release needs.** VERIFIED 2026-12-24 by reading, not by running, at commit `367f8d64f4252a7c1dd478a56ebe4b31c66b1867` of `sqlcipher/sqlcipher`: `main.mk` (the rules for `sqlite3.c`, `sqlite3.h`, `.target_source`, `lemon`, `mkkeywordhash`, `mksourceid`, `src-verify` and `$(JIMSH)`), `Makefile.in` (`B.tclsh = @BTCLSH@`), `autosetup/autosetup-find-tclsh` (the order in which `configure` looks for a Tcl shell) and `autosetup/sqlite-config.tcl` (`sqlite-check-tcl` returns before any search with `--disable-tcl`; `sqlite-determine-codegen-tcl` takes `jimsh` unless `--with-tclsh` names another shell).
- **The image.** The software list of `ubuntu-24.04`, image version 20261129.29.1, names GnuPG 2.4.4, GNU make 4.3 and GNU C++ 12.4.0, 13.3.0 and 14.2.0, and does not name `tclsh` (it names the package `tk` 8.6.14). VERIFIED 2026-12-24 (`actions/runner-images`, `images/ubuntu/Ubuntu2404-Readme.md`). Whether `tclsh` is on the image anyway is UNVERIFIED and does not matter for the run.
- **That the forced interpreter gives the same bytes** as the build of the crate's publisher is UNVERIFIED; it is what the run finds out. A difference is a failed comparison (ticket #228).

## Amendment (2026-12-25): `cargo` for the experiment crates of F2/S-6 and SA/S-12

Proposed 2026-12-25. It is accepted under PRD PD-112 with the CTO session's approval comment that names the head commit of the pull request that adds this section. It has no effect before that. The ADR 0044 amendment that it builds on is on `main`, and the maintainers' approval of it is recorded on pull request #302 (2026-12-26). Everything above stays as written and is read with this amendment.

ADR 0044 (amendment of 2026-12-25, "crates for the F2/S-6 and SA/S-12 experiments only") says which outside packages these two experiments may build and on what conditions. It leaves the hosted jobs to this ADR. This amendment admits the `cargo` commands and the image programs for them, names the file that admits a lock file, and sets what the jobs check. It admits no package. The conditions of that ADR 0044 amendment hold here in full and are not repeated; where the two texts differ, the stricter one holds. The jobs also stand under the ADR 0042 amendment of 2026-12-25 (PRD PD-152), and no run of them is a result for a spike row.

### Jobs and commands

The two jobs below are new. The Linux job of the amendment "tests of experiment code on Linux" stays as it is and starts no `cargo`.

- **Lock-file job.** It writes the first lock file of a workspace in one of the two folders below, or a new one after its packages change, to the job's log. It commits nothing. It runs on `ubuntu-24.04` only, because Cargo resolves a lock file for all systems at once. It is started by hand, and whoever starts it types in the workspace and the versions for `cargo update`.
- **Build job.** It fetches, builds and tests the workspaces in `experiments/F2-S-6/` and `experiments/SA-S-12/`: for `x86_64-unknown-linux-gnu` on `ubuntu-24.04`, and for `aarch64-apple-darwin` on `macos-26`. ADR 0044 admits hosted builds with outside packages for no other folder, so every other workspace under `experiments/` stays unbuilt. The job starts the tests of every member of the workspace, so the review of a new or changed test checks that it meets every condition of that ADR 0042 amendment, the one on the macOS feature, service or device of the spike included.

| Command | Job | Fixed options |
|---|---|---|
| `cargo generate-lockfile` | Lock file | None |
| `cargo update` | Lock file | One package, by name and current version, and `--precise` with the version in the tables of ADR 0044 |
| `cargo fetch` | Build | `--locked --target <target>` |
| `cargo build`, `cargo test` | Build | `--workspace --locked --offline --target <target> --message-format=json` |

Each command also has `--manifest-path` with the workspace's manifest and starts in the root folder of the checkout. `--workspace` is fixed because without it Cargo can leave out members of the workspace and still succeed. Any other option, a feature for example, comes only from the command lines in the record of the reading (ADR 0044, "Every build"), and none that leaves out a member or a test, such as `--exclude`, is allowed. The jobs run no other `cargo` command, no alias and no `cargo` with a `+toolchain` argument.

### Image programs admitted for the build job only

Each program is provided by the image, is not pinned (item 1), and is admitted for the use named here and no other. A build script that starts another program of the image waits for an amendment that admits it. The programs of the pinned toolchain, `rustc` for example, are not image programs.

| Image program | System | Used for |
|---|---|---|
| `cc`, with the assembler and the linker that it calls | Both | Links the Rust programs. Compiles the C and assembly source of the packages that ADR 0044 admits, when a build script in the record of the reading starts it; such a script also runs small test programs that it has just compiled |
| `ar`, with the `ranlib` that it may call | Both | Packs the compiled files into static libraries, started by the same build scripts |
| `xcrun` | `macos-26` | Finds the system SDK for `rustc` and for the build scripts |
| `readelf` on Linux, `otool` on macOS | One each | Read the static libraries and the finished programs, for the check of prebuilt object files that ADR 0044 asks for |

### The file that admits a lock file

Each of the two folders holds one workspace. Its manifest `Cargo.toml`, its lock file `Cargo.lock` and the record of the reading, `READING.md`, lie in the root of the folder. The file `.github/experiment-crates.toml` on `main` holds one entry for each admitted lock file, with these four fields and no other:

```toml
[[admitted]]
lock = "experiments/<folder>/Cargo.lock"
lock_sha256 = "<SHA-256 of that lock file>"
record = "experiments/<folder>/READING.md"
record_sha256 = "<SHA-256 of that record>"
```

- **Read from the current `main`.** The build job reads the entries from `main` as it is when the build starts, and prints the commit. It never takes them from the pull request or from its base branch. It reads the lock file and the record from the commit that it tests.
- **Valid.** An entry is valid when it is on `main`, both SHA-256 values are those of the two files in the tested commit, and the tested change does not remove the entry. So an entry that a pull request adds has no effect in its own run, and a pull request that withdraws an entry does not build once more.
- **Order.** The file is a harness path, so an entry has a pull request of its own and comes first (AGENTS.md section 12). The pull request with the lock file and the record is opened and fails, because it has no entry yet. The entry with the SHA-256 values of these two files then merges. The job is run again, finds the entry and builds. A new lock file or a new record needs a new entry in the same order; the new entry stands beside the old one, which is removed afterwards. When a workspace is retired, its entry is removed too. A lock file of the two folders merges only when an entry on `main` matches it. The review holds this until the build job is there.
- **What an entry means.** It ties two files to a confirmed reading. It admits no package; only the tables of ADR 0044 do. The review of the entry compares every version and checksum in the lock file with those tables, and the features in the manifests with the list of ADR 0044. It checks that every package without a source in the lock file is the repository's own code and lies in one of the two folders, since a copy of an outside package has no source there either. It also checks that the second reviewer has confirmed the reading, and that the first advisory check is recorded. The advisory check before a result is recorded belongs to the review of that result. When an advisory touches a listed package, the entry of every lock file that names the package is removed, which stops the builds of that lock file.

### What the jobs check

A script of the harness makes these checks with `python3` and `git` (item 1). The build job runs the script, and every harness file that it imports, as the tip of the base branch has them, like the other checks of the harness (ADR 0047 item 7), and the lock-file job as `main` has them. A pull request's own copy runs only when the base branch has none yet. When a check fails, the job fails and nothing after it runs.

Both jobs, before the first `cargo` command:

1. **Place.** The job stops when it does not run on a GitHub-hosted runner.
2. **Toolchain and configuration.** Every `cargo` command starts from an empty environment, to which the script adds only the variables that it lists by name. One of them is `RUSTUP_TOOLCHAIN`, always with the version number in the root file `rust-toolchain.toml`; the job stops when that file names anything but a version number. `rustup` takes this variable before any toolchain file, so a file in an experiment's folder cannot choose another toolchain, and the log shows the output of `rustc -vV`. The Cargo home is new and empty. The job stops when the root folder of the checkout or a folder above it holds a Cargo configuration file, `.cargo/config.toml` or `.cargo/config`. The repository has none, and one could replace a source or name a program to run without a change of the lock file.
3. **Workspace.** The job starts no `cargo` for a folder whose manifest has no `[workspace]` table of its own and stops there, because Cargo would then look for the workspace and its lock file in a parent folder.

The lock-file job also stops when the typed workspace is not one of the two, when a typed package name is anything but a letter followed by letters, digits, `-` and `_`, or when a typed version is not one full version number. So no typed value can be an option of `cargo`. The values reach `cargo` as arguments of their own and never as part of a shell command.

Then the build job, for each of the two folders:

4. **Entry.** The table gives the result:

| Tested commit | Result for this folder |
|---|---|
| Lock file there, with a valid entry | Fetched, built and tested. The result decides |
| Lock file there, without a valid entry | Nothing is fetched and nothing is built. The job fails when the tested change touches the folder. Otherwise it passes, and the output says that the workspace is not tested and why |
| No lock file | Nothing is fetched and nothing is built. The job passes, and the output says that there is no lock file |

What a change touches or removes is seen as in the other checks of the harness: from the commit where a pull request left its base branch to its head commit, and for a push from the commit before it. In the second row a change outside the folder passes, because a pull request that repairs or withdraws an entry could otherwise never pass. A file of entries on `main` that is missing or not in the form above holds no valid entry. A change that leaves the file in another form fails the job.

5. **Lock file and record.** The record holds what the script compares in one fixed form; a record in another form, or without a build for the runner's target, stops the job. Every package that has a source in the lock file has crates.io as that source and has a checksum. The lock file and the record name the same outside packages, with the same versions and checksums.

Then, for each build that the record lists for the runner's target, in this order:

6. **Lists.** The command lines and the variables of the build are those of the record, and only the variables of the C compiler may have another value, which the script sets and the log shows (ADR 0044, "Every build"). The job stops when the record holds an option or a variable that is not on the script's own list of allowed ones, a Cargo configuration key, for which point 2 leaves no file, or a value that ADR 0044 or point 2 does not allow. It also stops when the record lacks a variable that one of them demands.
7. **Fetch.** `cargo fetch` runs with a new, empty Cargo home, because Cargo checks a package against its checksum when it downloads it and takes a file that is already there without a new check. The downloaded packages must be exactly those that the record puts in the groups "Compiled" and "Fetched, never compiled" for this build.
8. **Build and test.** Only then `cargo build` and `cargo test` run, offline and with a new, empty target folder outside the checkout. Cargo's messages must name no outside package as compiled that the record does not put in the group "Compiled". A build with TLS must pass the check of prebuilt object files of ADR 0044. A build with TLS for macOS also fails when the build script of `aws-lc-sys` warns that it leaves out its jitter entropy source. Cargo hides the warnings of a package from crates.io, so the job makes them visible (ADR 0057, amendment of 2026-12-22, "TLS settings: three notes").

**What Cargo checks itself.** The script does not look for a git source, another registry, `[patch]` or `[replace]` in the manifests. Each of them changes the lock file, the entry fixes that file, and `--locked` stops the fetch and the build when the manifests no longer fit it. Cargo can clone such a git source before it stops, but it builds nothing from it.

**Tests of the checks.** Every reason for which the text above, or the text of ADR 0044 that it names, stops or fails a job has a test of its own with made-up files, and so has each row of the table. Where the reason lies in the lock file, the test has a lock file that must be refused for that reason alone. Each check also has a case that passes, and there the workspace's own packages are among the compiled ones. The tests start no `cargo` and fetch nothing. No entry reaches `main` before the checks and their tests are there.

### Conditions of the jobs

- **Limits.** Each job runs on a standard GitHub-hosted runner with one of the two labels above and has a time limit of at most 30 minutes. Its token can at most read the repository. It names no secret, saves no credentials, and keeps no cache and no artifact. It uses no action other than the pinned `actions/checkout`, installs nothing but the pinned toolchain, and never uses `sudo`.
- **What the limits and checks do not hold back.** They do not protect against a pull request that edits the workflow: a pull request runs its own version of that file, which can leave out every check, before anyone has reviewed it. A pull request that changes only a manifest, the toolchain file, or a source file, test or build script of the experiment can keep a valid entry, and its code runs. `--offline` binds Cargo and not the programs that it starts, so such code can still reach the network. A lock file names no features, so when a changed manifest turns on a package that was fetched and never compiled, Cargo's messages show it only after its build script has run. "What a pull request can change" above says what such a run can reach. The review and the merge hold the conditions, and a green run is no proof that they held.
- **No silent gap.** The output names each of the two workspaces as built and tested or as not tested, so that a green job is not read as tested code. The job does not notice a test that the source marks as ignored or that a manifest leaves out; the review of the experiment looks for these. The output also holds what ADR 0044 asks each build to record, because the job keeps no artifact. The Linux job named above prints the other workspaces under `experiments/`.
- **Always reported.** The build job is one of the jobs that the required aggregator counts (ADR 0047). It runs on every pull request, with no filter on the changed paths.
- **End.** Exception 2 of ADR 0044 ends when milestone M1 runs `cargo-deny` and `cargo-vet` in CI. From then on these jobs fetch and build nothing under this amendment, so an amendment that ends them or says how they go on is accepted before that change merges.

### Evidence

- **Cargo.** VERIFIED 2026-12-25, and for `--workspace` and `[patch]` 2026-12-26, in `rust-lang/cargo` at commit `3acc79c0c841844675bc53a605922dbfc441e750`, the version in Rust 1.100.1, by reading and not by a run:
  - `cargo fetch` chooses packages by target and not by feature, writes a lock file when there is none and `--locked` is not given, and starts `rustc` (`doc/book/src/commands/cargo-fetch.md`, `src/ops/cargo_fetch.rs`).
  - `cargo generate-lockfile` takes the newest version that the requirements allow, with resolver 3 one that fits the Rust version if there is one, for all features and all systems. It downloads no package of a registry. It starts `rustc` for its version when the lock file gets an outside package (`src/ops/cargo_update.rs`, `src/ops/resolve.rs`, `doc/book/src/reference/resolver.md`). `cargo update` with `--precise` sets one package to one version (`doc/book/src/commands/cargo-update.md`).
  - Without `--workspace` and without the key `workspace.default-members`, a command takes only the root package when the root manifest has one (`doc/book/src/commands/cargo-test.md`).
  - Cargo resolves the manifests first and compares the result with the lock file after that, so it clones a git source that a manifest names even with `--locked` (`src/ops/resolve.rs`, `src/ops/lockfile.rs`, `src/workspace/registry.rs`, `src/sources/git/source.rs`). A `[patch]` entry that nothing uses is written to the lock file too (`src/ops/lockfile.rs`).
  - `--locked` stops when the lock file is missing or would change, and `--offline` keeps Cargo from the network (`doc/book/src/commands/cargo-build.md`).
  - Cargo reads configuration from the current folder, every parent folder and the Cargo home, and not from the folder that `--manifest-path` names. It takes a file `.cargo/config` before `.cargo/config.toml` (`doc/book/src/reference/config.md`).
  - The lock file lies in the root folder of the workspace, which Cargo also looks for in parent folders (`src/workspace/workspace.rs`).
  - A downloaded package is checked against its checksum, and a file that is already in the Cargo home is used as it is (`src/sources/registry/download.rs`).
- **Running a job again.** A run that is started again uses the commit of the first run: VERIFIED 2026-12-25 (GitHub documentation, "Re-running workflows and jobs"). So it tests the same files, and it sees a new entry only because the job fetches `main` itself at its start.
- **Toolchain choice.** `rustup` 1.29.3 takes the first that is set of these: a `+toolchain` argument, the variable `RUSTUP_TOOLCHAIN`, a `rustup override`, a toolchain file. VERIFIED 2026-12-26 (`rust-lang/rustup`, tag `1.29.3`, `doc/user-guide/src/overrides.md`).
- **Programs.** `rustc` 1.100.1 links with `cc` and asks `xcrun` for the SDK on macOS: VERIFIED 2026-12-25 (`rust-lang/rust`, tag `1.100.1`, `compiler/rustc_codegen_ssa/src/back/link.rs`). `cc` 1.15.0 starts the C compiler, `ar` and `xcrun`, but not `ranlib`, and the build script of `aws-lc-sys` 0.48.0 runs a test program that it has compiled: VERIFIED 2026-12-25 in their repositories (`rust-lang/cc-rs`, tag `cc-v1.15.0`, `src/lib.rs`; `aws/aws-lc-rs`, tag `aws-lc-sys/v0.48.0`, `builder/cc_builder.rs`), not in the published packages, which the reading of ADR 0044 covers. Whether the table of programs is complete is UNVERIFIED until a job has run.
- **Images.** The software list of `macos-26`, image version 20261215.0569.1, names Rustup 1.29.3, Rust 1.100.1, Python 3.15.3 and the Xcode Command Line Tools 26.6: VERIFIED 2026-12-25 (`actions/runner-images`, `images/macos/macos-26-arm64-Readme.md`). The list of `ubuntu-24.04`, image version 20261129.29.1, names `binutils` 2.42, the package of `ar`, `ranlib` and `readelf`: VERIFIED 2026-12-25 (the same repository, `images/ubuntu/Ubuntu2404-Readme.md`). That `macos-26` has `cc`, `ar`, `ranlib`, `otool` and `xcrun` from those tools is UNVERIFIED, and a missing one fails the job. That neither image holds a Cargo configuration file in a folder above the checkout, the runner account's home included, is UNVERIFIED too, and one there stops the job.
- **Time and cost.** That 30 minutes are enough is UNVERIFIED; no such job has run. The token is as in the evidence of the amendment "tests of experiment code on Linux", and cost and root rights are as in that of the amendment on stub script tests.

## Amendment (2026-12-27): toolchain variable, order, advisories, folder names and macOS runner for the experiment crates of F2/S-6 and SA/S-12

Proposed 2026-12-27. It is accepted under PRD PD-112 with the CTO session's approval comment that names the head commit of the pull request that adds this section. It has no effect before that. Everything above stays as written and is read with this amendment. It adds to the amendment of 2026-12-25 on `cargo` for these crates, and "point" below means a point of the checks there.

- **Toolchain variable.** `RUSTUP_TOOLCHAIN` is not one of the variables that ADR 0044 keeps off the list because they name a Rust compiler (ADR 0057 names them), and here it can choose no compiler but the pinned one, because its value is always the version number in the root file `rust-toolchain.toml` (point 2) and never a path or another name, which `rustup` would accept too.
- **Order.** The versions and checksums of a lock file are compared with the tables of ADR 0044 before the file is committed, as ADR 0044 asks, and not only when its entry is reviewed. A wrong version or checksum of a listed package is then found before a commit holds it.
- **Advisories.** An advisory that touches a listed package also closes the list to new entries until the maintainers have decided. ADR 0044 stops further builds for that time, and removing the entry of every lock file that names the package, as the amendment of 2026-12-25 asks, would not stop a new entry from starting them again.
- **Folder names in the record.** ADR 0044 ("Fixed lists") wants the record to hold each variable together with its value. The paths of two folders are not fixed: the home folder of the runner, and the new folder that the script makes for each build. In a value of the record's list of variables (point 6), `{home}` stands for the first and `{temp}` for the second, and no other placeholder is allowed. The record defines both. This is no second exception beside the variables of the C compiler: the script always fills the two in the same way, and the second reviewer confirms that way with the record. The script prints the variables as the build gets them, because a log with only the placeholders would not show which folders a build used. Everything else in the list is written out in full, the version number of `RUSTUP_TOOLCHAIN` included, and the job stops when that number is not the one in `rust-toolchain.toml`. After a move of that file to another version, nothing is built until the second reviewer has confirmed a changed record and an entry for it is on `main`. What "What the limits and checks do not hold back" says about a change of the toolchain file therefore does not hold for its version number.
- **Runner of the macOS build.** The build job is two jobs, one for each target, and each prints for both workspaces whether it tests them for its target. Whether a workspace is admitted does not depend on the target, so the Linux job finds that out (point 4) for both, and its answer chooses the runner of the job for `aarch64-apple-darwin`: `macos-26` when a workspace is admitted, and `ubuntu-24.04` when none is. On `ubuntu-24.04` that job fetches and builds nothing. Without this choice, a pull request with nothing to build would wait for a macOS runner. Both jobs run on every pull request. The macOS job is never skipped, not even when the Linux job has failed, and the required aggregator needs both and takes a skipped job as failed. The macOS job does not rely on the choice of its runner. It goes through point 4 itself, with the entries of `main` as it is when this job starts, so that a job that is run again alone cannot build with an entry that has been removed since. It fails when there is a workspace to build and its system is not macOS, because a wrong choice could otherwise leave the macOS target unbuilt behind a green check.

Evidence:

- `rustup` 1.29.3 takes the name of a toolchain or an absolute path as the value of `RUSTUP_TOOLCHAIN`: VERIFIED 2026-12-27 by reading (`rust-lang/rustup`, tag `1.29.3`, `src/config.rs`, `src/toolchain/names.rs`).
- A job of this repository for `macos-26` that had nothing to build waited 15 minutes without getting a runner and was then cancelled: VERIFIED 2026-12-27 (run 52049587483, job `experiment-crates-macos`).
- The file paths on a GitHub-hosted runner are not static, and a job that is run again alone can use the outputs that other jobs had in the earlier attempt: VERIFIED 2026-12-27 (`github/docs`, commit `4810584f`, `content/actions/reference/runners/github-hosted-runners.md` and `content/actions/how-tos/manage-workflow-runs/re-run-workflows-and-jobs.md`).

## Amendment (2026-12-27): `bash` for the test of the host script in the Linux job

Proposed 2026-12-27. It is accepted under PRD PD-112 with the CTO session's approval comment that names the head commit of the pull request that adds this section, and has no effect before that. Everything above stays as written and is read with this amendment.

`experiments/test-host.sh` runs in the Linux job under the amendment of 2026-12-25 on tests of experiment code on Linux, and starts its copy of `experiments/host.sh` with the `sh` of the image. Condition 1 of the ADR 0042 amendment of 2026-12-25 asks that a test stops when a stand-in is missing. A test therefore has to learn of a name that has no stand-in, also when the call discards its error text. The `sh` of the image has no function that runs for such a name. `bash` 4 or newer has one: it runs `command_not_found_handle`.

**Decision.** One use is added to the table of image programs of that amendment, for what is named here and no other.

| Image program | Test | Used for |
|---|---|---|
| `bash` | `test-host.sh` | Runs the copy of `host.sh` in its POSIX mode, with a function for a name that has no stand-in |

The change of the test comes after this amendment is accepted.

**Options not taken.** A search of the script's text for command names, which the test has, does not find every call. Taking the test out of the job would lose its other checks.

**Consequences.** The change of the test says how its cases keep what running the script under the `sh` of the image checks today.

**Evidence.**

- `command_not_found_handle` is new in `bash` 4.0: VERIFIED 2026-12-27 (the NEWS file of bash, `https://tiswww.case.edu/php/chet/bash/NEWS`).
- The image list of `ubuntu-24.04` names Bash 5.2.21: VERIFIED 2026-12-25 (evidence of the amendment on tests of experiment code on Linux).
- That the `sh` of the image has no function for such a name: UNVERIFIED.
- That the function also runs in the POSIX mode of `bash` is UNVERIFIED until the changed test has a case that shows it.

## Amendment (2026-12-27): script tests of F3-S3 and of the host scripts on macOS

Proposed 2026-12-27. It is accepted under PRD PD-112 with the CTO session's approval comment that names the head commit of the pull request that adds this section, and has no effect before that. Everything above stays as written and is read with this amendment.

Three script tests are of use on macOS before anyone runs their scripts there: `experiments/test-host.sh` (the test of `host.sh`, the script of the host in a guest run), `experiments/F3-S3/test-guest.sh` and `experiments/F3-S3/test-scripts.sh`. The first two run on Linux under the amendment of 2026-12-25; the third runs nowhere. The amendment of 2026-12-24 on stub script tests left `F3-S3` out, because its test runs the spike's own probe, `probe.pl`, for real, and asked for its own look at PRD PD-98 and its own amendment. This is that amendment. It also covers the other two tests, because macOS has real programs that Linux lacks and that their scripts call, `security`, `pmset`, `hdiutil` and `codesign` among them. Parts below also admit programs in the Linux job, and set what has to hold there before these tests run on macOS.

### The look at PRD PD-98

PD-98 says where a spike runs, and it stays. PD-152 and the amendment of ADR 0042 of 2026-12-25 allow a test of a script under `experiments/` on a standard GitHub-hosted runner, macOS included, when every condition of that amendment holds; a test that needs the real macOS feature, a role account, an installer, Touch ID or the Secure Enclave is a spike run. None of these three tests needs one. `F3/S3` asks whether a process of the owner that is not root can reach files that a role account keeps closed. No test makes a role account or a folder that belongs to one, takes Full Disk Access or another grant, or changes System Integrity Protection. `probe.pl` runs on files that the test made in its temporary folder, as the user who made them (`test-scripts.sh:722` to `:812`); the refusals it meets there come from the modes of those files. So the test does not start the feature that the spike is about, and running it is not a run of the spike.

### Condition 1, stand-ins, test by test

Line numbers are those of commit `7f1178e`, before the change that added the second pass of `test-host.sh` (see "A name with no stand-in"). The stops of `test-guest.sh` and `test-host.sh`, with the cases that show them, ran and passed in the Linux job. Those of `test-scripts.sh`, which no job runs before the one below, were read and not run: they are UNVERIFIED until its first run on macOS.

**The pinned files.** `experiments/F3-S3/checked.sh` holds one line, as `cksum` prints it, for each of `guest.sh`, `common.sh`, `run.sh`, `admin-setup.sh`, `admin-verify.sh`, `probe.pl` and `experiments/host.sh`, as their commands were read against the stand-ins. Before it starts such a file or a part of one, each of the three tests ends with status 1 when a file that it starts differs from its line, or when the list in `checked.sh` does not match the files one for one (`test-guest.sh:150`, `:151`; `test-scripts.sh:147`; `test-host.sh:307`, `:308`). The stop prints the name of the file, or says that a line stands twice or out of order, and asks for a new reading of the commands before a line changes, together with the script, so a call that a later change adds does not pass while the old line stands. `cksum`, a POSIX utility, shows only that a file differs. It does not judge the change, and it would not stop a file made on purpose to match its line: what protects is that a person reads the commands, and no test can see whether that was done.

**The lines that name a path.** The three tests also compare lines of some of these files with a list that each test holds: `test-guest.sh` those of `guest.sh`, `test-host.sh` those of `host.sh`, and `test-scripts.sh` those of `run.sh`, the two admin scripts and `common.sh`. A line names a path when it is no comment and holds the word `PATH`, `PATH=` or `PATH+=`, `command -p`, `SPIKE_ROOT=` or `SPIKE_ROOT+=`, or a folder `/usr`, `/bin`, `/sbin` or `/opt` (the pattern is in `checked.sh`). These lists are a second net behind the pinned files: a form that they miss, such as `SPIKE_ROOT` set by `read`, rests on the pin and the reading.

`experiments/test-host.sh`:

- **Real programs.** The test itself uses POSIX utilities and `mktemp` on files of its temporary folder, which it removes on exit, and in its second pass `bash` (see "A name with no stand-in"). The copy of `host.sh` finds through its `PATH` only `bin/`: there `awk`, `cat`, `dirname`, `grep`, `head`, `mkdir`, `sed`, `sort`, `tail`, `tr` and `wc` are real behind wrappers (`:88`), the stand-ins of `cmp` and `ls` run the real programs (`:104` to `:111`), and every other name is a stand-in. Bodies of stand-ins reach `/usr/bin` and `/bin` for programs that read, or write in the temporary folder.
- **Stand-ins.** For the other programs that `host.sh` calls, among them `curl`, `hdiutil`, `ditto`, `codesign`, `spctl`, `openssl`, `ssh`, `ssh-keygen`, `security`, `bioutil`, `pmset`, `DevToolsSecurity`, `defaults` and `pbpaste`, and for `verify-clean.sh`.
- **A missing stand-in.** Before the first script starts, the test ends with status 1 when a stand-in or a wrapper is not the file that it wrote, or when `bin/` does not hold its 36 files (`:277`). The copy differs from `host.sh` in three lines, finds programs only in `bin/` and names by its path no program under `/usr`, `/bin`, `/sbin` or `/opt` other than `/bin/sh`; the test ends when that does not hold (`:56` to `:67`), when the absolute path of its hostile package would leave its folder (`:281` to `:288`), or when the lines of `host.sh` that name a path are not the three that the test lists (`:312` to `:323`). A second look reads `host.sh` for a command that the list of known names, which takes the names in `bin/`, does not hold; when it finds one, the test ends before it starts the copy (`:480` to `:521`, `:660`). A name that this look does not see and that `bin/` lacks gives `not found` when the copy reaches it, and the test ends there (`:342` to `:345`). `host.sh` keeps or drops the error text of some calls that only read (its lines 73, 91, 139, 209, 276, 524, 539, 549, 556, 608 and 634); there the check may not see a missing name, and the case fails only if its expected answer depends on the call; for a later change of `host.sh` the pin covers this. The second pass of the test on Linux sees such a name where a case reaches the line (see "A name with no stand-in"). The errors of the calls that change something, `curl`, `hdiutil`, `ditto` and `ssh`, are not held back. No real program is reached in any of these cases.

`experiments/F3-S3/test-guest.sh`:

- **Real programs.** POSIX utilities and `mktemp` for the test itself. The copy of `guest.sh` finds only `bin/`: `dirname`, `tail`, `grep`, `awk` and `tee` are real behind wrappers (`:62` to `:78`).
- **Stand-ins.** `sysctl`, `id` and `sudo`, and the three scripts that `guest.sh` starts, `admin-setup.sh`, `admin-verify.sh` and `run.sh` (`:68` to `:120`). Bodies of stand-ins reach `/usr/bin` and `/bin` for programs that read, or write in the temporary folder.
- **A missing stand-in.** Before `guest.sh` starts, the test ends with status 1 when a stand-in is not the file that it wrote, when a copy of a script is not whole, when `bin/` or `F3-S3/` does not hold its files (`:123` to `:130`), when a name in `bin/` is not what the copy finds, or when the lines of `guest.sh` that name a path are not the three that the test lists (`:162` to `:183`). The copy starts with a `PATH` of `bin/` alone (`:208`). A name that `bin/` lacks gives `command not found`, and the test ends there (`:211`, `:212`). For one of the three scripts the shell finds no file, and the check of the expected calls fails. `guest.sh:175` drops the error of `sudo -n true`, and `common.sh:19` that of `sysctl`; both stand-ins are among those that the test counts. A call of `guest.sh` to a name without a stand-in ends the test also when its error text is discarded (`:188` to `:194`, `:210`), where bash is 4 or newer.

`experiments/F3-S3/test-scripts.sh`:

- **Real programs.** The test itself: POSIX utilities, `mktemp`, `perl`, `shasum` and `stat`, on files of its temporary folder. The parts and copies of the scripts run with a `PATH` of `bin/`, where `awk`, `dirname`, `grep`, `mkdir` and `seq` are real (`:77`), or of `run/`, which lists its real programs at `:103`, `rm`, `mv` and `mkdir` among them, and `chmod` behind a wrapper at `:110` and `:111`. Two stand-in functions call the system `mktemp` and `rmdir`. By reading, every path that a program which changes files gets lies in the temporary folder.
- **Stand-ins.** `sysctl`, `stat`, `id`, `csrutil`, `dscl` and `dseditgroup` in `bin/`, and in the parts that run with `run/` a function or a marker for every other program that changes or measures the system (`:107` to `:111`).
- **A missing stand-in.** Before the first script starts, the test ends with status 1 when a stand-in is not the file that it wrote, when a link in `bin/` does not lead to its program, or when `bin/`, `host/` and `run/` do not hold the files of the test (`:23` to `:48`, `:148` to `:150`). In the parts that run with `run/`, a name that a function should have taken, and a `command not found`, stop the test (`:112` to `:116`), except in the part that runs `manifest` of `common.sh` (`:345`), which does not make that check, so a missing name there only fails its case; a name that no list holds is not seen by this test when the script discards its error text; `test-parts.sh`, once it is on `main`, will see such a name only where a case reaches the line and bash itself looks the name up. In the parts that run with `bin/` no separate check looks for a missing name: `dscl` and `dseditgroup`, the two stand-ins for programs that change the machine, are in `bin/` from the start (`:83`), and the calls that make the account are compared line by line (`:258` to `:273`); a name that `bin/` lacks finds no program, the case that depends on it fails, and the test ends with status 1. A missing name on which no case depends is not seen by this test; `test-parts.sh`, once it is on `main`, will see it only where a case reaches the line and bash itself looks the name up (see "A name with no stand-in"). No real program is reached in any of these cases.
- **The probe.** `probe.pl` runs for real (`:722` to `:812`): it lists, reads, creates, links, renames, clones and deletes the paths it is given, all of them files and folders of the test, and asks the system for the path of a file number on the volume of the temporary folder, which changes nothing. The parts of `run.sh` that the test runs have the line that starts the probe removed (`:470`, `:476`, `:487`) and a stand-in in its place (`:426`, and `:478` for the part about Finder).
- **The redirects, and the lines that name a program.** Before the first script starts, the test ends when the copy of `common.sh` for the parts does not set the install root in the temporary folder of the test, once, and `run/` as its last `PATH` (`:57` to `:60`, `:126`), or when the lines of `run.sh`, of the admin scripts and of `common.sh` that name a path are not exactly those that the test lists (`:131` to `:145`). The line of `run.sh` that starts the probe is one of the listed lines, so the removal above takes it.

### A name with no stand-in

A search path of stand-ins keeps every real program away, but a script can call a name that has no stand-in, discard the error text and go on, and the test still passes. Condition 1 asks for a stop. bash 4 or newer runs the function `command_not_found_handle` for such a name, also when the error text is discarded; a test that defines it records the name and ends with status 1. bash 3.2 of macOS has no such function, so the stop is made by a run on Linux of the same lines with the same stand-ins, and, for the parts of `test-scripts.sh`, stand-ins for `stat` and `ls` that take the forms macOS takes:

- `test-guest.sh` does this (`:188` to `:194`, `:210`), and a case shows the stop (`:229`).
- `test-host.sh` runs its cases with the `sh` of the machine. Where `uname` is not `Darwin` it also starts itself a second time beside them, and in that pass the copy of `host.sh` runs under `bash` in its POSIX mode with the function (commit `9d9022d`: the start of the test, and `run`); a run that records a name ends that pass, the test ends with status 1, and a case shows the stop. The pass under `sh` alone does not see such a name when its error text is discarded and the word search (`test-host.sh:519` to `:526`) misses it: it runs on, with no real program in reach, and the second pass makes the test fail. On macOS there is no second pass, and the Linux run of the same commit stands for it.
- `test-scripts.sh` has no such run yet. `experiments/F3-S3/test-parts.sh` is to make one: it runs the parts of `test-scripts.sh` on Linux under the function. The macOS job does not start `test-scripts.sh` before `test-parts.sh` has passed on `main`. `probe.pl` is left out of that run: it calls system calls by their macOS numbers.
- The macOS job needs the job `experiment-tests`, so it starts only when the same commit passed on Linux.

The function does not run for a name that holds a slash, that `exec` starts or that a program other than bash starts. The lists of lines that name a path cover paths in `/usr`, `/bin`, `/sbin` and `/opt`; every other path, absolute or relative, rests on the pinned files and the reading. In the scripts under these tests, the calls of the two other kinds found by reading are `chmod`, started by `find` (`admin-setup.sh:57` to `:60`), for which `test-scripts.sh` has the wrapper `run/chmod`, which runs the real `chmod` for these calls, here on files below the temporary folder of the test; `true` after `sudo -n` (`guest.sh:175`) and `cat` after `ssh` (`host.sh:367`) are arguments of stand-ins that do not start them.

A line that no case reaches starts nothing in a run, so no run shows whether its commands have stand-ins. By reading the scripts and the tests at commit `7f1178e`, every program that would change the machine outside the temporary folder of a test, and that a line of a started script or part names, has a stand-in in the test that starts it; `rm`, `mv`, `mkdir` and `chmod` run for real in some parts, on paths below that folder. For `host.sh` the stand-ins are in `bin/`. `test-host.sh` also searches the lines of `host.sh` and of `guest.sh` for a command that its lists of known names do not hold (`:519` to `:526`); the search is no proof, since it skips the lines that it lists as exact and has the limits that it states (`:478`, `:479`). For `guest.sh` the stand-ins are `sudo`, `sysctl` and `id` in `bin/` and the three scripts that it starts. For the parts of the other scripts they are files in `bin/` or `run/` and functions of the test; the line that starts `probe.pl` by its path is taken out of the parts. No search of this kind covers those parts: after a change of a script, a new reading does (the pinned files).

### Conditions 2 to 5

- **No root.** No test calls `sudo`: `test-guest.sh` puts a stand-in in its place (`:79`), and `test-scripts.sh` only reads the scripts for the word (from `:818`).
- **No install.** The tests write in their temporary folders and install nothing. Each test gives every shell that it starts a `TMPDIR` in its own folder, and ends when that did not take. On macOS three things may still write elsewhere in the temporary space of the system: bash 3.2 does not use `TMPDIR` for here-documents, so the shells write those short-lived files to the temporary folder of the system (VERIFIED 2026-12-27 in the source of bash 3.2 that Apple publishes: `redir.c` asks for the file without the flag with which `lib/sh/tmpfile.c` reads `TMPDIR`; not seen in a run); the shell that runs a test starts before `TMPDIR` is set; and `mktemp -d` without a template may use the per-user temporary folder whatever `TMPDIR` says (UNVERIFIED).
- **No secret.** Every value is made up or generated in the run. No test opens a network connection: in `test-host.sh`, `curl` and `ssh` are stand-ins, and the other two tests call no network program.
- **Hosted job.** The conditions of the job below.

### Image programs admitted for these tests only

Item 1 admits the POSIX shell utilities as a group, `sh` among them, and `mktemp` by name. Each program below is provided by the image, is not pinned (item 1), and is admitted for the use named here and no other.

| Image program | Test | Used for |
|---|---|---|
| `bash` | `test-guest.sh`, `test-scripts.sh` | Runs the test and the scripts, or parts of scripts, that it tests |
| `perl`, the modules it comes with only | `test-scripts.sh` | Runs `probe.pl` on files of the temporary folder |
| `shasum` | `test-scripts.sh` | SHA-256 of files of the temporary folder, in the test and in the lines it runs; it is a Perl program, so the `perl` of the image runs it, admitted for that too |
| `stat` | `test-scripts.sh` | Reads modes, file numbers and the volume number of files of the temporary folder |
| `seq` | `test-scripts.sh` | Lists of numbers |
| `uuidgen` | `test-scripts.sh` | A random marker in a stamp file of the temporary folder |

### Programs admitted in the Linux job

The table of the amendment of 2026-12-25 on tests of experiment code on Linux admits programs test by test. These uses are added to it, each for what is named here and no other; the POSIX shell utilities and `mktemp` stay admitted as there. The amendment of 2026-12-27 on the test of the host script already adds `bash` for `test-host.sh`.

The table of 2026-12-25 also names `tar` and `gzip` for `F3-S3/test-guest.sh` and `test-host.sh`, and `truncate` for `test-host.sh`. Neither test, nor `guest.sh`, `common.sh` or `host.sh`, holds any of the three names at commit `7f1178e`. From the acceptance of this amendment they are not admitted for those tests.

| Image program | Test | Used for |
|---|---|---|
| `bash` | `F3-S3/test-parts.sh` | Runs the test and the parts of scripts that it tests |
| `shasum` | `F3-S3/test-parts.sh` | SHA-256 of files of the temporary folder; it is a Perl program, so the `perl` of the image runs it, admitted for that too |
| `stat` | `F3-S3/test-parts.sh` | Reads modes, file numbers and the volume number of files of the temporary folder, behind the stand-in that takes the form macOS takes |
| `seq` | `F3-S3/test-parts.sh` | Lists of numbers |
| `uuidgen` | `F3-S3/test-parts.sh` | A random marker in a stamp file of the temporary folder |

That table admits `shasum` for `test-check-report.sh` in the script under test only. Pull request #323 (ticket #316), which is not on `main`, adds cases to that test that run the command of the cleanup guide (`experiments/CLEANUP.md`) that compares a copy of a report with its original, and that command calls `shasum`. What those cases run is UNVERIFIED here. In the Linux job, `shasum`, and the `perl` of the image as the program that runs it, are also admitted where `test-check-report.sh` runs that command, on report files that the test made up and on copies of them in its temporary folder. Nothing else changes.

### The job

- **One job.** These three tests and the tests of the amendment of 2026-12-24 run in one macOS job of the harness workflow, not in two. The pull request that comes first adds the job and the later one adds its steps. These three do not wait for the order of that amendment, which holds among its own folders. For `test-host.sh` and `test-guest.sh` this replaces the sentence of that amendment that the job starts only `test-scripts.sh`.
- **Conditions.** Those of the job of that amendment hold: the label `macos-26`, never a larger runner; at most 15 minutes for the whole job; a read-only token, no secret, no artifact and no cache; only the pinned `actions/checkout`, which does not keep its credentials; nothing installed; no root; the version of `bash` printed. The job starts no compiler and no `cargo`.
- **Every test runs.** Each test runs even when one before it failed, and the job fails when any of them failed or is missing. A test passes only with status 0, at least one line that starts `ok: ` and none that starts `FAILED: `, as in the Linux job.
- **How the tests start.** The script of the Linux job starts them, run by the `python3` of the image after its version check, under item 1 as on Linux. Each of these three tests starts with a `PATH` of the folders of macOS alone: `/usr/bin`, `/bin`, `/usr/sbin` and `/sbin`.
- **Always reported.** The job is one of those that the required aggregator counts (ADR 0047), on every pull request, with no filter on the changed paths.
- **No runner.** The aggregator accepts only `success` from each job it needs. So a job that failed, was cancelled, was skipped or still waits for a runner never reads as passed. When no runner comes, the job is run again. Taking it out of the aggregator, giving it a condition or letting it fail without effect would loosen a gate.

### No result for a spike

No result of this job is a result of `F3/S3` or of another spike row. No pass criterion is judged on it, and nothing it shows is recorded or cited for one. A green run does not show how a role account's folder behaves, and `F3/S3` still runs only in a guest (PRD PD-98).

### Options not taken

- **One run by hand, or a job that is removed after one green run.** A later change of a script would not be tested again, and removing the job would remove a check.
- **A second macOS job.** Two runners for each pull request under the same conditions.
- **A macOS runner only when `experiments/` changed.** A run that started no test would read as passed.

### Consequences

Every pull request waits for a macOS runner, so a time without runners holds every merge until a later run gets one. The job on Linux loses `tar`, `gzip` and `truncate`, which its tests do not call, and gains the uses in the table above, those for `test-parts.sh` once it is on `main`, and `shasum` for `test-check-report.sh`.

### Evidence

- **`uuidgen` on Linux.** That the `ubuntu-24.04` image brings it is UNVERIFIED; a missing one fails the job.
- **The `sh` of Linux.** `dash` 0.5.12 has no function for a name that it does not find: VERIFIED 2026-12-27 by reading `src/exec.c` at tag `v0.5.12` of its repository. That the `sh` of the image is that version is UNVERIFIED.
- **The function for a missing name.** bash has `command_not_found_handle` since version 4.0 (VERIFIED 2026-12-27, the NEWS file of bash, `https://tiswww.case.edu/php/chet/bash/NEWS`, new features of 4.0), so bash 3.2 has none. That it runs in the POSIX mode of bash too: VERIFIED 2026-12-27 on the `ubuntu-24.04` image by the failing case of the second pass of the host test, which passed in the job `experiment-tests` of pull request #410.
- **The programs and the line numbers.** VERIFIED 2026-12-27 by reading the three tests and the scripts that they run, at commit `7f1178e`; none of them was started by hand for this record, and the Linux job ran the two that it runs. Whether the list is complete is UNVERIFIED until the job has run.
- **macOS.** No run of any of the three tests on macOS is recorded. Whether they pass there, with its Bash 3.2 and its own tools, and fit in the time limit, is UNVERIFIED.
- **The image, cost and root rights.** As in the evidence of the amendment of 2026-12-24 on stub script tests. By that evidence the image list does not name `shasum`, `seq` or `uuidgen`, and it says nothing about `stat`; that macOS brings them is UNVERIFIED, and a missing one fails the job.
- **A runner that does not come.** A `macos-26` job of this repository waited 15 minutes without a runner and was then cancelled: VERIFIED 2026-12-27 (evidence of the amendment of 2026-12-27 on the experiment crates).

## Amendment (2026-12-27): the lock-file job also writes the lock file of the crate list

Proposed 2026-12-27. It is accepted under PRD PD-112 with the CTO session's approval comment that names the head commit of the pull request that adds this section. It has no effect before that. Everything above stays as written and is read with this amendment.

**Context.** Ticket #349 asks that the crate list with its exact versions, which the amendment to ADR 0045 in pull request #405 proposes, is compared with a lock file that Cargo wrote, and it allows no lock file that was made on a development machine. This amendment keeps that rule for the folder below. The lock-file job of the amendment of 2026-12-25 writes one on a GitHub-hosted runner, but takes only the folders of F2/S-6 and SA/S-12.

**Decision.**

- **Folder.** The lock-file job also takes `third_party/crypto-crates/lock/`, so the typed workspace may name it beside the two experiment folders. For this folder, `--precise` takes the version in the tables of that ADR 0045 amendment in place of the version in the tables of ADR 0044. The build job does not take the folder.
- **What the folder holds.** A `Cargo.toml` with its own `[workspace]` table, which names the crates that item 1 of that ADR 0045 amendment has Kexat's manifests name, `poly1305` and `libc` included, each with an `=` version and the features that Kexat asks for, all from crates.io with no other source and no `[patch]`, and a `src/lib.rs` without code, without which Cargo refuses the manifest. The two commands below read the manifest and write a lock file, and they compile nothing. No other job, build or test takes the folder, so no code in it or named by it is ever built or run from it, and the two files admit no crate.
- **Commands.** The two that the job already runs: `cargo generate-lockfile`, then one `cargo update --precise` for each typed package. Nothing is built, and no package of a registry is downloaded.
- **Comparison.** The lock file is for all systems, so it holds packages that this list does not. The audit record states, by reading the log, the SHA-256 of the lock file and every difference from the list and from the packages that the ADR 0045 amendment names as not compiled. The lock file is not committed.

**What allows the run.** This amendment, once it is accepted: it extends to one more folder the lock-file job that the amendment of 2026-12-25 admits, with the same runner, conditions and commands. ADR 0044 (amendment of 2026-12-25) and PRD PD-152 speak of the experiment folders only, and neither allows a run for this folder.

**Not taken.** A new workflow or tool: the job does this already. A lock file written on a development machine: ticket #349 allows none. Adding the folder to the folders of the build job: it would let an entry on `main` build a list that no ADR admits.

**Evidence.** The facts about `cargo generate-lockfile` and `cargo update` are those of the amendment of 2026-12-25 ("Evidence") and of ADR 0044 ("The first lock file"), which says that both commands read the index only, download no package and run no package code. UNVERIFIED: that Cargo resolves the same list, which is what the run finds out.

## Amendment (2026-12-29): programs for the experiment SA/S-32

Proposed until the CTO session accepts it under PRD PD-112, with an approval comment that names the head commit of the pull request that adds this section; accepted with that comment. Everything above stays as written and is read with this amendment.

SA/S-32 (IMPLEMENTATION_PLAN section 2) shows what a GitHub-hosted macOS machine allows, and every other hosted experiment waits for it (section 2.9). Condition 9 of the ADR 0042 amendment of 2026-12-28 leaves the programs and actions of a hosted run to this ADR. This amendment admits them for two things and nothing else: the workflow of SA/S-32, started by hand under that amendment, and the test of its scripts with stand-ins. It admits no crate and nothing that is installed.

### Actions

| Action | Pin | Licence | Used for |
|---|---|---|---|
| `actions/checkout` | As the other workflows pin it | MIT | Checkout; its token is not kept |
| `actions/cache/save` | v6.1.0, `55cc8345863c7cc4c66a329aec7e433d2d1c52a9` | MIT | Item (4) of the row only: one attempt to save a harmless file that the job makes itself, in a job of its own with `cache-mode: none`. The attempt is meant to be refused |

The use of `actions/cache/save` here is a test of the refusal and no caching, so it is outside the use that the tool table gives that action. No step restores a cache.

**Why v6.1.0.** The row asks for a pinned version that does not read `ACTIONS_CACHE_MODE`, so that the call really reaches the service, and for the message `cache write denied:`. v6.1.0 is the newest release, does both, and runs on Node 24. The toolkit library reads the variable from version 6.2.0, and from 5.2.0 in its 5.x line. A later move of this pin is another amendment.

### Image programs, for the workflow

Each program is provided by the macOS image of the labels `macos-15`, `macos-26` and `xcode-27`, is not pinned (item 1), and is admitted for the use named here and no other. The shell and the base utilities keep the use that item 1 gives them, and `bash` runs the script of the experiment. Licences are UNVERIFIED (recalled).

| Image program | Licence | Used for |
|---|---|---|
| `bash` | GPL (the version on the image) | Runs the script of the experiment |
| `sudo` | ISC style | Root for the steps of items (1) to (3) that need it, as condition 6 of the ADR 0042 amendment of 2026-12-28 allows |
| `sw_vers`, `csrutil`, `fdesetup` | Apple, part of macOS | `sw_vers` reads the macOS version for the check of the first step (condition 1) and records it; `csrutil status` and `fdesetup status` are recorded |
| `dscl` | Apple, part of macOS | Lists the used UIDs, and creates the group and the account `_kxspike` |
| `launchctl` | Apple, part of macOS | Starts the LaunchDaemons of items (2) and (3) and prints their state |
| `clang`, with the linker it calls | Apache-2.0 with LLVM exception | Compiles the small programs of the experiment |
| `codesign` | Apple, part of macOS | Signs those programs ad hoc and reads the CDHash of the genuine one |
| `log` | Apple, part of macOS | Reads the launch constraint lines of the unified log, for item (3) |
| `xxd`, `base64` | Vim licence; Apple, part of macOS | Turn the CDHash into the data value of the `SpawnConstraint` |

### Image programs that the two actions start

The actions run on the Node 24 that the runner brings, and start these programs of the image themselves. They are admitted for that use in this workflow only, are not pinned (item 1), and no step calls them.

| Image program | Licence | Used for |
|---|---|---|
| `git` | GPL-2.0 | `actions/checkout` fetches the commit of the run |
| `tar`, as `gtar` where the image has it | GPL-3.0-or-later (`gtar`); BSD (the system `tar`) | `actions/cache/save` packs the harmless file before it asks the service to save it |
| `zstd`, also under the name `zstdmt`, or `gzip` where the image has no `zstd` | BSD or GPL-2.0 (`zstd`); GPL-3.0-or-later or BSD (`gzip`) | `tar` compresses the packed file for `actions/cache/save` |

### The test with stand-ins

`bash` is admitted in the Linux job of the tests of experiment code (amendment of 2026-12-25 on tests of experiment code on Linux) for the test of SA/S-32, which runs the script against stand-ins for every program of the table above except `bash`. The test also uses the shell utilities that item 1 admits. Apart from `bash` it reaches no real program of that table, the `sudo` of the runner included.

### Conditions

- Every condition of the ADR 0042 amendment of 2026-12-28 holds for the workflow. A run needs the yes that its condition 3 asks for.
- The workflow installs nothing and uses no other action.
- A workflow of any other experiment takes nothing from this amendment.

### Not taken

- **An older version of the cache action.** v5.1.0 also prints the message, and v4.3.0 and v5.0.5 do not. None is needed while the newest release does not read the variable.
- **A script that calls the cache service itself.** It would have to read the runtime token of the runner, which condition 5 of the ADR 0042 amendment of 2026-12-28 allows only inside an admitted action.

### Evidence

- VERIFIED 2026-12-29: the tag v6.1.0 of `actions/cache` points to the commit above (GitHub API); the release is the latest one, of 2026-06-26, with `node24` and `@actions/cache` 6.1.0 (https://github.com/actions/cache/releases/tag/v6.1.0).
- VERIFIED 2026-12-29 by reading the built file `dist/save-only/index.js` of that tag: it does not name `ACTIONS_CACHE_MODE`, and it prints the service's `cache write denied:` message as a warning, without failing the step.
- VERIFIED 2026-12-29: the toolkit's release notes of the cache package give 6.2.0 and 5.2.0 as the versions that begin to read the variable (https://github.com/actions/toolkit/blob/main/packages/cache/RELEASES.md).
- VERIFIED 2026-12-29: `SpawnConstraint` in a launchd property list is enforced from macOS 14 (https://developer.apple.com/videos/play/wwdc2023/10266/).
- UNVERIFIED: that a save under `cache-mode: none` is answered with that message and not with another error (no public log of that case was found); how the constraint behaves with SIP off. The run of SA/S-32 finds both out.

## Amendment (2026-12-30): the linker of Rust programs on macOS

Proposed until the CTO session accepts it under PRD PD-112, with an approval comment that names the head commit of the pull request that adds this section; accepted with that comment. Everything above stays as written and is read with this amendment.

### `cc` and `xcrun` on macOS

The amendment of 2026-12-24 admits the C compiler of the image as the linker of Rust programs on Linux, and the amendment of 2026-12-25 admits `cc` and `xcrun` on macOS for the build job of the experiment crates only. On macOS the Rust compiler also links every program and test program with `cc`, and asks `xcrun` for the system SDK. This use is admitted: `cc`, with the assembler and the linker that it calls, and `xcrun`, as programs of the macOS image, for the pinned toolchains of item 2, in any CI job that this ADR allows to build Rust code. Licences are UNVERIFIED (recalled). Nothing is installed and no crate is admitted.

### The amendment of 2026-12-29

- `dscl` lists the used group IDs as well as the used UIDs.
- In "The test with stand-ins", "the table above" means the table "Image programs, for the workflow".

### Evidence

- VERIFIED 2026-12-25: `rustc` 1.100.1 links with `cc` and asks `xcrun` for the SDK on macOS (`rust-lang/rust`, tag `1.100.1`, `compiler/rustc_codegen_ssa/src/back/link.rs`).
- VERIFIED 2026-12-30: the software list of `macos-26` names Rustup 1.29.3 and Rust 1.100.1 (`actions/runner-images`, `images/macos/macos-26-arm64-Readme.md`).
- VERIFIED 2026-12-30 by reading `experiments/SA-S-32/run.sh`: line 39 lists the group IDs with `dscl`.

## Amendment (2026-12-30): the package check

**Status of this amendment: Accepted** by the owner's decision in chat on 2026-12-30, which is the maintainers' approval of its substance (PRD PD-176, PD-129). Items 11 and 12 were accepted by a second decision of the owner in chat on the same day. It takes effect with the merge of the pull request that adds it.

**Context and problem.** Item 5 admits `cargo-deny` and `cargo-vet` and lets both run on every pull request. It does not say what turns the job red, in which order it runs with the jobs that compile, or how the copies in `vendor/` are compared with the published packages, which ADR 0013 asks for (amendment "conditions and checks for the SQLCipher pin", item 5). A `cargo-vet` entry names a version. It says nothing about the files in `vendor/`, and those are what a build compiles.

**Decision.** Two parts. The package check is one job with two tools. The comparison of `vendor/` stays where ADR 0013 puts it, in each job that compiles an outside package. Both parts cover the root workspace and, once it exists, `fuzz/`; an "outside package" below is one that these two bring in.

1. **The package check.** For each of the two workspaces it runs `cargo-deny --locked check -D index-failure`, with `deny.toml` in the root named as its settings file, and `cargo-vet vet --locked --store-path <checkout>/supply-chain`. The first looks for security notices, withdrawn versions, licences (ADR 0032), sources, and banned and duplicate packages. The second asks for a review or an exemption for every package version from crates.io (ADR 0044, amendment of 2026-12-30). Both are started by their own names, with the variable `CARGO` naming the pinned Cargo, in an empty folder outside the checkout and with the paths of the manifest, the settings and the entries. So no alias has a say in them, and `cargo fetch`, which `cargo-deny` starts first, reads crates.io and not `vendor/`.
2. **When.** The job starts by itself for each pull request, for each push to `main`, and in every other run that compiles an outside package, a release run included. It leaves nothing out, and the required aggregator (ADR 0047) counts it. This is an engineering choice, stricter than PD-176 (b) asks: a rule that decides when to leave a step out needs a list of paths, and each gap in such a list is a way around the check.
3. **The comparison.** Each job that compiles an outside package first compares its own `vendor/` with the published packages, by the rules of ADR 0013 (amendment "conditions and checks for the SQLCipher pin", item 5, with its correction of 2026-12-25). `cargo vendor --locked` with a Cargo home of its own and into an empty folder outside the checkout, and `diff -r --no-dereference`, find every difference in names, kinds and content that these rules count, except one: Cargo leaves out a file named `.cargo-ok` at any level. A crate file that holds one below the root of the package therefore fails the step too. A changed executable bit is not found. Without an outside package there is no `vendor/`, and the step passes. If only one of the two exists, it fails. The comparison itself also checks the recorded hashes of the three SQLCipher packages, with the list of packages that are never built, as ADR 0013 says. That part exists before one of the three is admitted.
4. **Red.** A failed step fails the job. So does a download that still fails when a tool needs the file, a tool whose checksum differs, and a package whose state cannot be looked up, which is only a warning without `-D index-failure`. The package check also fails when the repository holds a file `deny.exceptions.toml` or `.deny.exceptions.toml`, from which `cargo-deny` takes further licences, and when, outside `vendor/`, two paths in the repository differ in letter case only, or a path has a character outside ASCII: macOS could then build from another lockfile than the one that was checked.
5. **Before the compiler.** A job that compiles an outside package starts only after the package check and `check-allowlist` (item 9) of the same run are green. This holds for every run of item 2, a release run included. As long as the pull request leaves the workflow and the check alone, the code of a package that has no entry yet, its build script included, therefore does not run in CI. The packages of `cargo-fuzz` stay the exception that item 4 of this ADR states. No step of the check or the comparison is meant to compile a package, and `cargo vendor` is meant to write the files that the comparison expects. Both are UNVERIFIED until the change that adds the job shows them.
6. **Settings of `cargo-deny`.** `unknown-registry`, `unknown-git`, `yanked` and `multiple-versions` are set to `deny`, because their default is a warning. `unsound` and `unmaintained` are set to `all`, because their default covers only packages that Kexat names itself. `all-features` is set to `true`, `include-dev` under `[licenses]` and `multiple-versions-include-dev` too, because packages behind an optional feature and packages that only tests use are otherwise left out. `targets` stays empty, so that the packages of every platform and behind every `--cfg` flag are looked at. A notice that does not concern Kexat, a package that is needed in two versions, and the licence of a package that is never built, get an entry with a reason. When `cargo-deny` is red for a package that is never built, such an entry is the only answer: a target filter or a list of allowed packages would hide other packages too. For a licence, a second version or a withdrawn version, it names the exact version. An entry for a security notice names the notice and no version, so it silences the notice for every version of the package. It always has an `allow` list with the exact name and version of each package that depends directly on the affected one, and the check is red for any other direct dependent, but for nothing further away. For a package that is never built, such an entry is allowed only when no version that the notice covers is in a graph that Kexat builds, and its reason names the versions that were looked at. No step checks that an entry has the list and the reason; the approval of every change in `deny.toml` holds it.
7. **Settings of `cargo-vet`.** The project keeps its own entries. It imports no list of another project and uses no `trusted` and no wildcard entry, because both accept versions that nobody of this project approved, and no `[policy]` entry, because one can ask for less. No step checks this; the approval of every change in `supply-chain/` holds it.
8. **Waiting time.** `.cargo/config.toml` sets `global-min-publish-age` to 21 days, so Cargo leaves out versions that the index shows as younger when it chooses new ones. A version without a publish time passes. `CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow` lifts this for one command, for a version that fixes a security fault. It lifts it for every package that the command chooses. Such a command therefore upgrades one named package, and the pull request gives a reason for each new version in the lockfile that is younger than 21 days. CI does not check the age, so the review has to. The limit protects the machine on which somebody upgrades. It does not apply to a program that `cargo install` takes from crates.io.
9. **What `check-allowlist` and each job hold.** Together they hold the rest of items 5 and 6 of that ADR 0013 amendment, among it the bans on replaced sources. Both parts exist before the first outside package is admitted.
   - **In the repository: `check-allowlist`.** It compares each lockfile with the lists that ADR 0013 names, and the manifests with its bans. Each row of a list records the licence that the package declares, and for every outside package of a lockfile the check compares it with the copy in `vendor/`. `check-allowlist` also allows two files and refuses every other Cargo settings or toolchain file: `.cargo/config.toml` in the root, with only the waiting time of item 8 and the source replacement that ADR 0013 records, and `rust-toolchain.toml` in the root, with only a `channel` that is a plain version number, a `profile`, and lists of components and targets. Any other key fails the check, and the values are compared too, so neither file includes another file or names a program, a lockfile, a variable or a folder other than `vendor/`. Letter case makes no difference, and `vendor/` and `experiments/` are left out. The check itself starts no Cargo, and it is green before the package check starts. `third_party/crypto-crates/lock/` holds the manifest of another workspace, which ADR 0013 does not allow there. That folder is gone, or a record of the maintainers allows it, before this check exists.
   - **Outside the repository: the job.** No other job can see its parent folders, Cargo home, environment and command lines. Each job that starts Cargo for one of the two workspaces, the package check included, therefore starts it with a Cargo home that was empty when the job began, with only the variables of a fixed list, one of which sets `RUSTUP_TOOLCHAIN` to the version that this ADR pins for that job, and with command lines of its own that are fixed and hold no `--config`. It stops when a parent folder or the Cargo home holds a Cargo settings file. Before it compiles, it asks `cargo tree` for the graph of its own build, with the target, the features and the flags of that build, and stops when a package of the list of packages that are never built is in it. What `cargo-fuzz` and `cargo-llvm-cov` add to the command lines and variables themselves is written beside the fixed list.
10. **Programs and limits.** `cargo -V`, `cargo metadata`, `cargo fetch`, `cargo tree` and `cargo vendor` of the pinned toolchain, also when one of the tools starts them; `git`, for the list of files and the database of security notices; `diff` and `tar`. The two tools are installed as item 6 of this ADR says. The package check has a standard runner with a label of item 11 of this ADR, a time limit, a token that can only read, no secret, no cache and no artifact.
11. **The experiments F2/S-6 and SA/S-12.** The package check covers no workspace under `experiments/`. Exception 2 of ADR 0044 and the amendment of 2026-12-25 on `cargo` for the crates of these two experiments both end on the day when CI runs the two tools. Instead, they stay in force until each of the two experiments has its result on record, for no other purpose and with every condition of exception 2 unchanged.
12. **The settings file and the jobs for experiment crates.** Item 2 of the amendment of 2026-12-25 on `cargo` stops these jobs when the root of the checkout holds a Cargo settings file, and item 8 adds one. Instead, the script deletes `.cargo/config.toml` in the root of its own checkout before it starts `cargo`, so that none of its settings has an effect in these jobs. The job that resolves a list of packages sets the waiting time of item 8 as a variable instead. The script still stops at every other such file, a link included. The settings file of item 8 is added only after the script has changed in a harness pull request of its own.

**What the package check cannot find.**

- A hostile or faulty line that the reviewer read and did not recognize.
- Anything in a package that entered with an exemption.
- A fault for which the RustSec database has no notice, for example one that only the maker of the package has announced on GitHub, or one in a package that the lockfile lists and no feature of Kexat brings in.
- A fault whose notice an entry in `deny.toml` silences, in any version of the package and for any use of it, as long as every package that depends directly on it is on the `allow` list of the entry. The review of every change of a lockfile therefore looks at each such entry again.
- A known fault in the Rust toolchain, its standard library included, or in a CI tool. Both tools look only at the packages of the two workspaces.
- Whether somebody did the review that an entry records.
- Outside code that Kexat's own source copies, includes from another folder, or downloads in a build script or a test. The tools treat all of it as Kexat's code, so the review of the pull request has to notice it.
- What a package does on a computer where it is built before CI has checked it.
- A change of the check itself in the same pull request: the workflow file, the scripts of `check-allowlist` and of the comparison and their lists, `supply-chain/`, `deny.toml`, `.cargo/` and the toolchain file are read as the pull request has them. The review has to recognize such a change, and one that loosens the check needs the maintainers (AGENTS.md section 8).
- A new security notice between two runs. If no pull request is opened for a while, nobody is told.

**Options not taken.**

- **`cargo-deny` alone.** It knows only what others have reported.
- **`cargo-vet` alone.** It trusts git and folder dependencies, and it does not read `vendor/`.
- **Comparing each package with the repository that it names, or OSS Rebuild.** Most runs end without a comparison (Evidence), and the reviewer reads the published package anyway, so a file that is only there is in front of them.
- **Lists of other projects.** Six public lists cover 15 of the 140 versions of the cryptography set.
- **A script of our own in place of these tools.** More to maintain, and nothing gained.

**Evidence.** Read on 2026-12-30.

- Firefox runs the same combination: one CI task vendors the packages again and runs `cargo vet`, when a lock file, a manifest, `supply-chain/` or the vendored folder changed. VERIFIED, https://hg-edge.mozilla.org/mozilla-central/raw-file/tip/taskcluster/kinds/source-test/vendor.yml and https://hg-edge.mozilla.org/mozilla-central/raw-file/tip/build/docs/rust.md
- Wasmtime runs `cargo deny` and `cargo vet --locked` when `Cargo.lock` or `supply-chain` changed. VERIFIED, https://github.com/bytecodealliance/wasmtime/blob/main/.github/workflows/main.yml
- `cargo-vet` enforces entries for packages of crates.io and treats folder, git and other registry dependencies as trusted. VERIFIED, https://github.com/mozilla/cargo-vet/blob/main/book/src/first-party-code.md
- The defaults of `unknown-git`, `unknown-registry`, `yanked` and `unsound`. VERIFIED, https://github.com/EmbarkStudios/cargo-deny/blob/main/docs/src/checks/sources/cfg.md and https://github.com/EmbarkStudios/cargo-deny/blob/main/docs/src/checks/advisories/cfg.md
- `cargo vendor` ignores the source replacement of the repository unless it is told otherwise, so it downloads from crates.io. VERIFIED, https://doc.rust-lang.org/cargo/commands/cargo-vendor.html
- The two settings of the waiting time, stable since Cargo 1.100. VERIFIED, https://doc.rust-lang.org/cargo/reference/config.html
- On 2026-08-20 somebody published `arrayref` 0.3.10 from its maintainer's account with a new dependency whose build script loaded malware. It was online for 86 minutes. VERIFIED, https://blog.rust-lang.org/2026/08/20/supply-chain-attack-on-arrayref/ . `cargo-vet` stops such a version, and so does the waiting time. A `trusted` entry for that account would have let it pass.
- `faster_log`, a copy of another package with code that steals keys, was online from May to September 2025. VERIFIED, https://blog.rust-lang.org/2025/09/24/crates.io-malicious-crates-fasterlog-and-asyncprintln/ . `cargo-vet` stops it, and the waiting time does not.
- Of 20,000 published versions, 10.3 percent were rebuilt byte for byte, and 68.6 percent of the runs ended before a comparison. VERIFIED in the abstract only, https://arxiv.org/abs/2612.21103v1
- The 15 of 140 versions: counted by script over the lists of Mozilla, Google, Bytecode Alliance, ISRG, Zcash and Embark, for `safe-to-deploy` at the exact version. VERIFIED.

**Consequences and accepted compromises.** A new security notice can turn an unrelated pull request red. That is wanted: the fault is on `main` already. An upgrade takes two pull requests, the entry first and the version after it (AGENTS.md section 12); one approval of the maintainers can cover both.

**Revisit conditions.** `cargo-vet` or `cargo-deny` is no longer maintained; the job takes longer than five minutes; a harmful package passes it.

## Amendment (2026-12-30): the lock-file job no longer takes the crate list

**Status of this amendment: Accepted** by the owner's decision in chat on 2026-12-30, which is the maintainers' approval of its substance (PRD PD-129). It takes effect with the merge of the pull request that adds it.

**Context.** The amendment of 2026-12-27 on the crate list let the lock-file job take the folder `third_party/crypto-crates/lock/`. The one run it was written for has been made, and its result is in the [audit record](../../third_party/crypto-crates/AUDIT.md). The folder holds the manifest of another workspace, which ADR 0013 does not allow there. `check-allowlist` (ticket #510) will refuse it for that reason.

**Decision.** The amendment of 2026-12-27 "the lock-file job also writes the lock file of the crate list" no longer applies, and the folder is deleted in a pull request of its own right after this one. The job takes the folders of F2/S-6 and SA/S-12 only. The option in the workflow, `LOCK_ONLY` and `check_list_manifest` in the script, and the tests that belong only to them are removed in a harness pull request after that. Until then the option still works on every branch that holds the manifest. Such a run is no longer allowed. The audit record changes with the folder.

**Not taken.** A record that allows the folder: `check-allowlist` would need an exception for a second workspace, for a run that nobody plans to repeat.

**Consequences.** A later comparison of the crate list with a lock file is made with `Cargo.lock` of the root workspace, once packages are admitted. The manifest that the run used stays in the history at the commit that the audit record names.

**Revisit conditions.** None.

## Amendment (2026-12-31): libsodium for the check of the two seals

**Status of this amendment: Proposed.** It is accepted when the maintainers' approval of its substance is recorded on the pull request that adds it (PRD PD-129), and it takes effect with the merge of that pull request. Everything above stays as written and is read with this amendment.

**Context and problem.** ADR 0042 (amendment of 2026-12-30, item 4) leaves the last step of the two seals, the value seal and the `K_val` wrap, to an independent library. The vectors in `Vectors/0.1/` come from the Python standard library, which has no XChaCha20-Poly1305, so they stop at the key, the nonce, the associated data, the plaintext and the order of the stored parts. A library has to make the sealed bytes, and CI has to notice when they no longer fit the vectors. This ADR admits no such library yet.

**Options considered.**

1. **libsodium from the Ubuntu archive, unpacked in the job (chosen).** It is a C library and shares no code with the `chacha20poly1305` crate. One function does the whole construction, so nobody puts it together from parts. The signed index of the archive gives the size and the SHA-256 of the package.
2. **OpenSSL of the runner image.** It has ChaCha20-Poly1305 with a nonce of 12 bytes and no XChaCha20-Poly1305. The step that derives the subkey would be code of this project, which AGENTS.md section 3 rule 1 forbids.
3. **A package from PyPI or npm.** It adds a package manager and more outside code, and gives the same library or one that is less known.
4. **`apt-get install`.** It needs root rights, runs the scripts of the package and takes the version of the day.

**Decision.** The following are admitted for one job of `.github/workflows/harness.yml`, and for nothing else.

| Tool | Version | Licence | Used for |
|---|---|---|---|
| `libsodium23`, Ubuntu 24.04, amd64 | 1.0.18-1ubuntu0.24.04.1, 161,290 bytes, SHA-256 `74d6f8fbd65f7f71b6f4f4223bef5fb57c1c14cd4e9ce788ead2b88e8c3ee236` | ISC; some files are BSD-2-Clause, MIT, CC0 or public domain, and one entry is GPL-2.0-or-later | Its shared object `libsodium.so.23.3.0` seals and opens made-up values and published test values |
| `curl` | Of the image | curl licence | Downloads that one package from `archive.ubuntu.com` or, when that fails, from `snapshot.ubuntu.com` |
| `sha256sum` | Of the image | GPL-3.0-or-later | Checks the package |
| `dpkg-deb` | Of the image | GPL-2.0-or-later | Unpacks the package into a temporary folder with `--extract`, which runs none of its scripts |
| `tar` | Of the image | GPL-3.0-or-later | Started by `dpkg-deb`, for that step only, to write the files into the folder |
| `python3` with `ctypes` of its standard library | Of the image | PSF-2.0 | Runs the script of the check, which loads the shared object |

1. **When.** The job starts by itself on every pull request and on every push to `main`. The required aggregator (ADR 0047) counts it. No list of paths decides whether it runs.
2. **The package first.** The job compares the size and the SHA-256 before it unpacks the package. Both sources have to give this one file. A download that fails at both sources, another size and another SHA-256 each make the job red. None of them skips the check. The second source is an exception to the rule "Failure" of section 6 (Installing tools), which lets no job fall back to another source. It holds for these two addresses in this job only, because both have to give the same file with the committed size and SHA-256. The archive drops a version when a newer one replaces it, and the snapshot service keeps it.
3. **The library next.** Before the library judges a vector of Kexat, it has to give the published result of appendix A.1 of draft-irtf-cfrg-xchacha-03.
4. **Four functions.** The script calls `sodium_init`, `sodium_version_string`, `crypto_aead_xchacha20poly1305_ietf_encrypt` and `crypto_aead_xchacha20poly1305_ietf_decrypt`. Another function needs an amendment.
5. **Nothing is installed.** The job uses no `sudo`, no package manager, no secret, no cache, no artifact and no action other than `actions/checkout`. Its token can only read the repository, it has a time limit, and it runs on `ubuntu-24.04`.
6. **Never in Kexat.** No program of Kexat links the library, no output of the job reaches a build, and it runs on no machine other than a GitHub-hosted runner. Keys, nonces and plaintexts are made-up values or published test values.
7. **A new version is a new pin.** This table and the workflow then change by an amendment and a harness pull request. The security notices are looked up again on that day.

**What a green job shows.** The committed sealed bytes are what libsodium makes from the committed inputs, and libsodium refuses the changed ones. That is one implementation, checked with published vectors. It becomes a comparison of two implementations when the Rust code of the seal gives the same bytes. Until then a green job is no evidence for the cryptography gate, and the verdict on both layouts stays provisional (ADR 0042, amendment of 2026-12-30, item 4).

**Security implications.** The job loads outside code on a hosted machine that holds nothing of value and is deleted after the run. A manipulated library could give wrong bytes. The published vectors would show most such faults, and the later comparison with the Rust code the rest; a wrong library alone opens no gate. The job does not find a mistake in the inputs, which come from the ADR texts and are reviewed as vectors. No guard changes and no security claim is added.

**Consequences.** When both sources are down, every pull request waits. The committed SHA-256 keeps the package fixed, so a security update of Ubuntu does not reach the job by itself. For a job that handles only test values, a known fault matters when it touches one of the four functions.

**Evidence.**

- VERIFIED 2026-12-31: `main/binary-amd64` of `noble-updates` (dated 2026-12-30) and of `noble-security` (dated 2026-12-31) name this version, size and SHA-256. The `InRelease` file of each holds the SHA-256 of that index, and `gpgv` accepts its signature with the archive key of Ubuntu.
- VERIFIED 2026-12-31: the files from `archive.ubuntu.com` and from `snapshot.ubuntu.com` (time 20261230T000000Z) both have this SHA-256. The field `Depends` names only `libc6`.
- VERIFIED 2026-12-31, security notices of libsodium in Ubuntu 24.04: OSV (`api.osv.dev`, `Ubuntu:24.04:LTS`) lists none for this version, and CVE-2025-69277 with USN-7949-1 for the version before it. The OVAL data of Ubuntu for 24.04 (dated 2026-12-30) names no other entry for the package, and calls this one fixed in 1.0.18-1ubuntu0.24.04.1. The project itself has published no advisory on GitHub. The CVE search page of Ubuntu did not answer on that day.
- VERIFIED 2026-12-31: CVE-2025-69277 is a missing check in `crypto_core_ed25519_is_valid_point` (https://ubuntu.com/security/CVE-2025-69277). The job calls no Ed25519 function, so the flaw is out of its reach even without the fix.
- VERIFIED 2026-12-30: the file `copyright` of the package gives the ISC licence for every file that no other entry names, and the other licences of the table.
- VERIFIED 2026-12-30: appendix A.1 of draft-irtf-cfrg-xchacha-03 holds a complete example (https://www.ietf.org/archive/id/draft-irtf-cfrg-xchacha-03.txt).
- VERIFIED 2026-12-31: the software list of `ubuntu-24.04`, image version 20261129.29.1, names curl 8.5.0, dpkg 1.22.6 and Python 3.12.3, and does not name libsodium (`actions/runner-images`, `images/ubuntu/Ubuntu2404-Readme.md`).
- VERIFIED 2026-12-31: `dpkg-deb --extract` starts `tar` to write the files (source of dpkg 1.22.6, `src/deb/extract.c`, function `extracthalf`, https://raw.githubusercontent.com/guillemj/dpkg/1.22.6/src/deb/extract.c). It reads the zstd data of the package with the library `libzstd1`, which the `dpkg` package of Ubuntu 24.04 needs (`Pre-Depends` in the index of `noble-updates`).
- UNVERIFIED: the licences of the programs of the image, which are recalled.

**Revisit conditions.** A security notice that touches one of the four functions, an `ubuntu-24.04` image that is withdrawn, or a use of the library outside this job.

## Amendment (2026-12-31): corrections to the libsodium amendment

**Status of this amendment: Proposed** until the CTO session accepts it under PRD PD-112, with an approval comment that names the head commit of the pull request that adds this section; accepted with that comment. It is read with the amendment of 2026-12-31 "libsodium for the check of the two seals", called the first amendment here. It admits no further tool and loosens nothing.

**Context.** The first amendment leaves open which copy of libsodium the script loads, and some of its sentences say more, or less, than what holds. No job uses it yet.

**Decision.**

1. **The unpacked file, by its full path and its own hash.** The script takes the absolute path of the unpacked `libsodium.so.23.3.0`. Before it loads the file, it compares the SHA-256 of the file with the value `fe00408090ea084504d7cb0130af56a22554fe299034b864551b65a64ca8a7b5`, which the script holds. Another hash, a path that is not absolute, a missing file and a symbolic link at that place make the job red before any library is loaded, and a test shows each of the four. The image probably has a copy of its own (Evidence), and a load of that copy would make the check of the package say nothing about the library that runs. A path cannot rule it out, because an installed copy has a full path and the same file name too, and the version text cannot, because both Ubuntu versions of the package print 1.0.18. The hash can: a file that has it is the unpacked file byte for byte, wherever it lies. The committed sealed bytes come from the unpacked file too.
2. **More published vectors.** Besides the example of the draft, the library has to pass the XChaCha20-Poly1305 file of Wycheproof, which ADR 0013 names (amendment of 2026-12-30, "Vectors"). A test is left out only when its nonce does not have 24 bytes, because the two functions take no other size. The log names each test that is left out by its number in the file, with this reason. The job is red unless 306 tests ran and 9 were left out.
3. **The canary item is covered.** Its stored form (ADR 0051) is a value seal with a fixed content. The job seals and checks it like the value seal and the `K_val` wrap.
4. **The package is no upstream release binary.** The rule "Release binaries" of section 6 (Installing tools) takes a tool from the release of its own project. This package is built by Ubuntu and is a second exception to that section, for this job only. Its hash was compared with the signed index of the Ubuntu archive at admission, and the workflow of the job, which is a harness path, holds it and compares the download with it.

**Sentences of the first amendment that are read differently.**

- *Option 1, "shares no code".* The crate and libsodium are separate code bases, and neither contains the other. One part has a common origin: the portable backend of the crate `poly1305` began as a port of poly1305-donna, and libsodium holds a poly1305-donna version too. A fault from that origin could stay unseen when both sides run that part. On amd64, the processor type of the job, libsodium 1.0.18 runs its separate SSE2 version instead.
- *Option 4, `apt-get install`.* This package has no installation script, so that reason does not hold for it. The need for root rights and the version of the day remain, and they are enough.
- *"The Rust code of the seal", in "What a green job shows".* It means the known-answer test on the `chacha20poly1305` crate that ADR 0042 asks for (amendment of 2026-12-30, item 4). That test needs no product code. The verdict on the two layouts waits for it and not for product code.
- *"Most such faults" and "the rest", in "Security implications".* The published vectors show a fault only for lengths and values that they contain. Those of Wycheproof with a nonce of 24 bytes have plaintexts of up to 513 bytes; the one sealed input of 1,048,576 bytes is compared only when the crate gives the same bytes. A library made to deceive runs inside the process of the check and could fake its result. The pinned hash and the signed index stand against that, and not the vectors.

**Consequences.** The job is written to this amendment and merges after it.

**Evidence.**

- VERIFIED 2026-12-31: the image script `install-php.sh` of `actions/runner-images` installs `php<version>-cli`, the software list of `ubuntu-24.04` names PHP 8.3.6, and the index of `noble-updates` gives `libsodium23` as a dependency of `php8.3-cli`. UNVERIFIED: that a running machine has the copy.
- VERIFIED 2026-12-31: the control archive of the package holds `control`, `md5sums`, `shlibs`, `symbols` and `triggers`, and no script (`dpkg-deb --ctrl-tarfile`). The file `libsodium.so.23.3.0` in it has 355,040 bytes and the SHA-256 of item 1.
- VERIFIED 2026-12-31: the source of libsodium 1.0.18 chooses the SSE2 version of Poly1305 when the processor has SSE2 (`src/libsodium/crypto_onetimeauth/poly1305/onetimeauth_poly1305.c`), and its portable version is in `poly1305/donna/`.
- VERIFIED 2026-12-31: `src/backend/soft.rs` in `poly1305` 0.9.1 says that it was originally a port of poly1305-donna. The crate file has the SHA-256 of `third_party/crypto-crates/packages.sha256`.
- VERIFIED 2026-12-31: the Wycheproof file at commit `cb2308fa39a7451e03405ef4796d62dc9924d82d` has 315 tests. 306 have a nonce of 24 bytes, and the longest plaintext of these has 513 bytes.

**Revisit conditions.** Those of the first amendment.

## Amendment (2026-12-31): programs of the local hooks

**Status of this amendment: Accepted** by the maintainers (2026-12-31), with the ADR 0047 amendment of the same day "one git hook in place of the local agent hooks". It takes effect with the merge of the pull request that adds both.

**Decision.** The uses that the entry "Image programs" of the tool set gives to `commit-checks.sh`, `stop-checks.sh` and `test-hooks.sh` end with these files: `jq` for hook input and replies, the `cargo` calls of the hooks and of their tests, `pgrep` and `pkill`. `jq` stays admitted for the `required` job, and `cargo` for every other use that this ADR names. The new hook and its test use `git`, `bash`, `python3` and the POSIX utilities `mktemp` and `rm`, all of them admitted above.

**Consequences.** No new program, action or package.

**Revisit conditions.** None.

## Amendment (2027-01-01): the tools that read the built programs

**Status of this amendment: Proposed** until the CTO session accepts it under PRD PD-112, with an approval comment that names the head commit of the pull request that adds this section; accepted with that comment.

**Context and problem.** ADR 0013 wants proof of how SQLCipher got into `kexatd`, and IMPLEMENTATION_PLAN section 3.4, rule 8 wants to know which programs hold it. Both need tools that read a built file. So far this ADR admits two such tools, and only for the crates under `experiments/`.

**Decision.** These programs of the images are admitted, each for the one use and the jobs named here. None is pinned and none is downloaded.

| Image program | Job | Used for |
|---|---|---|
| `nm` | `programs` on macOS, `script-tests` on Linux | Lists symbols |
| `otool` | `programs` | Lists the libraries that a program loads |
| `readelf` | `script-tests` | The same on Linux |
| `xcrun` | `programs` | Names the version and the folder of the SDK |
| `cc`, `ar` | `programs` | Build SQLCipher and link the two programs |
| `ar -t` | `programs` | Lists the members of a library, which shows whether `nm` has read them all |
| `pkill` | `programs`, `rust` | Ends a `kexatd` that the job has started |

The labels `macos-15` and `xcode-27` now serve the job `rust` as well, so that the tests of both programs run on macOS 15, 26 and 27.

**Security implications.** `nm`, `otool` and `readelf` only read files, and `xcrun` is only asked for the version and the folder of the SDK. A tool that fails or prints nothing usable makes the job red. No security claim is added.

**Revisit conditions.** An image without one of these programs, or a build of a third program.

## Amendment (2027-01-01): a second SQLCipher for the known-answer file

**Status of this amendment: accepted** 2027-01-01 by the maintainers, for the one run described here and for a repeat of it after a technical failure, and for nothing else.

**Context and problem.** ADR 0013 wants a database file that another build of SQLCipher made, with another crypto provider (amendment "conditions and checks for the SQLCipher pin", item 9, and item 4 of its corrections of 2026-12-25). Kexat has to read it. No tool of this ADR can make that file.

**Options considered.**

1. **The package of Ubuntu 24.04 (chosen).** Ubuntu built it, from an older source and with OpenSSL. Its hash comes from a signed index.
2. **Our own build of SQLCipher with OpenSSL.** It would use the source and the build settings of this project again, so a mistake in either could be in both files.

**Decision.** Two packages are admitted for one run on GitHub. Both have version 4.5.6-1build2 for amd64 and come from `archive.ubuntu.com`, folder `pool/universe/s/sqlcipher/`.

| Package | Holds | Size in bytes | SHA-256 |
|---|---|---|---|
| `sqlcipher` | The program | 759,434 | `237b2dbee00330358f62edc86203180e7b60d3a7ed100b0a3f5c0f65c9f7865e` |
| `libsqlcipher1` | The library with SQLCipher | 606,724 | `30ffc3589facffbd72fc8720fb5ab7448b4dfb6e99929f0f41b4b3321f45a611` |

1. **One use.** The package makes the known-answer file, and it reads one file that Kexat wrote, so that both directions are tried. If the run breaks for a technical reason, the same run may be repeated. Any other use needs a new decision of the maintainers. `Vectors/known-answers/sqlcipher/other_build.sh` holds every step.
2. **One place.** The run happens on GitHub-hosted machines, and the package only on `ubuntu-24.04`. The workflow stands on a branch of its own that is never merged. CI on `main` reads the finished file and never fetches the package.
3. **Before use.** The script compares both hashes and stops on a difference. It unpacks with `dpkg-deb --extract` into a temporary folder, installs nothing and needs no root rights. `curl` and `sha256sum` of the image do the rest.
4. **Made-up data only.** The key and the three rows are made up and stand in the script. The package never comes near a real secret, a program of Kexat that is given to anyone, or a Mac of a person.

**Security implications.** Outside code runs on a machine that holds nothing of value and is deleted afterwards. A faulty package could make a wrong file; Kexat would then fail to read it, and nobody would take that for a pass. The package is old, which does not matter for two files that this project makes itself. No security claim is added.

**Evidence.**

- VERIFIED 2027-01-01: the index `universe/binary-amd64/Packages.gz` of `noble` names these versions, sizes and hashes. `InRelease` of `noble` (dated 2024-04-25) holds the SHA-256 of that index, and `gpgv` accepts its signature with the archive key of Ubuntu. The two downloaded files have the hashes.
- VERIFIED 2027-01-01: the indexes of `noble-updates` and `noble-security` for `universe` on amd64 name no newer version.
- VERIFIED 2027-01-01: the library needs `libcrypto.so.3` of OpenSSL (`readelf -d`). The file `copyright` puts most files into the public domain and `src/crypto.h`, `src/crypto.c` and `src/crypto_impl.c` under BSD-3-Clause.
- VERIFIED 2027-01-01: OSV lists CVE-2019-8457 and CVE-2020-27207 for this version (`api.osv.dev`, `Ubuntu:24.04:LTS`).
- VERIFIED 2027-01-01, by the one run (GitHub Actions run [53128440128](https://github.com/quiet-node/kexat/actions/runs/53128440128)): on the image `ubuntu24` 20261129.29.1 both packages had the hashes above, and the program ran with the libraries of the image. It named itself SQLCipher 4.5.6 community with OpenSSL 3.0.13. A test build of `kexat-store` on macOS 26.7.3 read its file, and it read the file that this test build wrote: the three rows came back, and its integrity checks found no fault. [README.md](../../Vectors/known-answers/sqlcipher/README.md) of the file holds the details.

**Revisit conditions.** The file has to be made again, for example because the settings of ADR 0013 change.

## Amendment (2027-01-01): programs for the release and the installer of Kexat 0.0.1

**Status of this amendment: Proposed** until the CTO session accepts it with an approval comment that names the head commit of the pull request.

**Context.** ADR 0059, amendment of 2026-12-31, item 8, leaves the tools and rules of the release workflow of 0.0.1 to this ADR. Item 1 admits a program of the image only for the uses that this ADR names.

**Decision.**

1. **One build.** The job `programs` of `harness.yml` builds both programs and compares the build of `kexatd` with its record. It then signs and packs these same files. Its last check unpacks the archive and applies the rules of `check_programs.py` to the two files in it, beside the builds that this script makes itself. The job hands the archive on right after this check, before any code of the pull request runs on this machine; a job that is repeated replaces the archive of the attempt before, so a run has one. The job `install` installs this archive with `install.sh` on macOS 15 and on macOS 27, and the release publishes it. Nothing is built for the release alone. No spike row takes its result from these two jobs, so they are not hosted spike runs, and the ban on artifacts in condition 7 of the ADR 0042 amendment of 2026-12-28 is about something else.
2. **The release workflow.** Only the tag `v0.0.1` starts `.github/workflows/release.yml`. It resolves the tag to a commit and looks for the successful push run of `harness.yml` on `main` with that head commit. Without such a run, or when the run holds no archive, nothing is published. Runs of pull requests do not match this search, so their archives are out of reach. The checksum file that the job `programs` made travels with the archive, and the workflow verifies it once more. GitHub lets every job of a run store an artifact under a name that is already taken, and the workflow gets the last one stored. A program or a test on `main` that swaps the archive together with its checksum file would therefore go unnoticed here. Nothing in the workflows rules this out: it has to be found when the code is reviewed on its way to `main`. It has one job, on a standard runner, with a time limit, no secret and no cache. Its token can write, so it runs no code of the repository or of a package. No run shows this workflow before the first tag: until then a test compares its text with a recorded one, so that a change of its start, its rights, the run it takes or the comparison is noticed.
3. **Uses.** These are admitted, for 0.0.1 with the builds that correct it only:

| Program | Where | Use |
|---|---|---|
| `codesign` | Job `programs` | Signs the two programs ad hoc, with the hardened runtime |
| `tar`, `shasum` | Job `programs`, `install.sh` | Pack and unpack the programs; write and compare the SHA-256 |
| `actions/upload-artifact` | Job `programs`, at the commit that the workflow names | Hands the archive on; kept for 7 days from a run on `main`, the time in which its commit can get a tag, and for one day from a pull request |
| `actions/download-artifact` | Job `install`, at the commit that the workflow names | Takes the archive |
| `openssl`, `python3` with its `http.server` | Job `install` | A certificate for one run and a server on 127.0.0.1 that answers in place of `github.com` |
| `curl`, `sh`, `zsh`, `pkill` | Job `install`, `install.sh` | Run `install.sh` and its downloads, then run `kexat setup` in a new shell, and end `kexatd` |
| `sw_vers`, `sysctl` | `install.sh` | Read the version of macOS and whether the Mac has Apple silicon |
| `gh`, `sha256sum` | `release.yml` | Find the run, take its archive, compare the SHA-256 and create the pre-release of the pushed tag |

4. **The oldest macOS version.** `MACOSX_DEPLOYMENT_TARGET` stays unset, as ADR 0045 (amendment of 2026-12-26, decision item 5) wants for a build that a user gets, and the records in `third_party/sqlcipher/` were made without it. The Rust code is then built for macOS 11, and the C code for the version of the SDK, which is newer than macOS 15. So the compiler does not refuse a C function that macOS 15 lacks. To find such a function, the job `install` makes a vault with the published programs at both ends of the supported range: on macOS 15, which `install.sh` still accepts, and on macOS 27.

**Security implications.** The installer has no switch for a test: a settings file of `curl`, which exists on the test machine only, sends the address of the release to the local server. So the test runs the same file that a person runs. A missing C function in a part that the test does not reach stays unseen. No security claim is added.

**Evidence.** `curl` reads the folder in `CURL_HOME` for `.curlrc` and takes `connect-to` and `cacert` from it, and `http.server` of Python 3.14 takes `--tls-cert`: VERIFIED 2027-01-01 by running `install.sh` this way on Linux, with stand-ins for the programs and for the commands of macOS. That it works the same way on the macOS images, and that the programs built on macOS 26 start on macOS 15 and on macOS 27 and make a vault there: VERIFIED 2027-01-01 by the job `install` on both. With `overwrite: true`, `actions/upload-artifact` deletes an artifact of the same name before it stores the new one: VERIFIED 2027-01-01 by reading its README at the commit that the workflow names.

**Consequences.** No new package.

**Revisit conditions.** A release that is not 0.0.1.

## Amendment (2027-01-01): a typed password in the jobs that make a vault

**Status.** Proposed until the CTO session accepts it with an approval comment.

**Context.** The jobs `programs` and `install` of `harness.yml` run `kexat setup`. With the master password (ADR 0059, amendment of 2027-01-01, "a master password in 0.0.1") setup asks for it twice, at a terminal only, and a job has no terminal. The workflow is a rules path, so it changes before the code.

**Options considered.** An option, a variable or another input of `kexat` for the password: no, that is a way in that a person would have too. `expect` of macOS: one more program, and no test of it on the Linux machine of the script tests. A script for `python3`, which both jobs run already: chosen.

**Decision.** In these two jobs `python3` also runs `.github/scripts/setup_vault.py`, in the version of the base commit, or of the pull request where the base does not have it yet. It starts `kexat setup` at a pseudo terminal, types a made-up password after each of the two exact prompts (ADR 0060, amendment "the master password in the messages of 0.0.1"), hands on the exit code and fails after 120 seconds. Until the code that asks for the password is on `main`, it also accepts a setup without a prompt; then a pull request of its own ends that.

**Security implications.** `kexat` gets no other way to take the password. No check is removed: a failed setup still fails the job. No security claim is added.

**Evidence.** The script with shell scripts in place of `kexat`: VERIFIED 2027-01-01 on Linux by `test_setup_vault.py`. With `kexat` on macOS: UNVERIFIED until the two jobs have run.

**Consequences.** No new package and no new program.

**Revisit conditions.** `kexat setup` asks for something else.

## Amendment (2027-01-02): the job `install` uses the commands of Kexat

**Status.** Proposed until the CTO session accepts it with an approval comment.

**Context.** In the job `install` of `harness.yml`, the programs that `install.sh` put on the Mac only made a vault. A `kexat add`, `list`, `get`, `change` or `delete` that fails with the release programs would have passed.

**Decision.** In this job, on its macOS runners, these programs also serve the uses below.

| Program | Use |
|---|---|
| `python3`, standard library only | Runs `.github/scripts/use_vault.py`. It takes the master password of the test and its question from `setup_vault.py`, runs each of the five commands at a pseudo terminal, answers the prompts with made-up values and compares the exit code and the whole output |
| `zsh` | Starts each of these commands in a new shell |
| `pgrep` | Fails the job when no `kexatd` runs after `kexat setup`, and tells the script when an ended `kexatd` is gone |
| `pkill` | Lets the script end `kexatd`, once between two commands and once at the end |

Both scripts come from the base commit, or from the pull request where the base does not have one yet.

**Security implications.** No check of the job is removed: a failed setup fails it, and so does a missing `kexatd` after the setup. The values are made up, so the log may show them. No security claim is added.

**Evidence.** The prompt loop and the comparison with shell scripts in place of Kexat: VERIFIED 2027-01-02 on Linux by `test_use_vault.py`. The five commands with the installed programs on macOS 15 and on macOS 27: VERIFIED 2027-01-02 by the job `install`.

**Consequences.** No new package, no new action and no new program of the image.

**Revisit conditions.** A command of Kexat is added, or changes what it asks or shows.

## Amendment (2027-01-02): a nightly compiler for the item check

**Status of this amendment: Proposed** until the CTO session accepts it under PRD PD-112, with an approval comment that names the head commit of the pull request that adds this section; accepted with that comment. Everything above stays as written and is read with this amendment.

**Context.** ADR 0045 (amendment of 2026-12-27, item 3) asks for a check that finds each use of a listed package in Kexat's code, those with no name in the source included, and compares it with a list. Which function an `into()` calls, or which type stands behind an alias, is known to the compiler alone. Its interfaces for other programs are not open on the stable toolchain: they need a nightly compiler and the component `rustc-dev`. Item 2 admits a nightly for coverage and fuzzing only.

**Decision.**

1. **A third use of a nightly.** One dated nightly toolchain is admitted for the item check, with the components `rustc-dev` and `llvm-tools` and the standard library for `aarch64-apple-darwin`. With it, CI compiles the reader, a program of this repository on the interfaces of the compiler, and the reader then reads Kexat's crates and the test programs of the check. For this, the outside packages in the lock file are compiled too, their build scripts included, and Kexat's own crates up to the point where the compiler has checked them. The test programs have a lock file of their own, and each package from crates.io in it stands in `third_party/ALLOWLIST.md` with the same version and checksum, which a test compares. The other packages in it are folders of this repository, which have no checksum. The package check (amendment of 2026-12-30) covers this lock file too: the job `packages` runs `cargo-deny` and `cargo-vet` on it and compares the versions and features that a Mac builds from it with the table "Product", and nothing from the file compiles in CI before that job is green. Item 1 of the amendment of 2026-12-31 to ADR 0044 ("packages are fetched by checksum, and the repository holds no copies") holds for this lock file as for `Cargo.lock`: its packages are fetched and checked with the others, before anything compiles, and in the check Cargo runs without network. That holds for Cargo alone: a build script or a macro of a package is not cut off from the network, and what stands against a harmful one is the reading of each package before it is admitted.
2. **Nothing from it ships.** Item 2 of section 2 holds: the pinned stable toolchain is the only one that makes a release artifact. The check writes into a folder of its own, and no later step uses what is in there.
3. **A date of its own.** The pin is `nightly-2026-09-26`, which calls itself 1.100.0-nightly (commit `5ceaf6608`, 2026-09-25). It is the last nightly before the version number went up, so of all nightlies it is the closest to the pinned stable toolchain 1.100.1. Coverage and fuzzing have no pin yet and choose theirs by what their tools need. One date for all three is allowed when it is this one.
4. **The pin moves with the stable toolchain.** When `rust-toolchain.toml` names a new version, the pin moves to the last nightly of the same minor version. While the two minor versions differ, the check warns on a pull request and fails on `main`, so no release is built from such a commit. The pin stands in `.github/item-check/nightly.txt`, and a change of it follows the rule of section 2 for the date of a nightly.
5. **Where it runs.** As steps of the job `programs` on `macos-26`, which the required job `required` depends on. Their packages are fetched and compared with their hashes before anything in that job compiles. The step that reads Kexat's crates stands before every step that runs code of the pull request, and in a pull request it takes the check and its list from the base commit, or from the pull request while the base commit has none. On a push to `main` everything comes from the pushed commit, because a release is built from the archive of that run. The test programs come from the pull request and are read with the check of the pull request, after the archive is stored, so a change of the check is tested before it merges. The job has no secret and the read-only token of the workflow. On a machine of a developer the nightly is not installed.
6. **It fails closed.** A nightly that cannot be installed, a reader that does not compile, a crate with no complete record, a kind of target that the reader does not know, and a Kexat package that holds a program and has features of its own each make the job red. No other nightly is tried.

**What a green check does not show.**

- *It reads with another compiler.* The nightly and the stable compiler can choose differently which function a call means, though both take the same source. Code behind a condition on the compiler version, or code that only one of the two accepts, can differ between what is read and what ships.
- *It trusts what runs beside it.* Build scripts and procedural macros of the admitted packages run on the same machine and could change its records; the audit of each package (ADR 0044) stands against that. A crate of Kexat with a build script or procedural macros of its own is refused. A change of the workflow could start something earlier, and the review of that change stands against it.
- *It reads Kexat's crates, not the packages.* What a listed function does inside its own package, and which further packages it calls, is the matter of the review of that package.

What the check records, and which uses it cannot see in Kexat's own code, stands in ADR 0045 (amendment of 2027-01-02, "the tool of the item check and its limits").

**Options not taken.**

- *The stable compiler with the variable that opens its unstable interfaces (`RUSTC_BOOTSTRAP`).* It would read with the compiler that ships. The variable is meant for the build of Rust itself, and with it any crate of the build could use unstable features unseen.
- *The printed intermediate form of the compiler.* Its text has no stable shape, and calls can already be replaced by their bodies in it.
- *A ready-made framework for lints (`dylint`).* It uses the same interfaces and the same nightly, and its lock file held 254 packages when it was looked at. Each would need the admission of this ADR.
- *A script over the source text.* It sees neither the type behind an inferred call nor a macro's result.

**Evidence.**

- The nightly of 2026-09-26 calls itself `1.100.0-nightly (5ceaf6608 2026-09-25)`, the one of the next day `1.101.0-nightly`, and the first offers `rustc-dev` for `aarch64-apple-darwin` and `x86_64-unknown-linux-gnu`: VERIFIED 2026-12-31, https://static.rust-lang.org/dist/2026-09-26/channel-rust-nightly.toml and the same file of 2026-09-27.
- The reader compiles with it and reads Kexat's crates and the test programs: VERIFIED 2027-01-02 on a branch that is not merged, on the runner `macos-26` (run 53261552750). The two steps take about a minute and a half there.
- 254 packages in the lock file of `dylint`: VERIFIED 2026-12-31, https://github.com/trailofbits/dylint at commit `eb75db9a7008599dddba15027136fe05cfc7f5ac`.
- The compiler is licensed under MIT and Apache-2.0: VERIFIED 2026-12-31, file `COPYRIGHT` of https://github.com/rust-lang/rust at the commit of the nightly.

**Consequences.** The interfaces of the compiler change without notice, so each move of the pin can need work on the reader. A new use of a listed package takes two pull requests, the one with the list first. No new package, action or image program enters.

**Revisit conditions.** The interfaces that the reader uses open on the stable toolchain. Or a use is found that the reader does not see and cannot be taught to see.

## Amendment (2027-01-02): the package files of a release

**Status of this amendment: Proposed** until the CTO session accepts it under PRD PD-112, with an approval comment that names the head commit of the pull request that adds this section; accepted with that comment. It is an engineering matter. It admits no tool and no package.

**Context.** Item 6 of the ADR 0044 amendment of 2026-12-31 ("packages are fetched by checksum, and the repository holds no copies") asks each release to carry the published file and the index line of every outside package, with a list of their checksums that a signature covers. Kexat 0.0.1 came out without them, and no later build may (ADR 0059, amendment of 2027-01-01, item 5). This section says how the workflows do it.

**Decision.**

1. **The list** is `.github/package-copies.sha256`. It holds the SHA-256 of the `.crate` file and of the index line of each outside package in the lock files, in the form that `sha256sum --check` reads. It is a file of the repository, so the signed tag of a release covers it. A package with two versions in the lock files has one index file with a line for each, and the SHA-256 is that of this file.
2. **The copies** are made by `.github/scripts/package_copies.py` in the job `programs`, from the files that the same job then builds from, after they are checked and before anything compiles. Each file is compared with its checksum in the lock file. The folder is laid out as a local registry, so Cargo builds from it with no further step. The job hands it on as the artifact `packages`, only when it equals the list. When it does not, the run prints the new list as a warning and hands nothing on, for the same reason as with the record of the compiler commands (ADR 0045, amendment of 2027-01-02 on that record, item 3). When a copy cannot be made or the list is missing, the job fails.
3. **The release workflow** starts for the tag `v0.0.2` alone, in the place of `v0.0.1` in item 2 of the amendment of 2027-01-01 on the programs for the release. It takes the list from the tagged commit, compares every file of the artifact with it, and stops when one is changed, missing or too many. It attaches the files as `kexat-<version>-packages.tar` with the list beside it. So an artifact that something else stored under that name is found here.
4. **To build from them**, compare the list with that of the signed tag and the files with the list, name the unpacked folder as the replacement of crates.io in the settings of a new Cargo home, and build the tag with `--locked` and offline, as ADR 0044 describes.

**Options considered.** To attach each file on its own: 94 files beside the two that a person looks for. To fetch the files anew in the release workflow: they would be files that no build of this project has used, and the release would depend on crates.io at that moment.

**Security implications.** No guard is loosened and no claim is added. The list ties the files to the signed tag. It does not say that a package is good.

**Evidence.** VERIFIED 2027-01-02, run 53262976461 on the runner `macos-26`, on a branch that is not merged and has the version number 0.0.2: both programs were built offline from the copies alone, in a new Cargo home, and with them a vault was set up and every command of Kexat used. The `kexat` from the copies was the same file, bit for bit, as the one that the steps of the job `programs` built in that run. The two `kexatd` differed; they were built by different commands in different target folders, and which of these makes the difference was not looked at. VERIFIED 2027-01-02: one copied index line was compared with the one that https://index.crates.io served, and they were the same.

**Consequences.** A change of a lock file needs a pull request with the new list before the next release. When crates.io marks a listed version as withdrawn, its index line changes and the next run no longer equals the list. That stops a release until somebody has looked at the reason.

**Revisit conditions.** A release without package files is wanted; Cargo changes the form in which it stores the index.
