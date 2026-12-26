"""Private broker for the frozen two-client schedule."""
import errno
import fcntl
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
from time import monotonic_ns
from pin import provenance


def closed(fd):
    try:
        os.fstat(fd)
    except OSError as exc:
        return exc.errno == errno.EBADF
    return False


def run(mode, case, cfg, meta):
    events, children, owned = [], [], set()

    def log(*fields):
        events.append([monotonic_ns(), *fields])

    def own(fd):
        owned.add(fd)
        return fd

    def release(fd):
        os.close(fd)
        owned.remove(fd)
        return closed(fd)

    def spawn(name, args, fds=()):
        child = subprocess.Popen(args, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                 pass_fds=fds, cwd=tmp if mode == "linux" else None)
        children.append(child)
        log("start", name, child.pid)
        return child

    def reap(name, p):
        pipes = [p.stdin.fileno(), p.stdout.fileno()]
        p.stdin.close()
        status = p.wait(timeout=2)
        extra = p.stdout.read()
        p.stdout.close()
        log("exit", name, p.pid, status, extra.hex(), [closed(n) for n in pipes])

    def put(p, obj):
        p.stdin.write((json.dumps(obj)+"\n").encode())
        p.stdin.flush()

    def get(p):
        return json.loads(p.stdout.readline())

    def rebind():
        alternate.replace(path)
        log("bind", 2, path.stat().st_ino)

    def direct():
        program = tmp/"reader"
        program.write_bytes(image)
        program.chmod(0o700)
        pair = [spawn(i, [str(program)]) for i in range(2)]
        for i, p in enumerate(pair):
            log("barrier", i, p.stdout.read(32).hex())
        rebind()
        for i, p in enumerate(pair):
            p.stdin.write(struct.pack("<q", cfg["offsets"][i]))
            p.stdin.flush()
        for i, p in enumerate(pair):
            log("stdout", i, p.stdout.read(96).hex())
            reap(i, p)

    def matrix():
        pair = [spawn(i, [sys.executable, "-B", "client.py", mode, str(off)])
                for i, off in enumerate(cfg["offsets"])]
        tables = [{}, {}]
        requests, slots, final = {}, {}, {}
        generation, version, rights, failure = 41, 1, "R", None

        def drive(i):
            p, table = pair[i], tables[i]
            while True:
                msg = get(p)
                op, *args = msg
                if op == "done":
                    log("done", i, args[0], len(table))
                    reap(i, p)
                    return
                fd = args[0]
                if op == "open":
                    if args != [cfg["path"], 0]:
                        raise ValueError(msg)
                    handle = own(os.open(path, os.O_RDONLY))
                    table[3] = handle
                    log("open", i, msg, 3, 10*version+i, version, os.fstat(handle).st_ino,
                        fcntl.fcntl(handle, fcntl.F_GETFL) & os.O_ACCMODE)
                    reply = [3, ""]
                elif op == "dup":
                    table[4] = own(os.dup(table[fd]))
                    reply = [4, ""]
                    log("dup", i, fd, 4, os.fstat(table[4]).st_ino)
                elif op == "close":
                    log("close", i, fd, release(table.pop(fd)))
                    reply = [0, ""]
                elif op == "read":
                    if fd not in table:
                        reply, pos = [-errno.EBADF, ""], None
                    else:
                        pos = os.lseek(table[fd], 0, os.SEEK_CUR)
                        if version == 2 and pos == 1 and failure:
                            reply = [-errno.EIO, ""]
                        else:
                            data = os.read(table[fd], args[1])
                            reply = [len(data), data.decode()]
                    log("read", i, msg, pos, reply)
                elif op == "pread":
                    req = "q"+str(i)
                    item = [req, 10+i, 1, rights, args[2], args[1]]
                    log("submit", i, msg, item, os.lseek(table[fd], 0, os.SEEK_CUR))
                    requests[i] = item
                    return
                else:
                    raise ValueError(msg)
                put(p, reply)

        for i in pair_ids:
            drive(i)
        capacity = 1 if case == "full" else 2
        pending = set()
        for i in pair_ids:
            if len(pending) == capacity:
                log("refused", i, "FULL")
                final[i] = [-errno.EAGAIN, ""]
            else:
                pending.add(i)
                frame = own(os.memfd_create("read-slot"))
                slots["q"+str(i)] = [tables[i][4 if mode == "elf" else 3], frame]
                log("lease", i, os.fstat(frame).st_ino)

        def open_server():
            p = spawn("g"+str(generation), [sys.executable, "-B", "server.py",
                      str(generation), json.dumps(slots)], tuple(n for pair in slots.values() for n in pair))
            for i in sorted(pending):
                put(p, ["submit", *requests[i]])
                log("server", get(p))
            return p

        def end_server(p, how):
            put(p, [how])
            reap("g"+str(generation), p)

        def finish(i):
            req = requests[i][0]
            put(server, ["finish", req])
            packet = get(server)
            data = os.pread(slots[req][1], 1, 0)
            if data.hex() != packet[-1]:
                raise RuntimeError("frame mismatch")
            log("publish", i, packet, data.hex())
            return packet

        def admit(i, packet):
            if packet[1] != generation:
                log("drop", i, "STALE", packet)
            elif i not in pending:
                log("drop", i, "CANCELLED", packet)
            elif packet[2:-1] != requests[i] or rights != "R" or failure:
                raise RuntimeError("invalid completion")
            else:
                pending.remove(i)
                final[i] = [1, bytes.fromhex(packet[-1]).decode()]
                log("accept", i, packet)

        server = open_server()
        rebind()
        version = 2
        if case in ("early", "late", "purge", "revoke", "failed", "repeat"):
            held = finish(0) if case == "late" else None
            end_server(server, "crash")
            server = None
            generation += 1
            if case == "purge":
                os.truncate(anchor, 0)
                failure = "LOST"
            elif case == "revoke":
                rights, failure = "-", "REVOKED"
            elif case == "failed":
                try:
                    (tmp/"missing-route").read_bytes()
                except FileNotFoundError as exc:
                    log("restore", exc.errno)
                    failure = "RESTORE_FAILED"
            log("route", generation, rights, failure, anchor.stat().st_size)
            if not failure:
                server = open_server()
                if held:
                    admit(0, held)
                if case == "repeat":
                    end_server(server, "crash")
                    server = None
                    failure = "EXHAUSTED"
                    log("limit", 1)
            if failure:
                for i in sorted(pending):
                    log("error", i, failure)
                    final[i] = [-errno.EIO, ""]
                pending.clear()
        if case == "cancel":
            pending.remove(0)
            final[0] = [-errno.ECANCELED, ""]
            log("cancel", 0)
            admit(0, finish(0))
        order = [1, 0] if case == "reverse" else [0, 1]
        for i in order:
            if i in pending:
                admit(i, finish(i))
        if server:
            end_server(server, "stop")
        for req, (_, frame) in slots.items():
            log("release", req, release(frame))
        slots.clear()
        for i in order:
            pos = os.lseek(tables[i][3], 0, os.SEEK_CUR)
            log("refusal" if case == "full" and i == 1 else "settle", i, final[i], pos)
            put(pair[i], final.pop(i))
        for i in order:
            drive(i)
        log("balance", len(pending), len(slots), len(final), sum(map(len, tables)))

    pair_ids = range(2)
    try:
        with tempfile.TemporaryDirectory(dir="/workspace/scratch") as directory:
            tmp = Path(directory)
            path, alternate, anchor = tmp/cfg["path"], tmp/"next", tmp/"old"
            path.parent.mkdir()
            path.write_bytes(cfg["versions"][0].encode())
            os.link(path, anchor)
            alternate.write_bytes(cfg["versions"][1].encode())
            log("bind", 1, path.stat().st_ino)
            if mode == "linux":
                direct()
            else:
                matrix()
            log("store", anchor.read_bytes().hex(), path.read_bytes().hex())
        log("cleanup", not tmp.exists(), len(owned), sum(p.poll() is None for p in children))
    finally:
        for p in children:
            if p.poll() is None:
                p.kill()
                p.wait(timeout=2)
            p.stdin.close()
            p.stdout.close()
        for fd in list(owned):
            release(fd)
        print(json.dumps(dict(meta, mode=mode, case=case, events=events)), flush=True)


if __name__ == "__main__":
    meta = provenance()
    cfg = json.loads(Path("fixture.json").read_text())
    image = bytes.fromhex(Path("reader.hex").read_text())
    meta["elf"] = hashlib.sha256(image).hexdigest()
    if meta["elf"] != "6a6391b6c50705b5d1cdcb6d2c319577253fa1fe02fd638ebe7da7672a0a24d1":
        raise SystemExit("wrong ELF")
    for mode in cfg["profiles"]:
        for case in cfg["cases"]:
            run(mode, case, cfg, meta)
    run("linux", "normal", cfg, meta)
