"""The test vectors of the 0.1 layouts are what their program makes (ADR 0042, amendment of 2026-12-30).

The program in Vectors/0.1 is written from the ADR texts alone. Its command `check` makes every vector again, runs every
refusal and compares each byte with the stored files.
"""

import shutil
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

VECTORS = Path(__file__).resolve().parents[2] / "Vectors" / "0.1"
TIMEOUT_SECONDS = 60


def run_check(folder: Path) -> subprocess.CompletedProcess[str]:
    """Run the program of a folder in a process of its own, which writes no file."""
    return subprocess.run(
        [sys.executable, "-B", str(folder / "layouts.py"), "check"],
        capture_output=True, text=True, timeout=TIMEOUT_SECONDS, check=False,
    )


class LayoutVectorsTest(unittest.TestCase):
    """The stored vectors match the program, and a difference is found."""

    def test_every_vector_file_matches(self) -> None:
        """The program makes exactly the stored files, and each refusal is refused by its check."""
        result = run_check(VECTORS)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_a_difference_is_found(self) -> None:
        """A changed, a missing and an added file each turn the check red on their own and are named."""
        stored = (VECTORS / "key-file.json").read_bytes()
        changed = stored.replace(b"4b45584154", b"4b45584155", 1)
        self.assertNotEqual(changed, stored)
        for name, content, line in (
            ("key-file.json", changed, "key-file.json: differs"),
            ("anchor-mac.json", None, "anchor-mac.json: missing"),
            ("added.json", b"{}\n", "added.json: no layout"),
        ):
            with self.subTest(line), tempfile.TemporaryDirectory() as temporary:
                folder = Path(temporary) / "0.1"
                shutil.copytree(VECTORS, folder)
                if content is None:
                    (folder / name).unlink()
                else:
                    (folder / name).write_bytes(content)
                result = run_check(folder)
                self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
                self.assertEqual(result.stdout.splitlines(), [line])


if __name__ == "__main__":
    unittest.main()
