# Audit record: `pkg-config` 0.3.34

`pkg-config` runs the program of the same name and turns its answer into link settings for Cargo. SHA-256 of the package: `f6b464fbc74e149a392436b17d523f769e057cb6877f6a5c4618bc6f11800548`. [README.md](README.md) states the method and the limits of this record. Line numbers are lines of `src/lib.rs`.

**Result.** The package itself downloads nothing and writes nothing. It starts one outside program, which the environment can choose, and what that program prints decides what is linked. This build compiles the package and does not call it.

| Question | Answer |
|---|---|
| Source | One file, 1,225 lines. No build script, no dependency, no feature |
| Programs it runs | One (:185, :224): the program that `PKG_CONFIG` names, else `pkg-config`, and `pkgconf` if that one cannot be started (:694-710). A name without a folder is found through `PATH`, also one from `PKG_CONFIG`. It runs twice for each library: once for the flags, once for the version (:606-621) |
| Environment variables it reads | See the next table. The program that it starts inherits the whole environment. For `PKG_CONFIG_PATH`, `PKG_CONFIG_LIBDIR` and `PKG_CONFIG_SYSROOT_DIR` it gets the value of the first spelling that is set, under the plain name (:735-743). By default it also gets `PKG_CONFIG_ALLOW_SYSTEM_LIBS=1` and `PKG_CONFIG_ALLOW_SYSTEM_CFLAGS=1` (:744-749) |
| Files it reads or writes | Opens and writes none. It asks whether some files exist (:1003, :1085) |
| Network | None |
| Output for Cargo | Link lines made from the program's answer (:774), a warning for a file name from which it cannot tell the library (:1025), and one `rerun-if-env-changed` line for each variable that it reads through `env_var_os` (:682-687). There is no such line for `HOST`, `TARGET`, `CARGO_PKG_NAME`, `PKG_CONFIG_PATH_FOR_TARGET` and `PATH`, nor for the `.pc` files that the program reads |
| Generated source text | None |
| `unsafe` | None. No foreign function |

## Environment variables

`SQLCIPHER` stands for the name of the library that the caller asks for.

| Variable | Line | Effect |
|---|---|---|
| `PKG_CONFIG`, four spellings | 659-668, 694 | The program that runs. The first spelling that is set wins, also when it is empty |
| `PKG_CONFIG_PATH`, `PKG_CONFIG_LIBDIR`, `PKG_CONFIG_SYSROOT_DIR`, four spellings each | 735, 738, 741 | Where the program looks for libraries |
| `PKG_CONFIG_ALLOW_CROSS`, four spellings | 640 | Allows a cross build with any value but `0`; `0` forbids it. Only when it is not set, `PKG_CONFIG` or `PKG_CONFIG_SYSROOT_DIR` allows it (:647-648) |
| `SQLCIPHER_NO_PKG_CONFIG` | 597-598 | Turns the search off |
| `SQLCIPHER_STATIC`, `SQLCIPHER_DYNAMIC`, `PKG_CONFIG_ALL_STATIC`, `PKG_CONFIG_ALL_DYNAMIC` | 780-786 | A static or a dynamic library. Only the presence of the variable counts, so `SQLCIPHER_STATIC=0` asks for a static library here, while `build.rs` of `libsqlite3-sys` reads the same value as dynamic (:503-506 of that file) |
| `SYSROOT` | 898 | A folder that counts as part of the system. Not used on macOS |
| `HOST`, `TARGET` | 629, 630, 660, 887 | A native or a cross build, and which spellings of the other variables count. `TARGET` also decides how the name of a library is cut from the name of its file (:1011) |
| `CARGO_PKG_NAME` | 300, 335 | Text of error messages only |
| `PKG_CONFIG_PATH_FOR_TARGET`, `PKG_CONFIG_PATH` | 380-386 | Text of error messages only, as they are spelled here |

## What the answer of the program can do

The answer becomes link settings, and these include free arguments for the linker (:946, :966, :997, :1052). A line break after a backslash stays inside a word (:1104-1106), so an answer could add a whole line for Cargo. That was read and not tried. Whoever chooses the program or its `.pc` files therefore chooses what is linked.

## In this build

`libsqlite3-sys` 0.41.0 calls the package at two places of its `build.rs` (:532, :549). Both belong to the search for a library of the machine. This build reaches them only through the settings that [the SQLCipher record](../sqlcipher/AUDIT.md#ways-away-from-the-compared-file) lists in the row "A library of the machine is linked and no C file is compiled", for example `LIBSQLITE3_SYS_USE_PKG_CONFIG`.
