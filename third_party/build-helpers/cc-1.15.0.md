# Audit record: `cc` 1.15.0

`cc` compiles C code inside a build script. SHA-256 of the package: `6bcc41d6ea6a5a81790848dd0b869637a838ca83a3947105d9d9e415cb25f915`. [README.md](README.md) states the method and the limits of this record. Line numbers without a file name are lines of `src/lib.rs`.

**Scope.** The record covers one build: `build.rs` of `libsqlite3-sys` 0.41.0 (:198-391 of that file) compiles one C file with the feature `bundled-sqlcipher`, natively for `aarch64-apple-darwin`, without the feature `parallel` of `cc`, and without flags for `rustc`. Of the variables that `cc`, the compiler, the archiver or `xcrun` reads, only those of the first two rows of the table of variables are set when `cc` starts. The record does not cover a build in which another one is set. This is a limit of the record and not a fact about the build of Kexat, which does not exist yet: item 3 of the ADR 0013 amendment of 2026-12-24 asks for a closed list of variables, and ticket #221 sets it. When that list gets another variable that one of these programs reads, its effect has to be recorded first.

**Result.** In this build the package runs the compiler, the archiver and `xcrun`. It has no network code, and it compiles only the file that the build script names and small test files of its own.

| Question | Answer |
|---|---|
| What it runs | The programs of the next table. It has no build script (`Cargo.toml` :17). Its dependencies in this build are `find-msvc-tools` and `shlex`, each with its own record |
| Files it reads | It opens no existing file. It only asks whether `flag_check.c` exists in `OUT_DIR` (:2147) |
| Files it writes | In `OUT_DIR`: a test file with a random name, which it deletes again (`src/tempfile.rs` :87), `flag_check.c` when `DEBUG` is on, the object files and the library |
| Environment variables it reads | See below |
| Network | None in the package. A tool in front of the compiler can use it, see the findings |
| Generated source text | `src/target/generated.rs`, a table of names of targets. The package does not hold the generator (:1-2 of that file). The file equals, by SHA-256, the one in the repository `rust-lang/cc-rs` at commit `9eb04d23fd1289713d97ec204460b193c40e68de`, which the package names and which carries the tag `cc-v1.15.0`. That shows only that these two files are equal, and nothing about the rest of the package |

## Programs

All three programs are found through `PATH`. The package starts no shell.

| Program | What for | Line |
|---|---|---|
| `cc` | To find out which compiler it is | `src/tool.rs` :218, :259, :308 |
| `xcrun` | To ask for the version of the macOS SDK | 6010 |
| `cc` | To test with `flag_check.c` whether the compiler accepts a flag; in this build only when `DEBUG` is on (:3359, :5651) | 2370 |
| `cc` | To compile `sqlcipher.c` | 2773 |
| `ar` | To pack the object file into the library | 4271, 4274, 4391, 4401 |

## Environment variables

The table names the variables whose values `cc` itself uses in the covered build and, in its last row, variables that nobody sets there and that `cc` looks for. It looks for `CC_KNOWN_WRAPPER_CUSTOM` only when `CC` or `AR` is set, and for `CC_SHELL_ESCAPED_FLAGS` only when a flags variable is set. It reads `SDKROOT` only when the path of the compiler holds `.xctoolchain/` (:4485, :5928), which the default compiler `cc` does not; the compiler and `xcrun` read this variable themselves. It looks for `CARGO_CFG_TARGET_FEATURE` only for the MSVC and GNU compiler families (:3244, :3553), and the covered build uses Clang. The compiler, the archiver and `xcrun` read more variables, which it does not name. "Four spellings" is explained in [README.md](README.md#how-to-read-a-record).

| Set by | Variables |
|---|---|
| Cargo | `OUT_DIR`, `OPT_LEVEL`, `DEBUG`, `HOST`, `TARGET`, `CARGO_MANIFEST_DIR`, `CARGO_ENCODED_RUSTFLAGS`, `CARGO_CFG_TARGET_ARCH`, `CARGO_CFG_TARGET_VENDOR`, `CARGO_CFG_TARGET_OS`, `CARGO_CFG_TARGET_ENV`, `CARGO_CFG_TARGET_ABI` |
| The environment of the build | `PATH` |
| Nobody, in the build that this record covers | `CC`, `AR`, `CFLAGS`, `CPPFLAGS` and `ARFLAGS`, four spellings each; `SDKROOT`, `MACOSX_DEPLOYMENT_TARGET`, `RUSTC_WRAPPER`, `CC_KNOWN_WRAPPER_CUSTOM`, `CC_SHELL_ESCAPED_FLAGS`, `CRATE_CC_NO_DEFAULTS`, `CC_FORCE_DISABLE`, `CC_ENABLE_DEBUG_OUTPUT`, `CARGO_TRIM_PATHS_SCOPE`, `CARGO_TRIM_PATHS_REMAP` |

## Findings for ticket #221

- **The environment decides what is built.** Variables of the last row can replace the compiler, the archiver and, through the compiler and `xcrun`, the SDK and can add flags after those of the build script (:3106-3107, :3164-3171), mostly without a warning. The programs that `cc` starts get the variables of the build script too (`src/build_env.rs` :184-187), apart from a few that `cc` sets or removes itself. The environment must therefore hold nothing but listed variables.
- **A tool in front of the compiler can bring in object files from another machine.** `cc` puts the program that `RUSTC_WRAPPER` names in front of the compiler when its file name, without the extension and in any case of letters, is `sccache`, `cachepot`, `buildcache` or `kache`, so a script named `sccache.sh` counts (:4866-4880). It does this with the default compiler (:4724) and also when `CC` names the compiler, as the path of an existing file or as a command name (:4894-4901, :4956-4959). A comparison of names is therefore no safe check against such a program; only an unset `RUSTC_WRAPPER` is. Cargo sets this variable for a build script from `CARGO_BUILD_RUSTC_WRAPPER` or `build.rustc-wrapper` too. `CC` can name such a tool itself: `cc` knows these four, `ccache`, `distcc` and `icecc`, and one more name from `CC_KNOWN_WRAPPER_CUSTOM` (:4917-4937). Tools of this kind can take compiled files from a shared store or let other machines compile, as the documentation of `sccache`, `distcc` and `icecream` says (read on 2026-12-26). None of these is set in the covered build. An empty `CC` counts as set: it hides the less specific spellings and gives the default compiler (:4888, :5869-5884).
- **The machine decides the oldest macOS version.** Without `MACOSX_DEPLOYMENT_TARGET`, `cc` passes the version of the installed SDK to the compiler as the oldest macOS version, or 11.0 when `xcrun` gives none (:6091).
- **Old files in `OUT_DIR` can change the result.** An existing `flag_check.c` is used as it is (:2147-2148). When the old library cannot be deleted, `cc` says nothing (:4136), and the archiver adds to it. A new build folder avoids both.
- **Values are printed.** `cc` prints the names and the values of variables such as `CC` and `CFLAGS` (:5672-5676), and Cargo keeps this output in a file. No such variable may hold a secret.
- **A change of `PATH` goes unnoticed.** `cc` does not tell Cargo that the result depends on `PATH` (:5743).

When another crate of the same build turns on `parallel`, as `aws-lc-sys` does, `jobserver` and `libc` become part of this build script ([AUDIT.md](../sqlcipher/AUDIT.md) says when), and this record does not cover that code.
