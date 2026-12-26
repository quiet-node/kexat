# Audit record: build-time code of the cryptography crates

This record covers the code that runs on the build machine when the crates of ADR 0045 are built: build scripts, macros, the libraries inside them, and source files that a program wrote. AGENTS.md section 3 rule 5 and [ADR 0044](../../docs/adr/0044-rust-core-swift-app-local-socket.md) ask for an audit of the build scripts and the macros; the libraries run as part of them. The record says what the code runs, which files and environment variables it reads, and whether it can reach the network. It is no review of the cryptography.

The set is the 13 crates of [ADR 0045](../../docs/adr/0045-rust-cryptography-library-set.md) and everything they bring in for `aarch64-apple-darwin`: 140 packages, resolved from the crates.io index on 2026-12-26. [packages.sha256](packages.sha256) holds the SHA-256 of each published package. Every package that was read matches it. "Only through `age`" below means that the package leaves the set when `age` does: 85 of the 140 do.

## Result

- Nothing in the set reaches the network during a build, and no build script or macro declares or calls a foreign function in its own code.
- 13 packages have a build script. Ten of them start the Rust compiler, by the name in `RUSTC` or, for three of them without that variable, `rustc` from `PATH`, and through a wrapper when `RUSTC_WRAPPER` or `RUSTC_WORKSPACE_WRAPPER` names one. None starts another program on this target.
- Everything the build scripts write stays in `OUT_DIR`.
- 12 packages are macro crates. Only the macros behind the translated texts of `age` open files, and they open only files of the `age` package.
- Settings outside the packages can change what is built, one of them the source of random numbers. The section "Settings that steer the build" lists them.
- Nine packages bring source files that a program wrote and that are compiled here. Rule 5 of AGENTS.md section 3 does not allow them as it stands (section "Generated source files").

## Build scripts

"Compiler" is the program that `RUSTC` names. All 13 scripts run for this target. A number with a colon is a line of the file in the published package.

| Package | What it starts | Environment variables, besides those of the compiler start | What it reads and writes | Only through `age` |
|---|---|---|---|---|
| `curve25519-dalek` 5.1.0 | compiler, once, through `rustc_version` (twice with a compiler before 1.89) | `CARGO_CFG_TARGET_ARCH`, `CARGO_CFG_TARGET_FEATURE`, `CARGO_CFG_TARGET_POINTER_WIDTH`, `CARGO_CFG_CURVE25519_DALEK_BITS`, `CARGO_CFG_CURVE25519_DALEK_BACKEND` | nothing | |
| `getrandom` 0.4.4 | nothing | `CARGO_CFG_SANITIZE` | nothing | |
| `libc` 0.2.192 | compiler, once or twice (:395, :397, :405); `freebsd-version` (:558) and `emcc` (:585) for other targets only | `LIBC_CI`, `LIBC_BUILD_VERBOSE`, `WIND_RELEASE_ID`, `CARGO_FEATURE_RUSTC_DEP_OF_STD`, five `CARGO_CFG_TARGET_*`, seven `CARGO_CFG_LIBC_UNSTABLE_*`, four `RUST_LIBC_UNSTABLE_*` | nothing | |
| `mime_guess` 2.0.5 | nothing | `OUT_DIR` | writes `mime_types_generated.rs` (:26) | yes |
| `num-traits` 0.2.19 | compiler, through `autocfg`: one version call (up to four when a wrapper fails) and two or three test compilations | `OUT_DIR`, `TARGET`, `CARGO_ENCODED_RUSTFLAGS`, and `HOST`, `CARGO_TARGET_DIR`, `RUSTFLAGS` when the one before is missing | the compiler writes small files, which are removed | |
| `parking_lot_core` 0.9.12 | nothing | `CARGO_CFG_SANITIZE` | nothing | yes |
| `proc-macro2` 1.0.107 | compiler: version call (:250) and up to four test compilations (:190) | `RUSTC_BOOTSTRAP`, `RUSTC_STAGE`, `OUT_DIR`, `TARGET`, `CARGO_ENCODED_RUSTFLAGS` | the compiler reads `src/probe/`; a folder `probe` is made and removed (:176, :229) | |
| `quote` 1.0.47 | compiler, version call (:25) | none | nothing | |
| `rustversion` 1.0.23 | compiler, version call, at most three times (`build/build.rs` :30, :33) | `OUT_DIR`, `HOST` | writes `version.expr` (:103), which the macro crate then compiles | yes |
| `serde` 1.0.228 | compiler, version call (:62) | `OUT_DIR`, `CARGO_PKG_VERSION_PATCH` | writes `private.rs` (:27) | yes |
| `serde_core` 1.0.228 | compiler, version call (:106) | `OUT_DIR`, `CARGO_PKG_VERSION_PATCH`, `TARGET` | writes `private.rs` (:24) | yes |
| `thiserror` 1.0.69 | compiler, one or two test compilations (:90) | as `proc-macro2` | the compiler reads `build/probe.rs`; a folder `probe` is made and removed (:76, :128) | yes |
| `thiserror` 2.0.21 | compiler, one or two test compilations (:122) and a version call (:181) | as `proc-macro2`, and `CARGO_PKG_VERSION_PATCH` | as version 1.0.69 (:108, :160), and writes `private.rs` (:28) | yes |

