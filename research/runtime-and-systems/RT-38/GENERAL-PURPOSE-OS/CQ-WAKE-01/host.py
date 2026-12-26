"""One private producer and one waiting process per schedule."""

import json
import mmap
import os
import select
import socket
import time
import traceback
from pathlib import Path

from pin import inputs


def emit(value):
    print(json.dumps(value), flush=True)


def snapshot(q):
    return [int.from_bytes(q[i:i+4], "little") for i in range(4, 516, 4)]


def sleep_witness(pid):
    # Observe only our own waiter. Never persist syscall arguments or addresses.
    root = Path("/proc") / str(pid)
    limit = time.monotonic() + 1
    while time.monotonic() < limit:
        before = (root / "stat").read_text().rsplit(")", 1)[1].split()[0]
        call = (root / "syscall").read_text().split()
        after = (root / "stat").read_text().rsplit(")", 1)[1].split()[0]
        if before == after == "S" and call[0] in ("7", "271") and int(call[2], 0) == 1:
            return [before, int(call[0]), 1, after]
        time.sleep(0.001)
    raise TimeoutError("no sleeping single-fd poll witness")


def take(fd):
    try:
        return os.eventfd_read(fd)
    except BlockingIOError as exc:
        return -exc.errno


def consumer(sock, fd, q, mode):
    poll = select.poll()
    poll.register(fd, select.POLLIN)
    log = []

    def gate(label):
        sock.sendall(label.encode())
        if sock.recv(16) != b"go":
            raise ValueError(label)

    def wait(ms):
        if mode == "sleep" or (mode == "stale" and log):
            sock.sendall(b"enter")
        ready = poll.poll(ms)
        if any(key != fd for key, mask in ready):
            raise ValueError("foreign readiness")
        log.append([[mask for key, mask in ready], take(fd), q[0]])

    empty = q[0]
    gate("empty")
    q[1] = 1
    gate("arm")
    if mode == "omit-recheck":
        seen = None
    else:
        seen = q[0]
    gate("checked")
    again = None
    if not seen:
        wait(100 if mode == "omit-recheck" else 3000)
        if mode == "stale":
            q[1] = 0
            q[1] = 1
            again = q[0]
            gate("rearmed")
            if not again:
                wait(3000)
    q[1] = 0
    tail = q[0]
    slots = snapshot(q)
    delivered = []
    if seen or log[-1][0]:
        for i in range(tail):
            delivered.append(slots[i])
            q[4+i*4:8+i*4] = bytes(4)
        q[0] = 0
    result = dict(empty=empty, seen=seen, waits=log, tail=tail, slots=slots,
                  delivered=delivered, again=again, residual=[take(fd), take(fd)])
    sock.sendall(json.dumps(result).encode())


def run(epoch, mode, count, pulses):
    q = mmap.mmap(-1, 516, flags=mmap.MAP_SHARED)
    fd = os.eventfd(0, os.EFD_NONBLOCK | os.EFD_CLOEXEC)
    parent, child = socket.socketpair(type=socket.SOCK_SEQPACKET)
    parent.settimeout(5)
    child.settimeout(5)
    pid = os.fork()
    if pid == 0:
        parent.close()
        try:
            consumer(child, fd, q, mode)
        except Exception:
            traceback.print_exc()
            os._exit(1)
        os._exit(0)
    child.close()
    trace = []

    def publish():
        for key in reversed(accepted):
            offset = 4 + 4*q[0]
            q[offset:offset+4] = key.to_bytes(4, "little")
            q[0] += 1
        trace.append(["publish", q[0], q[1]])
        if q[1]:
            for _ in range(pulses):
                depth = q[0]
                os.eventfd_write(fd, 1)
                trace.append(["signal", depth])

    accepted = [epoch*256+i for i in range(1, count+1)]
    try:
        gates = ["empty", "arm", "checked"]
        if mode == "stale":
            gates.append("rearmed")
        for gate in gates:
            if parent.recv(32) != gate.encode():
                raise ValueError(gate)
            trace.append([gate, q[0], q[1]])
            if (gate, mode) in (("empty", "gap"), ("empty", "omit-recheck"),
                                ("arm", "armed"), ("checked", "pending")):
                publish()
            if gate == "checked" and mode == "stale":
                depth = q[0]
                os.eventfd_write(fd, 1)
                trace.append(["signal", depth])
            parent.sendall(b"go")
            if (gate, mode) in (("checked", "sleep"), ("rearmed", "stale")):
                if parent.recv(16) != b"enter":
                    raise ValueError("wait entry")
                trace.append(["blocked", sleep_witness(pid)])
                publish()
        result = json.loads(parent.recv(8192))
    finally:
        parent.close()
        status = os.waitstatus_to_exitcode(os.waitpid(pid, 0)[1])
        os.close(fd)
    emit(dict(epoch=epoch, mode=mode, accepted=accepted, trace=trace, result=result,
              exit=status, final=list(q[:4]), remaining=snapshot(q)))
    q.close()


if __name__ == "__main__":
    cases, source = inputs()
    emit(source)
    for index, row in enumerate(cases["cases"], 1):
        run(index, *row)
