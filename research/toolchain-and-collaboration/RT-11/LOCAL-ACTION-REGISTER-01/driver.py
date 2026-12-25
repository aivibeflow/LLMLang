#!/usr/bin/python3
import json, os, subprocess, sys
from pathlib import Path

root = Path(__file__).parent
env = {"PATH": "/usr/bin:/bin", "LC_ALL": os.environ["LC_ALL"]}
args = [os.environ["REAL"], *sys.argv[1:]]
(root / "capture").write_text(json.dumps(dict(
    cwd=os.getcwd(), env=env, args=args,
    staged={p.name:p.read_bytes().hex() for p in Path.cwd().glob("*.a")},
    source=Path("package.rs").read_text())))
sys.exit(subprocess.call(["/usr/bin/strace", "-f", "-yy", "-s", "16384",
                          "-e", "openat,execve", "-o", root/"trace", *args], env=env))
