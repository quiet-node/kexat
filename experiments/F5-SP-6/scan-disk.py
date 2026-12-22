#!/usr/bin/env python3
"""Throwaway spike code for F5/SP-6: looks for key material in files.

Usage: scan-disk.py STARTED PATH... with one text per line on standard input. The first text is a canary that is known to be in one file. The other texts are key material and are never printed. A line of 64 hexadecimal digits is also searched as 32 raw bytes.

Only regular files of the calling user are read. A file or directory that cannot be read counts as unreadable when it changed after STARTED (seconds since 1970); an older one cannot hold a key of this run.
"""

import mmap
import os
import re
import stat
import sys


def main():
    started = int(sys.argv[1])
    texts = [line.rstrip(b"\n") for line in sys.stdin.buffer]
    if len(texts) < 2 or any(len(text) < 20 for text in texts):
        sys.exit("scan-disk: the texts to look for are missing")
    canary, secrets = texts[0], texts[1:]
    secrets += [bytes.fromhex(text.decode()) for text in secrets if re.fullmatch(rb"[0-9a-f]{64}", text)]
    counts = {"files": 0, "canary": 0, "secret": 0, "unreadable": 0}

    def unreadable(error):
        if isinstance(error, NotADirectoryError):
            # A path given as a file: scan() has read it already.
            return
        try:
            recent = os.lstat(error.filename).st_ctime >= started
        except FileNotFoundError:
            return
        except OSError:
            recent = True
        if recent:
            counts["unreadable"] += 1
            print("unreadable:", error.filename)

    def scan(path):
        try:
            status = os.lstat(path)
            if not stat.S_ISREG(status.st_mode) or status.st_uid != os.getuid() or status.st_size == 0:
                return
            with open(path, "rb") as file, mmap.mmap(file.fileno(), 0, access=mmap.ACCESS_READ) as content:
                counts["files"] += 1
                if content.find(canary) != -1:
                    counts["canary"] += 1
                if any(content.find(secret) != -1 for secret in secrets):
                    counts["secret"] += 1
                    print("key material found in:", path)
        except OSError as error:
            error.filename = path
            unreadable(error)
        except ValueError:
            # The file became empty between the two calls.
            return

    for root in sys.argv[2:]:
        scan(root)
        for directory, _, names in os.walk(root, onerror=unreadable):
            for name in names:
                scan(os.path.join(directory, name))
    print("texts=%d" % len(texts), " ".join("%s=%d" % item for item in counts.items()))


if __name__ == "__main__":
    main()
