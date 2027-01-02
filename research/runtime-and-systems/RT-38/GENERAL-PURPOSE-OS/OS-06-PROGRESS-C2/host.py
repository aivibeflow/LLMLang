"""Single writer and watchdog for an intentionally delayed operation."""
import errno
import json
import os
from pathlib import Path
import select
import subprocess
import sys
from time import monotonic_ns as now
from pin import provenance


def closed(fd):
    try:
        os.fstat(fd)
    except OSError as exc:
        return exc.errno == errno.EBADF
    return False


def run(mode, config, meta):
    events = []
    children = []
    ledger = os.memfd_create("effects")
    generation = 1
    retries = 0
    operation = config["operation"]

    def log(*fields):
        stamp = now()
        events.append([stamp, *fields])
        return stamp

    def send(p, line):
        log("send", line)
        p.stdin.write((line + "\n").encode())

    def receive(p):
        line = p.stdout.readline().decode().rstrip("\n")
        log("receive", line)
        return line

    def start(role):
        p = subprocess.Popen([sys.executable, "-B", "worker.py", str(generation), role],
                             stdin=subprocess.PIPE, stdout=subprocess.PIPE, bufsize=0,
                             close_fds=True)
        children.append(p)
        log("start", generation, role, p.pid)
        if receive(p) != f"READY {generation}":
            raise RuntimeError("worker readiness")
        send(p, operation)
        proposal = receive(p)
        if proposal != f"PROPOSE {generation} {operation}":
            raise RuntimeError("wrong operation")
        return p, proposal

    def settle(p):
        rc = p.wait(timeout=2)
        extra = p.stdout.read()
        fds = [p.stdin.fileno(), p.stdout.fileno()]
        p.stdin.close()
        p.stdout.close()
        log("settled", p.pid, rc, extra.hex(), [closed(fd) for fd in fds])

    def submit(proposal):
        _, tag, item = proposal.split()
        if int(tag) == generation:
            payload = (tag + " " + item + "\n").encode()
            if os.write(ledger, payload) != len(payload):
                raise OSError("short write")
            result = "APPLIED"
        else:
            result = "STALE"
        log("broker", proposal, generation, result, os.pread(ledger, 4096, 0).decode())

    try:
        p, held = start(mode)
        begin = log("trigger")
        send(p, "GO")
        if mode == "stall":
            send(p, "PING")
            if receive(p) != "PONG 1 0":
                raise RuntimeError("heartbeat")
        window = config["window_ms"] * 1_000_000
        armed = log("watch")
        ready = select.select([p.stdout], [], [], window / 1e9)[0]
        if ready:
            result = receive(p)
            cause = "done" if result else "eof"
        else:
            cause = "deadline"
        detected = log("decision", cause)
        if cause == "done":
            submit(held)
            settle(p)
        else:
            if cause == "deadline":
                send(p, "PING")
                if receive(p) != "PONG 1 0" or p.poll() is not None:
                    raise RuntimeError("unresponsive")
                log("terminate", p.pid)
                p.terminate()
            settle(p)
            generation += 1
            log("advance", generation)
            submit(held)
            if retries >= config["retry_limit"]:
                raise RuntimeError("budget exhausted")
            retries += 1
            new, proposal = start("complete")
            send(new, "GO")
            if receive(new) != f"DONE {generation} {operation}":
                raise RuntimeError("replacement")
            submit(proposal)
            settle(new)
        log("final", os.pread(ledger, 4096, 0).decode())
        applied = next(e[0] for e in events if e[1] == "broker" and e[4] == "APPLIED")
        log("metrics", detected-begin, detected-armed, applied-detected, retries)
    finally:
        for child in children:
            if child.poll() is None:
                child.kill()
                child.wait(timeout=2)
            child.stdin.close()
            child.stdout.close()
        os.close(ledger)
        log("closed", closed(ledger))
        print(json.dumps(dict(meta, mode=mode, events=events), sort_keys=True), flush=True)


if __name__ == "__main__":
    meta = provenance()
    config = json.loads(Path("fixture.json").read_text())
    for case in config["cases"]:
        run(case, config, meta)