`mime_guess` has no `build` key in its manifest; Cargo finds its `build.rs` by name. The other 127 packages have no build script.

How a script finds the compiler:

| Variables it follows | Scripts |
|---|---|
| `RUSTC` | `quote`, `serde`, `serde_core`, and the version calls of `proc-macro2` and `thiserror` 2.0.21 |
| `RUSTC`, `RUSTC_WRAPPER` | `curve25519-dalek`, `libc`, `rustversion` |
| `RUSTC`, `RUSTC_WRAPPER`, `RUSTC_WORKSPACE_WRAPPER` | `num-traits`, and the test compilations of `proc-macro2` and both `thiserror` |

Without `RUSTC`, the scripts of `curve25519-dalek`, `num-traits` and `rustversion` start `rustc` from `PATH`. No script checks which program it starts.

### Libraries inside the build scripts

| Package | Used by | What it does |
|---|---|---|
| `autocfg` 1.5.1 | `num-traits` | starts the compiler as shown above; no `unsafe` code |
| `rustc_version` 0.4.1 | `curve25519-dalek` | starts the compiler with `-vV`; no `unsafe` code |
| `semver` 1.0.28 | `rustc_version` | reads text it is given; uses `unsafe` for its own string storage |
| `unicase` 2.10.0 (only through `age`) | `mime_guess`, build script and library | compares text without regard to case; one table in it is generated |

## Macros

| Package | What runs it | Environment variables | Files | Writes `unsafe` code | Only through `age` |
|---|---|---|---|---|---|
| `displaydoc` 0.2.7 | error text of `tinystr` | none | none | no | yes |
| `futures-macro` 0.3.34 | nothing in the set calls it | none | none | yes, in code that nothing here asks for | yes |
| `i18n-embed-fl` 0.10.1 | every message text of `age` | `CARGO_MANIFEST_DIR`, `CARGO_PKG_NAME` | reads `Cargo.toml`, `i18n.toml` and `i18n/en-US/age.ftl` of `age` | no | yes |
| `i18n-embed-impl` 0.8.4 | once in `age` | the same | reads `Cargo.toml` and `i18n.toml` of `age` | no | yes |
| `pin-project-internal` 1.2.0 | `StreamWriter` and `StreamReader` of `age`, which encrypt and decrypt a file | none | none | **yes** | yes |
| `proc-macro-error-attr3` 3.1.1, with the library `proc-macro-error3` 3.1.1 | `i18n-embed-fl` | none | none | no | yes |
| `rust-embed-impl` 8.14.0 | once in `age` | `CARGO_MANIFEST_DIR`; `SOURCE_DATE_EPOCH` through `rust-embed-utils` | reads every file in the folder `i18n/` of `age` and follows links | no | yes |
| `rustversion` 1.0.23 | `arc-swap` | `OUT_DIR`; `CARGO_PKG_NAME` and the clock for an error text | none when it runs; `version.expr` of its own build script is compiled into it (`src/lib.rs` :216) | no | yes |
| `serde_derive` 1.0.228 | data types of the translation crates | `CARGO_PKG_VERSION_PATCH` | none | no | yes |
| `thiserror-impl` 1.0.69 | error types of `i18n-embed` and `i18n-config` | none | none | no | yes |
| `thiserror-impl` 2.0.21 | error types of `fluent-syntax` | `CARGO_PKG_VERSION_PATCH` | none | no | yes |
| `zeroize_derive` 1.5.0 | one counter in `hpke` (`src/aead.rs` :98) | none | none | no | |

