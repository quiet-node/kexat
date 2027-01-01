#!/usr/bin/env python3
"""Show that check_deps.py and check_programs.py refuse wrong release builds of the real programs (ADR 0013, amendment "a failed first start of SQLCipher is final", points 4 and 5).

Usage, in the root folder of the checkout: try_wrong_programs.py CARGO [ARGUMENT ...]

This is a test. It needs the packages of the workspace and compiles SQLCipher, so it runs in the job that has them and not with the tests of the scripts. It changes a copy of the workspace in a temporary folder and builds there, so no wrong program stands in the folder `target` of the checkout, and SQLCipher is compiled once more. Cargo starts in the checkout, because it looks for its settings, and rustup for the version of the compiler, from the folder in which it starts. So the wrong programs are built with the settings of the right ones.

Exit codes: 0 when every wrong build is refused for its own reason, 1 when one is not, 2 when the test cannot decide.
"""

import json
import os
import shutil
import sys
import tempfile
from pathlib import Path

# -I keeps the folder of this file off the import path. Appended, so nothing in it hides a standard module.
sys.dont_write_bytecode = True
sys.path.append(os.path.dirname(os.path.abspath(__file__)))

from check_deps import CheckError, ask, check_graph, graph_of, run  # noqa: E402
from check_programs import build, check_program  # noqa: E402

# (program, feature of `kexat-sys` that it wrongly turns on, a source for its `main.rs`, what the check of the built program must say). The function `start_sqlite` calls into both kinds of test code. `kexatd` calls it through `kexat-store`; `kexat` never does, and the linker could then leave SQLite out.
WRONG = [
    ("kexat", "sqlite", "fn main() {\n    let _ = kexat_sys::start_sqlite();\n}\n", "kexat: it holds a symbol of SQLite or SQLCipher"),
    ("kexatd", "sqlite-start-seam", None, "kexatd: it holds test code, kexat_sqlite_test_start"),
    ("kexatd", "sqlite-test-allocator", None, "kexatd: it holds test code, kexat_sqlite_test_allocator"),
]
NAMED = 'kexat-sys = { path = "../kexat-sys"'


def check(cargo):
    """Return one line for each wrong build that a check lets pass or refuses for another reason."""
    missed = []
    with tempfile.TemporaryDirectory() as folder:
        copy = Path(folder, "kexat")
        shutil.copytree("crates", copy / "crates")
        for name in ("Cargo.toml", "Cargo.lock"):
            shutil.copy(name, copy)
        workspace = ("--manifest-path", str(copy / "Cargo.toml"))
        own = {package["name"] for package in json.loads(ask(cargo, "metadata", "--no-deps", "--locked", "--format-version", "1", *workspace))["packages"]}
        for program, feature, source, expected in WRONG:
            manifest = copy / "crates" / program / "Cargo.toml"
            text = manifest.read_text(encoding="utf-8")
            if text.count(NAMED) != 1:
                raise CheckError(f"crates/{program}/Cargo.toml does not name kexat-sys as this test expects")
            manifest.write_text(text.replace(NAMED, f'{NAMED}, features = ["{feature}"]'), encoding="utf-8")
            if source:
                (manifest.parent / "src/main.rs").write_text(source, encoding="utf-8")
            if f"{program}: it turns on the feature {feature} of kexat-sys" not in check_graph(program, graph_of(cargo, program, *workspace), own):
                missed.append(f"check_deps.py does not refuse {program} with the feature {feature}")
            if expected not in check_program(program, build(cargo, program, *workspace, "--target-dir", str(copy / "target"))):
                missed.append(f"check_programs.py does not refuse {program} with the feature {feature}")
            manifest.write_text(text, encoding="utf-8")
    return missed


if __name__ == "__main__":
    sys.exit(run(check, "Every wrong program is refused."))
