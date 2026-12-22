#!/usr/bin/env python3
"""Throwaway spike code for F5/SP-6: looks for key material in files.

Usage: scan-disk.py STARTED RECORD PATH... with one text per line on standard input. The first text is a canary that is known to be in one file. The other texts are key material and are never printed. A line of 64 hexadecimal digits is also searched as 32 raw bytes.

Only the content of regular files of the calling user is read; names and extended attributes are not searched. A PATH may be a symbolic link, but links below it are not followed. A PATH that does not exist is skipped.

A directory that cannot be listed counts as unreadable whatever its age, because its own change time says nothing about the files below it. The one exception: RECORD is the output of an earlier scan, or /dev/null, and a directory that it names as unreadable counts as unsearched. A regular file that cannot be read counts as unreadable when it changed after STARTED (seconds since 1970); an older one cannot hold a key of this run.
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
    if not all(sys.argv[2:]):
        sys.exit("scan-disk: a path is empty")
    with open(sys.argv[2]) as record:
        known = set(record.read().splitlines())
    canary, secrets = texts[0], texts[1:]
    secrets += [bytes.fromhex(text.decode()) for text in secrets if re.fullmatch(rb"[0-9a-f]{64}", text)]
    counts = {"files": 0, "unsearched": 0, "canary": 0, "secret": 0, "unreadable": 0}

    def unlistable(error):
        # A path that does not exist holds nothing, and scan() has handled a path given as a file.
        if not isinstance(error, (FileNotFoundError, NotADirectoryError)):
            line = "unreadable folder: %a" % error.filename
            counts["unsearched" if line in known else "unreadable"] += 1
            print(line)

    def scan(path):
        status = None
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
                    print("key material found in:", path, flush=True)
        except FileNotFoundError:
            return
        except OSError:
            if status is None or status.st_ctime >= started:
                counts["unreadable"] += 1
                print("unreadable file: %a" % path)
        except ValueError:
            # The file became empty between the two calls.
            return

    for root in map(os.path.realpath, sys.argv[3:]):
        scan(root)
        for directory, _, names in os.walk(root, onerror=unlistable):
            for name in names:
                scan(os.path.join(directory, name))
    print("texts=%d" % len(texts), " ".join("%s=%d" % item for item in counts.items()))


if __name__ == "__main__":
    main()
