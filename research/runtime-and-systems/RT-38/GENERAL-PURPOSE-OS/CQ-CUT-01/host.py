"""Linux completion queue. All IPC objects and workers belong to this invocation."""
import fcntl
import hashlib
import json
import mmap
import os
import platform
from pathlib import Path
import resource
import select
import socket
import struct
import subprocess
import sys
import traceback

HERE = Path(__file__).resolve().parent
FIX = json.loads((HERE / "cases.json").read_bytes())
N = FIX["capacity"]
START = FIX["start"]
SLOT = struct.Struct("<HHI")


def emit(kind, **row):
    print(json.dumps(dict(kind=kind, **row), separators=(",", ":")), flush=True)


def descriptors():
    live = []
    for entry in os.listdir("/proc/self/fd"):
        try:
            os.fstat(int(entry))
        except OSError as e:
            assert e.errno == 9
        else:
            live.append(int(entry))
    return sorted(live)


def close(fd):
    os.close(fd)
    try:
        os.fstat(fd)
    except OSError as e:
        return e.errno
    raise RuntimeError("still open")


def marker(generation, key):
    return struct.pack("<II", generation, key)


def transfer_row(fd):
    s = os.fstat(fd)
    value = os.pread(fd, 8, 0)
    try:
        os.pwrite(fd, b"!", 0)
    except OSError as error:
        denied = error.errno
    else:
        denied = 0
    return [s.st_dev, s.st_ino, s.st_size, value.hex(),
            fcntl.fcntl(fd, fcntl.F_GETFL) & os.O_ACCMODE, denied]


def send(sock, value):
    raw = json.dumps(value).encode()
    assert sock.send(raw) == len(raw)


def receive(sock):
    return json.loads(sock.recv(65536))


def worker(sock, ring, bell, gen, n, count, signals):
    packet, loans, flags, _ = socket.recv_fds(sock, 16, N)
    assert packet == marker(gen, n) and len(loans) == n and not flags & socket.MSG_CTRUNC
    send(sock, [os.getpid(), [transfer_row(fd) for fd in loans]])
    early = receive(sock)
    assert early == ["cancel", gen, n]
    send(sock, ["ack", gen, n, transfer_row(loans[-1])])
    assert receive(sock) == "publish"
    closed = []
    for key in range(n, n - count, -1):
        fd = loans[key - 1]
        observed = os.pread(fd, 8, 0)
        assert observed == marker(gen, key)
        closed.append([key, observed.hex(), close(fd)])
        cursor = ring[0]
        SLOT.pack_into(ring, 1 + SLOT.size * (cursor % N), gen, key, 2 if key == early[2] else 1)
        ring[0] = (cursor + 1) % 256
    send(sock, [closed, [transfer_row(fd) for fd in loans[:n - count]]])
    if count >= 2:
        assert receive(sock) == ["cancel", gen, n - 1]
        send(sock, ["late", gen, n - 1])
    assert receive(sock) == "release"
    if not signals:
        os._exit(23)
    for _ in range(signals):
        os.eventfd_write(bell, 1)
    send(sock, ["signalled", signals])
    assert receive(sock) == "stop"


def counter(bell):
    try:
        return os.eventfd_read(bell)
    except BlockingIOError as e:
        return ["empty", e.errno]


