# Audit record: `cc` 1.14.0

`cc` compiles C code inside a build script. SHA-256 of the package: `e2c83b047f9bcb5587644e37662f4d130495e397921920a78a9f7508bb9f9fc9`. [README.md](README.md) states the method and the limits of this record. Line numbers without a file name are lines of `src/lib.rs`.

**Scope.** The record covers one build: `build.rs` of `libsqlite3-sys` 0.41.0 (:198-391 of that file) compiles one C file with the feature `bundled-sqlcipher`, natively for `aarch64-apple-darwin`, without the feature `parallel` of `cc`, and without flags for `rustc`. Of the variables that `cc`, the compiler, the archiver or `xcrun` reads, only those of the first three rows of the table of variables are set when `cc` starts. The record does not cover a build in which another one is set. This is a limit of the record and not a fact about every build of Kexat: item 3 of the ADR 0013 amendment of 2026-12-24 asks for a closed list of variables, and `start_cargo.sh` sets one for the builds in CI. When that list gets another variable that one of these programs reads, its effect has to be recorded first.

**How this version was read.** Two readers read 1.15.0 ([cc-1.15.0.md](cc-1.15.0.md)), with the limits that [README.md](README.md#who-read-them-and-how) states. For 1.14.0, both published packages were compared file by file on 2026-12-31, and every line that differs was read. A second AI agent did this again without the first result, read the code of the covered build in 1.14.0, and then checked this record. A file that does not differ is covered by the reading of 1.15.0, within the same limits. "Differences from 1.15.0" lists what differs. A script moved each line number of `src/lib.rs` from the older record to this version and compared the two lines; all are the same, except the call that compiles (:2758), which was read by itself.

**Result.** In this build the package runs the compiler, the archiver and `xcrun`. It has no network code, and it compiles only the file that the build script names and small test files of its own.

| Question | Answer |
|---|---|
| What it runs | The programs of the next table. It has no build script (`Cargo.toml` :17). Its dependencies in this build are `find-msvc-tools` and `shlex`, each with its own record |
| Files it reads | It opens no existing file. It only asks whether `flag_check.c` exists in `OUT_DIR` (:2138) |
| Files it writes | In `OUT_DIR`: a test file with a random name, which it deletes again (`src/tempfile.rs` :87), `flag_check.c` when `DEBUG` is on, the object files and the library |
| Environment variables it reads | See below |
| Network | None in the package. A tool in front of the compiler can use it, see the findings |
| Generated source text | `src/target/generated.rs`, a table of names of targets. The package does not hold the generator (:1-2 of that file). The generator is the program `dev-tools/gen-target-info` of the repository `rust-lang/cc-rs`. It asks a nightly Rust compiler for its targets, adds those that only an old compiler still knows, and writes the name of each target with its name in LLVM (`src/main.rs`, `src/read.rs` and `src/target_specs.rs` of that program, read at the commit below on 2026-12-31; it was not run). The file equals, by SHA-256, the one in the repository `rust-lang/cc-rs` at commit `5935be10609d2bbd2ad19da8d7bea6efffd12e32`, which the package names and which carries the tag `cc-v1.14.0`. That shows only that these two files are equal, and nothing about the rest of the package |

## Programs

`cc` is started as `/usr/bin/cc`, the path in the variable `CC`. `xcrun` and `ar` are found through `PATH`. The package starts no shell.

| Program | What for | Line |
|---|---|---|
| `cc` | To find out which compiler it is | `src/tool.rs` :218, :259, :308 |
| `xcrun` | To ask for the version of the macOS SDK | 5995 |
| `cc` | To test with `flag_check.c` whether the compiler accepts a flag; in this build only when `DEBUG` is on (:3344, :5636) | 2361 |
| `cc` | To compile `sqlcipher.c` | 2758 |
| `ar` | To pack the object file into the library | 4256, 4259, 4376, 4386 |

## Environment variables

The table names the variables whose values `cc` itself uses in the covered build, `CLANG_NO_DEFAULT_CONFIG`, which only the compiler uses, and, in its last row, variables that nobody sets there and that `cc` looks for. It looks for `CC_KNOWN_WRAPPER_CUSTOM` only when `CC` or `AR` is set to something else than the path of an existing file, and for `CC_SHELL_ESCAPED_FLAGS` only when a flags variable is set. It reads `SDKROOT` only when the path of the compiler holds `.xctoolchain/` (:4470, :5913), which `/usr/bin/cc` does not; the compiler and `xcrun` read this variable themselves. It looks for `CARGO_CFG_TARGET_FEATURE` only for the MSVC and GNU compiler families (:3229, :3538), and the covered build uses Clang. The compiler, the archiver and `xcrun` read more variables, which it does not name. "Four spellings" is explained in [README.md](README.md#how-to-read-a-record).

| Set by | Variables |
|---|---|
| Cargo | `OUT_DIR`, `OPT_LEVEL`, `DEBUG`, `HOST`, `TARGET`, `CARGO_MANIFEST_DIR`, `CARGO_ENCODED_RUSTFLAGS`, `CARGO_CFG_TARGET_ARCH`, `CARGO_CFG_TARGET_VENDOR`, `CARGO_CFG_TARGET_OS`, `CARGO_CFG_TARGET_ENV`, `CARGO_CFG_TARGET_ABI` |
| The environment of the build | `PATH` |
| `start_cargo.sh` | `CC`, with the value `/usr/bin/cc`; `CLANG_NO_DEFAULT_CONFIG` and `CC_ENABLE_DEBUG_OUTPUT`, each with the value 1 |
| Nobody, in the build that this record covers | The three other spellings of `CC`; `AR`, `CFLAGS`, `CPPFLAGS` and `ARFLAGS`, four spellings each; `SDKROOT`, `MACOSX_DEPLOYMENT_TARGET`, `RUSTC_WRAPPER`, `CC_KNOWN_WRAPPER_CUSTOM`, `CC_SHELL_ESCAPED_FLAGS`, `CRATE_CC_NO_DEFAULTS`, `CC_FORCE_DISABLE`, `CARGO_TRIM_PATHS_SCOPE`, `CARGO_TRIM_PATHS_REMAP` |

## Findings for ticket #221

- **The environment decides what is built.** Variables of the last row can replace the compiler, the archiver and, through the compiler and `xcrun`, the SDK and can add flags after those of the build script (:3091-3092, :3149-3156), mostly without a warning. The programs that `cc` starts get the variables of the build script too (`src/build_env.rs` :184-187), apart from a few that `cc` sets or removes itself. The environment must therefore hold nothing but listed variables.
- **A tool in front of the compiler can bring in object files from another machine.** `cc` puts the program that `RUSTC_WRAPPER` names in front of the compiler when its file name, without the extension and in any case of letters, is `sccache`, `cachepot`, `buildcache` or `kache`, so a script named `sccache.sh` counts (:4851-4865). It does this with the default compiler (:4709) and also when `CC` names the compiler, as the path of an existing file or as a command name (:4879-4886, :4941-4944). A comparison of names is therefore no safe check against such a program; only an unset `RUSTC_WRAPPER` is. Cargo sets this variable for a build script from `CARGO_BUILD_RUSTC_WRAPPER` or `build.rustc-wrapper` too. `CC` can name such a tool itself: `cc` knows these four, `ccache`, `distcc` and `icecc`, and one more name from `CC_KNOWN_WRAPPER_CUSTOM` (:4902-4922). Tools of this kind can take compiled files from a shared store or let other machines compile, as the documentation of `sccache`, `distcc` and `icecream` says (read on 2026-12-26). In the covered build `CC` names the compiler itself, and `RUSTC_WRAPPER` and `CC_KNOWN_WRAPPER_CUSTOM` are not set. An empty `CC` counts as set: it hides the less specific spellings and gives the default compiler (:4873, :5854-5869).
- **`CC` holds a full path.** When the value of `CC` is the path of an existing file, `cc` starts that file and reads no flag and no wrapper out of the value (:4877-4887). If the file did not exist, it would split the value at spaces like a command line (:4924-4944). The other spellings come first, so each of them would hide `CC` (:5843-5849). By reading, the full path changes the first word of each compiler command and nothing else in the covered build.
- **`CLANG_NO_DEFAULT_CONFIG` passes through.** `cc` only names this variable to Cargo as one that the compiler reads (:5768) and hands it on unchanged with the rest of the environment (`src/build_env.rs` :184-187). Its effect is the work of the compiler, which this record does not cover. A step of the job `programs` checks it with Apple's compiler.
- **The machine decides the oldest macOS version.** Without `MACOSX_DEPLOYMENT_TARGET`, `cc` passes the version of the installed SDK to the compiler as the oldest macOS version, or 11.0 when `xcrun` gives none (:6076).
- **Old files in `OUT_DIR` can change the result.** An existing `flag_check.c` is used as it is (:2138-2139). When the old library cannot be deleted, `cc` says nothing (:4121), and the archiver adds to it. A new build folder avoids both.
- **Values are printed.** `cc` prints the names and the values of variables such as `CC` and `CFLAGS` (:5657-5661), and Cargo keeps this output in a file. No such variable may hold a secret.
- **The commands are printed.** With `CC_ENABLE_DEBUG_OUTPUT` set to 1, `cc` prints each command that it starts and how it ended, and passes on the error output of its trial runs (`src/command_helpers.rs`:56, :75-82, :146-158). By reading, no argument of a command depends on this variable.
- **A change of `PATH` goes unnoticed.** `cc` does not tell Cargo that the result depends on `PATH` (:5728).

When another crate of the same build turns on `parallel`, as `aws-lc-sys` does, `jobserver` and `libc` become part of this build script ([AUDIT.md](../sqlcipher/AUDIT.md) says when), and this record does not cover that code.

## Differences from 1.15.0

Version 1.14.0 was published on 2026-12-11 and 1.15.0 on 2026-12-18 (crates.io index, read on 2026-12-31). Both ask for the same packages in the same version ranges. Eleven files differ:

| Files | What 1.15.0 adds | Effect in the covered build |
|---|---|---|
| `src/parallel/command_runner.rs`; `unix.rs`, `unsupported.rs` and `windows.rs` in `src/parallel/reactor/` | A build with `parallel` goes on when the system cannot report the end of a compiler run, for example because no file handle is free. 1.14.0 stops such a build with an error | None: without `parallel` these files are not compiled |
| `src/command_helpers.rs`, `src/lib.rs` | A hint after a failed cross build with Clang when a system header is missing, and comments on the order of flags | None: the build is native, and the hint is only text |
| `CHANGELOG.md`, `Cargo.toml`, `Cargo.toml.orig`, `Cargo.lock`, `.cargo_vcs_info.json` | Version numbers and the commit; `Cargo.lock` of the package names a newer `jobserver`, which this build does not use | None |

The records of [`shlex`](shlex-2.0.1.md) and [`find-msvc-tools`](find-msvc-tools-0.1.18.md) name three lines of `src/lib.rs` of 1.15.0: :5900, :6233 and :6237. In 1.14.0 the same lines are :5885, :6218 and :6222.

So 1.14.0 lacks no fix that the covered build needs. A build with `parallel` can fail where 1.15.0 goes on; it does not produce another result. RustSec and OSV hold no entry for `cc`, and the repository `rust-lang/cc-rs` lists no security advisory (all read on 2026-12-31).
