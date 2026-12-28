#!/usr/bin/env python3
"""times.py TFBLINK LISTS FOLDER...   the middle of seven runs of each command, start and reading included, over all folders at once."""
import gzip, os, subprocess, sys, time
tool, lists, folders = sys.argv[1], sys.argv[2], sys.argv[3:]; slow = []
files = [os.path.join(d, f) for top in folders for d, _, l in os.walk(top) for f in l if f.endswith(".tf")]
print("%d files, %d lines; program %d bytes, packed %d; lists %d bytes" % (len(files), sum(open(f, "rb").read().count(b"\n") for f in files), os.path.getsize(tool), len(gzip.compress(open(tool, "rb").read(), 9)), os.path.getsize(lists)))
for args, limit in ((["versions"], 1), (["history", "aws_instance"], 1), (["check", "--version", "6.75.0"], 1), (["upgrade", "6.75.0", "--from", "5.100.0"], 1), (["upgrade", "6.75.0", "--from", "4.67.0"], 1), (["patch", "6.75.0", "--from", "5.100.0"], 2), (["range", "--version", "6.75.0"], 3)):
    t = []
    for _ in range(7):
        b = time.monotonic(); r = subprocess.run([tool] + args + ([] if args[0] in ("versions", "history") else folders), stdout=subprocess.DEVNULL, stderr=subprocess.PIPE); t.append(time.monotonic() - b)
    text = " ".join(args); print("%-40s %7.3f s   code %d %s" % (text, sorted(t)[3], r.returncode, r.stderr.decode()[:200] if r.returncode > 1 else ""))
    if sorted(t)[3] > limit: slow.append("%s takes %.1f s" % (text, sorted(t)[3]))
    if r.returncode > 1: slow.append("%s ends with %d" % (text, r.returncode))
print("RESULT " + ("bad: " + ", ".join(slow) if slow else "ok")); sys.exit(1 if slow else 0)
