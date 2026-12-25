"""Redirect the large stream, then exec so wait4 still measures the exporter."""

import os, sys

with open(sys.argv[1], "xb") as f:
    os.dup2(f.fileno(), 1)
os.execvp("leanexport", ["leanexport", "Main", "--", *sys.argv[2:]])