What a reviewer of Kexat's own code must know:

- **`derive(Zeroize)` alone wipes nothing on drop.** It writes no `Drop`, except with the deprecated `#[zeroize(drop)]`; `ZeroizeOnDrop` does. A field or enum variant with `#[zeroize(skip)]` stays in memory without a warning, and an enum is wiped only in its current variant.
- **`pin-project-internal` writes `unsafe` code into `age`** in a way that the `forbid(unsafe_code)` of `age` does not report. That line of `age` therefore does not cover this code.
- **`proc-macro-error3` is a young copy** of an older crate: its first release is of 2026-06-08 and its maintainer is new. It was not compared with the original.
- **A program with `debug_assertions` on reads the texts of `age` at run time**, from the folder where the package was unpacked on the build machine, and stops when the folder is missing.
- **`age` puts file times into the program** for its seven text files, unless `SOURCE_DATE_EPOCH` is set. Whether they survive in the finished program is UNVERIFIED.
- **Every file in the folder `i18n/` ends up in the program.** The published package holds seven text files there (44,587 bytes), no links and no control characters. The unpacked folder that a build uses must be the verified one, because a file added to it would be built in without a message.

The libraries that these macros use to read files are `find-crate` 0.6.3, `i18n-config` 0.4.8, `i18n-embed` 0.16.0, `rust-embed-utils` 8.14.0, `walkdir` 2.5.1 and `same-file` 1.0.6. They read only below the folder that `CARGO_MANIFEST_DIR` names, except where a link leads out of it. `basic-toml` 0.1.10 and `toml` 0.5.11 read text that they are given.

## Generated source files

"Generated" means that a program wrote the file. The first table lists the files that are compiled for this target.

| Package | Files | What wrote them | Runs during a build | Repository, commit of the release |
|---|---|---|---|---|
| `syn` 2.0.119 | `src/gen/clone.rs`, `debug.rs`, `eq.rs`, `hash.rs`, `visit.rs` (14,632 lines) | `syn-internal-codegen` of its repository, named in each file | yes, in every macro that uses it | `dtolnay/syn`, `3295f9e9841785ac88a5e558c884854d5fb7d67f` |
| `syn` 3.0.10 (only through `age`) | `src/gen/clone.rs`, `visit_mut.rs` (6,218 lines) | the same | yes | `dtolnay/syn`, `97ec37dda8a893a460066da694fd1eb7cb30538a` |
| `typenum` 1.20.1 | `src/gen/consts.rs`, `generic_const_mappings.rs`, `op.rs` | a build script that is not in the package | yes | `paholg/typenum`, `0db9a0f731981f29266b63586c29fa07e4477b1a` |
| `unicode-ident` 1.0.27 | `src/tables.rs` | a program of its repository | yes | `dtolnay/unicode-ident`, `c1ac3afb721f3cea6527bc2255340a04d0de3ca0` |
| `unicase` 2.10.0 (only through `age`) | `src/unicode/map.rs` | `scripts/mapgen.py`, left out of the package | yes | `seanmonstar/unicase`, `1e739ff80fe2297c52efda9d05f0bea1038a7eb9` |
| `intl_pluralrules` 7.0.2 (only through `age`) | `src/rules.rs` (3,187 lines) | not named in the file; concluded from `src/lib.rs` :62, which points to a generator | yes | `zbraniecki/pluralrules`, `d0715d5b7cca72e228d6e6c4de154bd30dfdd06a` (no tag) |
| `p521` 0.14.1 (only through `age`) | `src/arithmetic/field/p521_64.rs` (1,221 lines) | fiat-crypto; line 1 holds the command | no | `RustCrypto/elliptic-curves`, `42d76c29f2663c334b344ed75310259d09223a96` |
| `curve25519-dalek` 5.1.0 | `src/backend/serial/u64/constants.rs` (8,061 lines) | not named in the file; concluded from `CHANGELOG.md` :216, which names an earlier generator | no | `dalek-cryptography/curve25519-dalek`, `d0d2dd7863decd4db8e05d7c575c16cdca94b83b` (no tag) |
| `unic-langid-impl` 0.9.6 (only through `age`) | `src/layout_table.rs` (12 lines) | `src/bin/generate_layout.rs` of the package, from CLDR data that is not in the package | yes | `zbraniecki/unic-locale`, `4f37b35b55ab2354319abe11db6e84fe83abe895` (no tag) |

How each file was checked:

