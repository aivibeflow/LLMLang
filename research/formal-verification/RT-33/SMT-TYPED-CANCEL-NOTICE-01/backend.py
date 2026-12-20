"""Forward original SMT-LIB and hold only the first actual response."""
import json
import os
from pathlib import Path
import subprocess
import sys
import time

root = Path(os.environ["LLMLANG_NOTICE_TEST"])
solver_path = os.environ["LLMLANG_NOTICE_Z3"]
if "-version" in sys.argv[1:]:
    os.execv(solver_path, [solver_path, *sys.argv[1:]])

sentinel = "llmlang-response-end"
commands = []
with subprocess.Popen([solver_path, *sys.argv[1:]], stdin=subprocess.PIPE,
                      stdout=subprocess.PIPE, text=True) as solver:
    assert solver.stdin and solver.stdout
    with (root / "commands").open("a", buffering=1) as log:
        for line in sys.stdin:
            solver.stdin.write(line)
            commands.append(line.rstrip("\n"))
            if line.rstrip("\n") != '(echo "llmlang-response-end")':
                continue
            solver.stdin.flush()
            replies = []
            for value in solver.stdout:
                token = value.rstrip("\n")
                if token == sentinel:
                    break
                replies.append(token)
            else:
                raise RuntimeError("solver closed before the response sentinel")
            print(json.dumps({"wire": commands, "response": replies}), file=log)
            if "(check-sat)" in commands and not (root / "held").exists():
                decision = next(x for x in replies if x in ("sat", "unsat", "unknown"))
                (root / "held").write_text(decision)
                until = time.monotonic() + 8
                while not (root / "release").exists():
                    if time.monotonic() >= until:
                        raise TimeoutError("test did not release the selected solver response")
                    time.sleep(0.005)
            for value in replies:
                print(value)
            print(sentinel, flush=True)
            commands = []
    solver.stdin.close()
