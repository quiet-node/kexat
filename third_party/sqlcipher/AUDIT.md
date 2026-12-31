# Audit record: build-time code of the SQLCipher packages

This record covers three things: the reading of the two Rust files of `sqlcipher-src` that ADR 0013 asks for in item 2 of the amendment of 2026-12-24 "the SQLCipher version and its source crate", the audit of the build script of `libsqlite3-sys` that ADR 0044 asks for, and a shorter record of four crates that `rusqlite` brings in ("Crates that `rusqlite` brings in"). It has the form that the amendment of 2026-12-25 to ADR 0044 ("Before the first build"; Proposed) sets for the build-time code of two experiments: what the code runs, which files and environment variables it reads, and whether it can reach the network.

| Package | Version | SHA-256 of the published package | Files in this record |
|---|---|---|---|
| `sqlcipher-src` | `=421.0.0` | `dbcf02307df45f68565e0dcba007c21db0973d911f1fd5956b24a2cea3f3f899` | `src/lib.rs`, `src/libtomcrypt_sources.rs` |
| `libsqlite3-sys` | `=0.41.0` | `7afda52a0fe64b054cb7027592478e1121f85e3a81cb767e9920eeb4578572aa` | `build.rs`, and `sqlcipher/bindgen_bundled_version.rs`, which `build.rs` copies into the build |

Both packages match their checksums in the crates.io index. The other files of `sqlcipher-src` are in [FILES.md](FILES.md). The last section records `rusqlite` and three small crates that it brings in; the lines of `rusqlite` with `unsafe` have their own record, [rusqlite-0.44.0.md](rusqlite-0.44.0.md).

## Result

- With the feature `bundled-sqlcipher` and the default features, on an Apple host for an Apple target, with none of the triggers under "Ways away from the compared file", and with no variable set through which `cc`, the compiler, `xcrun` or `LIBSQLITE3_FLAGS` changes the programs, the headers or the flags, the build compiles one C file of the packages: the compared `sqlcipher.c`, with CommonCrypto as the provider. Outside the packages it uses the C compiler, the archiver, `xcrun` and the macOS SDK only.
- Kexat's own build must set `LIBSQLITE3_FLAGS` to one exact value, whose words ADR 0013 records. By reading, no such word changes which C file is compiled or which provider it uses; the words turn parts of SQLite off, keep temporary data in memory, order the setup of SQLCipher and, as soon as ADR 0013 also names the word for it, leave out the code that turns its log on (`sqlcipher.c:111383`). Ticket [#221](https://github.com/quiet-node/kexat/issues/221) carries the check of the compiler command.
- None of the files downloads anything, on any path. Their only web addresses stand in comments.
- `build.rs` starts no program itself. It calls the crate `cc`, which starts the C compiler, the archiver and `xcrun`. On other paths it calls `pkg-config`, `vcpkg` or `bindgen`.
- Several settings lead the build to another library, another provider or a changed source. `build.rs` prints a warning for one of them only: the feature `sqlcipher` together with `bundled`, or with `bundled-windows` on Windows, and without `bundled-sqlcipher` (:120-127). Cargo does not show that warning by default, because the package comes from crates.io. Item 3 of the same amendment forbids them, and ticket #221 carries the check that refuses them.
- Two of the files, and one file of `cc`, are generated source text. ADR 0044, amendment of 2026-12-30, allows such a file when the review record names it ("What this record does not cover").

## The files

| | `src/lib.rs` | `src/libtomcrypt_sources.rs` | `build.rs`, on the path above |
|---|---|---|---|
| SHA-256 | `a35362a1d3108819f177b31ba000ae53933217b9d129cdab99cca9d43d6ee8d3` | `34c2b8895ccb026069a0f7b2fd5375d79f828ae07cfd3c09426d3c58714e365a` | `7670a4019ca750bcfd54518a6d6d1d613ac0b5fd822146080dea35c293ae3db0` |
| Lines | 34 | 410 | 926 |
| What it is | Seven constants and one function, `source_dir()` | A list of 407 file names, which `src/lib.rs` takes in as a constant | The build script |
| Reads | `README.md` and the file list, both when it is compiled | Nothing | `sqlcipher/bindgen_bundled_version.rs` (:192, :69-76), and `sqlcipher.c` through `cc` (:199) |
| Writes | Nothing | Nothing | `bindgen.rs` in `OUT_DIR` (:75, :80); through `cc` the object file, the library and small test files of `cc` itself, also in `OUT_DIR` (:391) |
| Starts | Nothing | Nothing | Only through `cc` (:391) |
| Downloads | Nothing | Nothing | Nothing |
| Tells Cargo | Nothing | Nothing | To link the built library (through `cc`) and the system frameworks Security and CoreFoundation (:305-306), the folders `include` (:195) and `lib_dir` (:393), and when to run the script again |
| Environment | `CARGO_MANIFEST_DIR` when it is compiled (:33) | None | See the next table |
| `unsafe` | None. The manifest forbids it, which Cargo does not enforce for a dependency | None | One call, `env::set_var` (:530), not on this path |