- **Every file in the table equals, by SHA-256, the file in the package's own repository** at the commit in the table, which the package names in `.cargo_vcs_info.json`. That shows only that the published package equals the repository. It says nothing about the program that wrote the file. The comparison was made on 2026-12-26.
- **Made again from the named source, with an equal result:** the values in `curve25519-dalek` (every constant and table) and in `typenum` `consts.rs` and `generic_const_mappings.rs` (3,438 names, 1,148 mappings).
- **Made again in part:** `unicode-ident` and `unicase` hold data of Unicode 18.0.0. They were compared with the data of Unicode 16.0, without a difference for the characters of that version; `unicase` has 49 more entries, all for newer characters. An unchecked read in `unicode-ident` (`src/lib.rs` :278, :291) relies on its table: the largest offset is 8,063 and the table has 8,064 entries.
- **Made again, with a difference:** `intl_pluralrules` does not equal the plural rules of CLDR 37, from which it says it was made. For 11 languages the cardinal rules and for 8 languages the ordinal rules give another answer for some numbers, among them Arabic, Romanian, Lithuanian and Ukrainian. The cause is in the generator: for the operand `n` it uses the whole-number part, and for a range it leaves out the division. In Arabic, for example, 103 gets the form "other" and not "few". A model of this fault explains every difference in 17,989 numbers per language. It has no effect on Kexat: the texts of `age` hold no text that depends on a number.
- **Compared with the repository only:** both `syn`, `typenum` `op.rs` and `p521`. They were searched for `unsafe`, `include`, `env!` and program starts, without a hit, and were not read in full.
- **Read in full:** `src/layout_table.rs` of `unic-langid-impl`. It holds four lists of numbers; each number is the code of a script or a language written as text. They were not compared with the CLDR data, because the package does not name its version.

Rule 5 of AGENTS.md section 3 bans generated code from outside this repository. No record allows these files, so the packages are not admitted until the rule or a decision covers them.

Not compiled for this target, but in the packages: more files in `src/gen/` of both `syn`, `src/db/generated.rs` of `const-oid`, `p521_32.rs` of `p521`, the tables for 32 bit, x86-64 and Lizard in `curve25519-dalek`, `src/likelysubtags/tables.rs` of `unic-langid-impl`, and parts of `libc` for other systems. A changed feature or setting can bring them in.

Tables without a sign of a generator were recomputed where mathematics allows it, without a difference: the sizes in `hybrid-array`, the tables in `bech32`, the round constants in `keccak` and the constants in `sha2` except the start values of SHA-512/224 and SHA-512/256. No package holds a compiled file.

## Settings that steer the build

| Setting | What it changes |
|---|---|
| `--cfg getrandom_backend="custom"`, `"extern_impl"` | Random bytes come from a function that some other linked code provides. It is asked instead of the operating system, and nothing checks its quality |
| `--cfg getrandom_backend="rndr"`, `"unsupported"` | Random bytes come from the processor and not from macOS; or every request fails |
| `--cfg curve25519_dalek_bits="32"` | Another implementation of the curve arithmetic. A misspelt value means the default, without a warning |
| `--cfg curve25519_dalek_backend="fiat"` | Arithmetic from the package `fiat-crypto`, which is not in the set. `"simd"` and `"avx512"` stop the build on this target; a misspelt value means the default, without a warning |
| `--cfg p384_backend="fiat"` | Arithmetic from the package `fiat-crypto` |
| `--cfg chacha20_backend`, `keccak_backend`, `sha1_backend`, `sha2_backend`, `sha2_256_backend`, `sha2_512_backend`, `sha2_backend_soft` | Another implementation of the cipher or hash. A value for other hardware stops the build or needs an unstable compiler |
| `--cfg cpubits="32"`, `"16"` | Another word size in `crypto-bigint`, which `p256`, `p384` and `p521` use; `"16"` stops the build |
| `--cfg procmacro2_semver_exempt`, `--cfg fuzzing` | Extra code in `proc-macro2`; `fuzzing` also adds a public function to `age` |
| `RUSTC`, `RUSTC_WRAPPER`, `RUSTC_WORKSPACE_WRAPPER` | Which program ten build scripts start |
| `RUSTC_BOOTSTRAP` | Turns on unstable parts of `proc-macro2` and of both `thiserror` |
| `RUSTC_STAGE` | `proc-macro2` and both `thiserror` skip their test compilations and assume an answer |
| `RUSTFLAGS`, `CARGO_ENCODED_RUSTFLAGS`, `CARGO_CFG_*` | Carry the `--cfg` words above, and reach the compiler that the scripts start. The flags also carry processor features (`-C target-feature`, `-C target-cpu`), which select code in `chacha20`, `keccak` and `sha2` and can switch off the run-time check of `cpufeatures` |
| `LIBC_CI` | Makes warnings of `libc` errors; nothing else on macOS |
| `SOURCE_DATE_EPOCH` | Replaces the file times of the texts of `age` |
| `debug_assertions` in the profile | Where `age` takes its texts from (see "Macros") |

