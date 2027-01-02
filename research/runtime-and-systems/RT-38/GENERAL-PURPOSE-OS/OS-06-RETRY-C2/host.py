"""Relay a fixed loss schedule. Read the kernel counter only after settlement."""
import errno
import json
import os
from pathlib import Path
import subprocess
import sys
from pin import provenance


def closed(fd):
    try:
        os.fstat(fd)
    except OSError as exc:
        return exc.errno == errno.EBADF
    return False


def run(policy, cuts, config, meta):
    counter = os.eventfd(0, os.EFD_NONBLOCK | os.EFD_CLOEXEC)
    trace = []
    children = []

    def start(role, argument, fds):
        p = subprocess.Popen([sys.executable, "-B", "worker.py", role, policy, str(argument)],
                             pass_fds=fds, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                             text=True)
        children.append(p)
        trace.append(["start", role, p.pid])
        return p

    def send(p, line):
        p.stdin.write(line + "\n")
        p.stdin.flush()
        trace.append(["to", p.pid, line])

    def receive(p):
        line = p.stdout.readline()
        trace.append(["from", p.pid, line])
        if not line.endswith("\n"):
            raise RuntimeError("incomplete line")
        return line[:-1]

    def settle(p):
        fds = [p.stdin.fileno(), p.stdout.fileno()]
        p.stdin.close()
        status = p.wait(timeout=2)
        extra = p.stdout.read()
        p.stdout.close()
        trace.append(["settled", p.pid, status, extra, [closed(fd) for fd in fds]])

    def drain():
        try:
            return os.eventfd_read(counter)
        except BlockingIOError as exc:
            if exc.errno != errno.EAGAIN:
                raise
            return "EAGAIN"

    try:
        server = start("service", counter, (counter,))
        client = start("client", config["limit"], ())
        send(client, config["request"])
        for cut in cuts.split(","):
            request = receive(client)
            trace.append(["cut", cut])
            reply = "UNKNOWN"
            if cut != "request":
                send(server, request)
                action, ack = receive(server).split(" ", 1)
                if cut == "pass":
                    reply = ack
            send(client, reply)
        receive(client)
        settle(client)
        settle(server)
        trace.append(["counter", drain(), drain()])
    finally:
        for p in children:
            if p.poll() is None:
                p.kill()
                p.wait(timeout=2)
            p.stdin.close()
            p.stdout.close()
        os.close(counter)
        trace.append(["closed", closed(counter)])
        print(json.dumps(dict(meta, policy=policy, cuts=cuts, trace=trace)), flush=True)


if __name__ == "__main__":
    meta = provenance()
    config = json.loads(Path("fixture.json").read_text())
    for policy, cuts in config["cases"]:
        run(policy, cuts, config, meta)
