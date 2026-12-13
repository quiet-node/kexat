# ADR 0054: CI toolchain and tool set

## Status

Proposed 2026-12-13. Admits the CI tools that ADR 0047 item 9 left to their own ADR: the toolchains, the coverage tool, the fuzzing tool, the dependency policy tools and how each tool is installed, and records which tools are not admitted. Pending spikes QA/S-2 (fuzz toolchain) and TM/SP-23 (reproducible builds) for the parts they gate. Where the 24-hour fuzz runs happen stays open in PRD OQ-57; this ADR does not decide it. Carries a dated amendment of 2026-12-13 to ADR 0047 (item 9 points here), Proposed with this ADR and accepted only with it. No new security claim (SEC 11 unchanged).

## Date

2026-12-13

## Context and problem

The test plan sets gates that need tools: line and branch coverage floors per crate (TESTING_STRATEGY RG-01, PD-54), fuzzing on every pull request, nightly, weekly and per release candidate (TESTING_STRATEGY section 2 cadence, RG-04), dependency and licence policy (ADR 0044, IMPLEMENTATION_PLAN 3.4 and 9.2), secret-leak scans (PD-54), and a reproducible-build comparison (ADR 0027, RG-09, IMPLEMENTATION_PLAN 9.3). None of these records names a tool beyond `cargo-fuzz`, `cargo-deny` and `cargo-vet`, and ADR 0047 item 9 says each CI tool is admitted by its own ADR when first needed (AGENTS.md section 3 rule 5).

One gate cannot be met on the stable Rust toolchain: no tool measures branch coverage on stable Rust, and `cargo-fuzz` needs a nightly compiler (Evidence). Without a record, each CI change would pick its tools and their install method on its own, which rule 5 does not allow. This ADR names the tool set once, with the reason, version, licence and install method of each, so that the M1 CI work builds on a decision.

## Requirements and constraints

- AGENTS.md section 3 rule 5: no third-party build-time code; every admitted item has a pinned version, a written reason, a second reviewer and a licence check; adding to an allowlist is an ADR. ADR 0044: the runtime crate allowlist, `cargo-deny` and `cargo-vet`, audited `build.rs` and proc macros, offline builds from vendored sources.
- PD-46 and ADR 0042: zero budget; free hosted runners on the public repository (PD-96). PD-54: coverage of at least 95 percent for decision logic and 85 percent elsewhere, fuzzing with `cargo-fuzz` and a 24-hour zero-crash gate, secret-leak scans, reproducible builds, no silent exceptions.
- TESTING_STRATEGY: RG-01 (line and branch coverage), RG-04 (24 hours per target group in two runs, host and schedule PRD OQ-57), RG-09 and RG-10 (fuzz and test tools never in a release artifact), the cadence table of section 2 (5 minutes per target on pull requests, 1 hour per target nightly, 8 hours per target group weekly, 24 hours per target group per release candidate).
- IMPLEMENTATION_PLAN 3.4 and 3.5: dependency rules and the build flags; 9.2: checks on every pull request; 9.3: two CI builds of the tag compared unsigned.
- ADR 0027: third-party actions pinned by commit SHA; releases built from a tag; unsigned outputs of two CI builds compared. ADR 0047: harness paths (item 7), maintainer approval for harness paths, the one-concern rule.
- AGENTS.md section 7.5: Swift 6 language mode with strict concurrency checking; no force unwraps or `try!` on decoded data; no `print`-family calls on secret-bearing values. IMPLEMENTATION_PLAN DP-11: the extension is plain JavaScript with no npm, no bundler and no build-time code.
- PD-58: no personal names and no working notes in the repository.

## Options considered

1. **A pinned stable toolchain for everything that builds or ships, a separately pinned dated nightly for branch coverage and fuzzing only, a small set of tools installed from verified release binaries or built with `cargo install --locked`, and in-house checks where a tool would add third-party code for little gain (chosen).**
2. **Stable only, with region coverage instead of branch coverage:** no nightly at all, but RG-01 names branch coverage and `cargo-fuzz` needs nightly, so this lowers one gate and drops another. Rejected.
3. **Nightly for all builds and tests:** one toolchain, but release artifacts would be built by an unstable compiler, and every nightly bump would touch the shipped code. Rejected.
4. **Tools installed through `taiki-e/install-action` and vendor actions such as `EmbarkStudios/cargo-deny-action`:** less setup, checksum checks built in, but third-party code runs inside the gate on every job, and the action's manifests lag upstream releases (Evidence). Rejected.

## Trade-off analysis

The nightly is the cost of meeting RG-01 and the fuzz gate as written. Confining it to two measuring jobs keeps every shipped artifact on the stable compiler, so a nightly defect can give a wrong coverage number or a wrong fuzz result, but cannot reach the owner. The residual is that coverage and fuzzing observe code compiled by a different compiler than the one that builds the release; for the same source this is expected to behave the same, but it is not proven, and it is recorded in the risk register (R-96).