On this target, with none of them set, `getrandom` calls `CCRandomGenerateBytes` of macOS, and `curve25519-dalek` uses its 64-bit serial code.

UNVERIFIED: whether a variable such as `CARGO_CFG_CURVE25519_DALEK_BACKEND` in the plain environment, without `--cfg`, reaches the build script through Cargo; the script would follow it.

## Packages without build-time code of their own

116 packages have no build script and no macro. Their manifests hold no `links` entry and no build dependency. 47 of them still run during a build, because a build script or a macro uses them as a library; the other 69 are only compiled.

| Use | In the set without `age` | Only through `age` |
|---|---|---|
| Runs in a build only | `autocfg`, `rustc_version`, `semver`, `syn` 2.0.119, `unicode-ident` | `basic-toml`, `find-crate`, `i18n-config`, `mime`, `proc-macro-error3`, `strsim`, `syn` 3.0.10, `toml`, `unicase` |
| Runs in a build and is part of the product | `cfg-if`, `const-oid`, `cpufeatures`, `crypto-common`, `digest`, `hybrid-array`, `sha2`, `typenum` | `arc-swap`, `block-buffer`, `fluent`, `fluent-bundle`, `fluent-langneg`, `fluent-syntax`, `i18n-embed`, `intl-memoizer`, `intl_pluralrules`, `lock_api`, `log`, `memchr`, `parking_lot`, `rust-embed`, `rust-embed-utils`, `rustc-hash`, `same-file`, `scopeguard`, `self_cell`, `smallvec`, `tinystr`, `type-map`, `unic-langid`, `unic-langid-impl`, `walkdir` |
| Part of the product only | `aead`, `base16ct`, `chacha20`, `chacha20poly1305`, `cipher`, `cmov`, `cpubits`, `crypto-bigint`, `ctutils`, `der`, `ecdsa`, `ed25519`, `ed25519-dalek`, `elliptic-curve`, `ff`, `group`, `hkdf`, `hmac`, `hpke`, `inout`, `p256`, `poly1305`, `primefield`, `primeorder`, `rand_core`, `rfc6979`, `sec1`, `sha1`, `signature`, `subtle`, `universal-hash`, `wnaf`, `x25519-dalek`, `zeroize` | `age`, `age-core`, `base64`, `base64ct`, `bech32`, `cookie-factory`, `futures`, `futures-channel`, `futures-core`, `futures-executor`, `futures-io`, `futures-sink`, `futures-task`, `futures-util`, `io_tee`, `keccak`, `kem`, `ml-kem`, `module-lattice`, `nom`, `p384`, `p521`, `pbkdf2`, `pin-project`, `pin-project-lite`, `rand`, `salsa20`, `scrypt`, `secrecy`, `sha3`, `shake`, `slab`, `sponge-cursor`, `turboshake`, `x-wing` |

The packages of the second row run during a build only because `age` is in the set.

What a search of `src/` in these packages found, for the parts that are compiled on this target:

- **During a build,** the 47 libraries open no file, read no variable, start no program and use no network, with two exceptions: `autocfg` and `rustc_version` start the compiler for the build scripts, and the file libraries that the section "Macros" names read the files and variables given there.
- **`cpufeatures`** asks macOS for the features of the processor through `sysctlbyname` and stops the program when macOS does not know a name (`src/aarch64.rs`). Whether every name exists on every supported version of macOS is UNVERIFIED.
- **Foreign functions:** `getrandom` calls `CCRandomGenerateBytes`, `cpufeatures` calls `sysctlbyname`, and `parking_lot_core` calls the thread functions of the system. `cmov`, `zeroize` and `sha2` hold assembly or processor instructions for this target.
- **50 packages of the whole set** take their own `README.md` into the documentation text while they are compiled. The macros of `age` include its text files (section "Macros"). Apart from `src/mime_types.rs`, which the library of `mime_guess` includes, no other `include` of a source file was found in compiled code.
- **`age` 0.13.0** opens a file by a name that its caller gives (`src/identity.rs` :72). Its code that starts another program or reads variables (`src/plugin.rs`, `src/cli_common.rs`) belongs to the features `plugin` and `cli-common`, which stay off.