`build.rs` uses two names of `sqlcipher-src`: `source_dir()` (:172, and :93 on a WebAssembly path) and `SOURCE_FILE` (:173). It never uses the list of LibTomCrypt files. The folder in `source_dir()` is fixed when `sqlcipher-src` is compiled, so no variable changes it later. Another copy of the package, by a `[patch]` or a source replacement of Cargo, brings its own folder.

The list of 407 names equals the `.c` files under `sqlcipher/libtomcrypt/` without the five tables that other files include (`aes_tab.c`, `safer_tab.c`, `twofish_tab.c`, `whirltab.c`, `sober128tab.c`). It holds no duplicate, no missing file and no path that leaves the folder.

## Settings that steer the build

The flags that `build.rs` sets for SQLCipher on macOS are in lines 200 to 217, 221 to 225 and 334, and in line 304 (CommonCrypto) when no other provider is chosen. It also sets `-w`, through `warnings(false)` (:218), which hides the warnings of the C compiler.

| Setting | Line | Effect |
|---|---|---|
| `OUT_DIR` | 79 | Folder for everything that is written |
| `TARGET`, `HOST` | 235, 236, 336, 397, 709, 710 | Both must contain `apple` for CommonCrypto; `TARGET` also gives the prefix of the OpenSSL variables. With `buildtime_bindgen`, a `TARGET` that differs from `HOST` leaves some items out of the generated bindings (:709-723) |
| `CARGO_CFG_WINDOWS`, `CARGO_CFG_TARGET_OS`, `CARGO_CFG_TARGET_ENV`, `CARGO_CFG_TARGET_FAMILY`, `CARGO_CFG_TARGET_FEATURE` | 43, 50, 58, 64, 65, 326 | Flags and paths for Windows, Android and WebAssembly |
| `LIBSQLITE3_SYS_USE_PKG_CONFIG` | 112 | Another library, see below |
| `OPENSSL_DIR`, `OPENSSL_LIB_DIR`, `OPENSSL_INCLUDE_DIR`, each also with the prefix `AARCH64_APPLE_DARWIN_` | 241, 242, 396-412 | OpenSSL, see below. A name with the prefix wins, even when it is empty |
| `LIBSQLITE3_FLAGS` | 229, 378-388 | Adds any word that starts with `-D`, `-U` or `SQLITE_` to the compiler command, after the flags above. A word that starts with `SQLITE_` gets `-D` in front (:382-383). Any other word stops the build. A value that is not valid UTF-8 is ignored without a message |
| `SQLITE_MAX_VARIABLE_NUMBER`, `SQLITE_MAX_EXPR_DEPTH`, `SQLITE_MAX_COLUMN` | 363, 368, 373 | One flag each, with the value unchecked |
| `SQLCIPHER_LIB_DIR`, `SQLCIPHER_INCLUDE_DIR`, `SQLCIPHER_STATIC` with a SQLCipher feature; `SQLITE3_LIB_DIR`, `SQLITE3_INCLUDE_DIR`, `SQLITE3_STATIC` without one (:415-419) | 527, 442, 503 | Only when a library of the machine is linked, and the `_INCLUDE_DIR` variable only when the `_LIB_DIR` variable is set too and the bindings are generated (`buildtime_bindgen`). When the `_LIB_DIR` variable is set, the script sets `PKG_CONFIG_PATH` for itself (:530) |
| `VCPKGRS_DYNAMIC` | 516 | Named to Cargo here and read by `vcpkg`, for the Microsoft compiler only |
| `LIBSQLITE3_SYS_BUNDLING`, `DEP_OPENSSL_INCLUDE` | 629, 293 | The first only with the feature `buildtime_bindgen`, the second only with `bundled-sqlcipher-vendored-openssl` |
| Feature `wasm32-wasi-vfs` | 346 | Adds a second C file, on a WebAssembly target only |
| Features `unlock_notify`, `column_metadata`, `preupdate_hook`, `session`, `with-asan` | 350, 353, 356, 359, 320 | One flag each. `preupdate_hook` and `session` also turn on `buildtime_bindgen`, which generates the bindings during the build |

