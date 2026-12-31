"""Prove what the comparison of the dependencies finds when the index says something else than the package. This file exists on a throwaway branch only and never reaches main.

Usage: prove_index.py CHECK
CHECK is check_fetched.py. All packages here are made up. A server on 127.0.0.1 lives as long as this program and serves them with an index that is true in the first case and false in the others. Cargo resolves and fetches, and nothing is compiled.
"""

import hashlib
import http.server
import io
import json
import os
import subprocess
import sys
import tarfile
import tempfile
import threading
from pathlib import Path

FALSE = "proof-top 1.0.0: Cargo gives this package other dependencies than its own manifest names"
TRUE = {"name": "proof-dep", "req": "^1.0.0", "features": [], "optional": False, "default_features": True, "target": None, "kind": "normal"}
OTHER = TRUE | {"name": "proof-other"}
# The manifest of proof-top always names proof-dep as a normal dependency for every system.
CASES = (
    ("the index says what the manifest says", [TRUE], True),
    ("another kind", [TRUE | {"kind": "build"}], False),
    ("another system", [TRUE | {"target": "cfg(windows)"}], False),
    ("another name in the code", [TRUE | {"name": "renamed", "package": "proof-dep"}], False),
    ("another package", [OTHER], False),
    ("one package more", [TRUE, OTHER], False),
    ("one package less", [], False),
)


def crate(name, dependencies):
    """Return a made-up package in the form in which crates.io serves one."""
    files = {"Cargo.toml": f'[package]\nname = "{name}"\nversion = "1.0.0"\nedition = "2021"\n\n[lib]\npath = "src/lib.rs"\n\n[dependencies]\n{dependencies}', "src/lib.rs": ""}
    buffer = io.BytesIO()
    with tarfile.open(fileobj=buffer, mode="w:gz") as archive:
        for path, text in files.items():
            entry = tarfile.TarInfo(f"{name}-1.0.0/{path}")
            entry.size = len(text)
            archive.addfile(entry, io.BytesIO(text.encode()))
    return buffer.getvalue()


CRATES = {"proof-top": crate("proof-top", 'proof-dep = "1.0.0"\n'), "proof-dep": crate("proof-dep", ""), "proof-other": crate("proof-other", "")}


def run(dependencies, check):
    """Resolve and fetch with this index line for proof-top, and return the result of the comparison."""

    class Handler(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            pages = {"/index/config.json": json.dumps({"dl": f"http://127.0.0.1:{self.server.server_port}/crate"}).encode()}
            for name, body in CRATES.items():
                line = {"name": name, "vers": "1.0.0", "deps": dependencies if name == "proof-top" else [], "cksum": hashlib.sha256(body).hexdigest(), "features": {}, "yanked": False}
                pages[f"/index/{name[:2]}/{name[2:4]}/{name}"] = json.dumps(line).encode() + b"\n"
                pages[f"/crate/{name}/1.0.0/download"] = body
            body = pages.get(self.path)
            self.send_response(404 if body is None else 200)
            self.send_header("Content-Length", str(len(body or b"")))
            self.end_headers()
            self.wfile.write(body or b"")

        def log_message(self, *_):
            pass

    with tempfile.TemporaryDirectory() as folder, http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        top, home = Path(folder, "top"), Path(folder, "home")
        (top / "src").mkdir(parents=True)
        home.mkdir()
        (top / "src/lib.rs").touch()
        (top / "Cargo.toml").write_text('[package]\nname = "proof"\nversion = "0.1.0"\nedition = "2024"\n\n[dependencies]\nproof-top = "=1.0.0"\n')
        (home / "config.toml").write_text(f'[source.crates-io]\nreplace-with = "proof"\n\n[source.proof]\nregistry = "sparse+http://127.0.0.1:{server.server_port}/index/"\n')
        env = {key: os.environ[key] for key in ("PATH", "HOME", "RUSTUP_HOME", "RUSTUP_TOOLCHAIN") if key in os.environ} | {"CARGO_HOME": str(home), "CARGO_TERM_COLOR": "never"}

        def cargo(*arguments):
            """Return what Cargo prints, and stop when it fails, since a false index alone makes no command of Cargo fail."""
            return subprocess.run(["cargo", *arguments], cwd=top, env=env, check=True, stdout=subprocess.PIPE, text=True, timeout=120).stdout

        cargo("generate-lockfile")
        cargo("fetch", "--locked")
        metadata = cargo("metadata", "--locked", "--offline", "--all-features", "--format-version", "1")
        server.shutdown()
        return subprocess.run([sys.executable, "-I", check, "graph"], input=metadata, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=60)


def main():
    """Run each case and check the exit code and the message."""
    failed = False
    for title, dependencies, passes in CASES:
        result = run(dependencies, sys.argv[1])
        good = result.returncode == 0 and FALSE not in result.stdout if passes else result.returncode == 1 and FALSE in result.stdout
        failed |= not good
        print(f"{'As expected' if good else '::error::Not as expected'}: {title}: exit code {result.returncode}, the comparison said:\n{result.stdout.replace('::error::', '  ')}", flush=True)
    sys.exit(failed)


if __name__ == "__main__":
    main()
