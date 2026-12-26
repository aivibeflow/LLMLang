"""Matched service pairs. Record raw endpoint bytes independently of service replies."""
import errno
import json
import os
from pathlib import Path
import select
import stat
import subprocess
import sys
import termios
import tty
from pin import provenance


def closed(fd):
    try:
        os.fstat(fd)
    except OSError as exc:
        return exc.errno == errno.EBADF
    return False


def run(unit, policy, payloads, cfg, meta):
    children, events, descriptors = [], [], []

    def memory(name):
        fd = os.memfd_create(name)
        descriptors.append(fd)
        return fd

    def start(role, kind, out=-1, store=-1):
        fds = tuple(f for f in (out, store) if f >= 0)
        p = subprocess.Popen([sys.executable, "-B", "worker.py", role, unit, kind,
                              str(out), str(store), str(cfg["checkpoint_after"])],
                             stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                             pass_fds=fds, text=True)
        children.append(p)
        events.append(["start", role, kind, p.pid, len(fds)])
        return p

    def send(p, text):
        p.stdin.write(text + "\n")
        p.stdin.flush()
        events.append(["to", p.pid, text])

    def read(p):
        line = p.stdout.readline()
        events.append(["from", p.pid, line])
        if not line.endswith("\n"):
            raise RuntimeError("missing reply")
        return line[:-1]

    def settle(p):
        pipe = [p.stdin.fileno(), p.stdout.fileno()]
        p.stdin.close()
        code = p.wait(timeout=2)
        extra = p.stdout.read()
        p.stdout.close()
        events.append(["exit", p.pid, code, extra, [closed(f) for f in pipe]])

    try:
        store = memory("recovery")
        if unit == "counter":
            output = authoritative = memory("counter")
            os.ftruncate(output, 8)
            events.append(["counter", os.pread(output, 4096, 0).hex()])
        else:
            master, output = os.openpty()
            descriptors.extend([master, output])
            tty.setraw(output)
            events.append(["tty", stat.S_ISCHR(os.fstat(output).st_mode),
                           os.isatty(output), bool(termios.tcgetattr(output)[1] & termios.OPOST)])
            authoritative = memory("receiver")
        old = start("source", policy, output, store if policy in ("journal", "checkpoint") else -1)
        new = start("target", policy) if policy == "replica" else None
        for i, payload in enumerate(payloads, 1):
            send(old, f"OP {i} {payload}")
            if policy == "replica":
                update = read(old)
                if i <= cfg["replicate_through"]:
                    send(new, update)
                    read(new)
                else:
                    events.append(["withheld", update])
            read(old)
            if unit == "counter":
                events.append(["counter", os.pread(output, 4096, 0).hex()])
            else:
                buf = b""
                while len(buf) < len(payload) + 1:
                    if not select.select([master], [], [], 1)[0]:
                        raise TimeoutError("tty input")
                    data = os.read(master, 4096)
                    if not data:
                        raise EOFError("tty input")
                    buf += data
                events.append(["peer", buf.hex()])
                if os.write(authoritative, buf) != len(buf):
                    raise RuntimeError("receiver spool")
            events.append(["store", os.pread(store, 4096, 0).hex()])
        if policy == "migration":
            send(old, "QUIESCE")
            legacy = read(old)
            strict = start("target", "strict")
            send(strict, "IMPORT " + legacy)
            if read(strict) != "INCOMPATIBLE":
                raise RuntimeError("unexpected admission")
            settle(strict)
            send(old, "RESUME")
            read(old)
            send(old, "QUIESCE")
            snapshot = read(old)
            converted = json.dumps({"unit": unit, "value": int(snapshot.split(":")[1])},
                                   separators=(",", ":"), sort_keys=True)
            new = start("target", policy)
            send(new, "IMPORT " + converted)
            if read(new) != "STAGED":
                raise RuntimeError("staging")
            send(old, "RETIRE")
            read(old)
        else:
            send(old, "CRASH")
        settle(old)
        events.append(["boundary", os.pread(authoritative, 4096, 0).hex()])
        if new is None:
            fd = {"rebuild": authoritative, "checkpoint": store, "journal": store}.get(policy, -1)
            new = start("target", policy, store=fd)
        send(new, "PUBLISH")
        read(new)
        send(new, "QUOTE " + str(cfg["query_delta"]))
        read(new)
        send(new, "END")
        settle(new)
        events.append(["final", os.pread(authoritative, 4096, 0).hex(),
                       os.pread(store, 4096, 0).hex()])
        if unit == "tty":
            events.append(["extra", bool(select.select([master], [], [], 0)[0])])
    finally:
        for p in children:
            if p.poll() is None:
                p.kill()
                p.wait(timeout=2)
            p.stdin.close()
            p.stdout.close()
        for fd in descriptors:
            os.close(fd)
        events.append(["closed", [closed(fd) for fd in descriptors]])
        print(json.dumps(dict(meta, unit=unit, policy=policy, events=events)), flush=True)


if __name__ == "__main__":
    meta = provenance()
    cfg = json.loads(Path("fixture.json").read_text())
    for unit, payloads in cfg["subjects"].items():
        for policy in cfg["policies"]:
            run(unit, policy, payloads, cfg, meta)