Installing tools from upstream release binaries with a committed SHA-256 costs a little setup per tool and a manual step at each version bump, and it keeps the only third-party code in a CI job to the tool itself. Building with `cargo install --locked` instead runs the tool's dependency build scripts on the CI runner; it is used only where upstream publishes no binary for the runner. In-house checks (the per-crate coverage threshold, the Swift `print` check, the extension checks, the added-lines secret scan) need their own tests, but each is a small standard-library script under the project's own review, against a third-party tool that would bring its own release and supply-chain surface.

## Security and operational implications

### 1. Toolchains

- **Stable.** The pinned stable toolchain in `rust-toolchain.toml` (a harness path, ADR 0047 item 7) builds and tests every crate and is the only toolchain that ever produces a release artifact. The release builds of IMPLEMENTATION_PLAN 9.3 read only that file.
- **Nightly.** A second, separately pinned, dated nightly toolchain is admitted for exactly two uses: branch-coverage measurement (item 2) and fuzzing (item 3). It never builds anything that ships. Its date is pinned in one file under an existing harness path of ADR 0047 item 7, so a bump is a harness pull request that changes nothing else and needs maintainer approval. The date and the components it lists are set by the harness change that first needs it: the fuzz spikes of M0 (QA/S-2, F2/S-1), or at the latest the CI change at M1.
- **Install.** Both toolchains are installed by `rustup` from the official Rust distribution, reading the pinned files. Whether the hosted runner images ship `rustup` is UNVERIFIED and is checked when the workflow is written; if they do not, installing `rustup` itself needs an amendment of this ADR.

### 2. Coverage (RG-01, PD-54)

- **Tool.** `cargo-llvm-cov` with branch coverage, run on the pinned nightly, because branch coverage requires nightly (Evidence).
- **Thresholds.** 95 percent for decision-logic crates and 85 percent elsewhere, for line and branch coverage both (PD-54, RG-01), enforced per crate. The tool has threshold flags for lines, functions and regions but none for branches, so an in-house script that uses only its language's standard library reads the exported JSON per crate and fails the job below the floor. The script and its tests live under an existing harness path. The map that marks each crate as decision logic or not does not exist yet; it is written with the Cargo workspace at M1 and is itself gate evidence (ADR 0047 item 6).
- **Exclusions.** Any excluded file is listed with a written reason that reviewers see (PD-54 (d)); the exclusion list sits beside the script.
- **Not admitted.** `cargo-tarpaulin`: branch coverage is not implemented, and its default Linux engine is x86_64 only. `grcov`: it converts coverage data and adds no measurement over what `cargo-llvm-cov` already exports.

### 3. Fuzzing (RG-04, F2/S-1, QA/S-2)

- **Tool.** `cargo-fuzz` with `libfuzzer-sys` on the pinned nightly. All fuzz targets live in the `fuzz/` crate (IMPLEMENTATION_PLAN 3.1), which is test-only and never linked into a product binary; RG-10 scans release artifacts for fuzz tools.
- **Build-time code exception.** `libfuzzer-sys` has a `build.rs` that uses the `cc` crate to compile the vendored libFuzzer C++ sources. This is a named, bounded exception to "no third-party build-time code" (AGENTS.md section 3 rule 5), valid only inside `fuzz/`. Conditions: `libfuzzer-sys`, `cc` and their transitive crates are pinned in a lock file; the `build.rs` of each is audited before the pin is accepted, as ADR 0044 requires; `cargo-deny` and `cargo-vet` cover that tree like the product tree; `libfuzzer-sys` and the libFuzzer sources never appear in the dependency graph of a product crate (`check-deps`, IMPLEMENTATION_PLAN 3.4); and nothing in the tree fetches code at build time. A crate of this tree that the product tree also uses (for example `libc`, on the ADR 0044 allowlist, or `cc` if the bundled SQLCipher build uses it, UNVERIFIED) follows the product rules there: this exception admits crates for `fuzz/` only and admits nothing for the product. The resolved versions of `cc` and its tree are UNVERIFIED until that audit. For product builds, the statement of ADR 0045 and ADR 0027 that SQLCipher is the only C compiled at build time is unchanged; the libFuzzer C++ is compiled only in fuzz builds.
- **Sanitizers.** Which sanitizers each fuzz run uses is not set here; QA/S-2 confirms what works on each runner, and the fuzz workflow records it.
- **Schedule on hosted runners.** A hosted job runs at most 6 hours (Evidence). 5 minutes per target on pull requests and 1 hour per target nightly fit in one job each. The weekly run of 8 hours per target group exceeds the cap and is split into chained jobs (for example two of 4 hours), with the corpus handed over between segments. The corpus is carried between segments by `actions/upload-artifact` and `actions/download-artifact` (item 5); `actions/cache` may keep the corpus between runs. Cache entries unused for 7 days are removed and a repository holds 10 GB by default (Evidence).
- **24-hour release-candidate runs (PRD OQ-57, not decided here).** RG-04 asks for 24 hours per target group in two runs: (a) in process with `cargo-fuzz` and sanitizers, and (b) in T2 against the candidate's binaries over their real sockets. Two options, for OQ-57 to choose between:
  - *Hosted.* Each target group runs as at least 5 chained segments of under 6 hours with the corpus handed over. For the 15 target groups of RG-04 (FZ-01 to FZ-11 and FZ-13 to FZ-16) run (a) is about 360 job-hours; run in parallel it holds 15 of the 20 job slots for about 25 hours of wall time, leaving 5 for pull-request CI. Run (b) needs macOS runners, of which at most 5 run at once, so 15 target groups take at least about 72 hours of wall time and hold every macOS slot. This arithmetic is derived from the limits in the Evidence, not measured.
  - *Local.* The runs happen on the project's one Mac in the separate test account (PD-46), which also hosts T3, the spikes and daily use, as the OQ-57 text describes.