def batch(row, gen):
    name, n, count, signals = row
    baseline = descriptors()
    with mmap.mmap(-1, 1 + SLOT.size * N) as ring:
        ring[0] = START
        bell = os.eventfd(0, os.EFD_CLOEXEC | os.EFD_NONBLOCK)
        parent, peer = socket.socketpair(socket.AF_UNIX, socket.SOCK_SEQPACKET)
        pid = os.fork()
        if not pid:
            parent.close()
            try:
                worker(peer, ring, bell, gen, n, count, signals)
            except BaseException:
                traceback.print_exc()
                os._exit(71)
            os._exit(0)
        peer.close()
        parent.settimeout(5)
        live, offers, readers, sources = {}, [], [], []

        def offer(key):
            if key in live:
                return "duplicate"
            if len(live) == N:
                return "full"
            fd = os.memfd_create("cq-private")
            assert os.pwrite(fd, marker(gen, key), 0) == 8
            stat = os.fstat(fd)
            sources.append([key, stat.st_dev, stat.st_ino])
            readers.append(os.open(f"/proc/self/fd/{fd}", os.O_RDONLY | os.O_CLOEXEC))
            live[key] = fd
            return "admitted"

        for key in [*range(1, n + 1), n] + ([n + 1] if n == N else []):
            offers.append([key, offer(key)])
        emit("offers", gen=gen, name=name, baseline=baseline, pid=pid, offers=offers,
             sources=sources, empty=ring[:].hex())
        assert socket.send_fds(parent, [marker(gen, n)], readers) == 8
        returned = [close(fd) for fd in readers]
        who, received = receive(parent)
        send(parent, ["cancel", gen, n])
        ack = receive(parent)
        emit("ack", gen=gen, who=who, received=received, returned=returned,
             ack=ack, held=list(live), extra=offer(n + 2) if n == N else None)
        send(parent, "publish")
        closed, pending = receive(parent)
        late = None
        if count >= 2:
            send(parent, ["cancel", gen, n - 1])
            late = receive(parent)
        emit("cut", gen=gen, closed=closed, pending=pending, late=late, held=list(live),
             ring=ring[:].hex(), bell=counter(bell), wait=list(os.waitpid(pid, os.WNOHANG)),
             extra=offer(n + 3) if n == N else None)
        poll = select.poll()
        poll.register(bell, select.POLLIN)
        poll.register(parent, select.POLLIN)
        send(parent, "release")
        written = receive(parent) if signals else None
        ready = poll.poll(3000)
        assert ready
        eof = False
        waited = None
        if any(fd == parent.fileno() for fd, mask in ready):
            eof = parent.recv(1) == b""
            waited = list(os.waitpid(pid, 0))
        emit("wake", gen=gen, written=written, eof=eof, waited=waited,
             ready=[["bell" if fd == bell else "peer", mask] for fd, mask in ready],
             reads=[counter(bell), counter(bell)], ring=ring[:].hex(), held=list(live))

        def settle(epoch, key, status):
            if epoch != gen or key not in live:
                return [epoch, key, "ignored"]
            fd = live.pop(key)
            old = os.pread(fd, 8, 0)
            assert os.pwrite(fd, marker(gen + 100, key), 0) == 8
            new = os.pread(fd, 8, 0)
            return [epoch, key, status, old.hex(), new.hex(), close(fd)]

        stale = settle(gen - 1, n, "stale")
        terminals = []
        head = START
        while head != ring[0]:
            offset = 1 + (head % N) * SLOT.size
            epoch, key, code = SLOT.unpack_from(ring, offset)
            terminals.append(settle(epoch, key, {1: "success", 2: "cancelled"}[code]))
            SLOT.pack_into(ring, offset, 0, 0, 0)
            head = (head + 1) % 256
        if eof and waited == [pid, 23 << 8]:
            for key in list(live):
                terminals.append(settle(gen, key, "peer-dead"))
        duplicate = settle(gen, n, "duplicate")
        if not eof:
            send(parent, "stop")
            waited = list(os.waitpid(pid, 0))
        emit("settle", gen=gen, waited=waited, stale=stale, duplicate=duplicate,
             terminals=terminals, held=list(live), head=head, ring=ring[:].hex())
        parent.close()
        os.close(bell)
    emit("inventory", gen=gen, final=descriptors())


if __name__ == "__main__":
    _, revision, label = sys.argv
    assert __debug__ and label in ("first", "clean")
    assert subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip() == revision
    assert not subprocess.check_output(["git", "status", "--porcelain"])
    assert sys.executable == "/usr/bin/python3" and platform.python_version() == "3.13.5"
    assert hashlib.sha256(Path(sys.executable).read_bytes()).hexdigest() == FIX["python"]
    assert (platform.release(), platform.machine()) == (FIX["kernel"], FIX["arch"])
    assert resource.getrlimit(resource.RLIMIT_NOFILE)[0] >= 512
    emit("header", revision=revision, label=label, executable=sys.executable,
         version=platform.python_version(), python=FIX["python"], kernel=platform.release(),
         arch=platform.machine(), hashes={name: hashlib.sha256((HERE / name).read_bytes()).hexdigest()
                                         for name in ("cases.json", "protocol.md", "host.py", "audit.py")})
    for gen, row in enumerate(FIX["rows"], 1):
        batch(row, gen)
