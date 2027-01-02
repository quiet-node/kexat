# Audit record: build-time code of the cryptography crates

This record covers the code that runs on the build machine when the crates of [ADR 0045](../../docs/adr/0045-rust-cryptography-library-set.md) are built: build scripts, macros and the libraries inside them. It says what this code runs, which files and environment variables it reads, and whether it can reach the network, as [ADR 0044](../../docs/adr/0044-rust-core-swift-app-local-socket.md) asks. It also names the source files that a program wrote (AGENTS.md section 3 rule 5). It is no review of the cryptography.

Where this record calls an amendment of ADR 0045 Proposed, or a version undecided, it gives the state of 2026-12-27. On 2026-12-31 the parts that the first group of packages needs were accepted, among them `libc` 0.2.191, `getrandom` 0.4.4 and `hmac` for the anchor MAC ([ADR 0045](../../docs/adr/0045-rust-cryptography-library-set.md), amendment of 2026-12-30 on admission in groups). The rest is still Proposed. This record read `libc` 0.2.192; [the record of 0.2.191](../build-helpers/libc-0.2.191.md) covers only the code of that version that runs during a build. Apart from the lines that it cites, its other source files were searched, not read.

## Scope

The record covers one build: the target `aarch64-apple-darwin` and the 140 packages that [packages.sha256](packages.sha256) lists with the SHA-256 of each published package. They were resolved from the crates.io index on 2026-12-26 for 13 crates that ADR 0045 names (`chacha20poly1305`, `hkdf`, `sha2`, `hpke`, `x25519-dalek`, `ed25519-dalek`, `p256`, `subtle`, `zeroize`, `getrandom`, `age`, `hmac` and `sha1`), with default features off and these features on: `alloc` and `zeroize` of `chacha20poly1305`; `fast` and `zeroize` of `ed25519-dalek`; `chacha`, `getrandom` and `x25519` of `hpke`; `ecdsa` of `p256`; `precomputed-tables` and `zeroize` of `x25519-dalek`; `alloc` of `zeroize`; `zeroize` of `hmac`, `poly1305`, `sha1` and `sha2`; none of `age`, `getrandom`, `hkdf` and `subtle`. `poly1305` 0.9.1 is not one of the 13: it is named beside them only to turn on its feature `zeroize` (amendment of ADR 0045 on exact versions, Proposed), which adds no code that runs during a build; [PRODUCT_CODE.md](PRODUCT_CODE.md) records the reading of the lines that it adds. `cipher` 0.5.2 is named in the same way since pull request #428, only to turn on its feature `zeroize`; it has no build script and is no macro crate, and the resolution of 2026-12-26 was made without it. The manifest of the lock file job also named `libc` 0.2.192, which the FFI crate of Kexat is to call itself (ADR 0044). `sha1`, and `hmac` as an entry of its own, come from the amendment of ADR 0045 on one-time codes (2026-12-22), which is Proposed. SQLCipher through `rusqlite` is not in this record; [the SQLCipher record](../sqlcipher/AUDIT.md) covers it.

In this build debug assertions are off, no variable of the last row of the table of variables is set, and no `--cfg` is given in the compiler flags, except `sha1_backend="soft"`, which no build script and no macro reads. The record does not cover another build. This is a limit of the record and not a fact about the build of Kexat, which does not exist yet.

Since 2027-01-01 [packages.sha256](packages.sha256) also lists `argon2` and `blake2`, 142 packages in all. Counts of 140, 85 and 134 in this record, and the mark "(`age`)" on `base64ct`, which `argon2` now brings in too, are about the set before that day; see "Argon2id for the master password".

## How the versions were chosen

The choice of 2026-12-26 followed one rule: the newest version that the packages asking for it accept and that was at least three weeks old, which means published on or before 2026-12-05. A younger version needed a written reason, and the rule gives way when a version fixes a security fault. The rule for later choices stands in accepted records since 2026-12-30: Cargo leaves out versions younger than 21 days, and only the fix of a security fault lifts that (PRD PD-176 (b); [ADR 0054](../../docs/adr/0054-ci-toolchain-and-tool-set.md), amendment of that day on the package check, item 8). A build that resolves to other versions than those of [packages.sha256](packages.sha256) is not covered by this record.

Five versions of the set are younger than the limit:

