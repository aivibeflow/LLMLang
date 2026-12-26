"""Two processes, two reserved completions and one notification per batch."""

import json
import mmap
import os
import socket
import struct
import traceback

from pin import inputs

SLOT = struct.Struct("<HBB")
SIZE = 4096


def emit(value):
    print(json.dumps(value, separators=(",", ":")), flush=True)


def close_probe(fd):
    os.close(fd)
    try:
        os.fstat(fd)
    except OSError as exc:
        return exc.errno
    raise RuntimeError("descriptor survived close")


def partial():
    fd = os.memfd_create("partial")
    try:
        os.ftruncate(fd, -1)
    except OSError as exc:
        return [exc.errno, close_probe(fd)]
    os.close(fd)
    raise RuntimeError("unexpected construction")


def make_buffer(epoch, key):
    fd = os.memfd_create("private-read")
    try:
        os.ftruncate(fd, SIZE)
        zero = os.pread(fd, SIZE, 0) == bytes(SIZE)
        marker = struct.pack("<HB", epoch, key)
        written = os.pwrite(fd, marker, 0)
        info = os.fstat(fd)
        reader = os.open(f"/proc/self/fd/{fd}", os.O_RDONLY | os.O_CLOEXEC)
    finally:
        closed = close_probe(fd)
    return reader, [info.st_dev, info.st_ino, zero, written, closed]


def reserve(cases, policy):
    admitted = {}
    results = []
    for key, owner in cases["offers"]:
        if key in admitted:
            outcome = "duplicate"
        elif len(admitted) == cases["capacity"]:
            outcome = "full"
        elif policy == "delegated" and owner in admitted.values():
            outcome = "quota"
        else:
            admitted[key] = owner
            outcome = "accepted"
        results.append(outcome)
    return list(admitted), results


def receive_probe(fd):
    info = os.fstat(fd)
    marker = os.pread(fd, 3, 0)
    try:
        os.pwrite(fd, b"!", 0)
    except OSError as exc:
        denied = exc.errno
    else:
        denied = 0
    return [info.st_dev, info.st_ino, info.st_size, marker.hex(), denied]


def worker(channel, ring, bell):
    while True:
        body, fds, flags, _ = socket.recv_fds(channel, 32, 2)
        if not body:
            raise RuntimeError("unexpected supervisor exit")
        if flags & socket.MSG_CTRUNC or len(fds) != 2:
            raise RuntimeError("descriptor transfer")
        epoch, first, second = struct.unpack("<HBB", body)
        probes = [receive_probe(fd) for fd in fds]
        channel.sendall(json.dumps(probes).encode())
        command = channel.recv(16)
        if command == b"die":
            os._exit(23)
        if command not in (b"cancel", b"publish"):
            raise RuntimeError("unknown command")
        closes = []
        for key, fd in ((second, fds[1]), (first, fds[0])):
            closes.append(close_probe(fd))
            tail = ring[0]
            cancelled = command == b"cancel" and key == first
            SLOT.pack_into(ring, 1 + (tail % 2) * SLOT.size, epoch, key, cancelled)
            ring[0] = (tail + 1) % 256
        os.eventfd_write(bell, 1)
        channel.sendall(bytes(closes))
        if command == b"publish":
            if channel.recv(16) != b"cancel":
                raise RuntimeError("missing late cancellation")
            channel.sendall(b"late")


def read_bell(fd):
    try:
        return os.eventfd_read(fd)
    except BlockingIOError as exc:
        return -exc.errno


def batch(cases, policy, epoch, head, channel, ring, bell, child):
    phase = cases["phases"][(epoch - 1) % 2]
    if epoch == cases["death"]:
        phase = "death"
    failed = partial()
    leases, decisions = reserve(cases, policy)
    readers, owners = zip(*(make_buffer(epoch, key) for key in leases))
    sent = socket.send_fds(channel, [struct.pack("<HBB", epoch, *leases)], readers)
    sent_closes = [close_probe(fd) for fd in readers]
    received = json.loads(channel.recv(1024))
    row = dict(policy=policy, epoch=epoch, phase=phase, partial=failed, decisions=decisions,
               owners=owners, sent=sent, closed=sent_closes, received=received,
               head=head, outstanding=leases.copy())
    if phase == "death":
        channel.sendall(b"die")
        row["eof"] = channel.recv(1) == b""
        _, status = os.waitpid(child, 0)
        row["exit"] = os.waitstatus_to_exitcode(status)
        row["terminals"] = [[key, "peer-dead"] for key in leases]
        leases.clear()
    else:
        channel.sendall(b"cancel" if phase == "before" else b"publish")
        row["peer_closes"] = list(channel.recv(2))
        if phase == "after":
            channel.sendall(b"cancel")
            row["late"] = channel.recv(16).decode()
    row["bell"] = [read_bell(bell), read_bell(bell)]
    row["ring"] = ring[:].hex()
    if phase != "death":
        terminals = []
        depth = (ring[0] - head) % 256
        if depth > 2:
            raise RuntimeError("overrun")
        for _ in range(depth):
            offset = 1 + (head % 2) * SLOT.size
            generation, key, cancelled = SLOT.unpack_from(ring, offset)
            if generation != epoch or key not in leases:
                raise RuntimeError("stale or duplicate completion")
            leases.remove(key)
            terminals.append([key, "cancelled" if cancelled else "ok"])
            ring[offset:offset + SLOT.size] = bytes(SLOT.size)
            head = (head + 1) % 256
        row["terminals"] = terminals
    row.update(retained=leases, after=ring[:].hex(), next_head=head)
    emit(row)
    return head


def descriptor_set():
    live = []
    for name in os.listdir("/proc/self/fd"):
        try:
            os.fstat(int(name))
        except OSError as exc:
            if exc.errno != 9:
                raise
        else:
            live.append(int(name))
    return sorted(live)


def run(cases, policy):
    parent, peer = socket.socketpair(socket.AF_UNIX, socket.SOCK_SEQPACKET)
    bell = os.eventfd(0, os.EFD_NONBLOCK | os.EFD_CLOEXEC)
    try:
        with parent, peer, mmap.mmap(-1, 1 + 2 * SLOT.size, flags=mmap.MAP_SHARED) as ring:
            head = cases["start"]
            ring[0] = head
            child = os.fork()
            if child == 0:
                parent.close()
                try:
                    worker(peer, ring, bell)
                except BaseException:
                    traceback.print_exc()
                    os._exit(70)
            peer.close()
            for epoch in range(1, cases["cycles"] + 2):
                head = batch(cases, policy, epoch, head, parent, ring, bell, child)
    finally:
        os.close(bell)


if __name__ == "__main__":
    fixture, provenance = inputs()
    emit(provenance)
    for mode in fixture["policies"]:
        baseline = descriptor_set()
        run(fixture, mode)
        emit(dict(policy=mode, baseline=baseline, final=descriptor_set()))
