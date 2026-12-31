"""Run the comparisons with a published package that has dependencies. This file exists on a throwaway branch only and never reaches main.

It lets Cargo resolve `chacha20poly1305` with every package that it needs, each in the exact version of the rows below, fetches them into a Cargo home of its own and runs the checks on them. Nothing is compiled.
"""

import os
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path

ROWS = """\
| `aead` | 0.6.1 | `1973cfbc1a2daf9cf550e74e1f088c28e7f7d8c1e1418fb6c9dc5184b7e84c99` | yes | Interface of `chacha20poly1305` for sealing and opening | MIT OR Apache-2.0 | alloc |
| `block-buffer` | 0.12.2 | `b0f73270c90b44a606fe795a9343b4dcdde2ba004e100a2657480afc6c70dfd7` | yes | Buffer for one block of a hash or a cipher | MIT OR Apache-2.0 | zeroize |
| `cfg-if` | 1.0.5 | `4e7648175b45a9a48536d676f68d918270699102aa8dab5496df06904c914600` | no | Macro that picks code for the platform at build time | MIT OR Apache-2.0 | none |
| `chacha20` | 0.10.2 | `65c35e4b699c7e15ccbe7ee35c005e4fc0a278d22238a2857e6ce2dadeda1b06` | yes | Stream cipher inside `chacha20poly1305` | MIT OR Apache-2.0 | cipher, xchacha, zeroize |
| `chacha20poly1305` | 0.11.0 | `9b89e1c441e926b9c82a8d023f6e1b7ae0adcfaa7d621814e4d60789bac751cb` | yes | Value seal: locks and unlocks a stored value (ADR 0013) | Apache-2.0 OR MIT | alloc, zeroize |
| `cipher` | 0.5.2 | `e8cf2a2c93cd704877c0858356ed03480ff301ee950b43f1cbe4573b088bfa6c` | yes | Interface of `chacha20`; named by Kexat only to switch on its wipe (ADR 0045) | MIT OR Apache-2.0 | block-buffer, stream-wrapper, zeroize |
| `cmov` | 0.5.4 | `0c9ea0ac24bc397ab3c98583a3c9ba74fa56b09a4449bbe172b9b1ddb016027a` | yes | Selection and comparison without a branch, for `ctutils` | Apache-2.0 OR MIT | none |
| `cpufeatures` | 0.3.1 | `5ca28b0ae3115b884660db4118d803791fd6756b6e88f39c0f3f7859060d7566` | no | Asks the system which instructions the processor has, for `sha2` | MIT OR Apache-2.0 | none |
| `crypto-common` | 0.2.2 | `ce6e4c961d6cd6c9a86db418387425e8bdeaf05b3c8bc1411e6dca4c252f1453` | yes | Common types for keys and nonces of the packages here | MIT OR Apache-2.0 | zeroize |
| `ctutils` | 0.4.8 | `261af4dc7a06ea8a527a8717d8cbba3417530d6ea14e1edb3de6b67806be474f` | yes | Comparison in constant time inside `digest` and `universal-hash` | Apache-2.0 OR MIT | none |
| `hybrid-array` | 0.4.15 | `27f864f10dfb56725ce5ce5472bc52252c8f93a4ab86327122cebf62c5f59a17` | yes | Arrays with a length fixed by the type, for all packages here | MIT OR Apache-2.0 | zeroize |
| `inout` | 0.2.6 | `3a580c13f0ffc335ef42dd3f6b1a41b726051c5e1656d9a3aa6fddb3c5dfbbf9` | yes | Input and output buffers of the ciphers | MIT OR Apache-2.0 | none |
| `libc` | 0.2.191 | `65cd87c9a6d60536580b316ad985726104730a5151c99845f2490428ef91240a` | no | Declares the system calls that `kexat-sys` makes (ADR 0044) | MIT OR Apache-2.0 | none |
| `poly1305` | 0.9.1 | `6e2d0073b297041425c7c3df6eb4792d598a15323fe63346852b092eca02904c` | yes | Tag inside `chacha20poly1305`; named by Kexat only to switch on its wipe (ADR 0045) | Apache-2.0 OR MIT | zeroize |
| `typenum` | 1.20.1 | `b6f5e870be6c3b371b77fe0ee0bafb859fa4964b4404c27de1d380043c4dda20` | no | Numbers as types, for `hybrid-array` | MIT OR Apache-2.0 | const-generics |
| `universal-hash` | 0.6.1 | `f4987bdc12753382e0bec4a65c50738ffaabc998b9cdd1f952fb5f39b0048a96` | yes | Interface of `poly1305` | MIT OR Apache-2.0 | none |
| `zeroize` | 1.9.2 | `85ccff8a4805aba1eaa4cd4afcd49f7557dd2cf5fd79ffc37f8959466effc5aa` | yes | Wipes keys and secrets from memory (ADR 0044, ADR 0045) | Apache-2.0 OR MIT | alloc |
"""
# The lines that Kexat itself will have. Every other package is named only to fix its version.
FEATURES = {"chacha20poly1305": ["alloc", "zeroize"], "cipher": ["zeroize"], "poly1305": ["zeroize"]}
SCRIPTS = Path(__file__).resolve().parent
START = ["bash", str(SCRIPTS / "start_cargo.sh"), "cargo"]


