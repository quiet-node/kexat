"""Prove what Cargo does with a package that differs from its checksum. This file exists on a throwaway branch only and never reaches main.

Usage: prove_fetch.py CRATE LOCK
CRATE is a published package that Cargo has fetched, and LOCK the lock file that names it. A server on 127.0.0.1 lives as long as this program. It serves the line of the crates.io index for the package, and the package itself or a changed copy.
"""

import hashlib
import http.server
import io
import json
import os
import re
import subprocess
import sys
import tarfile
import tempfile
import threading
import tomllib
import urllib.request
from pathlib import Path


def index_path(name):
    """Return where a sparse index holds the file of a package, whose name has at least four characters."""
    return f"{name[:2]}/{name[2:4]}/{name}"


def contents(crate, name, version):
    """Print the files of the package, and stop when it has a build script, a macro or a dependency that is switched on."""
    with tarfile.open(fileobj=io.BytesIO(crate), mode="r:gz") as archive:
        for member in archive:
            print(f"  {member.size:>8} {json.dumps(member.name)}")
        names = archive.getnames()
        manifest = tomllib.loads(archive.extractfile(f"{name}-{version}/Cargo.toml").read().decode())
    tables = [manifest, *manifest.get("target", {}).values()]
    needed = [key for table in tables for kind in ("dependencies", "build-dependencies") for key, value in table.get(kind, {}).items() if not (isinstance(value, dict) and value.get("optional"))]
    build = manifest["package"].get("build", False)
    if needed or build or any(path.endswith("/build.rs") for path in names) or manifest.get("lib", {}).get("proc-macro"):
        sys.exit("::error::The package has a build script, a macro or a dependency.")
    print("No build script, no macro and no dependency that is switched on.")


def fetch(name, version, line, crate, checksum):
    """Fetch the package from a server of our own with a lock file that names this checksum, and return the exit code, the text of Cargo and whether the package was sent."""
    sent = []

    class Handler(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            pages = {"/index/config.json": json.dumps({"dl": f"http://127.0.0.1:{self.server.server_port}/crate"}).encode(), f"/index/{index_path(name)}": line, f"/crate/{name}/{version}/download": crate}
            body = pages.get(self.path)
            self.send_response(404 if body is None else 200)
            self.send_header("Content-Length", str(len(body or b"")))
            self.end_headers()
            self.wfile.write(body or b"")
            if body is crate:
                sent.append(self.path)

        def log_message(self, *_):
            pass

    with tempfile.TemporaryDirectory() as folder, http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
        threading.Thread(target=server.serve_forever, daemon=True).start()
        top, home = Path(folder, "top"), Path(folder, "home")
        (top / "src").mkdir(parents=True)
        home.mkdir()
        (top / "src/lib.rs").touch()
        (top / "Cargo.toml").write_text(f'[package]\nname = "proof"\nversion = "0.1.0"\nedition = "2024"\n\n[dependencies]\n{name} = {{ version = "={version}", default-features = false }}\n')
        (top / "Cargo.lock").write_text(f'version = 4\n\n[[package]]\nname = "proof"\nversion = "0.1.0"\ndependencies = [\n "{name}",\n]\n\n[[package]]\nname = "{name}"\nversion = "{version}"\nsource = "registry+https://github.com/rust-lang/crates.io-index"\nchecksum = "{checksum}"\n')
        (home / "config.toml").write_text(f'[source.crates-io]\nreplace-with = "proof"\n\n[source.proof]\nregistry = "sparse+http://127.0.0.1:{server.server_port}/index/"\n')
        env = {key: os.environ[key] for key in ("PATH", "HOME", "RUSTUP_HOME", "RUSTUP_TOOLCHAIN") if key in os.environ} | {"CARGO_HOME": str(home), "CARGO_TERM_COLOR": "never"}
        result = subprocess.run(["cargo", "fetch", "--locked"], cwd=top, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=120)
        server.shutdown()
        return result.returncode, result.stdout, bool(sent)


def prove(name, version, line, crate, checksum):
    """Check the three cases, each by the exit code, the text of Cargo and whether it asked for the package."""
    changed = crate[:-1] + bytes([crate[-1] ^ 1])
    other = ("1" if checksum[0] == "0" else "0") + checksum[1:]
    cases = (
        ("the published package", crate, checksum, 0, "Downloaded", True),
        ("one changed bit in the package", changed, checksum, 101, "failed to verify the checksum of", True),
        ("another checksum in the lock file", crate, other, 101, "changed between lock files", False),
    )
    failed = False
    for title, body, locked, code, text, asked in cases:
        found = fetch(name, version, line, body, locked)
        good = found[0] == code and text in found[1] and found[2] == asked
        failed |= not good
        print(f"{'As expected' if good else '::error::Not as expected'}: {title}: exit code {found[0]}, package sent: {found[2]}, Cargo said:\n{found[1]}")
    return failed


def main():
    """Check the package that Cargo fetched and run the cases with it."""
    path, lock = Path(sys.argv[1]), tomllib.loads(Path(sys.argv[2]).read_text())
    name, version = re.fullmatch(r"(.+)-([0-9]+\.[0-9]+\.[0-9]+)\.crate", path.name).groups()
    checksum = next(package["checksum"] for package in lock["package"] if (package["name"], package["version"]) == (name, version))
    crate = path.read_bytes()
    if hashlib.sha256(crate).hexdigest() != checksum:
        sys.exit("::error::The fetched package does not have the checksum of the lock file.")
    print(f"{path.name}: SHA-256 {checksum}, as in the lock file. It holds:")
    contents(crate, name, version)
    with urllib.request.urlopen(f"https://index.crates.io/{index_path(name)}", timeout=30) as answer:
        lines = answer.read().splitlines(keepends=True)
    line = next(line for line in lines if json.loads(line)["vers"] == version)
    sys.exit(prove(name, version, line, crate, checksum))


if __name__ == "__main__":
    main()
