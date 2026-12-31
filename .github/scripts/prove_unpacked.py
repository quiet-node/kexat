"""Prove that the check of the unpacked files stops at one byte more. This file exists on a throwaway branch only and never reaches main.

Usage: prove_unpacked.py HOME CHECK NAME, in the root folder of the checkout
HOME is the Cargo home after the fetch, CHECK the script check_fetched.py, and NAME the folder `name-version` of a package in it. Everything happens in a copy of the registry folder. Nothing is fetched or compiled.
"""

import shutil
import subprocess
import sys
import tempfile
from pathlib import Path


def main():
    """Check the unchanged copy and then the copy with one byte more, and stop unless each has the expected exit code and message."""
    home, check, name = Path(sys.argv[1]), sys.argv[2], sys.argv[3]
    with tempfile.TemporaryDirectory() as second:
        shutil.copytree(home / "registry", Path(second, "registry"))
        (folder,) = Path(second, "registry/src").iterdir()
        package, version = name.rsplit("-", 1)
        for changed, code, text in ((False, 0, "Check of the fetched packages passed."), (True, 1, f'::error::"{package} {version}: the unpacked files are not those of the published package"')):
            if changed:
                with open(folder / name / "src/lib.rs", "ab") as file:
                    file.write(b"\n")
            result = subprocess.run([sys.executable, "-I", check, str(folder)], capture_output=True, text=True, timeout=300)
            print(f"One byte more: {changed}. Exit code {result.returncode}. Output: {(result.stdout + result.stderr).strip().removeprefix('::error::')}")
            if result.returncode != code or result.stdout.strip() != text:
                sys.exit("::error::The check did not answer as expected.")


if __name__ == "__main__":
    main()
