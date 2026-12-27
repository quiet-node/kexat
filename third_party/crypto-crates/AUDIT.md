# Audit record: build-time code of the cryptography crates

This record covers the code that runs on the build machine when the crates of [ADR 0045](../../docs/adr/0045-rust-cryptography-library-set.md) are built: build scripts, macros and the libraries inside them. It says what this code runs, which files and environment variables it reads, and whether it can reach the network, as [ADR 0044](../../docs/adr/0044-rust-core-swift-app-local-socket.md) asks. It also names the source files that a program wrote (AGENTS.md section 3 rule 5). It is no review of the cryptography.

## Scope

The record covers one build: the target `aarch64-apple-darwin` and the 140 packages that [packages.sha256](packages.sha256) lists with the SHA-256 of each published package. They were resolved from the crates.io index on 2026-12-26 for the 13 crates of ADR 0045, with default features off and these features on: `alloc` and `zeroize` of `chacha20poly1305`; `fast` and `zeroize` of `ed25519-dalek`; `chacha`, `getrandom` and `x25519` of `hpke`; `ecdsa` of `p256`; `precomputed-tables` and `zeroize` of `x25519-dalek`; `alloc` of `zeroize`; `zeroize` of `hmac`, `sha1` and `sha2`; none of `age`, `getrandom`, `hkdf` and `subtle`.

In this build debug assertions are off, no variable of the last row of the table of variables is set, and no `--cfg` is given in the compiler flags, except `sha1_backend="soft"`, which no build script and no macro reads. The record does not cover another build. This is a limit of the record and not a fact about the build of Kexat, which does not exist yet.

85 of the 140 packages are in the set only because of `age`. In the tables "(`age`)" marks them.

## Result

- No code of the set that runs during a build uses the network. "Findings" names a case in which rustup could.
- 13 packages have a build script. Ten of them start the Rust compiler. No script starts another program for this target.
- The build scripts write only below `OUT_DIR`.
- 12 packages are macro crates. Three of them read files, and only files of the package `age`.
- No package is admitted on this record. Before its entry in the allowlist, all build-time code of a package is read line by line by one reader and confirmed by a second, as ADR 0044 asks for the packages of its two experiments. "How it was read" names what is still missing.
- Eleven packages hold compiled source files that a program wrote, `mime_guess` only in part. Rule 5 of AGENTS.md section 3 does not allow them as it stands, so these packages cannot be admitted before the rule or a decision covers them.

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

How each file was checked: (i) made again, or its values computed again, from the named source, with an equal result; (ii) equal by SHA-256 to the same file in the package's own repository at the commit of the release, which shows only that these two files are equal and nothing about the rest of the package; (iii) read in full, as "How it was read" says. The comparison was made on 2026-12-26, for `mime_guess` on 2026-12-27, and (ii) holds for every file of the table except as the row of `mime_guess` says. The repository and the commit are those that the package names.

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

## How it was read

| Reading | Packages |
|---|---|
| Read in full by two readers | The build scripts and probe files of the 13 packages of the table "Build scripts"; the 12 macro crates except `serde_derive`; `autocfg`, `find-crate`, `i18n-config`, `rust-embed-utils`, `rustc_version`, `same-file`, `walkdir` |
| Read in full by one reader | `serde_derive`; every other package of "Libraries inside them"; the library code of `libc`, `mime_guess`, `parking_lot_core`, `proc-macro2`, `quote`, `serde`, `serde_core` and `thiserror` 1.0.69 and 2.0.21; `cmov`, `ctutils`, `rand_core`, `subtle` and `zeroize`, which run during a build only if Cargo joins the features of build and product |
| Only searched | Every other package of the set, and the library code of `curve25519-dalek`, `getrandom` and `num-traits` |

"In full" means every source file that this build compiles, without its comments. In the long tables of `intl_pluralrules`, `mime_guess`, `syn` and `typenum` a script checked that each row has the form of the others, and the rest was read. The search looked for access to files, variables, programs and the network and for signs of generated text, and the places found were read. A generated file without any such sign can be missing from the table above. The packages of the second row still need the second reader.

## Findings

- **The compiler is not checked.** Ten build scripts start the program that `RUSTC` names. No script checks which program that is.
- **`proc-macro2`, `quote` and both versions of `thiserror` hold a `rust-toolchain.toml` that asks for the component `rust-src`.** Their build scripts start the compiler in the folder of the package. If `RUSTC` leads to rustup and `RUSTUP_TOOLCHAIN` is not set, rustup reads this file (ADR 0054); whether it then loads the component from the network is UNVERIFIED.
- **The random source can be replaced.** With `--cfg getrandom_backend="custom"` or `"extern_impl"`, random bytes come from a function of other linked code and not from macOS, and nothing checks their quality.
- **Every file in the folder `i18n/` of `age` ends up in the program.** The published package holds seven text files there. A file added to the unpacked folder would be built in without a message.
- **Without `SOURCE_DATE_EPOCH`, `age` puts the change and creation times of these seven files into its code.**
- **With debug assertions on, `age` reads these files at run time** from the folder of the build machine where its package was unpacked.
- **`pin-project-internal` writes `unsafe` code into `age`** in a way that the `forbid(unsafe_code)` of `age` does not report.
- **`proc-macro-error3` is a young copy of an older crate:** its first release is of 2026-06-08, and it was not compared with the original.
- **The plural rules in `intl_pluralrules` differ from CLDR 37,** from which it says they were made, for some numbers in 11 languages (cardinal) and 8 languages (ordinal). It has no effect on Kexat: the texts of `age` hold no text that depends on a number.
- **`cpufeatures` 0.3.1 stops the program when macOS does not know a name that it asks for** (`src/aarch64.rs` :170-171): SHA-512 and Keccak ask for `hw.optional.armv8_2_sha512` and `hw.optional.armv8_2_sha3`, and that every supported macOS version knows both is UNVERIFIED.
- **`curve25519-dalek` ignores a misspelt value of `curve25519_dalek_backend`** and chooses the backend itself, without a message (`build.rs` :80).

## Limits

- AI agents did the readings, and another agent checked the main rows against the packages. This is no independent human review (ADR 0042). Nothing was built or run.
