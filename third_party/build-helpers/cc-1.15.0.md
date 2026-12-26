# Audit record: `cc` 1.15.0

`cc` compiles C code inside a build script. It starts the C compiler and packs the result into a library. SHA-256 of the package: `6bcc41d6ea6a5a81790848dd0b869637a838ca83a3947105d9d9e415cb25f915`. [README.md](README.md) states the method and the limits of this record. Line numbers without a file name are lines of `src/lib.rs`.

**Result.** The package has no network code, and it compiles only the files that the build script names and small test files of its own. The environment chooses the compiler, the archiver, the SDK and the flags, through many variable names and mostly without a warning. A build is therefore repeatable only from an environment that holds nothing but listed variables. Ticket #221 requires that.

| Question | Answer |
|---|---|
| Source | 23 Rust files with about 11,600 lines, and two small C and C++ files for tests of the compiler. No build script (`Cargo.toml` :17). Dependencies: `find-msvc-tools` and `shlex`; with the feature `parallel` also `jobserver` and `libc` |
| Programs it runs | The compiler, the archiver and `xcrun`, see below |
| Environment variables it reads | See below. Every program that it starts gets the whole environment (`src/build_env.rs` :106, :185-186) |
| Files it writes | Only in `OUT_DIR`, see below |
| Network | None in the package. A program that it starts can have its own network access, for example a compiler cache that `RUSTC_WRAPPER` names |
| Output for Cargo | See below |
| Generated source text | `src/target/generated.rs`: a table of 355 pairs that gives the compiler's name for each Rust target, and no function. The package does not hold the generator (:1-2 of that file) |
| `unsafe` | A type for a value that is set once (`src/utilities.rs` :193-258), and code that only the feature `parallel` compiles (`src/parallel/`). Foreign functions only with `parallel`, through `libc`, and on Windows |

## Programs, in the order of this build

The order holds for one C file. `cc` stands for the chosen compiler and `ar` for the chosen archiver.

| Step | Program | Line | When |
|---|---|---|---|
| 1 | `cc -E <test file>` | `src/tool.rs` :308 | Always, to find out which compiler it is |
| 2 | `cc -?` | `src/tool.rs` :259 | For Clang and for an unknown compiler. A compiler that reports success here is treated like the Microsoft compiler (:274 of that file) |
| 3 | `cc --version` | `src/tool.rs` :218 | For Clang |
| 4 | `xcrun --show-sdk-version --sdk macosx` | 6010 | Only when `MACOSX_DEPLOYMENT_TARGET` is not set. If it fails, `cc` uses 11.0 without a message (:6091) |
| 5 | `xcrun --show-sdk-path --sdk macosx` | 5960 | Only when the path of the compiler contains `.xctoolchain/` (:4485) and `SDKROOT` is not a usable path |
| 6 | `cc ... -c flag_check.c` | 2370 | One test for each flag that needs one: with debug information on, and for some flags of `rustc` |
| 7 | `cc ... -c <source>` | 2773 | The compile step |
| 8 | `ar cqD <library> <object>` | 4391 | If it fails, `ar cq` without a message (:4401) |
| 9 | `ar sD <library>` | 4277 | `ar s` when step 8 or 9 fails with `D` (:4271, :4280) |

With `CC` and `AR` not set, the programs are `cc` and `ar`, found through `PATH` (:4593, :5113). `xcrun` always comes from `PATH`. An archiver whose name contains `libtool` runs instead of steps 8 and 9 (:4447). The package starts no shell on macOS and Linux.

## Environment variables

Two rules apply to the names marked "four spellings". For a variable with one value, the first spelling that is set wins, also when it is empty (:5874). An empty `CC_aarch64-apple-darwin` therefore hides `CC`, and `cc` from `PATH` runs. For a variable that holds flags, all four are joined, and the most specific one comes last (:5894).