On this path the script stops with an error when the bindings file cannot be copied (:75), when Cargo gives no `OUT_DIR`, `TARGET` or `HOST` (:79, :235-236, :397), when `LIBSQLITE3_FLAGS` holds another word (:385), and when the C compiler or the archiver fails (`cc`, :391). With `OPENSSL_DIR` it also looks for the folders of OpenSSL there (:263-273). It stops when the folder of the headers is missing (:279-283), or when `OPENSSL_LIB_DIR` names a folder that is missing (:275-277). When `OPENSSL_DIR` holds neither `lib64` nor `lib`, it goes on without a folder for the libraries.

The table names the variables that `build.rs` reads when it runs. One more, `CARGO_MANIFEST_DIR`, is fixed when the script is compiled (:95, :176). The table does not name every feature. The build helpers read variables of their own, and [their records](../build-helpers/README.md) name them for this build. The most important ones belong to `cc`: `CC`, `AR`, `SDKROOT` and `PATH` choose the programs and the headers, and `CPPFLAGS` and `CFLAGS` come after every other flag.

## Ways away from the compared file

Each of these changes what is built. The table states what the text of the scripts and of the C file selects; such a build can also fail, for example when a header or a library is missing. For `cc` and for `LIBSQLITE3_FLAGS` the table gives examples and is not complete. `build.rs` warns only when the feature `sqlcipher` meets `bundled`, or `bundled-windows` on Windows, without `bundled-sqlcipher` (:120-127), and not when `LIBSQLITE3_SYS_USE_PKG_CONFIG` or the feature `loadable_extension` applies first (:112-115). "Compared" means equal to the C file of the signed SQLCipher release, as [FILES.md](FILES.md) states.

| What happens | Trigger |
|---|---|
| A library of the machine is linked and no C file is compiled | `LIBSQLITE3_SYS_USE_PKG_CONFIG` set to anything but `0`, an empty value included (:112). Feature `loadable_extension` (:113). Feature `sqlcipher` without `bundled-sqlcipher` (:116-128). No feature that bundles a source (:145-147). When `pkg-config` finds nothing, the script still tells the linker to look for the library (:538, :565), except with `loadable_extension` |
| Nothing is compiled or linked | Feature `in_gecko` (:81) |
| Another package brings its own SQLite or SQLCipher | Feature `bundled-wasm`, for the target `wasm32-unknown-unknown` only (:87-109). The package is `sqlite-wasm-rs` |
| Plain SQLite of `libsqlite3-sys` is compiled | Feature `bundled`, or `bundled-windows` for a Windows target, without `bundled-sqlcipher` and `sqlcipher` (:116-131, :175-182) |
| The build script does not run at all | `[target.<triple>.sqlite3]` in the Cargo configuration, from a file or from `--config`, because the package declares `links = "sqlite3"` |
| Another copy of `sqlcipher-src` or `libsqlite3-sys` is used | `[patch]`, `[replace]`, a `paths` override, a source replacement, or a path or Git dependency |
| A variable such as `OPENSSL_DIR` or `LIBSQLITE3_FLAGS` is set without a trace in the shell | An `[env]` table in the Cargo configuration |
| The result of an earlier build is used | Files left in the build folder. Cargo runs the script again when the script was compiled again or when something that it names has changed, and for a file it compares only the time of the last change. The bindings file is not among the named files (:196-197) |
| The same C file with OpenSSL | `OPENSSL_DIR` set, or `OPENSSL_LIB_DIR` and `OPENSSL_INCLUDE_DIR` both set (:245-302). Feature `bundled-sqlcipher-vendored-openssl` (:292). A host or a target that is not Apple (:307-309). `-USQLCIPHER_CRYPTO_CC` in `LIBSQLITE3_FLAGS`: with no provider named, `sqlcipher.c` takes OpenSSL (:110896-110901 of that file) |
| The same C file with another provider | In `LIBSQLITE3_FLAGS`: a word that starts with `-DSQLCIPHER_CRYPTO_CUSTOM=` (:229-234), or `-USQLCIPHER_CRYPTO_CC` with `-DSQLCIPHER_CRYPTO_LIBTOMCRYPT` (:111322-111334 of `sqlcipher.c`) |
| The same C file without encryption | `-U` words for `SQLITE_HAS_CODEC`, `SQLITE_EXTRA_INIT` and `SQLITE_EXTRA_SHUTDOWN` together in `LIBSQLITE3_FLAGS`. The `#error` checks that SQLCipher adds to `sqlcipher.c` stand inside the part that `SQLITE_HAS_CODEC` turns on (:110662-115162), so they do not catch it |
| An empty library | `SQLITE_AMALGAMATION` in `LIBSQLITE3_FLAGS`: the whole of `sqlcipher.c` stands inside `#ifndef SQLITE_AMALGAMATION` (:54) |
| A file from outside the package is compiled in | In `LIBSQLITE3_FLAGS`, for example `SQLITE_CUSTOM_INCLUDE=<file>` (:339-343 of `sqlcipher.c`), `-D_HAVE_SQLITE_CONFIG_H` for `sqlite_cfg.h` (:14871-14874) or `-D_HAVE_MINGW_H` for `mingw.h` (:316-319) |
| Any of these changes to the flags, or a file named with `-include` | Words in `CPPFLAGS` or `CFLAGS`, which `cc` adds last and without a check. Each name also works with the target added (`CFLAGS_<target>`) or, in a native build, with `HOST_` and, in a cross build, with `TARGET_` in front |
| Another compiler, or an object file from a cache | `CC`, which can name a wrapper and carry arguments. `RUSTC_WRAPPER` when it names a compiler cache such as `sccache`, which `cc` then puts in front of the C compiler. Such a tool can fetch the object file from another machine. Cargo also sets `RUSTC_WRAPPER` from its own configuration (`build.rustc-wrapper`). When `CC` is not set, `-Clinker-plugin-lto` among the flags for `rustc` makes `clang` the compiler |
| Other headers, tools or compiler arguments, without a trace in the scripts | Variables that the compiler or `xcrun` reads by itself, for example `CCC_OVERRIDE_OPTIONS`, `CPATH` and `DEVELOPER_DIR`. A build with one of them set is not covered |
| Other compiler flags | Flags for `rustc` in `CARGO_ENCODED_RUSTFLAGS`, from which `cc` derives flags for the C compiler |