- **Install.** `cargo-fuzz` publishes no checksum and no Apple-silicon binary, so it is built with `cargo install --locked` at the pinned version on every runner.

### 4. Dependency policy

`cargo-deny` (licences, advisories, sources, duplicate and banned crates) and `cargo-vet` (every crate audited or exempted with a reason) run on every pull request, as ADR 0044 and IMPLEMENTATION_PLAN 9.2 item 4 already require. Both are installed from upstream release binaries checked against the SHA-256 files upstream publishes. The vendor action `EmbarkStudios/cargo-deny-action` is not admitted (item 5).

### 5. Installing tools

- **Actions.** First-party `actions/*` actions only, each named in the table of item 11: `actions/checkout`, `actions/cache`, `actions/upload-artifact` and `actions/download-artifact`, each pinned by full commit SHA (ADR 0027). No third-party GitHub Action is admitted. Any other action, first-party included (for example an attestation action that the release workflow of ADR 0027 may need), is admitted by an amendment of this ADR when first needed.
- **Release binaries.** Each admitted tool is downloaded from its upstream release at a pinned version and checked against a SHA-256 committed in the repository, under an existing harness path; a mismatch fails the job. Where upstream publishes a checksum, the committed value is checked against it at admission. Where upstream publishes none, the hash is computed once at admission from the downloaded file and committed, or the tool is built with `cargo install --locked` at a pinned version.
- **Not admitted.** `taiki-e/install-action` and vendor actions: they put third-party code inside the gate on every job, and the install action's manifests lag upstream (on 2026-12-13 it listed `cargo-vet` 0.10.4 against upstream 0.10.5, and it does not list `cargo-fuzz`).
- **Build scripts of tools.** A tool built with `cargo install --locked` runs its own dependencies' build scripts on the CI runner. That runner builds no release artifact in the same job, and the tool's output is a check result, never a shipped file. This is accepted for `cargo-fuzz` only, the one tool installed this way.

### 6. Secret scanning

- **Controls now.** The in-house added-lines scan of the harness CI workflow (`.github/scripts/check_secrets.py`, standard library only, added by the harness change that adds that workflow; until it merges, this control is owed), plus GitHub secret scanning and push protection switched on with the going-public checklist (ADR 0047 item 10). Secret scanning runs free on public repositories (VERIFIED in ADR 0047); push protection on a public Free repository is UNVERIFIED (Evidence). That is resolved when push protection is switched on with the checklist; if it is not available, the added-lines scan and secret scanning remain the controls and this ADR is amended to say so.
- **Not admitted.** `gitleaks`: its upstream states it is feature complete and that future releases are security patches only. Its successor, `Betterleaks`, has not been checked in detail (rule format, allowlists, compatibility), so it is UNVERIFIED. `trufflehog`: AGPL-3.0, with a commercial edition sold by its vendor, and a verification step that calls third-party services (`--no-verification` turns it off; whether it is on by default is UNVERIFIED).
- **Limit.** A pattern scan misses secrets with no known pattern, encoded or split values and secrets in binary files. The plaintext-spill scans of TESTING_STRATEGY (SC-01) are separate and unchanged.

### 7. Reproducible builds (ADR 0027, RG-09, TM/SP-23)

- **Method.** The flags already in IMPLEMENTATION_PLAN 3.5 and 9.3: `--remap-path-prefix`, a fixed `SOURCE_DATE_EPOCH`, `cargo build --locked --offline` from `vendor/`, and the same pinned stable toolchain for both builds. The two builds are separate CI runs of the same tag; their unsigned outputs are compared by SHA-256, and a mismatch stops the release (IMPLEMENTATION_PLAN 9.3). Cargo's `trim-paths` option is unstable and is not used, since release builds use stable only.
- **Not admitted.** `diffoscope`: a debugging aid for finding why two outputs differ, licensed GPL-3+, and not needed for the pass or fail decision, which is the hash comparison.
- **macOS.** Which steps of a macOS build are nondeterministic (for example linker identifiers, code signatures, timestamps, debug-symbol bundles) is UNVERIFIED and is resolved by TM/SP-23.