def write(top, rows, features):
    """Write a package that names each package of the rows with these features, and a list that has these rows only."""
    (top / "src").mkdir(parents=True, exist_ok=True)
    (top / "src/lib.rs").touch()
    lines = [f'{name} = {{ version = "={row[1]}", default-features = false, features = [{", ".join(f'"{feature}"' for feature in features(name))}] }}' for name, row in rows.items()]
    (top / "Cargo.toml").write_text('[package]\nname = "proof"\nversion = "0.1.0"\nedition = "2024"\n\n[dependencies]\n' + "\n".join(lines) + "\n")
    text = Path("third_party/ALLOWLIST.md").read_text()
    start = text.index("|\n", text.index("|---|", text.index("\n## Product\n"))) + 2
    end = text.index("\n## ", start)
    (top / "third_party").mkdir(exist_ok=True)
    (top / "third_party/ALLOWLIST.md").write_text(text[:start] + ROWS + text[end:])


def main():
    """Resolve, fetch and compare, and return whether anything failed."""
    rows = {cells[0]: cells for cells in ([cell.strip(" `") for cell in line.strip("|").split("|")] for line in ROWS.splitlines())}
    failed = False
    with tempfile.TemporaryDirectory(dir=os.environ["RUNNER_TEMP"]) as folder:
        top = Path(folder, "top")
        env = os.environ | {"RUNNER_TEMP": folder, "CARGO_NET_OFFLINE": "false"}

        def cargo(*arguments):
            """Return what Cargo prints, and stop when it fails."""
            return subprocess.run([*START, *arguments, "--manifest-path", str(top / "Cargo.toml")], env=env, check=True, stdout=subprocess.PIPE, text=True, timeout=300).stdout

        def compare(title, script, argument, text=""):
            """Run one check in the folder of the package, print its result and return whether it failed."""
            result = subprocess.run([sys.executable, "-I", str(SCRIPTS / script), argument], cwd=top, input=text, stdout=subprocess.PIPE, text=True, timeout=300)
            print(f"{title}: exit code {result.returncode}\n{result.stdout}", flush=True)
            return result.returncode != 0

        passes = (
            ("the lines of Kexat alone, where the features are for information, since the rows are for the whole group", lambda name: FEATURES.get(name, []), False),
            ("the features of the rows", lambda name: [feature for feature in rows[name][6].split(", ") if feature != "none"], True),
        )
        for title, features, counts in passes:
            print(f"== {title}", flush=True)
            write(top, rows, features)
            env["CARGO_NET_OFFLINE"] = "false"
            cargo("generate-lockfile")
            locked = {(package["name"], package["version"], package["checksum"]) for package in tomllib.loads((top / "Cargo.lock").read_text())["package"] if "source" in package}
            if locked != {tuple(row[:3]) for row in rows.values()}:
                sys.exit(f"::error::The lock file and the rows differ: {sorted(locked ^ {tuple(row[:3]) for row in rows.values()})}")
            cargo("fetch", "--locked")
            env["CARGO_NET_OFFLINE"] = "true"
            failed |= compare("Licences and complete packages", "check_fetched.py", str(next(Path(folder, "cargo-home/registry/src").iterdir())))
            failed |= compare("Dependencies of the index against the manifests", "check_fetched.py", "graph", cargo("metadata", "--locked", "--all-features", "--format-version", "1"))
            failed |= compare("Features", "check_allowlist.py", "build", cargo("tree", "--workspace", "--locked", "--prefix", "none", "--format", "{p} [{f}]")) and counts
    return failed


if __name__ == "__main__":
    sys.exit(main())