## The build helpers

A build helper is a crate that is compiled into a build script. Besides `sqlcipher-src`, which has no build script and no dependency, this build has five, all in the build script of `libsqlite3-sys` 0.41.0.

| Helper | Record | Comes in through | In this build |
|---|---|---|---|
| `cc` 1.14.0 | [cc-1.14.0.md](../build-helpers/cc-1.14.0.md) | Feature `bundled-sqlcipher`, which turns on `bundled`, which needs `cc` | Compiles `sqlcipher.c` (:198) |
| `find-msvc-tools` 0.1.18 | [find-msvc-tools-0.1.18.md](../build-helpers/find-msvc-tools-0.1.18.md) | `cc` | Compiled, not called on macOS and Linux |
| `shlex` 2.0.1 | [shlex-2.0.1.md](../build-helpers/shlex-2.0.1.md) | `cc` | Compiled, called only when `CC_SHELL_ESCAPED_FLAGS` is on |
| `pkg-config` 0.3.34 | [pkg-config-0.3.34.md](../build-helpers/pkg-config-0.3.34.md) | Default feature `min_sqlite_version_3_45_3` | Compiled, called only when a library of the machine is linked (:532, :549) |
| `vcpkg` 0.2.15 | [vcpkg-0.2.15.md](../build-helpers/vcpkg-0.2.15.md) | Default feature `min_sqlite_version_3_45_3` | Compiled, never called for a target without the Microsoft compiler (:571-573) |