### 8. Swift app

- **Lint.** `swift-format` as bundled with the pinned Xcode toolchain (run as `swift format`), with the opt-in rules `NeverForceUnwrap` and `NeverUseForceTry` enabled in the repository's `.swift-format` configuration. Neither rule applies to test code.
- **`print` family.** swift-format has no rule against `print`, so an in-house check fails on `print`, `NSLog`, `dump` and `debugPrint` in app sources (AGENTS.md section 7.5).
- **Not covered by a tool.** `as!`, `fatalError` and `precondition` on decoded data (AGENTS.md section 7.5) stay with review and tests; no tool admitted here checks them.
- **Strict concurrency.** Swift 6 language mode with strict concurrency checking, with warnings treated as errors, set through the Xcode build settings. The exact setting names are UNVERIFIED and are confirmed when the app project is created.
- **Not admitted.** `SwiftLint`: third-party code whose only use here would be a `print` ban that the in-house check covers; its releases publish no checksum except for the Bazel archive.

### 9. Chrome extension

No third-party JavaScript tool is admitted now. In-house checks cover the stated rules of DP-11 and ADR 0052: the manifest's permissions match an allowlist, and the extension tree holds no `package.json`, no `node_modules`, no minified script and no third-party script. Whether a linter (for example Biome or Deno) is admitted is decided when the extension work package (WP-6) starts.

### 10. Runners

- **Labels.** Jobs use pinned image labels, never `-latest`: `ubuntu-24.04` and `macos-26` (Apple silicon) for build, T1 and tool jobs. Hosted macOS jobs cover the pinned hosted labels only (`macos-15`, `macos-26` for the T2 matrix).
- **Stated limit, macOS 27.** The hosted label list of 2026-12-13 has no macOS 27 image (Evidence). The test matrix of IMPLEMENTATION_PLAN (10.2, M2) is unchanged: until a hosted macOS 27 image exists, T2 and T3 on macOS 27 run locally, in the virtual machine and on the owner's Mac in the test account, as PD-54 already provides.
- **Limit of a label.** A label pins the operating system's major version, not the image build; the image changes underneath it. How the release builds meet the "pinned images" of IMPLEMENTATION_PLAN 9.3 is part of TM/SP-23.
- **Free plan limits.** Standard hosted runners are free on public repositories; at most 20 concurrent jobs, of which at most 5 are macOS; 6 hours per job and 35 days per workflow run. Scheduled workflows run only from the default branch and are disabled after 60 days without repository activity, so a quiet period stops the nightly and weekly runs until they are re-enabled.

### 11. Tool table

