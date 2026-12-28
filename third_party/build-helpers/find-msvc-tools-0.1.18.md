# Audit record: `find-msvc-tools` 0.1.18

`find-msvc-tools` finds the Microsoft compiler and its tools on Windows. SHA-256 of the package: `4bdf85a5bc8b49a7a104626cda0d7687a65acf630529b5486b88f92a0d1160c1`. [README.md](README.md) states the method and the limits of this record. Line numbers without a file name are lines of `src/find_tools.rs`.

**Result.** On macOS and Linux a small part is compiled. It starts nothing, and `cc` does not call it for a target of ours. On a Windows computer the package starts programs and calls the operating system.

| Question | On macOS and Linux | On a Windows computer |
|---|---|---|
| Source | `src/lib.rs`, `src/tool.rs` and part of `src/find_tools.rs`. 11 files with 2,951 lines in all. No build script, no dependency, no feature | All files |
| Programs it runs | None | `cl.exe`, found through `PATH` (:493, :497). `vswhere.exe` in a folder that `ProgramFiles(x86)` or `ProgramFiles` names (:690-708) |
| Environment variables it reads | `VCINSTALLDIR` (:1539), `VSINSTALLDIR` (:1540), `PATH` (:1560), `VisualStudioVersion` (:270) | The same, and `VSCMD_ARG_TGT_ARCH` (:474), `VSTEL_MSBuildProjectFullPath` (:525), `VCToolsVersion` (:903), `VSCMD_ARG_VCVARS_SPECTRE` (:962), `LIB`, `PATH` and `INCLUDE` (:1046), `WindowsSdkDir` (:1133), `WindowsSDKVersion` (:1135), `ProgramFiles(x86)` (:690), `ProgramFiles` (:691) |
| Files it reads or writes | Opens and writes none. It asks whether a program exists in the folders that the variables name (:1545) | Reads the folders of Visual Studio and of the Windows SDK, and the registry (`src/registry.rs`) |
| Network | None | None |
| Output for Cargo | None | None |
| `unsafe` and foreign functions | None | Yes: the registry, COM (`src/com.rs`, `src/setup_config.rs`), `LoadLibraryA` for `kernel32.dll` (:360), `GetProcAddress` (:373), `GetMachineTypeAttributes` (:393-397) and `GetNativeSystemInfo` (:1238) |
| Generated source text | Not compiled | `src/windows_sys_bindings.rs`. Its first line says that the file is generated. The package holds neither the generator nor its input. The file equals, by SHA-256, `find-msvc-tools/src/windows_sys_bindings.rs` in the repository `rust-lang/cc-rs` at commit `5935be10609d2bbd2ad19da8d7bea6efffd12e32`, which the package names and which carries the tag `find-msvc-tools-v0.1.18`. That shows only that these two files are equal, and nothing about the rest of the package |

"On a Windows computer" depends on the system on which the build script runs, not on the target.

## In this build

`cc` 1.15.0 asks the package for a tool only when the target uses the Microsoft compiler (`src/lib.rs` :6233 of `cc`). `cc` also passes some of its functions on to build scripts, under the name `windows_registry`. `build.rs` of `libsqlite3-sys` 0.41.0 does not use them.

A caller on macOS or Linux that passes an architecture alone, for example `x86_64`, passes the check for a Microsoft target (:149-156). It can then get a program from a folder that `VCINSTALLDIR`, `VSINSTALLDIR` or `PATH` names, but only when `VCINSTALLDIR` and `VSINSTALLDIR` are both set (:1539-1540). `cc` passes the architecture alone too, but only after it has checked that the target uses the Microsoft compiler (`cc` 1.15.0, `src/lib.rs` :6233-6237).