| Version | Published | Reason |
|---|---|---|
| `block-buffer` 0.12.2 | 2026-12-07 | Closes GHSA-5pq6-3fh2-3h7f: other crates could call a function that reads memory without a check, and needed no `unsafe` for it |
| `ecdsa` 0.17.1, `p521` 0.14.1 (`age`) | 2026-12-09, 2026-12-10 | Fix RUSTSEC-2026-0662, which names `p521`. The same fault had a notice of its own for `ecdsa`, RUSTSEC-2026-0675, which was withdrawn on 2026-12-15. 0.17.0 and 0.14.0 were withdrawn from crates.io |
| `getrandom` 0.4.4, `libc` 0.2.192 | 2026-12-07, 2026-12-20 | Both were younger than three weeks on 2026-12-27 and neither is decided. No security fault is fixed. The lock files of `experiments/F2-S-5` and `experiments/F5-SP-6` hold these versions. `getrandom` 0.4.4 is three weeks old on 2026-12-28. The version list of pull request [#405](https://github.com/quiet-node/kexat/pull/405), which merged on 2026-12-27 and whose amendment is Proposed, proposes to choose both for this set only with its acceptance, not before 2027-01-10, when both are three weeks old |

For 24 of the 140 packages, a newer version of the same compatible series was published between 2026-12-06 and 2026-12-26 (compared by script with the crates.io index, read again on 2026-12-27; later releases are not counted). None was taken. The two tables and the list below say what each newer version fixes, from its change log or, where the package has none, from reading the differences to the version of the set. Those differences were read in part.

Security fixes, and why the exception for them was not used:

| Version of the set | What a newer version fixes | Why it was not taken |
|---|---|---|
| `crypto-bigint` 0.7.11 | 0.7.12 has an entry under "Security" in its change log: in `BoxedMontyParams::new`, a branch that depends on the modulus, and a limit on a count of leading zeros that is not constant time. No advisory names it | The function exists only with the feature `alloc` of `crypto-bigint` (`src/modular/monty_params.rs` :215-216), which this build leaves off, so it is not compiled. No other package of the set calls it, or `BoxedUint::pow_mod`, which calls it |
| `block-buffer` 0.12.2 | 0.12.3 refuses a block size of 0, with which a safe function writes outside the buffer. The authors' [pull request 1642](https://github.com/RustCrypto/utils/pull/1642) names it GHSA-j4xh-34gc-w692; on 2026-12-30 neither OSV nor the authors' list of advisories showed that number | The buffer types that `digest` and `cipher` use accept only sizes from 1 to 255, and no other package of the set calls the function; see [PRODUCT_CODE.md](PRODUCT_CODE.md) (added 2026-12-30) |
| `smallvec` 1.16.6 (`age`) | 1.16.7 fixes GHSA-qh3p-ghwg-hcr4. It also changes the iterator of `drain_filter`, and `Drain` now keeps the rest of the vector when a destructor panics | The advisory is about a feature that is off, see "Security notices", and the feature `drain_filter` is off too. The change to `Drain` is not a security fix |
| `ml-kem` 0.3.4 (`age`), `module-lattice` 0.2.4 (`age`) | `ml-kem` 0.3.5 and 0.3.7 and `module-lattice` 0.2.6 remove timing that depends on secrets on Arm Cortex-M3 and on plain RV32I | The covered target is `aarch64-apple-darwin`, which is neither |

Other fixes:

| Version of the set | What a newer version fixes | Why the covered build does not depend on it |
|---|---|---|
| `curve25519-dalek` 5.1.0 | 5.1.1: the build of the AVX-512 backend with `precomputed-tables` off | Another target |
| `ctutils` 0.4.8 | 0.4.9: the index overflow of a lookup | No other package of the set calls the lookup |
| `cpufeatures` 0.3.1 | 0.3.2: faults in the detection of processor features, among them the stop on a query that macOS refuses | The covered build does not ask macOS; see "Findings". The other fixes are for other targets |
| `hpke` 0.15.2 | 0.15.3: a panic when the export-only mode is set up with a SHAKE or TurboSHAKE key derivation | No other package of the set uses that mode |
| `rand` 0.10.4 (`age`) | 0.10.5: an overflow in `WeightedIndex::update_weights`, and a panic in `index::sample_weighted` for very large counts | No other package of the set names either |
| `memchr` 2.8.3 (`age`) | 2.8.4: the build for x86-64 targets without SSE2 | Another target |
| `ml-kem` 0.3.4 (`age`) | 0.3.8: ciphertext coefficients of 12 bits in custom parameter sets are changed when decoded if their value is 3329 or more. (0.3.6 repairs a fault that 0.3.5 brought in and 0.3.4 does not have) | The fault is in custom parameter sets only |
| `proc-macro2` 1.0.107 | up to 1.0.112: printing deeply nested tokens no longer recurses, and more invalid literals and reserved prefixes are refused | The package runs at build time, on source of the build |
| `thiserror` (`age`), `thiserror-impl` 2.0.21 (`age`) | up to 2.0.24: the reading of format strings | Build time |
| `proc-macro-error3` (`age`), `proc-macro-error-attr3` 3.1.1 (`age`) | 3.2.0: quotes, backslashes and newlines in error messages | Build time |

No fix to library code was seen in these newer versions: `autocfg` 1.5.2 (a fix in a test), `cipher` 0.5.3, `hybrid-array` 0.4.16, `keccak` 0.2.3 and 0.2.4, `rustc-hash` 2.1.5, and `serde`, `serde_core` and `serde_derive` 1.0.230.

85 of the 140 packages are in the set only because of `age`. In the tables "(`age`)" marks them.

The record also names faults in product code that the readers came across. They did not look for all of them.

## Argon2id for the master password (2027-01-01)

[ADR 0045](../../docs/adr/0045-rust-cryptography-library-set.md), amendment "Argon2id for the master password", brings in `argon2` 0.6.0, `blake2` 0.11.0 and `base64ct` 1.8.3. [PRODUCT_CODE.md](PRODUCT_CODE.md) records the reading of their code, their features and commits, and what was found about audits. For this record:

- None has a build script or is a macro crate. In the files that a build compiles there is no sign that a program wrote them; for the test vectors of `base64ct`, which only tests compile, that stays undecided. Their sources include only their own `README.md`, as documentation.
- Published 2026-08-27, 2026-08-26 and 2026-01-12: each older than the 21 days of the age rule, and none withdrawn.
- At the commit that each package names, every published file equals its repository, apart from the `Cargo.toml` that Cargo rewrites and the files that packaging adds.
- By the manifests and the crates.io index, no further package comes into the set (`cpufeatures`, which `argon2` asks for on x86 and x86_64, is in it). Cargo was not run.
- OSV, RustSec and the advisories of the three repositories, 2027-01-01: no notice covers these versions. RUSTSEC-2019-0019 names `blake2` before 0.8.1.
- "Every package" marks `argon2` and `blake2` as "in full", and `base64ct` was read in full too: by one reader, with no second reader, which is less than "How it was read" describes.

## Result

- No code of the set that runs during a build uses the network. "Findings" names a case in which rustup could.
- 13 packages have a build script. Ten of them start the Rust compiler. No script starts another program for this target.
- The build scripts write only below `OUT_DIR`.
- 12 packages are macro crates. Three of them read files, and only files of the package `age`.
- Two of the 140 versions have an open security notice: `basic-toml` 0.1.10 and `smallvec` 1.16.6. See "Security notices".
- No package is admitted on this record. Two readers read all build-time code of the set, as ADR 0044 asks for the packages of its two experiments; "How it was read" has the details.
- Twelve packages hold compiled source files that a program wrote, `mime_guess` and `serde_core` only in part. ADR 0044, amendment of 2026-12-30 (PRD PD-176), allows such a file when the review record of that exact version names it, what wrote it and what was checked. That admits no package: each one still needs its own admission.

## Build scripts

| Package | Starts the compiler | Files |
|---|---|---|
| `curve25519-dalek` 5.1.0 | for its version, through `rustc_version` | none |
| `getrandom` 0.4.4 | no | none |
| `libc` 0.2.192 | for its version | none |
| `mime_guess` 2.0.5 (`age`) | no | writes `mime_types_generated.rs` |
| `num-traits` 0.2.19 | for its version and for test compilations, through `autocfg` | the compiler writes test files |
| `parking_lot_core` 0.9.12 (`age`) | no | none |
| `proc-macro2` 1.0.107 | for its version and for test compilations | the compiler reads `src/probe/` of the package and writes test files |
| `quote` 1.0.47 | for its version | none |
| `rustversion` 1.0.23 (`age`) | for its version | writes `version.expr` |
| `serde` 1.0.228 (`age`) | for its version | writes `private.rs` |
| `serde_core` 1.0.228 (`age`) | for its version | writes `private.rs` |
| `thiserror` 1.0.69 (`age`) | for test compilations | the compiler reads `build/probe.rs` of the package and writes test files |
| `thiserror` 2.0.21 (`age`) | for its version and for test compilations | as 1.0.69, and writes `private.rs` |

## Macros

| Package | Files it reads |
|---|---|
| `i18n-embed-fl` 0.10.1 (`age`) | `Cargo.toml`, `i18n.toml` and `i18n/en-US/age.ftl` of `age` |
| `i18n-embed-impl` 0.8.4 (`age`) | `Cargo.toml` and `i18n.toml` of `age` |
| `rust-embed-impl` 8.14.0 (`age`) | every file in the folder `i18n/` of `age`; it follows links |

The other nine read no file: `zeroize_derive` 1.5.0, and only through `age` also `displaydoc` 0.2.7, `futures-macro` 0.3.34, `pin-project-internal` 1.2.0, `proc-macro-error-attr3` 3.1.1, `rustversion` 1.0.23, `serde_derive` 1.0.228 and `thiserror-impl` 1.0.69 and 2.0.21.

## Libraries inside them

Packages of the two tables above are used as libraries too and are not named again.

- **In the set without `age`:** `autocfg`, `rustc_version`, `semver`, `syn` 2.0.119, `unicode-ident`.
- **Only through `age`:** `arc-swap`, `basic-toml`, `block-buffer`, `cfg-if`, `const-oid`, `cpufeatures`, `crypto-common`, `digest`, `find-crate`, `fluent`, `fluent-bundle`, `fluent-langneg`, `fluent-syntax`, `hybrid-array`, `i18n-config`, `i18n-embed`, `intl-memoizer`, `intl_pluralrules`, `lock_api`, `log`, `memchr`, `mime`, `parking_lot`, `proc-macro-error3`, `rust-embed`, `rust-embed-utils`, `rustc-hash`, `same-file`, `scopeguard`, `self_cell`, `sha2`, `smallvec`, `strsim`, `syn` 3.0.10, `tinystr`, `toml`, `type-map`, `typenum`, `unic-langid`, `unic-langid-impl`, `unicase`, `walkdir`. Some of them are in the product without `age` too, but run during a build only because of it.

`autocfg` and `rustc_version` start the compiler for the build scripts above. `find-crate`, `i18n-config`, `i18n-embed`, `rust-embed-utils`, `same-file` and `walkdir` read or list the files of the table "Macros" for the macros. The others open no file and start no program.

## Environment variables

| | Variables that the code above reads |
|---|---|
| Set by Cargo, where there is a value | `RUSTC`, `OUT_DIR`, `TARGET`, `HOST`, `CARGO_ENCODED_RUSTFLAGS`, `CARGO_MANIFEST_DIR`, `CARGO_PKG_NAME`, `CARGO_PKG_VERSION_MAJOR`, `CARGO_PKG_VERSION_MINOR`, `CARGO_PKG_VERSION_PATCH`, and with the start `CARGO_CFG_TARGET_`: `ABI`, `ARCH`, `ENV`, `FEATURE`, `OS`, `POINTER_WIDTH` |
| Set by the build script of `mime_guess` | `MIME_TYPES_GENERATED_PATH` |
| Set by the build | `PATH`, `SOURCE_DATE_EPOCH` |
| Not set in the covered build | `RUSTC_WRAPPER`, `RUSTC_WORKSPACE_WRAPPER`, `RUSTC_BOOTSTRAP`, `RUSTC_STAGE`, `RUSTFLAGS`, `CARGO_TARGET_DIR`, `LIBC_CI`, `LIBC_BUILD_VERBOSE`, `WIND_RELEASE_ID`, `CARGO_FEATURE_RUSTC_DEP_OF_STD`, `CARGO_CFG_SANITIZE`, `CARGO_CFG_CURVE25519_DALEK_BACKEND`, `CARGO_CFG_CURVE25519_DALEK_BITS`; with the start `RUST_LIBC_UNSTABLE_`: `FREEBSD_VERSION`, `GNU_FILE_OFFSET_BITS`, `GNU_TIME_BITS`, `MUSL_V1_2_3`; with the start `CARGO_CFG_LIBC_UNSTABLE_`: the same four, `MUSL_V1_2`, `TIME64`, `UCLIBC_TIME64` |

## Generated source files

How each file was checked: (i) made again, or its values computed again, from the named source, with an equal result; (ii) equal by SHA-256 to the same file in the package's own repository at the commit of the release, which shows only that these two files are equal and nothing about the rest of the package; (iii) read in full, as "How it was read" says. The comparison was made on 2026-12-26, for `mime_guess` and `serde_core` on 2026-12-27, and (ii) holds for every file of this table except as the row of `mime_guess` says. The repository and the commit are those that the package names.

| Package | Files | What wrote them | Also checked | Commit |
|---|---|---|---|---|
| `syn` 2.0.119 | `src/gen/`: `clone.rs`, `debug.rs`, `eq.rs`, `hash.rs`, `visit.rs` | `syn-internal-codegen` of its repository | (iii) | `3295f9e9841785ac88a5e558c884854d5fb7d67f` |
| `syn` 3.0.10 (`age`) | `src/gen/`: `clone.rs`, `visit_mut.rs` | the same | (iii) | `97ec37dda8a893a460066da694fd1eb7cb30538a` |
| `typenum` 1.20.1 | `src/gen/`: `consts.rs`, `generic_const_mappings.rs`, `op.rs` | a build script that is not in the package | (i) except `op.rs`, (iii) | `0db9a0f731981f29266b63586c29fa07e4477b1a` |
| `unicode-ident` 1.0.27 | `src/tables.rs` | a program of its repository | (iii) | `c1ac3afb721f3cea6527bc2255340a04d0de3ca0` |
| `unicase` 2.10.0 (`age`) | `src/unicode/map.rs` | `scripts/mapgen.py`, which is not in the package | (iii) | `1e739ff80fe2297c52efda9d05f0bea1038a7eb9` |
| `intl_pluralrules` 7.0.2 (`age`) | `src/rules.rs` | not named in the file; concluded from `src/lib.rs` :62, which points to a generator | made again with a difference, see "Findings"; (iii) | `d0715d5b7cca72e228d6e6c4de154bd30dfdd06a` |
| `p521` 0.14.1 (`age`) | `src/arithmetic/field/p521_64.rs` | fiat-crypto | | `42d76c29f2663c334b344ed75310259d09223a96` |
| `curve25519-dalek` 5.1.0 | `src/backend/serial/u64/constants.rs` | not named in the file; concluded from `CHANGELOG.md` :216, which names an earlier generator | (i) | `d0d2dd7863decd4db8e05d7c575c16cdca94b83b` |
| `unic-langid-impl` 0.9.6 (`age`) | `src/layout_table.rs` | not named in the file; concluded from `src/bin/generate_layout.rs` of the package, which writes these tables from CLDR data that is not in it | (iii) | `4f37b35b55ab2354319abe11db6e84fe83abe895` |
| `memchr` 2.8.3 (`age`) | `src/arch/all/packedpair/default_rank.rs` | not named in the file; concluded from `scripts/make-byte-frequency-table` of its repository, which writes a table of this form | (iii) | `5fdb40c054e1fff359a2f7bdf7f87a13b34b465d` |
| `mime_guess` 2.0.5 (`age`) | `src/mime_types.rs` | in part a script that its header names; the header also describes changes by hand | (ii) only without the line ends, which are CRLF in the package and LF in the repository; (iii) | `805964fb54871f0154ee155bf21729b77ffd4a1c` |
| `serde_core` 1.0.228 (`age`) | `src/de/impls.rs`, only the `Duration` block | the derive macro of `serde`, then cleaned up, as the comment at :2121 says | (iii) | `a866b336f14aa57a07f0d0be9f8762746e64ecb4` |

Reading in full does not show that the values of a table are right. `tables.rs` and `map.rs` were compared with the Unicode 16.0 data of Python 3 and agree for every character assigned there. Not verified are their values for newer characters and the values of `layout_table.rs`, `default_rank.rs` and `mime_types.rs`; `p521_64.rs` was only compared by (ii) and searched.

The table above lists the files that this target compiles. A search found more shipped files that a tool wrote, in whole or in part, and whose generated part this target does not compile. The next table lists those with a mark, a named writer or another sign that the row gives. The only check made on them is (ii), on 2026-12-27, and it holds for each: each file is equal to the one in the repository at the commit that the package names. That does not show that their content is right. They were not made again (i) and not read in full (iii).

| Package | Files | What wrote them | Also checked | Commit |
|---|---|---|---|---|
| `syn` 2.0.119 | `src/gen/`: `fold.rs`, `visit_mut.rs` | `syn-internal-codegen` of its repository | | `3295f9e9841785ac88a5e558c884854d5fb7d67f` |
| `syn` 3.0.10 (`age`) | `src/gen/`: `debug.rs`, `eq.rs`, `fold.rs`, `hash.rs`, `visit.rs` | the same | | `97ec37dda8a893a460066da694fd1eb7cb30538a` |
| `p521` 0.14.1 (`age`) | `src/arithmetic/field/p521_32.rs` | fiat-crypto | | `42d76c29f2663c334b344ed75310259d09223a96` |
| `unic-langid-impl` 0.9.6 (`age`) | `src/likelysubtags/tables.rs` | not named in the file; concluded from `src/bin/generate_likelysubtags.rs` :111-200 of the package, which prints tables of these names from CLDR data that is not in it | | `4f37b35b55ab2354319abe11db6e84fe83abe895` |
| `const-oid` 0.10.3 | `src/db/generated.rs` | `oiddbgen` of its repository, which is not in the package | | `3c35e972cd4bbaf72c947364fdb964f8f95c3e9a` |
| `libc` 0.2.192 | `src/unix/linux_like/linux/musl/b64/wasm32/wali.rs` | `WALI/scripts/autogen.py`, which is not in the package | | `898887761a5cc756e40aedf055397feb7a77adce` |
| `libc` 0.2.192 | in `src/unix/linux_like/`: `linux/uclibc/arm/mod.rs`, `l4re/uclibc/x86_64/mod.rs`, `l4re/uclibc/aarch64/mod.rs` | in part a generator that the files do not name: a comment (:265, :156 and :135) calls the constants after it generated, with types set by hand | | `898887761a5cc756e40aedf055397feb7a77adce` |
| `curve25519-dalek` 5.1.0 | `src/backend/serial/u32/constants.rs` | not named in the file; concluded for two of its tables, `ED25519_BASEPOINT_TABLE_INNER_DOC_HIDDEN` and `AFFINE_ODD_MULTIPLES_OF_BASEPOINT`, from `CHANGELOG.md` :216 and from `build.rs` of release 1.2.6 in its repository, which wrote tables of these names | | `d0d2dd7863decd4db8e05d7c575c16cdca94b83b` |
| `curve25519-dalek` 5.1.0 | `constants.rs` in `src/backend/vector/avx2/` and `src/backend/vector/ifma/` | not known: the files name no generator, and none was found in the package or in `build.rs` of release 1.2.6 for their table `BASEPOINT_ODD_LOOKUP_TABLE`; that it is generated is concluded only from its form and its comment, "Odd multiples of the Ed25519 basepoint" | | `d0d2dd7863decd4db8e05d7c575c16cdca94b83b` |
| `serde` 1.0.228 (`age`) | `src/core/de/impls.rs`, only the `Duration` block, as in `serde_core`; in the repository `src/core` is a link to the source folder of `serde_core` | the derive macro of `serde`, then cleaned up | | `a866b336f14aa57a07f0d0be9f8762746e64ecb4` |
| `syn` 2.0.119 | `tests/debug/gen.rs` | `syn-internal-codegen` of its repository | | `3295f9e9841785ac88a5e558c884854d5fb7d67f` |
| `syn` 3.0.10 (`age`) | `tests/debug/gen.rs` | the same | | `97ec37dda8a893a460066da694fd1eb7cb30538a` |
| `typenum` 1.20.1 | `tests/generated.rs` | not named in the file, which says only that it is generated; concluded from `generate/src/main.rs` :154 of its repository, which writes a file of this name | | `0db9a0f731981f29266b63586c29fa07e4477b1a` |
| `unicode-ident` 1.0.27 | `tests/tables/tables.rs`, `tests/trie/trie.rs` | `ucd-generate` 0.3.1 | | `c1ac3afb721f3cea6527bc2255340a04d0de3ca0` |
| `unicode-ident` 1.0.27 | `tests/fst/`: `xid_start.fst`, `xid_continue.fst` | not named in the files; concluded from `README.md` :28 of the package, which names `ucd-generate` for this format | | `c1ac3afb721f3cea6527bc2255340a04d0de3ca0` |
| `curve25519-dalek` 5.1.0 | only test values in `src/field.rs` (from :522), `src/scalar.rs` (:1585), `src/edwards.rs` (:1926 and :1934), `src/ristretto.rs` (from :1389), `src/ristretto/elligator.rs` (from :77) and `src/lizard/lizard_ristretto.rs` (:265) | Sage, as the comments of `field.rs` and `scalar.rs` say; `ed25519.py` for `edwards.rs`; `ristretto.sage`, which is in the package under `vendor/`, for the other three | | `d0d2dd7863decd4db8e05d7c575c16cdca94b83b` |
| `syn` 2.0.119 | `src/gen/token.css` | `codegen/src/css.rs` of its repository | | `3295f9e9841785ac88a5e558c884854d5fb7d67f` |
| `syn` 3.0.10 (`age`) | `src/gen/token.css` | the same | | `97ec37dda8a893a460066da694fd1eb7cb30538a` |
| `displaydoc` 0.2.7 (`age`) | `README.md` | `cargo readme`, which `update-readme.sh` of its repository runs | | `20016487354a96b22a7b97974483ae4f51a1bddc` |
| `ml-kem` 0.3.4 (`age`) | only test values in `src/crypto.rs` | a Go program that a comment (:70) prints | | `6855b16a6cca9fc1c3eaea76776a7cd50ad67846` |
| `rand` 0.10.4 (`age`) | only test values in `src/rngs/xoshiro128plusplus.rs` (:111) and `src/rngs/xoshiro256plusplus.rs` (:114) | the reference C programs that the comments name | | `c03e547d051fee1e7c8b1217ff04b11bf0ea5138` |
| `scrypt` 0.12.0 (`age`) | only a test value in `src/mcf.rs` (:245) | `mkpasswd` | | `a795bf6f2dea6b9700fcc78f82a2ceaa19f36da7` |

The test values of `curve25519-dalek`, `ml-kem`, `rand` and `scrypt` stand in test modules (`#[cfg(test)]`), and `lizard_ristretto.rs` belongs to the feature `lizard`, which is off. The file of `serde` is compiled only for the documentation (`cfg(docsrs)`). The other files of this table are not compiled for this target.

Test data, examples and recorded output that a tool wrote form nine classes. They were compared by (ii) on 2026-12-27: all are equal, none differs and none is missing in its repository. Nobody read them in full, and none was made again.

| Class | Files | Packages | Result of (ii) | In the build for macOS |
|---|---|---|---|---|
| Seeds of failed cases that `proptest` wrote (`*.proptest-regressions`) | 6 | `crypto-bigint` 3, `base64ct` (`age`) 1, `const-oid` 1, `der` 1 | 6 equal | no |
| Expanded macro examples (`examples/*-expanded.rs`) | 6 | `pin-project` 1.2.0 (`age`) | 6 equal | no |
| Expanded macro output for tests (`tests/expand/**/*.expanded.rs`) | 54 | `pin-project` 1.2.0 (`age`) 36, `pin-project-lite` 0.2.19 (`age`) 18 | 54 equal | no |
| Fuzzer inputs (`src/fuzz/`) | 9 | `poly1305` 0.9.1 | 9 equal | no: `src/fuzz.rs` includes them, and it is compiled only for a fuzzer or a test on a processor with AVX2 |
| Recorded compiler messages (`*.stderr`) | 165 | `pin-project` (`age`) 50, `thiserror` 2.0.21 (`age`) 37, `thiserror` 1.0.69 (`age`) 31, `pin-project-lite` (`age`) 20, `proc-macro-error3` (`age`) 15, `quote` 7, `rustversion` (`age`) 5 | 165 equal | no |
| Binary test vectors (55 `.blb`, 18 `.bin`) | 73 | `sha3` (`age`) 18, `sha2` 12, `hmac` 11, `hkdf` 6, `aead` 4, `chacha20poly1305` 4, `turboshake` (`age`) 4, `chacha20` 2, `sha1` 2, `shake` (`age`) 2, and 1 each in `cipher`, `digest`, `ecdsa`, `p256`, `p384` (`age`), `p521` (`age`), `salsa20` (`age`), `sponge-cursor` (`age`) | 73 equal | no: only test code includes them |
| Test kit of `age` (`tests/testdata/testkit/`) | 143 | `age` 0.13.0 (`age`) | 143 equal | no |
| Sample keys and test data: 12 `.der`, 9 `.pem`, 3 `.pub` and 3 `.priv` under `tests/examples/`, 3 `.age` files outside the test kit, `tests/test-vectors.json` | 31 | `ed25519` 6, `ml-kem` (`age`) 6, `elliptic-curve` 4, `p256` 4, `age` (`age`) 3, `ed25519-dalek` 3, `der` 2, `sec1` 2, `x-wing` (`age`) 1 | 31 equal | no |
| `README.md`, the part between the marks of `cargo-rdme` | 1 | `tinystr` 0.8.5 (`age`) | 1 equal | no |

No file of these classes is compiled or included. This was concluded from a search of the sources outside `tests/`, `benches/` and `examples/` for `include!`, `include_bytes!`, `include_str!` and `#[path]`, and from the conditions at the places found. The features `dev` and `test-vectors`, which open the modules for test vectors, are not among the features of this build, and no package of the set asks for them in its normal or build dependencies. No build was made to confirm it. For the test vectors, the sample keys and test data, and the test kit of `age` no program is named in this record: that a tool wrote them is assumed from their form.

Cargo writes some files when a package is published or resolved. They were counted and not compared: 140 `Cargo.toml`, 127 `Cargo.lock`, 139 `.cargo_vcs_info.json` (`bech32` has none), and `Cargo-minimal.lock` and `Cargo-recent.lock` of `bech32`.

Files with very regular content and no mark, among them `src/asciibyte.rs` of `tinystr`, `src/uint/extra_sizes.rs` of `crypto-bigint` and test vectors written in the Rust source of `p256`, `p384`, `p521` and `base64ct`, were not decided either way. A generated file without a sign can be missing from these tables too.

**`src/sizes.rs` of `hybrid-array` 0.4.15: what wrote it could not be found out** (looked up on 2026-12-31). The file is a table of 820 array sizes, and every build of the package compiles it.

- **What is known.** The file names no generator. It is equal to the file in its repository at `09310c55b75e2cd408951c7e2e86dba16c63fc68`, the commit that the package names. The repository holds no generator: not today, not at that commit, and not at the commit of 2024-02-25 (`5adb57d68d`), which wrote most of the larger sizes in one step. Eleven people have changed the file since January 2024, many of them to add a small group of sizes. On 2024-02-16 the maintainer wrote that the sizes should ideally be generated by a script (pull request 49 there). No text was found that says whether one was used. This record therefore treats the table as written by a program that is not known.
- **What was checked.** The meaning of each line follows from its own number, so a script could check the whole table without knowing its author. Each of the 820 entries maps a number to the type of the same number, and none occurs twice. Each of the 267 types that the file builds from single bits has the bits of its number; the other 553 come from `typenum`. The other 80 lines that are not blank and not comments were read. The package itself has a test for each entry.
- **What a wrong entry would do.** The package relies on these numbers for its `unsafe` pointer conversions, so an array would have another length than its type says.
- **Decision.** ADR 0044 (amendment of 2026-12-30, item 1) leaves a file whose writer cannot be found out to the maintainers. On 2026-12-31 they allowed the build of Kexat to take this file, since each of its lines was checked. That covers version 0.4.15 alone; before Kexat takes any other version, the question goes back to them.

UNVERIFIED: whether a program wrote `src/psp.rs` and `src/unix/hurd/mod.rs` of `libc` 0.2.192. The first has 83 lines and the second 14 with an array length written like `28usize`, a form that `bindgen` writes, and `hurd/mod.rs` also has long chains of type names internal to glibc. Neither file names a generator. Both equal the repository file (ii), and neither is compiled for macOS.

## How it was read

| Reading | Packages |
|---|---|
| Read in full by two readers | Every package of the tables "Build scripts" and "Macros" and of "Libraries inside them", without the library code that the next row names; `cmov`, `ctutils`, `rand_core`, `subtle` and `zeroize`, which run during a build only if Cargo joins the features of build and product |
| Only searched | Every other package of the set, and the library code of `curve25519-dalek`, `getrandom` and `num-traits` |

"In full" means every source file that this build compiles, without its comments. The second reader did not see the answer of the first, and the two answers were compared. For `libc` both also read what a build for `x86_64-unknown-linux-gnu` compiles. In the long tables of `intl_pluralrules`, `mime_guess`, `syn` and `typenum` a script checked that each row has the form of the others, and the rest was read. The search looked for access to files, variables, programs and the network and for signs of generated text, and the places found were read. A generated file without any such sign can be missing from the table above.

A further reading, on 2026-12-27, went through every package that the table names as only searched, and the library code of `curve25519-dalek`, `getrandom` and `num-traits`, by a second method beside a wider word search: the shape of each `.rs` file (repeated lines, number of literals, line length, tables of literals) and the generators that a package or its repository names. It added rows to the second table of "Generated source files", the one of files whose generated part this target does not compile, and found no further generated file that this build compiles. For five packages the list of files in the repository could not be read, so only their package files were searched: `bech32` names no commit, the three `rust-embed` packages name no GitHub repository, and GitHub did not find the commit of `i18n-embed-fl`.

The product code of 28 packages of the set was read later, on 2026-12-27 and 2026-12-30, for another purpose; [PRODUCT_CODE.md](PRODUCT_CODE.md) records that reading. For this record the table above stays as it is: of 18 of these packages the library code was only searched.

## Findings

- **The compiler is not checked.** Ten build scripts start the program that `RUSTC` names. No script checks which program that is.
- **Six packages hold a `rust-toolchain.toml`.** Those of `ff` and `group` name the compiler version 1.85.0 and the components `clippy` and `rustfmt`. Those of `proc-macro2`, `quote` and both versions of `thiserror` ask for the component `rust-src`. Cargo starts the compiler for a package of this set in the folder of that package, with or without a build script (`path_args` in `src/util/workspace.rs` of Cargo, branch `rust-1.100.0`), and the build scripts of the last four start it there too. If the compiler that is started is the rustup proxy and `RUSTUP_TOOLCHAIN` is not set, rustup reads the file of that folder (ADR 0054); whether it then loads a compiler or a component from the network is UNVERIFIED. None of the other 134 packages holds a `rust-toolchain` file.
- **The random source can be replaced.** With `--cfg getrandom_backend="custom"` or `"extern_impl"`, random bytes come from a function of other linked code and not from macOS, and nothing checks their quality. With `"rndr"` they come from the processor's random instruction, and with `"unsupported"` every call fails.
- **Every file in the folder `i18n/` of `age` ends up in the program.** The published package holds seven text files there. A file added to the unpacked folder would be built in without a message.
- **Without `SOURCE_DATE_EPOCH`, `age` puts the change and creation times of these seven files into its code.**
- **With debug assertions on, `age` reads these files at run time** from the folder of the build machine where its package was unpacked.
- **`pin-project-internal` writes `unsafe` code into `age`** in a way that the `forbid(unsafe_code)` of `age` does not report.
- **`proc-macro-error3` is a young copy of an older crate:** its first release is of 2026-06-08, and it was not compared with the original.
- **The plural rules in `intl_pluralrules` differ from CLDR 37,** from which it says they were made, for some numbers in 11 languages (cardinal) and 8 languages (ordinal). It has no effect on Kexat: the texts of `age` hold no text that depends on a number.
- **`cpufeatures` 0.3.1 stops the program when macOS refuses a query about the processor or does not know the name in it** (`src/aarch64.rs` :170-171). In this set only SHA-512 and Keccak can ask, for `hw.optional.armv8_2_sha512` and `hw.optional.armv8_2_sha3` (:121-127), and only if the compiler does not set `sha3` (:11-21). Rust 1.100.1 sets it for `aarch64-apple-darwin` (`rustc --print cfg`, 2026-12-27), so the covered build does not ask. For a build without it, what macOS answers to a role account or inside a sandbox is UNVERIFIED. 0.3.2 treats a refused query as a missing feature.
- **`libc` links the system library `libiconv` into every program for macOS that uses it** (`src/unix/bsd/apple/mod.rs` :5577). The linker finds it by its search path.
- **`curve25519-dalek` ignores a misspelt value of `curve25519_dalek_backend`** and chooses the backend itself, without a message (`build.rs` :80).
- **`subtle` 2.6.1 checks the number given to `Choice::from` only with debug assertions on** (`src/lib.rs` :238-244). In a release build a number other than 0 or 1 can make the selection between two `Ordering` values undefined behaviour (:557-564).
- **`derive(Zeroize)` alone writes no code that wipes a value when it is dropped** (`zeroize_derive` 1.5.0, `src/lib.rs` :60-71); `derive(ZeroizeOnDrop)` or the older `#[zeroize(drop)]` does.
- **Some functions of `libc` 0.2.192 do not return on some input:** a loop with `CMSG_NXTHDR` does not end when a control message states the length 0 (`src/unix/bsd/apple/mod.rs` :4621-4633), and `FD_SET`, `FD_CLR` and `FD_ISSET` stop the program for a descriptor outside the set (`src/unix/bsd/mod.rs` :539-564).

## Faults that no other package of the set reaches

Found in the packages that were read in full. Code of Kexat does not exist yet and was not considered.

| Package and place | What happens | Why it is not reached |
|---|---|---|
| `crypto-common` 0.2.2, `src/hazmat.rs` :125-131, :165 | Saving or loading a list of `u128` values stops the program | No other package of the set saves such a list |
| `ctutils` 0.4.8, `src/traits/ct_lookup.rs` :33-36 | The counter of a lookup overflows with an index of type `u8` and 256 entries or more; this stops a program built with overflow checks, and without them the result can be wrong from 257 entries on | No other package of the set calls the lookup. 0.4.9 corrects the overflow |
| `const-oid` 0.10.3, `src/parser.rs` :42-94 | A number with very many leading zeros can use up the stack | The other packages of the set pass only fixed texts |
| `parking_lot` 0.12.5 (`age`), `src/raw_rwlock.rs` :815-820, :835-840 | When other threads wait for the lock, the release of an upgradable read lock does not order the reads before it | No other package of the set takes such a lock |
| `lock_api` 0.4.14 (`age`), `src/rwlock.rs` :2052-2055, :2801-2805, :2969-2976 | Guards may be shared between threads although the lock below may not | The locks of `parking_lot` may be shared |
| `libc` 0.2.192, `src/new/apple/libpthread/sys/qos.rs` :7-16 | An unknown value from macOS in `qos_class_t` is undefined behaviour | No other package of the set uses the type |
| `fluent-syntax` 0.12.0 (`age`), `src/parser/expression.rs` :147-153, :176, `src/parser/pattern.rs` :64, `src/parser/core.rs` :268, `src/parser/helper.rs` :51-56 | Deeply nested text uses up the stack; an escape that breaks off before a character of more than one byte stops the program | Only message files reach it, see below |
| `fluent-bundle` 0.16.0 (`age`), `src/resolver/inline_expression.rs` :145 | A message that passes the limit of placeables inside a placeable nested in another, or inside a select expression whose selector is a literal, stops the program | Only message files reach it, see below |
| `fluent-bundle` 0.16.0 (`age`), `src/types/number.rs` :151-156 | A number format asks for memory without a limit | `i18n-embed` and `age` do not add the function `NUMBER` |
| `i18n-embed` 0.16.0 (`age`), `src/fluent.rs` :591 | A requested language without a file stops the program | `age` asks only for languages that it has (`src/i18n.rs` :19, :97) |
| `unic-langid-impl` 0.9.6 (`age`), `src/subtags/variant.rs` :18-21 | Wrong variants of four characters in a language name are accepted | The names come from the folder of `age` and from its fixed text `en-US` |

`age` loads only the message files that the build put into the program (`src/i18n.rs` :10-11, :19, :97). The seven message files of the package do not trigger these faults: none holds an escape, a select expression or a placeable inside another, and no message has more than nine placeables, where the limit is 100 (counted on 2026-12-27). Product code can pass others in through `age::localizer()`; no record plans that call.

## Every package

One line for each package of [packages.sha256](packages.sha256). "Build script" and "macro crate" agree with the manifest of each published package. "Library" means that a build script or a macro uses the package. A line that says "build script" or "macro crate" does not add "library", even where the package is used as a library too. "In full" and "searched" are as under "How it was read"; a search can miss a generated file. "Generated files" is about source files of the package; test data, examples and recorded output are listed as classes under "Generated source files". The last column is explained under "Security notices".

| Package | Build-time code | Generated files | Read | Open notice |
|---|---|---|---|---|
| `aead` 0.6.1 | none found | none found | searched | none |
| `age` 0.13.0 (`age`) | none found | none found | searched | none |
| `age-core` 0.13.0 (`age`) | none found | none found | searched | none |
| `arc-swap` 1.9.5 (`age`) | library | none found | in full | none |
| `argon2` 0.6.0 | none found | none found | in full | none |
| `autocfg` 1.5.1 | library | none found | in full | none |
| `base16ct` 1.0.0 | none found | none found | searched | none |
| `base64` 0.23.1 (`age`) | none found | none found | searched | none |
| `base64ct` 1.8.3 (`age`) | none found | none found | searched | none |
| `basic-toml` 0.1.10 (`age`) | library | none found | in full | RUSTSEC-2026-0374 |
| `bech32` 0.12.0 (`age`) | none found | none found | searched | none |
| `blake2` 0.11.0 | none found | none found | in full | none |
| `block-buffer` 0.12.2 | library | none found | in full | none |
| `cfg-if` 1.0.5 | library | none found | in full | none |
| `chacha20` 0.10.2 | none found | none found | searched | none |
| `chacha20poly1305` 0.11.0 | none found | none found | searched | none |
| `cipher` 0.5.2 | none found | none found | searched | none |
| `cmov` 0.5.4 | only if Cargo joins the features of build and product | none found | in full | none |
| `const-oid` 0.10.3 | library | only in files that this target does not compile | in full | none |
| `cookie-factory` 0.3.3 (`age`) | none found | none found | searched | none |
| `cpubits` 0.1.1 | none found | none found | searched | none |
| `cpufeatures` 0.3.1 | library | none found | in full | none |
| `crypto-bigint` 0.7.11 | none found | none found | searched | none |
| `crypto-common` 0.2.2 | library | none found | in full | none |
| `ctutils` 0.4.8 | only if Cargo joins the features of build and product | none found | in full | none |
| `curve25519-dalek` 5.1.0 | build script | yes, see the table above | build script in full, library searched | none |
| `der` 0.8.3 | none found | none found | searched | none |
| `digest` 0.11.3 | library | none found | in full | none |
| `displaydoc` 0.2.7 (`age`) | macro crate | only `README.md`, see the second table | in full | none |
| `ecdsa` 0.17.1 | none found | none found | searched | none |
| `ed25519` 3.0.0 | none found | none found | searched | none |
| `ed25519-dalek` 3.0.0 | none found | none found | searched | none |
| `elliptic-curve` 0.14.3 | none found | none found | searched | none |
| `ff` 0.14.0 | none found | none found | searched | none |
| `find-crate` 0.6.3 (`age`) | library | none found | in full | none |
| `fluent` 0.17.0 (`age`) | library | none found | in full | none |
| `fluent-bundle` 0.16.0 (`age`) | library | none found | in full | none |
| `fluent-langneg` 0.13.1 (`age`) | library | none found | in full | none |
| `fluent-syntax` 0.12.0 (`age`) | library | none found | in full | none |
| `futures` 0.3.34 (`age`) | none found | none found | searched | none |
| `futures-channel` 0.3.34 (`age`) | none found | none found | searched | none |
| `futures-core` 0.3.34 (`age`) | none found | none found | searched | none |
| `futures-executor` 0.3.34 (`age`) | none found | none found | searched | none |
| `futures-io` 0.3.34 (`age`) | none found | none found | searched | none |
| `futures-macro` 0.3.34 (`age`) | macro crate | none found | in full | none |
| `futures-sink` 0.3.34 (`age`) | none found | none found | searched | none |
| `futures-task` 0.3.34 (`age`) | none found | none found | searched | none |
| `futures-util` 0.3.34 (`age`) | none found | none found | searched | none |
| `getrandom` 0.4.4 | build script | none found | build script in full, library searched | none |
| `group` 0.14.0 | none found | none found | searched | none |
| `hkdf` 0.13.0 | none found | none found | searched | none |
| `hmac` 0.13.0 | none found | none found | searched | none |
| `hpke` 0.15.2 | none found | none found | searched | none |
| `hybrid-array` 0.4.15 | library | one file, not decided: see the text below the tables above | in full | none |
| `i18n-config` 0.4.8 (`age`) | library | none found | in full | none |
| `i18n-embed` 0.16.0 (`age`) | library | none found | in full | none |
| `i18n-embed-fl` 0.10.1 (`age`) | macro crate | none found | in full | none |
| `i18n-embed-impl` 0.8.4 (`age`) | macro crate | none found | in full | none |
| `inout` 0.2.6 | none found | none found | searched | none |
| `intl-memoizer` 0.5.3 (`age`) | library | none found | in full | none |
| `intl_pluralrules` 7.0.2 (`age`) | library | yes, see the table above | in full | none |
| `io_tee` 0.1.1 (`age`) | none found | none found | searched | none |
| `keccak` 0.2.2 (`age`) | none found | none found | searched | none |
| `kem` 0.3.0 (`age`) | none found | none found | searched | none |
| `libc` 0.2.192 | build script | only in files that this target does not compile | in full | none |
| `lock_api` 0.4.14 (`age`) | library | none found | in full | none |
| `log` 0.4.35 (`age`) | library | none found | in full | none |
| `memchr` 2.8.3 (`age`) | library | yes, see the table above | in full | none |
| `mime` 0.3.18 (`age`) | library | none found | in full | none |
| `mime_guess` 2.0.5 (`age`) | build script | yes, see the table above | in full | none |
| `ml-kem` 0.3.4 (`age`) | none found | only test values, see the second table | searched | none |
| `module-lattice` 0.2.4 (`age`) | none found | none found | searched | none |
| `nom` 8.0.0 (`age`) | none found | none found | searched | none |
| `num-traits` 0.2.19 | build script | none found | build script in full, library searched | none |
| `p256` 0.14.0 | none found | none found | searched | none |
| `p384` 0.14.0 (`age`) | none found | none found | searched | none |
| `p521` 0.14.1 (`age`) | none found | yes, see the table above | searched | none |
| `parking_lot` 0.12.5 (`age`) | library | none found | in full | none |
| `parking_lot_core` 0.9.12 (`age`) | build script | none found | in full | none |
| `pbkdf2` 0.13.0 (`age`) | none found | none found | searched | none |
| `pin-project` 1.2.0 (`age`) | none found | none found | searched | none |
| `pin-project-internal` 1.2.0 (`age`) | macro crate | none found | in full | none |
| `pin-project-lite` 0.2.19 (`age`) | none found | none found | searched | none |
| `poly1305` 0.9.1 | none found | none found | searched | none |
| `primefield` 0.14.0 | none found | none found | searched | none |
| `primeorder` 0.14.0 | none found | none found | searched | none |
| `proc-macro-error-attr3` 3.1.1 (`age`) | macro crate | none found | in full | none |
| `proc-macro-error3` 3.1.1 (`age`) | library | none found | in full | none |
| `proc-macro2` 1.0.107 | build script | none found | in full | none |
| `quote` 1.0.47 | build script | none found | in full | none |
| `rand` 0.10.4 (`age`) | none found | only test values, see the second table | searched | none |
| `rand_core` 0.10.1 | only if Cargo joins the features of build and product | none found | in full | none |
| `rfc6979` 0.6.0 | none found | none found | searched | none |
| `rust-embed` 8.14.0 (`age`) | library | none found | in full | none |
| `rust-embed-impl` 8.14.0 (`age`) | macro crate | none found | in full | none |
| `rust-embed-utils` 8.14.0 (`age`) | library | none found | in full | none |
| `rustc-hash` 2.1.4 (`age`) | library | none found | in full | none |
| `rustc_version` 0.4.1 | library | none found | in full | none |
| `rustversion` 1.0.23 (`age`) | build script, macro crate | none found | in full | none |
| `salsa20` 0.11.0 (`age`) | none found | none found | searched | none |
| `same-file` 1.0.6 (`age`) | library | none found | in full | none |
| `scopeguard` 1.2.0 (`age`) | library | none found | in full | none |
| `scrypt` 0.12.0 (`age`) | none found | only a test value, see the second table | searched | none |
| `sec1` 0.8.1 | none found | none found | searched | none |
| `secrecy` 0.10.3 (`age`) | none found | none found | searched | none |
| `self_cell` 1.3.0 (`age`) | library | none found | in full | none |
| `semver` 1.0.28 | library | none found | in full | none |
| `serde` 1.0.228 (`age`) | build script | only in files that this target does not compile | in full | none |
| `serde_core` 1.0.228 (`age`) | build script | yes, see the table above | in full | none |
| `serde_derive` 1.0.228 (`age`) | macro crate | none found | in full | none |
| `sha1` 0.11.0 | none found | none found | searched | none |
| `sha2` 0.11.3 | library | none found | in full | none |
| `sha3` 0.12.0 (`age`) | none found | none found | searched | none |
| `shake` 0.1.0 (`age`) | none found | none found | searched | none |
| `signature` 3.0.0 | none found | none found | searched | none |
| `slab` 0.4.12 (`age`) | none found | none found | searched | none |
| `smallvec` 1.16.6 (`age`) | library | none found | in full | GHSA-qh3p-ghwg-hcr4 |
| `sponge-cursor` 0.1.0 (`age`) | none found | none found | searched | none |
| `strsim` 0.11.1 (`age`) | library | none found | in full | none |
| `subtle` 2.6.1 | only if Cargo joins the features of build and product | none found | in full | none |
| `syn` 2.0.119 | library | yes, see the table above | in full | none |
| `syn` 3.0.10 (`age`) | library | yes, see the table above | in full | none |
| `thiserror` 1.0.69 (`age`) | build script | none found | in full | none |
| `thiserror` 2.0.21 (`age`) | build script | none found | in full | none |
| `thiserror-impl` 1.0.69 (`age`) | macro crate | none found | in full | none |
| `thiserror-impl` 2.0.21 (`age`) | macro crate | none found | in full | none |
| `tinystr` 0.8.5 (`age`) | library | none found | in full | none |
| `toml` 0.5.11 (`age`) | library | none found | in full | none |
| `turboshake` 0.7.1 (`age`) | none found | none found | searched | none |
| `type-map` 0.5.1 (`age`) | library | none found | in full | none |
| `typenum` 1.20.1 | library | yes, see the table above | in full | none |
| `unic-langid` 0.9.6 (`age`) | library | none found | in full | none |
| `unic-langid-impl` 0.9.6 (`age`) | library | yes, see the table above | in full | none |
| `unicase` 2.10.0 (`age`) | library | yes, see the table above | in full | none |
| `unicode-ident` 1.0.27 | library | yes, see the table above | in full | none |
| `universal-hash` 0.6.1 | none found | none found | searched | none |
| `walkdir` 2.5.1 (`age`) | library | none found | in full | none |
| `wnaf` 0.14.1 | none found | none found | searched | none |
| `x-wing` 0.1.1 (`age`) | none found | none found | searched | none |
| `x25519-dalek` 3.0.0 | none found | none found | searched | none |
| `zeroize` 1.9.2 | only if Cargo joins the features of build and product | none found | in full | none |
| `zeroize_derive` 1.5.0 | macro crate | none found | in full | none |

## Security notices

Looked up on 2026-12-27 for the exact version of each of the 140 packages, in two sources: the query service of the OSV database (api.osv.dev), which includes the RustSec advisories, and the security advisories that the source repositories publish on GitHub (76 repositories). The three `rust-embed` packages have their repository elsewhere, so only OSV covers them. A notice published after that date is not covered. A fix without a notice is not found this way. What later versions fix is under "How the versions were chosen", among it entries that their change logs list under "Security" for `crypto-bigint`, `ml-kem` and `module-lattice`.

Two versions have an open notice. In this set both packages come in only through `age`.

- **`basic-toml` 0.1.10, [RUSTSEC-2026-0374](https://rustsec.org/advisories/RUSTSEC-2026-0374):** the package is no longer maintained. The notice names no fault. The package runs at build time, on one file that is part of the `age` package.
- **`smallvec` 1.16.6, [GHSA-qh3p-ghwg-hcr4](https://github.com/smallvec/smallvec/security/advisories/GHSA-qh3p-ghwg-hcr4):** a hostile length stops the program in the decoder for the `bincode` format. The notice names 1.16.7 as the fixed version. The notice does not reach this build because the decoder belongs to the feature `impl_bincode`, which is off: `smallvec` has no default feature, the resolution of the set turns none on, and no manifest of the set asks for `impl_bincode`. The feature also needs the packages `bincode` and `unty`, and neither is among the 140.

Two more advisories of the `smallvec` repository name a version range that covers 1.16.6 by number, but describe code of version 2 that 1.16.6 does not have. All files of the published 1.16.6 package were searched for `borsh` and `zeroize`, in any case of letters, with no match.

- GHSA-jqjp-p5r9-w9gv: a missing check in the Borsh decoder.
- GHSA-95wf-3g22-8397: `zeroize` leaves old bytes behind after the data moved to the heap. 1.16.6 also leaves old bytes in place when data moves to the heap, but offers no wipe; its two users in this set, `fluent-bundle` and `parking_lot_core`, store no secret in it.

## Limits

- AI agents did the readings, and another agent checked the main rows against the packages. This is no independent human review (ADR 0042). Nothing was built, and nothing from the packages was run.

## Lock file of the crate list (2026-12-27)

The lock file job of ADR 0054 (amendment of 2026-12-27) ran once on `lock/Cargo.toml`, a manifest in this folder that has since been removed (see the end of this section): [run 52169453120](https://github.com/quiet-node/kexat/actions/runs/52169453120), on `main` at `e1dba2ef5acc10b95022dafec4e61d850a73118d`, with Rust 1.100.1. No package was compiled. The manifest gained `cipher` 0.5.2 with `zeroize` after the run, and no run was made with that line. The manifest of that commit is the one that the cryptography record of pull request #421 reviewed; its SHA-256 is `b910fdb85fa05fdc6bc35769c9ecdcbb1e9a1316c2295860cbfb25173f8b8c6b`.

After `cargo generate-lockfile` the job set these versions, typed as its input, each to the version of the list:

```
autocfg@1.5.2=1.5.1 block-buffer@0.12.3=0.12.2 cipher@0.5.3=0.5.2 crypto-bigint@0.7.12=0.7.11
ctutils@0.4.9=0.4.8 curve25519-dalek@5.1.1=5.1.0 hybrid-array@0.4.16=0.4.15 memchr@2.8.4=2.8.3
ml-kem@0.3.8=0.3.4 keccak@0.2.4=0.2.2 cpufeatures@0.3.2=0.3.1 module-lattice@0.2.7=0.2.4
proc-macro-error3@3.2.0=3.1.1 proc-macro2@1.0.113=1.0.107 rand@0.10.5=0.10.4 rustc-hash@2.1.5=2.1.4
smallvec@1.16.7=1.16.6 syn@3.0.11=3.0.10 thiserror@2.0.24=2.0.21 serde@1.0.230=1.0.228
```

The four packages that their parent asks for at one exact version moved with it: `proc-macro-error-attr3`, `serde_core`, `serde_derive` and `thiserror-impl`.

**Result.** The printed lock file has the SHA-256 `6fecb7f4dd9ef51fd544b3569ddcf173a1bbf73cada188d57418893f3a167852` and 153 entries:

- the 140 packages of [packages.sha256](packages.sha256), each with the same version and checksum;
- the 12 packages that the amendment of ADR 0045 names as not compiled for this target, each with the version and checksum named there: `bitflags` 2.13.2, `curve25519-dalek-derive` 0.1.1, `fiat-crypto` 0.3.0, `pkcs8` 0.11.0, `r-efi` 7.2.0, `redox_syscall` 0.5.18, `spki` 0.8.1, `winapi-util` 0.1.11, `windows-link` 0.2.1, `windows-sys` 0.61.2, `zerofrom` 0.1.8 and `zerovec` 0.11.9;
- the package `crate-list` itself, which has no checksum.

No listed package is missing, none is added and none differs. All 152 checksums also equal the crates.io index of 2026-12-27, where none of these versions was yanked. The list that was compared is that of the amendment of ADR 0045 on exact versions, as pull request #405 merged it (`62031c62fbc577dc514e63283364db7875184dd6`); it is Proposed. The lock file is not committed. The log that holds it is kept for a limited time, so the SHA-256 above is what identifies it.

**What this match does not show.**

- Features. A lock file records none, so the match confirms neither the features that the amendment sets nor its column "Features in this build".
- Target. Cargo resolves for every platform, so the match does not confirm which packages are compiled for `aarch64-apple-darwin`.
- Versions. A typed version equals the list because it was typed. The manifest of that run fixed 15 of the 152 versions, and the typed values set 24: 20 typed and the four that moved with them. Cargo chose the other 113 itself, and they equal the list. The run shows that Cargo accepts these versions together and that the set of packages is complete for the features that the manifest names.
- Checksums. The job downloads no package (ADR 0054), so an equal checksum compares the index with the index, not with the content of a package.
- `rusqlite`. The manifest did not name it or the SQLCipher packages (ADR 0013), although its header comment called the packages that it named the ones Kexat asks for itself. In one workspace with `rusqlite`, more packages come in, `bitflags` is compiled and shared packages can gain features, so the first product lock file still needs the comparison of the amendment.

**The manifest is gone.** `lock/` was removed after the workspace of release 0.1 existed. ADR 0013 allows no second workspace beside the root and `fuzz/`, and from the first admitted package on, `Cargo.lock` in the root is the lock file to compare. Nothing is lost: the versions and features that the manifest named are in item 1 of the amendment of ADR 0045 on exact versions, the checksums are in [packages.sha256](packages.sha256) and in that amendment, and the last state of the file is in commit `884f684f` of this repository.