The last column records the admission checks of AGENTS.md section 3 rule 5: a pinned version (with a committed SHA-256 for a downloaded binary), the written reason (the item of this ADR), the licence check (every tool runs in CI and is never linked into a shipped artifact, so its licence places no term on Kexat's AGPL-3.0 distribution) and the second reviewer, which applies when the pull request that carries this ADR, or a later pin bump, is reviewed.

| Tool | Version | Licence | Used for | Runs on | Install method | Rule 5 checks |
|---|---|---|---|---|---|---|
| Rust stable toolchain | As pinned in `rust-toolchain.toml` (1.100.1 on 2026-12-13) | MIT OR Apache-2.0 (UNVERIFIED, recalled) | Every build and test; the only toolchain for release artifacts | Linux and macOS runners, developer machines | `rustup` from the official Rust distribution | Pinned in `rust-toolchain.toml`; reason: item 1; licence checked at admission (not linked as a library); second reviewer at review |
| Rust nightly toolchain | One dated nightly, pinned in one harness-path file (date set by the first change that needs it) | MIT OR Apache-2.0 (UNVERIFIED, recalled) | Branch coverage and fuzzing only | Linux and macOS runners | `rustup` from the official Rust distribution | Pinned by date; reason: item 1; licence as the stable toolchain; never builds a shipped artifact; second reviewer at review |
| `cargo-llvm-cov` | 0.9.4 | Apache-2.0 | Line and branch coverage per crate, exported as JSON | Linux and macOS runners | Upstream release binary; no published checksum, so SHA-256 computed at admission and committed | Pinned 0.9.4 plus committed SHA-256; reason: item 2; Apache-2.0, permissive, CI only; second reviewer at review |
| `cargo-fuzz` | 0.13.2 | Apache-2.0 | Builds and runs the fuzz targets | Linux x86_64 and macOS Apple-silicon runners | `cargo install --locked` at the pinned version (no Apple-silicon binary, no published checksum) | Pinned 0.13.2 with `--locked`; reason: item 3; Apache-2.0, permissive, CI only; second reviewer at review |
| `libfuzzer-sys` | 0.4.13 (version on the upstream main branch; the resolved release is pinned in the fuzz lock file at admission) | (MIT OR Apache-2.0) AND NCSA | libFuzzer engine linked into fuzz targets only; `build.rs` exception of item 3 | Fuzz jobs only | Cargo from the fuzz lock file; `build.rs` audited | Pinned in the fuzz lock file; reason: item 3; licence permissive, linked into fuzz targets that are never distributed; `build.rs` audit; second reviewer at review |
| `cc` (build dependency of `libfuzzer-sys`) | Requirement 1.0.83 or later with feature `parallel`; resolved version pinned at admission | MIT OR Apache-2.0 | Compiles the vendored libFuzzer C++ in `libfuzzer-sys`'s `build.rs` | Fuzz jobs only | Cargo from the fuzz lock file; audited with its tree | Pinned in the fuzz lock file; reason: item 3; MIT OR Apache-2.0; audited with its tree by `cargo-vet`; second reviewer at review |
| `cargo-deny` | 0.22.3 | Apache-2.0 (dual licence with MIT UNVERIFIED) | Licences, advisories, sources, bans | Linux (`x86_64-unknown-linux-musl`) and macOS (`aarch64-apple-darwin`) runners | Upstream release binary checked against the published `.sha256` | Pinned 0.22.3 plus committed SHA-256 matched to upstream; reason: item 4; Apache-2.0, CI only; second reviewer at review |
| `cargo-vet` | 0.10.5 | Apache-2.0 | Audit or exemption of every crate | Linux (`x86_64-unknown-linux-gnu`) and macOS (`aarch64-apple-darwin`) runners | Upstream release binary checked against the published `.sha256` | Pinned 0.10.5 plus committed SHA-256 matched to upstream; reason: item 4; Apache-2.0, CI only; second reviewer at review |
| `swift-format` | As bundled with the pinned Xcode (Xcode 26.6 is the `macos-26` image default; the bundled swift-format version is recorded at M1, UNVERIFIED) | Apache-2.0 | Swift lint with `NeverForceUnwrap` and `NeverUseForceTry` | macOS runners | Bundled with the Xcode toolchain; no download | Pinned with the Xcode version; reason: item 8; Apache-2.0, CI only; second reviewer at review |
| `actions/checkout`, `actions/cache`, `actions/upload-artifact`, `actions/download-artifact` | Pinned by full commit SHA at admission | First-party GitHub actions (licence checked at admission, UNVERIFIED here) | Checkout; tool, toolchain and corpus caching; corpus hand-over between fuzz segments | Every job | Referenced by commit SHA in the workflows | Pinned by commit SHA; reason: item 5; licence checked at admission; second reviewer at review |

## Evidence

All facts below were read from the cited primary source on 2026-12-13 unless marked otherwise.

- `cargo-llvm-cov` 0.9.4, released 2026-12-06, Apache-2.0. The README says branch coverage "is currently optional and requires nightly" and marks `--branch` unstable; tracking issue 8 is open. It has `--fail-under-lines`, `--fail-under-functions`, `--fail-under-regions` and `--fail-under-file-lines` and no branch threshold flag; per-crate runs with `-p`, export with `--json` or `--lcov`, and `--ignore-filename-regex` exist. Prebuilt binaries for Linux and macOS are published; no checksum file is in the asset list. VERIFIED 2026-12-13, https://github.com/taiki-e/cargo-llvm-cov
- Rust branch coverage uses `-C instrument-coverage` with `-Zcoverage-options=branch`, an unstable flag, so nightly; the default level is `block`. VERIFIED 2026-12-13, https://github.com/rust-lang/rust/blob/master/src/doc/unstable-book/src/compiler-flags/coverage-options.md . No tool gives branch coverage on stable Rust: VERIFIED 2026-12-13 against the sources in this list.
- `cargo-tarpaulin` 0.38.1, released 2026-12-07, Apache-2.0: help text `-b, --branch  Branch coverage: NOT IMPLEMENTED`; default Linux engine ptrace, x86_64 only. VERIFIED 2026-12-13, https://github.com/xd009642/tarpaulin
- `grcov` 0.10.9, released 2026-11-24, MPL-2.0: a `--branch` flag parses branch data; it converts data and does not instrument. VERIFIED 2026-12-13, https://github.com/mozilla/grcov . That it adds nothing over `cargo-llvm-cov` here is an inference, not a fetched fact.
- `cargo-fuzz` 0.13.2, released 2026-06-09, Apache-2.0. The README says libFuzzer works only on x86-64 and AArch64 on Unix-like systems, "also needs a nightly compiler" and needs a C++11 compiler. The Rust Fuzz book lists x86-64 Linux, x86-64 macOS and Apple-silicon macOS. Release assets are x86_64 Linux (musl), x86_64 macOS and x86_64 Windows only, with no checksum file. VERIFIED 2026-12-13, https://github.com/rust-fuzz/cargo-fuzz and https://rust-fuzz.github.io/book/cargo-fuzz/setup.html . Running the x86_64 macOS binary under Rosetta: UNVERIFIED.
- `libfuzzer-sys` 0.4.13 on the main branch, licence "(MIT OR Apache-2.0) AND NCSA"; its `build.rs` uses the `cc` build dependency (requirement 1.0.83 with feature `parallel`) and `cc::Build::new()` with `cpp(true)` to compile the vendored libFuzzer sources. VERIFIED 2026-12-13, https://github.com/rust-fuzz/libfuzzer
- `cc` licence "MIT OR Apache-2.0" (workspace licence in the upstream main-branch manifest). VERIFIED 2026-12-13, https://raw.githubusercontent.com/rust-lang/cc-rs/main/Cargo.toml . The version that resolves for `libfuzzer-sys` and its transitive tree: UNVERIFIED until the M1 audit.
- Stable-toolchain fuzzing alternatives, not chosen: `afl.rs` (Apache-2.0; whether it needs nightly UNVERIFIED); `bolero` 0.13.7 (MIT; which engines work on stable UNVERIFIED); `proptest` complements fuzzing but is not coverage-guided (UNVERIFIED, recalled). Source for `afl.rs`: https://github.com/rust-fuzz/afl.rs . None of these points is relied on.
- Whether libFuzzer can use several cores in one job (`-jobs`, `-workers`): UNVERIFIED (recalled).
- Hosted runners: "Use of the standard GitHub-hosted runners is free and unlimited on public repositories"; 6 hours per job, 35 days per workflow run; Free plan, 20 concurrent jobs of which at most 5 macOS; labels `ubuntu-24.04`, `ubuntu-22.04`, `ubuntu-26.04`, `macos-15`, `macos-26` (Apple silicon, M1, 3 cores, 7 GB), `macos-15-intel`, `macos-26-intel`; `macos-latest` maps to macOS 26 arm64. VERIFIED 2026-12-13, https://docs.github.com/en/actions/reference/limits , https://docs.github.com/en/actions/reference/runners/github-hosted-runners , https://github.com/actions/runner-images
- macOS 26 arm64 image: Xcode 26.6 default. VERIFIED 2026-12-13, https://raw.githubusercontent.com/actions/runner-images/main/images/macos/macos-26-arm64-Readme.md . The Swift compiler version inside each Xcode: UNVERIFIED.
- Scheduled workflows: "In a public repository, scheduled workflows are automatically disabled when no repository activity has occurred in 60 days"; they run from the default branch only. VERIFIED 2026-12-13, https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows
- Caches: entries not accessed for 7 days are removed; 10 GB per repository by default. VERIFIED 2026-12-13, https://docs.github.com/en/actions/reference/workflows-and-actions/dependency-caching
- Third-party actions should be pinned to a full-length commit SHA. VERIFIED 2026-12-13, https://docs.github.com/en/actions/reference/security/secure-use
- `cargo-deny` 0.22.3, released 2026-12-03, Apache-2.0 per the GitHub API (dual licence with MIT UNVERIFIED); assets for `aarch64-apple-darwin`, `aarch64-unknown-linux-musl`, `x86_64-unknown-linux-musl` and Windows, each with a `.sha256`; no `x86_64-apple-darwin` asset. `EmbarkStudios/cargo-deny-action` v2.1.5 exists. VERIFIED 2026-12-13, https://github.com/EmbarkStudios/cargo-deny and https://github.com/EmbarkStudios/cargo-deny-action
- `cargo-vet` 0.10.5, released 2026-12-11, Apache-2.0; assets for `x86_64-unknown-linux-gnu`, `aarch64-apple-darwin`, `x86_64-apple-darwin` and Windows, each with a `.sha256`, plus `sha256.sum`; documented install `cargo install --locked cargo-vet`. VERIFIED 2026-12-13, https://github.com/mozilla/cargo-vet and https://raw.githubusercontent.com/mozilla/cargo-vet/main/book/src/install.md
- `taiki-e/install-action` v2.91.1, Apache-2.0: verifies SHA-256 checksums by default; its manifests list `cargo-vet` 0.10.4 and do not list `cargo-fuzz`. VERIFIED 2026-12-13, https://github.com/taiki-e/install-action
- `gitleaks` v8.30.1, MIT: the README says it is "feature complete", that "Future releases will be security patches only", and that its author's focus moves to Betterleaks. VERIFIED 2026-12-13, https://github.com/gitleaks/gitleaks
- `Betterleaks` v1.10.1, MIT per the GitHub API, with `checksums.txt` and a Sigstore bundle. VERIFIED 2026-12-13, https://github.com/betterleaks/betterleaks . Its rule format, allowlists and compatibility with gitleaks configurations: UNVERIFIED.
- `trufflehog` v3.100.1, AGPL-3.0; the vendor sells TruffleHog Enterprise; verification calls out to third-party services and `--no-verification` disables it. VERIFIED 2026-12-13, https://github.com/trufflesecurity/trufflehog . Its default verification behaviour in CI and any AGPL obligation from CI-only use: UNVERIFIED.
- Push protection for a repository "Requires GitHub Secret Protection to be enabled" and is disabled by default. VERIFIED 2026-12-13, https://docs.github.com/en/code-security/secret-scanning/introduction/about-push-protection . Whether it is available free on a public repository on the Free plan: UNVERIFIED (that page and https://docs.github.com/en/code-security/secret-scanning/enabling-secret-scanning-features/enabling-push-protection-for-your-repository do not say).
- `--remap-path-prefix FROM=TO` remaps source paths in all output, including debug information. VERIFIED 2026-12-13, https://doc.rust-lang.org/rustc/command-line-arguments.html . `SOURCE_DATE_EPOCH` is the standard build-timestamp variable. VERIFIED 2026-12-13, https://reproducible-builds.org/docs/source-date-epoch/ . Cargo's `trim-paths` is unstable (tracking issue rust-lang/cargo#12137). VERIFIED 2026-12-13, https://doc.rust-lang.org/cargo/reference/unstable.html
- Which further settings a byte-identical Rust build needs (for example `codegen-units = 1`) and which macOS build steps are nondeterministic: UNVERIFIED (recalled), resolved by TM/SP-23.
- `diffoscope`: "License: GPL-3+". VERIFIED 2026-12-13, https://salsa.debian.org/reproducible-builds/diffoscope/-/raw/master/debian/copyright
- `swift-format`, Apache-2.0: "Swift 6 (included with Xcode 16) and above include swift-format in the toolchain", run as `swift format`; latest upstream tag 604.0.0. `NeverForceUnwrap` and `NeverUseForceTry` are opt-in lint rules that do not apply to test code; no rule bans `print`. VERIFIED 2026-12-13, https://github.com/swiftlang/swift-format and https://raw.githubusercontent.com/swiftlang/swift-format/main/Documentation/RuleDocumentation.md . Its `lint` subcommand and `--strict` flag: UNVERIFIED.
- `SwiftLint` 0.65.1, MIT; supports regex `custom_rules`; the only checksum in its release assets is for the Bazel archive. VERIFIED 2026-12-13, https://github.com/realm/SwiftLint
- Strict concurrency as errors in an Xcode project: the setting names (recalled: `SWIFT_VERSION = 6`, `SWIFT_STRICT_CONCURRENCY = complete`, `SWIFT_TREAT_WARNINGS_AS_ERRORS = YES`) are UNVERIFIED; the swift.org and Apple pages tried did not state them.
- Biome 2.6.11 and Deno 2.9.9 exist as standalone JavaScript linters (Biome's licence and publication of checksums only partly confirmed; Deno MIT). VERIFIED in part 2026-12-13, https://biomejs.dev/linter/ and https://github.com/denoland/deno ; not relied on, since no linter is admitted.
- No official Chrome manifest validator was found on https://developer.chrome.com/docs/extensions/reference/manifest ; that none exists elsewhere is UNVERIFIED.
- Licence of the Rust toolchain and of the four `actions/*` actions of item 5: UNVERIFIED (recalled), checked at admission.
- Whether the hosted runner images ship `rustup`: UNVERIFIED, checked when the workflow is written (item 1).
- No macOS 27 label in the hosted runner label list (labels listed: `macos-latest`, `macos-15`, `macos-26`, `macos-15-intel`, `macos-26-intel`). VERIFIED 2026-12-13 by absence, https://docs.github.com/en/actions/reference/runners/github-hosted-runners . When a hosted macOS 27 image will exist: UNVERIFIED.
- The swift-format version bundled with the pinned Xcode: UNVERIFIED, recorded at M1. Its `lint` mode and `--strict` flag, which the Swift lint job relies on, are UNVERIFIED and are confirmed when the Swift workflow is written.
- The in-house added-lines scan, `.github/scripts/check_secrets.py`, is added by the harness CI workflow change; whether it has merged is not stated by this ADR.

## Decision

1. **Toolchains.** The pinned stable toolchain of `rust-toolchain.toml` builds and tests everything and is the only toolchain that produces a release artifact. A separately pinned, dated nightly is admitted for branch coverage and fuzzing only; it never builds anything that ships; its date lives in one harness-path file and changes only by a harness pull request.
2. **Coverage.** `cargo-llvm-cov` with branch coverage on the pinned nightly. The PD-54 floors, line and branch, are enforced per crate by an in-house standard-library script over the exported JSON. `cargo-tarpaulin` and `grcov` are not admitted.
3. **Fuzzing.** `cargo-fuzz` with `libfuzzer-sys`, confined to the test-only `fuzz/` crate, never linked into a product binary. `libfuzzer-sys` and its `cc` build dependency are a named, bounded exception to the no-third-party-build-time-code rule, valid only inside `fuzz/`, under the conditions of item 3. Pull-request and nightly runs fit one hosted job; the weekly run is split into chained jobs with the corpus handed over by the artifact actions of decision 5. The host of the 24-hour runs stays with PRD OQ-57.
4. **Dependency policy.** `cargo-deny` and `cargo-vet`.
5. **Installing tools.** First-party `actions/*` actions only, each named in the table of item 11 (`actions/checkout`, `actions/cache`, `actions/upload-artifact`, `actions/download-artifact`), pinned by full commit SHA; no third-party GitHub Action. Tools come from upstream release binaries checked against a committed SHA-256 (from the upstream checksum, or computed at admission where upstream publishes none), or are built with `cargo install --locked` at a pinned version. `taiki-e/install-action` and vendor actions are not admitted.
6. **Secret scanning.** The in-house added-lines scan of the harness CI workflow plus GitHub secret scanning and push protection. No third-party scanner is admitted.
7. **Reproducible builds.** The documented flags and the same pinned stable toolchain; two separate CI runs of the tag compared by SHA-256 of their unsigned outputs (ADR 0027). `diffoscope` is not admitted. macOS nondeterminism is resolved by TM/SP-23.
8. **Swift.** Bundled `swift-format` with `NeverForceUnwrap` and `NeverUseForceTry`; an in-house `print`-family check; strict concurrency as errors through build settings whose names are confirmed when the app project is created. `SwiftLint` is not admitted.
9. **Chrome extension.** No third-party JavaScript tool now; in-house manifest and tree checks; a linter is decided when WP-6 starts.
10. **Runners.** Pinned labels (`ubuntu-24.04`, `macos-26`, and each hosted T2 version's own label), never `-latest`, within the Free plan limits of item 10. Hosted macOS jobs cover the pinned hosted labels only; T2 and T3 on macOS 27 run locally until a hosted image exists (stated limit of item 10).

Any CI tool outside the table of item 11 needs an amendment of this ADR or its own ADR before use.

## Consequences and accepted compromises

- Two Rust toolchains are maintained. A nightly bump can break coverage or fuzz jobs and needs a harness pull request; coverage and fuzz results describe code compiled by the nightly, not the stable build that ships (RISK_REGISTER R-96).
- `fuzz/` compiles third-party C++ at build time. It is bounded to test-only fuzz builds and audited, and `libfuzzer-sys` stays out of every product graph; the product's build-time C stays SQLCipher only.
- Tool pins are bumped by hand: a new upstream version means a new hash and a harness pull request.
- `cargo-fuzz` is built from source on CI runners, which runs its dependencies' build scripts there.
- Without a third-party scanner, secrets with no known pattern can pass the added-lines scan; GitHub's scanning is the second layer, and push protection on the Free plan is UNVERIFIED.
- The in-house scripts (coverage thresholds, Swift `print` check, extension checks, added-lines scan) need their own tests, run in CI.
- The 24-hour release-candidate runs, if hosted, hold most job slots for at least a day, and the T2 run takes every macOS slot for about three days; if local, they compete with T3 and daily use on the one Mac. OQ-57 decides.
- A quiet repository loses its scheduled nightly and weekly runs after 60 days until they are re-enabled.
- Owed: the comment in `rust-toolchain.toml` that calls the coverage tool and the nightly undecided is updated by its own harness pull request, since that file travels alone (ADR 0047 item 7).
- QA/S-2, and any spike that needs the nightly toolchain or `cargo-fuzz`, starts only after this ADR is accepted.
- Until a hosted macOS 27 image exists, every macOS 27 run of T2 and T3 uses the owner's one Mac (stated limit of item 10).

## Not decided by this ADR, and where each is decided

- Host and schedule of the 24-hour runs: PRD OQ-57.
- The nightly's date, its components and the file that pins it: the harness change that first needs it (the fuzz spikes of M0, at the latest the CI change at M1).
- The sanitizers each fuzz run uses: QA/S-2 and the fuzz workflow.
- Where T2 and T3 on macOS 27 run while no hosted macOS 27 image exists, beyond the local runs of item 10, and whether the matrix changes: a question for maintainers through PRD section 21 (not opened by this ADR).
- The crate map of decision logic for the coverage floors: the Cargo workspace change at M1.
- The Swift build setting names for strict concurrency: the change that creates the app project.
- An extension linter: the start of WP-6.
- macOS reproducibility and how pinned images are met: TM/SP-23.

## Revisit conditions

- Branch coverage becomes available on stable Rust (the unstable flag is stabilised or `cargo-llvm-cov` issue 8 closes): move coverage to stable.
- `cargo-fuzz` or another coverage-guided fuzzer works on stable: drop the nightly for fuzzing, which removes the nightly entirely if coverage has moved too.
- `cargo-llvm-cov` adds a branch threshold flag: the script may use it, keeping per-crate enforcement.
- A tool in the table publishes checksums or signatures it did not before: verify against them instead of the hash computed at admission.
- A tool in the table becomes unmaintained, changes licence, or has an advisory.
- A third-party secret scanner is verified to fit (for example Betterleaks, once its rules and allowlists are checked), or a leaked secret is found that the added-lines scan missed.
- GitHub changes the job time cap, the Free plan concurrency limits, or retires a pinned label; a hosted macOS 27 label appears.
- A nightly bump changes a coverage number or a fuzz result in a way not explained by the source.
