"""Relay state, reap the source before promotion and independently sample both files."""
from contextlib import ExitStack
import json
import os
from pathlib import Path
import subprocess
import sys
from pin import provenance


def case(policy, task, queries, stack, meta):
    def memory(label):
        return stack.enter_context(os.fdopen(os.memfd_create(label), "r+b")).fileno()

    device, journal = memory("effects"), memory("journal")
    trace = []

    def sample():
        return [os.pread(fd, 4096, 0).decode() for fd in (device, journal)]

    def start(role):
        inherited = (device, journal) if policy == "journal" else (device,)
        proc = subprocess.Popen([sys.executable, "-B", "worker.py", role, policy,
                                 str(device), str(journal if policy == "journal" else -1)],
                                pass_fds=inherited, stdin=subprocess.PIPE,
                                stdout=subprocess.PIPE, text=True)
        stack.callback(cleanup, proc)
        trace.append(["start", role, proc.pid])
        return proc

    def receive(proc):
        line = proc.stdout.readline()
        if not line:
            return None
        event = json.loads(line)
        trace.append(["out", proc.pid, event])
        return event

    def send(proc, payload):
        trace.append(["in", proc.pid, payload])
        print(payload if isinstance(payload, str) else json.dumps(payload),
              file=proc.stdin, flush=True)

    def target():
        proc = start("successor")
        if receive(proc) != ["ready", proc.pid]:
            raise RuntimeError("successor not ready")
        return proc

    try:
        new = None if policy == "journal" else target()
        old = start("source")
        send(old, task)
        while (event := receive(old)) is not None:
            if event[0] in ("replicate", "transfer"):
                send(new, event)
                if receive(new)[0] != "staged":
                    raise RuntimeError("staging failed")
                send(old, "staged")
        trace.append(["exit", old.pid, old.wait(timeout=2), sample()])
        if new is None:
            new = target()
        send(new, ["promote", queries])
        while receive(new) is not None:
            pass
        trace.append(["exit", new.pid, new.wait(timeout=2), sample()])
    finally:
        print(json.dumps(dict(meta, policy=policy, task=task, queries=queries, trace=trace),
                         sort_keys=True), flush=True)


def cleanup(proc):
    if proc.poll() is None:
        proc.kill()
        proc.wait(timeout=2)
    proc.stdin.close()
    proc.stdout.close()


if __name__ == "__main__":
    meta = provenance()
    fixture = json.loads(Path("fixture.json").read_text())
    for policy in fixture["policies"]:
        for cut in fixture["cuts"]:
            with ExitStack() as stack:
                case(policy, dict(cut=cut, requests=fixture["requests"]),
                     [fixture["requests"][-1], fixture["conflict"]], stack, meta)