| Variable | Line | Effect |
|---|---|---|
| `CC`, four spellings | 4590, 4883-4960 | The compiler. A value that is an existing path is taken whole. Any other value is split at spaces and can hold a wrapper and arguments |
| `AR`, four spellings | 5113 | The archiver |
| `RUSTC_WRAPPER` | 4870-4879 | A program with the name `sccache`, `cachepot`, `buildcache` or `kache` is put in front of the compiler, also when `CC` is an absolute path. Cargo is not told that the variable matters |
| `CC_KNOWN_WRAPPER_CUSTOM` | 4933 | One more name that counts as a wrapper inside `CC` |
| `CPPFLAGS`, `CFLAGS`, four spellings each | 3106-3107, 3164-3171 | Flags that are added last and without a check. They can remove or replace every flag of the build script |
| `ARFLAGS`, four spellings | 5094 | Flags for the archiver |
| `CC_SHELL_ESCAPED_FLAGS` | 5626 | Another way to split flags, see [the record of `shlex`](shlex-2.0.1.md) |
| `CRATE_CC_NO_DEFAULTS` | 3050 | Drops the default flags, for example the optimisation level and the target |
| `CARGO_ENCODED_RUSTFLAGS` | `src/build_env.rs` :169 | Some flags of `rustc` give flags for the C compiler. `-Clinker-plugin-lto` also makes `clang` the default compiler (:4554, :4600) |
| `CARGO_TRIM_PATHS_SCOPE`, `CARGO_TRIM_PATHS_REMAP` | 3880-3881 | Flags that replace paths in the object file |
| `SDKROOT` | 5928, 5954 | The SDK, when step 5 would run. The check for an SDK of another platform has no effect for macOS, because it compares with the name `macosx10.15`, and the name in use is `macosx` (:5944, `src/target/apple.rs` :10) |
| `MACOSX_DEPLOYMENT_TARGET` | 6023, `src/target/apple.rs` :28 | The oldest macOS version of the object file. Without it the installed SDK decides, so the result depends on the machine |
| `OUT_DIR`, `OPT_LEVEL`, `DEBUG`, `HOST`, `TARGET`, `CARGO_MANIFEST_DIR`, `CARGO_CFG_TARGET_*`, `CARGO_CFG_SANITIZE` | 5658, 5599, 5620, 5587, 5579, 3748, 3553, `src/command_helpers.rs` :488, `src/target/parser.rs` :23, :61-68 | Set by Cargo. Folder, optimisation, debug information and target |
| `CC_FORCE_DISABLE` | 5912 | Every compile step fails |
| `CC_ENABLE_DEBUG_OUTPUT` | `src/command_helpers.rs` :57-58 | More output. Any value but `0`, `false` or an empty one turns it on, `no` included |
| `TMPDIR` | 2174, `src/tool.rs` :68 | Folder of the test files, only without `OUT_DIR` |

`RANLIB` and `RANLIBFLAGS` (:5158, :5147) matter only to a build script that asks for them. Further variables are read only for C++, CUDA, Android, WebAssembly, the Microsoft compiler or a cross build with a prefix such as `CROSS_COMPILE` (:5489).

The compiler, the archiver and `xcrun` read variables of their own. `cc` names some of them (:5772-5829), for example `CPATH`, `C_INCLUDE_PATH`, `COMPILER_PATH`, `CCC_OVERRIDE_OPTIONS`, `DEVELOPER_DIR` and `TOOLCHAINS`, and passes all of them on without a check. It sets `LC_ALL=C` for the compiler (:3046) and `ZERO_AR_DATE=1` for the archiver (:4370).

## Files

All of them are in `OUT_DIR`.

- The test file of step 1 gets a random name, is created only if the name is free, can be read by its owner only (`src/tempfile.rs` :18-33), and is deleted afterwards (:87).
- `flag_check.c` has a fixed name. An existing file is used as it is (:2147-2148).
- The name of the object file can be foretold (`src/command_helpers.rs` :505).
- The old library is deleted first. If that fails, `cc` says nothing, and the archiver adds to the old library (:4136). Old object files can then stay in it.

A file that is left over, or that somebody else can write, in `OUT_DIR` can therefore change the result. A new build folder avoids both.

## Output for Cargo

- The two link lines for the library (:2447, :2459), and one `rerun-if-env-changed` line for each variable that it asks for by name (:5750). There is none for `PATH` (:5743), `RUSTC_WRAPPER` or another variable that it treats as set by Cargo (:5688-5690).
- The name and the value of most variables that it reads (:5672-5676). Cargo keeps this output in a file, so no such variable may hold a secret. The value is printed as it is: a line break in it starts a new line, which Cargo can read as an instruction.
- The standard output of the compiler and the archiver, unchanged (`src/command_helpers.rs` :56, :173), and their error output as warnings (:396).

## In this build

`build.rs` of `libsqlite3-sys` 0.41.0 calls `cc` for one C file (:198-391 of that file), without a compiler of its own choice. The feature `parallel` is off. With one file it would change nothing (:2763-2764).

## Not settled

- Whether Apple's `ar` accepts `D`, and what Apple's Clang answers to `-?`. Nothing was run.
- Whether the table in `src/target/generated.rs` equals the compiler's own list. Only the rows for `aarch64-apple-darwin` and `x86_64-unknown-linux-gnu` were read for their content.
- With the feature `parallel`, which the web part uses, one reader found by reading that `NUM_JOBS=0` without a job server makes the build wait for ever (`src/parallel/job_token.rs` :443). The record of the web part must look at that feature.