## Open security notices

Looked up on 2026-12-26 for the exact version of all 140 packages in two places: the OSV database (api.osv.dev, which carries the RustSec advisories), and the advisories that the 76 source repositories on GitHub publish themselves. The three `rust-embed` packages have their repository elsewhere, so only OSV covers them.

- **Open: two.**
  - RUSTSEC-2026-0374, `basic-toml` 0.1.10, unmaintained, published 2026-09-26, without a fixed version. It comes in only through `age` and `i18n-config`, runs only during a build and reads only the file `i18n.toml` of the `age` package.
  - GHSA-qh3p-ghwg-hcr4, `smallvec` up to 1.16.6, published 2026-12-19 by its repository only, closed by 1.16.7 of the same day: a hostile length in the `bincode` format stops the program. The code belongs to the feature `bincode`, which is off, so it is not compiled.
- **Closed by the versions chosen here:** RUSTSEC-2026-0387 (`crypto-bigint` before 0.7.6), RUSTSEC-2026-0385 (`ctutils` before 0.4.4), RUSTSEC-2026-0620 (`curve25519-dalek` before 5.1.0), RUSTSEC-2026-0662 (`p521` before 0.14.1), GHSA-qwgh-2vcv-g2f7 (`block-buffer` before 0.12.1) and GHSA-5pq6-3fh2-3h7f (`block-buffer` before 0.12.2, published by its repository only).

## Two versions of one package

- `syn` 2.0.119 and 3.0.10. Macro crates ask for different major versions: `zeroize_derive`, `rust-embed-impl`, `i18n-embed-fl`, `i18n-embed-impl`, `serde_derive` and `thiserror-impl` 1.0.69 for version 2; `pin-project-internal`, `displaydoc`, `proc-macro-error3`, `futures-macro` and `thiserror-impl` 2.0.21 for version 3.
- `thiserror` and `thiserror-impl` 1.0.69 and 2.0.21. `i18n-embed` and `i18n-config` ask for version 1, `fluent-syntax` for version 2.

Without `age` no package is in the set twice. No package that does cryptography is in it twice.

## Packages in the lock file that are not compiled

Cargo also writes packages for other systems and for features that are off into the lock file. This record covers neither their code nor their security notices.

- Fetched, never compiled on this target: `pkcs8` 0.11.0, `spki` 0.8.1, `zerovec` 0.11.9, `zerofrom` 0.1.8.
- In the lock file, never fetched for this target: `bitflags` 2.13.2, `curve25519-dalek-derive` 0.1.1, `fiat-crypto` 0.3.0, `r-efi` 7.2.0, `redox_syscall` 0.5.18, `winapi-util` 0.1.11, `windows-link` 0.2.1, `windows-sys` 0.61.2.

`bitflags` is compiled as soon as `rusqlite` is in the same workspace; its admission belongs to the storage packages.

## Who read it

Separate AI agents each read one group of packages, and another agent checked the main rows against the packages. This is no independent human review (ADR 0042).

Read in full: the 13 build scripts and their probe files, the source of the macro crates except parts of `serde_derive`, and the libraries `autocfg`, `rustc_version`, `rust-embed-utils`, `find-crate`, `i18n-config`, `same-file` and `walkdir`. All other packages were searched for access to files, variables, programs and the network, for `unsafe`, foreign functions, `include` and signs of generated text, and the places found were read.

## What this record does not cover

- **The cryptography** of these crates, and whether their `unsafe` code is sound.
- **A build.** Nothing was built or run. The list of packages comes from the index and the manifests, and the first lock file that Cargo writes decides; a package that is not in this list is audited before it is admitted.
- **Parts of `serde_derive`** (`internals/attr.rs`, `check.rs`, `name.rs`, `symbol.rs`, `receiver.rs`, `ast.rs`, `case.rs`), which were read in part or only searched.
- **A generated file without any sign of it.** The search looked for the usual words, long number tables, large and repetitive files and files that are not text.
- **Other targets, and features that are off.**
- **The compiler, Cargo and the system libraries.**
