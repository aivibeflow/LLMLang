"""One supervisor. No ledger reads until both service processes have exited."""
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


def run(cut, cfg, meta):
    reader, writer = os.pipe()
    children, events = [], []

    def log(*args):
        stamp = now()
        events.append([stamp, *args])
        return stamp

    def start(role):
        p = subprocess.Popen([sys.executable, "-B", "worker.py", str(writer), role],
                             pass_fds=(writer,), stdin=subprocess.PIPE,
                             stdout=subprocess.PIPE, bufsize=0)
        children.append(p)
        log("start", role, p.pid)
        return p

    def send(p, line):
        data = (line + "\n").encode()
        if p.stdin.write(data) != len(data):
            raise RuntimeError("short request")
        log("send", p.pid, line)

    def receive(p):
        line = p.stdout.readline().decode()
        log("receive", p.pid, line)
        return line

    def settle(p):
        fds = [p.stdin.fileno(), p.stdout.fileno()]
        p.stdin.close()
        rc = p.wait(timeout=2)
        extra = p.stdout.read()
        p.stdout.close()
        log("settled", p.pid, rc, extra.hex(), [closed(f) for f in fds])

    try:
        first = start(cut)
        send(first, cfg["original"])
        delayed = receive(first).removesuffix("\n")
        trigger = log("trigger")
        send(first, "GO")
        response = receive(first)
        confirmed = response == "ACK K7\n"
        if confirmed:
            if receive(first):
                raise RuntimeError("extra output")
        if response == "BUSY\n":
            log("armed")
            if select.select([first.stdout], [], [], cfg["window_ms"]/1000)[0]:
                raise RuntimeError("unexpected progress")
            detected = log("decision", "deadline")
            log("terminate", first.pid)
            first.terminate()
        else:
            detected = log("decision", "eof")
        settle(first)
        second = start("replacement")
        if receive(second) != "READY 2\n":
            raise RuntimeError("readiness")
        send(second, delayed)
        receive(second)
        retries = 0
        if confirmed:
            log("outcome", "CONFIRMED")
        else:
            for _ in range(2):
                if retries >= cfg["retry_limit"]:
                    log("limit", retries)
                    break
                retries += 1
                send(second, "RESOLVE 2 K7")
                log("outcome", receive(second).strip())
        send(second, cfg["fresh"])
        if receive(second) != "ACK B8\n":
            raise RuntimeError("fresh operation")
        restored = events[-1][0]
        settle(second)
        os.close(writer)
        log("writer", closed(writer))
        writer = None
        with os.fdopen(reader, "rb", closefd=False) as stream:
            log("effects", stream.read().decode())
        log("metrics", detected-trigger, restored-detected, retries)
    finally:
        for p in children:
            if p.poll() is None:
                p.kill()
                p.wait(timeout=2)
            p.stdin.close()
            p.stdout.close()
        if writer is not None:
            os.close(writer)
        os.close(reader)
        log("reader", closed(reader))
        print(json.dumps(dict(meta, cut=cut, events=events)), flush=True)


if __name__ == "__main__":
    metadata = provenance()
    fixture = json.loads(Path("fixture.json").read_text())
    for case in fixture["cuts"]:
        run(case, fixture, metadata)
