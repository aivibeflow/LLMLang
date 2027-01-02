"""Forward the existing Z3 protocol and set a fixture-only numeric resource limit."""
import json
import os
from pathlib import Path
import subprocess
import sys

SENTINEL = "llmlang-response-end"
setting = Path(os.environ["LLMLANG_RESOURCE_TEST_SETTING"])
events = Path(os.environ["LLMLANG_RESOURCE_TEST_EVENTS"])

with subprocess.Popen([os.environ["LLMLANG_RESOURCE_TEST_Z3"], *sys.argv[1:]],
                      stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as solver:
    with events.open("a", encoding="utf-8", buffering=1) as log:
        def record(value):
            print(json.dumps(value, sort_keys=True), file=log)

        record({"event": "spawn", "pid": solver.pid})
        original, provided, active_limit = [], [], None
        for raw in sys.stdin:
            command = raw.rstrip("\n")
            original.append(command)
            if command == "(check-sat)":
                active_limit = int(setting.read_text())
                option = f"(set-option :rlimit {active_limit})"
                provided.append(option)
                print(option, file=solver.stdin)
            provided.append(command)
            print(command, file=solver.stdin)
            if command != '(echo "llmlang-response-end")':
                continue
            solver.stdin.flush()
            response = []
            for line in solver.stdout:
                value = line.rstrip("\n")
                if value == SENTINEL:
                    break
                response.append(value)
            else:
                raise RuntimeError("Z3 closed before the protocol sentinel")
            record({"event": "transaction", "pid": solver.pid, "request": original, "forwarded": provided,
                    "response": response, "rlimit": active_limit})
            for line in response:
                print(line)
            print(SENTINEL, flush=True)
            original, provided, active_limit = [], [], None
    solver.stdin.close()