`libsqlite3-sys` asks for `cc` without its feature `parallel`, so `jobserver` is not in this build. That holds only while no crate of the same Cargo command asks for the feature: Cargo builds a dependency that several packages use with all the features that any of them turns on ([Cargo Book, feature unification](https://doc.rust-lang.org/cargo/reference/features.html#feature-unification), read on 2026-12-26). `aws-lc-sys` uses `cc` with `jobserver` ([ADR 0044](../../docs/adr/0044-rust-core-swift-app-local-socket.md)). One command that builds the courier with it and the core together would therefore put `jobserver` and `libc` into this build script too.

**The default feature.** `min_sqlite_version_3_45_3` turns on `pkg-config` and `vcpkg` and nothing else, and no Rust file of the package names it. This build needs neither of the two crates. Kexat cannot switch the feature off by a setting: `rusqlite` 0.44.0 asks for `libsqlite3-sys` with its default features (`Cargo.toml` :269-270 of `rusqlite`), and Cargo turns the default features on when any crate asks for them ([Cargo Book, features](https://doc.rust-lang.org/cargo/reference/features.html), read on 2026-12-26). Only a changed copy of `rusqlite` would remove them. By reading, `build.rs` would then not compile. Its part for a library of the machine (:471) is always compiled and names `pkg_config` without a check of a feature (:532, :549). For `vcpkg` it has a check at the call (:571), but that check does not take the call out of the compiled code (:573). Both crates therefore stay, and both have a record.

**Versions.** The records hold for these versions only. When Cargo makes a new lock file, it takes the newest version that a requirement allows and that is 21 days old (ADR 0054, amendment of 2026-12-30, item 8), so the choice changes with the day. The lock file of the product must therefore set `cc` to 1.14.0 (ADR 0013, amendment of 2026-12-31), or the other version needs a record first.

## The generated bindings

`sqlcipher/bindgen_bundled_version.rs` of `libsqlite3-sys` (SHA-256 `f5cd246c4e26fd7dee1acb71ab6b28d0e990aace2d4c9c4820a089cef49e0cd6`, 3,724 lines) holds the Rust declarations of the SQLCipher functions. Its first line names the generator, `rust-bindgen` 0.73.2. It does not say from which header it was made, and `libsqlite3-sys` carries no SQLCipher header. A script that reads both files as text therefore compared it with the compared `sqlite3.h` of `sqlcipher-src`, with the options for encryption, sessions and the pre-update hook turned on:

| Part | Result |
|---|---|
| Constants | All 531 have the value and the kind that the header gives. The header has an include guard and two pointer values, `SQLITE_STATIC` and `SQLITE_TRANSIENT`, that the bindings do not have |
| Types and variables | All 10 type names and 3 variables agree |
| Structures | All 23 with fields have the same fields in the same order and of the same type, with one exception below. The 16 others are only declared in the header too. All 39 carry `#[repr(C)]` |
| Functions | All 336 are in the header, and 334 have the same signature. 34 functions of the header are left out, each by a rule that `build.rs` names |

Differences, all explained by reading:

- `sqlite3_auto_extension` and `sqlite3_cancel_auto_extension` have a more exact type for their callback than the header. The text stands in `build.rs` (:650-677).
- `sqlite3_vfs.xDlSym` returns a pointer to a function. The header gives that function no parameters, and the bindings give it the parameters of `xDlSym` itself. Only code that calls the returned pointer would notice. `rusqlite` 0.44.0 does not use the name.

The script found all nine errors that were planted in copies of the file to test it.

That the file was made from this header is a conclusion from the comparison, because nothing in the package says it. The file also equals, by SHA-256, `libsqlite3-sys/sqlcipher/bindgen_bundled_version.rs` in the repository `rusqlite/rusqlite` at commit `2bf39cdd95c32d5eb83dd98acda531ac9acbd1b4`, which the package names and which carries the tag `v0.44.0`. That shows only that these two files are equal, and nothing about the rest of the package.

The comparison does not show the size, the alignment or the layout of any structure on `aarch64-apple-darwin`, because nothing was compiled. It does not show that a declared function exists in the built library: the functions for sessions and the pre-update hook are declared, and their code is off. With the value of `LIBSQLITE3_FLAGS` that ADR 0013 records, the same is true of `sqlite3_load_extension`, `sqlite3_enable_load_extension` and the two functions for R-trees. This list is not complete: other declared functions need a setting that this build does not have, for example `sqlite3_unlock_notify` and the functions for snapshots. It says nothing about what the C code does.

## Who read it

Two separate AI agents read `src/lib.rs`, `src/libtomcrypt_sources.rs` and `build.rs` in full on 2026-12-26. The second reader did not see the first reading. The two agreed on what is compiled, read, written, started and downloaded. Of the two, only the second named the `-U` words, `SQLITE_AMALGAMATION` and the calls of `xcrun`, and each of them was then checked in the source text. An earlier reading of `build.rs` on ticket [#228](https://github.com/quiet-node/kexat/issues/228) (2026-12-24), checked by a second reader, had already named `xcrun` and `-USQLCIPHER_CRYPTO_CC`. The statements on Cargo come from the Cargo Book, read on the same day: the pages on [build scripts](https://doc.rust-lang.org/cargo/reference/build-scripts.html), on the [configuration](https://doc.rust-lang.org/cargo/reference/config.html) and on [overriding dependencies](https://doc.rust-lang.org/cargo/reference/overriding-dependencies.html). The statements on `cc` were read in version 1.15.0; for 1.14.0, [its record](../build-helpers/cc-1.14.0.md) names every difference between the two. This is no independent human review (ADR 0042).

The bindings were not part of these two readings. The script compared them. On the same day another agent counted all declarations with a script of its own, ran the comparison of the functions again and compared the structures, with the same results. The values of the constants were compared once.

## What this record does not cover

- **Known faults in LibTomCrypt** (checked at the GitHub advisories of the project on 2026-12-26). Four advisories of 2026-11-17 name version 1.18.2 or its development branch, and none names a corrected version: `GHSA-58xf-q7q2-h5fc`, `GHSA-25rf-4hhw-jr7f`, `GHSA-m98w-9559-gx2x` and `GHSA-p4h4-fr46-m22c`. `sqlcipher-src` holds four of the files that they name. `ccm_memory.c` has the fault of the first advisory. `pkcs_5_2.c` holds PBKDF2, which the second one names because the import of an encrypted private key passes it an unlimited count from the key file; the package does not have that import: its `rsa_import_pkcs8()`, which the advisory's example calls, refuses an encrypted key (`pk/rsa/rsa_import_pkcs8.c` :92-99, :112-113). The fault of `GHSA-p4h4-fr46-m22c` is in `pem_read.c`, and the first fault that `GHSA-m98w-9559-gx2x` describes is in `pem_ssh.c`; the package holds neither file. `base64_decode.c` and `crypt_argchk.c` are on the path of the second fault that `GHSA-m98w-9559-gx2x` describes: the reader of `authorized_keys` text in `pem_ssh.c` passes a missing key field to the strict Base64 decoder, whose argument check, which `crypt_argchk.c` holds, ends the process. The packaged files have that check, and `pem_ssh.c` is not in the package. The build that this record covers compiles no file of LibTomCrypt, and neither does a build for Linux through `libsqlite3-sys`, which takes OpenSSL. The Linux measurement of 2026-12-26 in ADR 0013 was built with LibTomCrypt. Its result does not depend on these faults: `sqlcipher.c` calls neither `ccm_memory()` nor a Base64 decoder, and it calls PBKDF2 with a count from its own settings and not from the database file.
- **Known faults in SQLite** (the National Vulnerability Database, read on 2026-12-31; looked up once more before the packages are admitted). Since 2026-12-24 it has 26 new entries whose version range covers SQLite 3.54.1, the version in this package. The second look also covers SQLCipher itself. Whether the part that an entry names is in the build was found by reading the flags of ADR 0013 and searching `sqlcipher.c` for the named function; nothing was run. A flag of ADR 0013 protects only a build that sets it.

  | Part named by the entry | CVE-2026- | In Kexat's build |
  |---|---|---|
  | Full-text search 3, 4 and 5, R-Tree, and their shadow tables | 162307, 162306, 161339, 161338, 159504, 159458, 159452, 162305, 162672 | Left out by the flags |
  | Session extension, RBU, sorter references, the key-value system layer | 159503, 159456, 159450, 159457, 159449 | Never turned on |
  | Extensions and tools: disk use, expert, zip file, recovery, `ieee754`, regular expressions, integrity check in steps, decimal | 159460, 159459, 159455, 159454, 159448, 159447, 159446, 159445 | Not in `sqlcipher.c` |
  | `json_each` and its three sister functions, when memory runs out at one step of a statement chosen by an attacker | 162312 | Compiled in. Reached by a statement that uses such a function, and also by a view or a trigger of a crafted database file as soon as Kexat queries that name or changes that table. See "A crafted database file" below |
  | A database attached to the connection | 159453 | Compiled in. Needs a statement that attaches a database; a file cannot bring one along. Three parts of 0.1 are designed with an attached database: the backup export, the migration, and the change of the vault key when a new recovery key is made (SA, IMPLEMENTATION_PLAN). This entry is judged again before any of them is built |
  | Chained generated columns; nested views | 159451, 159502 | Compiled in, since no flag that ADR 0013 names leaves them out. A crafted database file can end the process with either flaw; see "A crafted database file" below. `sqlcipher.c` has two switches for these parts, and neither is used. With `SQLITE_OMIT_VIEW` the program cannot be linked, because the parser in this file still calls the function that the switch removes. `SQLITE_OMIT_GENERATED_COLUMNS` was not tried. The documentation of SQLite guarantees no `SQLITE_OMIT_` switch for the single-file source that this package holds (https://www.sqlite.org/compile.html, section 9, read on 2026-12-31). That holds for `SQLITE_OMIT_LOAD_EXTENSION` too, which ADR 0013 does set: it stays, because it keeps foreign native code out, and ADR 0013 has the built library checked for its effect |

  Of the entries from 2026-12-15 to 2026-12-21 only the texts were read, in part. Most name a part of the table, a command line tool or an option that Kexat does not set. Two are about code that is compiled in: 156331 needs a query with 100 or more nested `RIGHT JOIN`, which a view of a crafted file can hold, and 156329 needs `VACUUM` on a crafted file.

  **A crafted database file.** Fixed statements in Kexat are not enough against the six entries above that are compiled in, because the schema of a file is SQL as well: SQLite parses it when it reads the file for the first time, and runs a view or a trigger of it when a statement uses that name or changes that table. SQLCipher checks each page before SQLite sees it, so for a vault database only somebody with its key can make such a file. A backup is the wider case: whoever holds the key of its checks can write one that a restore opens (ADR 0013, amendment of 2026-12-30 on one more module left out). The table says what such a file reaches. It comes from reading `sqlcipher.c`; nothing of it was run.

  | CVE-2026- | Result | When Kexat queries the file unchecked | When Kexat first compares the whole schema with the expected one and runs nothing else before |
  |---|---|---|---|
  | 162312 | Memory of the process can be read | Reached, if memory runs out at that step | Not reached |
  | 159502 | The process ends | Reached | Not reached |
  | 156331 | Memory is lost with each query | Reached | Not reached |
  | 159451 | The process ends | Reached | **Still reached.** While SQLite loads the schema it reads the tables `sqlite_stat1` and `sqlite_stat4` if the file has them, and computes their generated columns. No comparison can come earlier |
  | 159453 | The process ends | Not reached without `ATTACH` | Not reached |
  | 156329 | The process ends | Not reached without `VACUUM` | Not reached |

  So the crate that opens the database has these conditions, and its change is where they are checked. The crate, `kexat-store`, is not in the repository yet.
  - It compares the texts of all rows of the schema with the expected ones before any other query, also on the way to an error message, and refuses every difference.
  - A test fails when its source names `ATTACH`, `VACUUM` or a JSON function.
  - Something other than the comparison has to stop a long chain of generated columns, or 159451 stays open for whoever holds the key. No flag of ADR 0013 does that today.

  For the restore of a backup the comparison is points 3 to 5 of the amendment of ADR 0013 named above. They are still Proposed; points 1, 2 and 6 are accepted. No backup is opened before they are accepted.
- **Generated source text.** Three such Rust files reach this build: `src/libtomcrypt_sources.rs` (made by `tools/assemble.py` of the package's repository), `sqlcipher/bindgen_bundled_version.rs`, and `src/target/generated.rs` of `cc`, the same file in 1.14.0 and in 1.15.0, the version in the lock file of F5/SP-1. All are generated outside this repository. ADR 0044, amendment of 2026-12-30 (PRD PD-176), allows such a file when the review record of that exact version names it, what wrote it and what was checked. That admits no package: each one still needs its own admission. `sqlcipher.c` is generated text too: ADR 0013 decides its use and the comparison that it needs. Five more generated Rust files come with the packages and are not compiled on this path. `src/windows_sys_bindings.rs` of `find-msvc-tools` 0.1.18 is compiled only when the build script runs on Windows. `libsqlite3-sys` holds four other files of bindings, two in `bindgen-bindings/` and two in `sqlite3/`; `build.rs` copies one of them only when a setting above selects another library, and this record does not cover their content. How each of the other files was checked: `src/libtomcrypt_sources.rs` was read in full, the bindings were compared as "The generated bindings" states, `sqlcipher.c` was compared as [FILES.md](FILES.md) states, and the files of `cc` and `find-msvc-tools` equal the ones in their repository ([records of the build helpers](../build-helpers/README.md)).
- **Other build-time code.** `libsqlite3-sys` does not need `libc`, but spike F5/SP-1 and other parts of the core do, and `libc` has a build script of its own. Version 0.2.192 of it is in [the record of the cryptography crates](../crypto-crates/AUDIT.md). Version 0.2.191, which F5/SP-1 pins, has [a record of its build script](../build-helpers/libc-0.2.191.md). Other features add `bindgen`, `prettyplease`, `quote` or `syn` to the build script, or the ordinary dependencies `openssl-sys` or `sqlite-wasm-rs` (WebAssembly only). `bindgen`, `prettyplease`, `openssl-sys` and `sqlite-wasm-rs` were not read. `quote` 1.0.47 and `syn` 3.0.10 are in the record of the cryptography crates; `libsqlite3-sys` also turns on `extra-traits` of `syn`, which compiles `debug.rs`, `eq.rs` and `hash.rs`, generated files. For these three, the record of the cryptography crates states one check: on 2026-12-27 each was equal by SHA-256 to the file in the repository of `syn` at the commit that the package names. They were not made again and not read in full.
- **The rest of `libsqlite3-sys` and `rusqlite`.** Their run-time code was not read for this record. For `rusqlite`, [rusqlite-0.44.0.md](rusqlite-0.44.0.md) reads the code with `unsafe` that this build compiles, and names what it did not read. Parts of their code were read for others: `src/lib.rs` and `src/error.rs` of `libsqlite3-sys` on ticket [#228](https://github.com/quiet-node/kexat/issues/228), and parts of `rusqlite` for the amendment of ADR 0013 on a failed first start.
- **A real build.** Everything here was found by reading. What a build does stays UNVERIFIED until F5/SP-1 and ticket #221.

## Crates that `rusqlite` brings in

This section covers four crates that `rusqlite` 0.44.0 brings into the build of ADR 0013 and that no other record covers: `rusqlite` itself, `bitflags`, `fallible-iterator` and `fallible-streaming-iterator`. The amendment of ADR 0013 that pins them is proposed in pull request [#423](https://github.com/quiet-node/kexat/pull/423). The section was written for the dependency line of that amendment: `rusqlite` with `default-features = false` and the features `bundled-sqlcipher` and `serialize`. ADR 0013 leaves `serialize` out until the backup export is built (amendment of 2026-12-31 on the versions of `cc` and `sqlite-wasm-rs`); such a build has one module less and no other code. `libsqlite3-sys`, `sqlcipher-src` and the build helpers have the records named above, and `smallvec` 1.16.6 has its record in [the cryptography audit](../crypto-crates/AUDIT.md). Recording a crate here does not admit it. None of the four runs code at build time, so for them the section states nothing about files, environment variables or network access at build time.

| Crate | Build script | Procedural macros | Generated files | Lines with `unsafe` in `src/` | Open security notices |
|---|---|---|---|---|---|
| `rusqlite` 0.44.0 | None (`build = false`) | None of its own; `rusqlite-macros` is optional and off | None found | 544, read in [rusqlite-0.44.0.md](rusqlite-0.44.0.md) where this build compiles them | None that covers this version |
| `bitflags` 2.13.2 | None (`build = false`) | None; `bitflags!` is a declarative macro | None found. `src/example_generated.rs` is an example of what the macro expands to, compiled only with the feature `example_generated`, which is off | 3: two in a macro of the feature `bytemuck`, which is off, and one comment | None found |
| `fallible-iterator` 0.3.0 | None (no `build` key and no `build.rs`) | None | None found | None | None found |
| `fallible-streaming-iterator` 0.1.9 | None (no `build` key and no `build.rs`) | None | None found | None | None found |

**How much was read.** The lines with `unsafe` were counted by whole word over all `.rs` files under `src/`, so comments, test code and modules that this build does not compile are included. For each of the four packages: the published crate file was downloaded and its SHA-256 matched the crates.io index; a script parsed the manifest and listed the files; a text search went through every `.rs` file for `include!`, `include_str!`, `include_bytes!`, `#[path`, `#[proc_macro` and the usual headers of generated files. The one match for generated text in `rusqlite` is a documentation comment. For this section the source was not read line by line, so the section says nothing about what the code does when it runs; [rusqlite-0.44.0.md](rusqlite-0.44.0.md) is a separate reading. Nothing was built or run.

**Security notices, looked up on 2026-12-27.** OSV (api.osv.dev), by name and version: no entry for any of the four. OSV also has older entries for `rusqlite`, each fixed in 0.26.2 or earlier. The advisories published by the source repositories: none for `bitflags/bitflags`, `sfackler/rust-fallible-iterator` and `sfackler/fallible-streaming-iterator`; four for `rusqlite/rusqlite` (GHSA-x358-6xhm-872r, GHSA-jjh7-c792-c9qw, GHSA-68ch-232w-w277 and GHSA-w3j2-jqpw-cx84), whose affected ranges all end at 0.42.0 or earlier. GHSA-x358-6xhm-872r, published on 2026-12-26, names no patched version. For this notice the gate of one module and the type that `in_values` yields were read in the published 0.44.0 file; by that reading, the code that the notice is about is not compiled here: `in_values` belongs to the module `vtab`, which no feature of the ADR 0013 build turns on, and in 0.44.0 it yields a `RawValue` borrowed from the iterator, not a `ValueRef`. For the other crates of the amendment's list, OSV by name and version, on the same day: no entry for `libsqlite3-sys` 0.41.0, `sqlcipher-src` 421.0.0, `cc` 1.15.0, `find-msvc-tools` 0.1.18, `shlex` 2.0.1, `pkg-config` 0.3.34 and `vcpkg` 0.2.15. OSV has older entries for `libsqlite3-sys` (fixed in 0.39.0 or earlier), `sqlcipher-src` (fixed in 420.0.0) and `shlex` (fixed in 1.3.0). The advisories published by `LucaCappelletti94/sqlcipher-src`, `rust-lang/cc-rs`, `rust-lang/pkg-config-rs` and `mcgoo/vcpkg-rs`: none; by `comex/rust-shlex`: one, for versions before 1.2.1. `smallvec` 1.16.6 has an open notice, which [the cryptography audit](../crypto-crates/AUDIT.md) records. These lookups are by crate, and say nothing about notices for the C source that `libsqlite3-sys` and `sqlcipher-src` carry.
