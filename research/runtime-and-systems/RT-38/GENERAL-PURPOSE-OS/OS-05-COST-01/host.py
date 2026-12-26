"""Private Linux namespace services. All requests and replies use local packets."""

import fcntl
import json
import os
import socket
import sys
import tempfile
import traceback
from pathlib import Path
from time import monotonic_ns as now

from pin import inputs


def emit(row):
    print(json.dumps(row, separators=(",", ":")), flush=True)


def server(ch, role, base, cfg):
    generation = 0
    binding = cfg["bindings"][0]
    ch.sendall(json.dumps([role, os.getpid()]).encode())
    while raw := ch.recv(2048):
        op, *args = json.loads(raw)
        fd = None
        if op == "bind":
            generation, binding = args
            answer = ["bound", generation]
        else:
            client, gen, who, rights, name = args
            if role in ("V", "A", "B"):
                if (role != "V" and role != client) or gen != (generation if client == "A" else 0):
                    raise ValueError("root")
                interp, net, guest = binding if client == "A" else cfg["bindings"][0]
                data = "left" if client == "A" else "right"
                if rights != "r" or (who == "guest" and not guest):
                    answer = ["deny", "EACCES"]
                elif role == "V":
                    table = dict(zip(cfg["paths"], [data, interp, net, "archive"]))
                    answer = [table[name], name.rsplit("/", 1)[1]]
                else:
                    prefix, rest = name[1:].split("/", 1)
                    answer = [dict(data=data, bin=interp, svc=net, hosts="selector")[prefix], rest]
            elif role == "selector":
                if name != "local/archive":
                    raise ValueError("host")
                answer = ["archive", "archive"]
            else:
                if rights != "r":
                    raise ValueError("leaf rights")
                fd = os.open(base / role, os.O_RDONLY | os.O_NOFOLLOW)
                answer = ["opened", role]
        packet = json.dumps([os.getpid(), answer]).encode()
        if fd is None:
            ch.sendall(packet)
        else:
            socket.send_fds(ch, [packet], [fd])
            os.close(fd)


class Arm:
    def __init__(self, base, cfg, mode):
        self.base, self.cfg = base, cfg
        self.central, self.cached = mode[0] == "C", mode[1] == "1"
        self.live, self.routes = {}, {}
        self.setup = []
        for role in (["V"] if self.central else ["A", "B", "selector"]) + [
                k for k in cfg["files"] if k not in cfg["passive"]]:
            self.launch(role, self.setup)

    def launch(self, role, log):
        t = now()
        parent, child = socket.socketpair(type=socket.SOCK_SEQPACKET)
        parent.settimeout(5)
        child.settimeout(10)
        pid = os.fork()
        if pid == 0:
            parent.close()
            for channel, _ in self.live.values():
                channel.close()
            try:
                server(child, role, self.base, self.cfg)
            except Exception:
                traceback.print_exc()
                os._exit(1)
            os._exit(0)
        child.close()
        self.live[role] = parent, pid
        ready = json.loads(parent.recv(2048))
        log.append(["start", role, pid, ready, t, now()])

    def call(self, role, msg, log):
        if role not in self.live:
            if role not in self.cfg["passive"]:
                raise ValueError("launch outside roster")
            self.launch(role, log)
        channel, _ = self.live[role]
        t = now()
        channel.sendall(json.dumps(msg).encode())
        raw, fds, flags, _ = socket.recv_fds(channel, 2048, 1)
        pid, answer = json.loads(raw)
        log.append(["rpc", role, pid, msg, answer, t, now()])
        if flags or len(fds) != int(answer[0] == "opened"):
            raise ValueError("descriptor count")
        return answer, fds

    def step(self, request):
        start = now()
        log = []
        hit = False
        evicted = 0
        if request[0] == "bind":
            result, _ = self.call("V" if self.central else "A", request, log)
            for key in list(self.routes):
                if key[0] == "A":
                    del self.routes[key]
                    evicted += 1
        else:
            _, client, gen, who, rights, path = request
            key = tuple(request[1:])
            hit = key in self.routes
            if hit:
                target, leaf = self.routes[key]
            else:
                (target, leaf), _ = self.call("V" if self.central else client, request, log)
                if target == "selector":
                    (target, leaf), _ = self.call(target, ["select", *request[1:5], leaf], log)
                if self.cached and target != "deny":
                    self.routes[key] = target, leaf
            if target == "deny":
                result = ["deny", leaf]
            else:
                _, (fd,) = self.call(target, ["open", *request[1:5], leaf], log)
                try:
                    result = [target, fcntl.fcntl(fd, fcntl.F_GETFL) & os.O_ACCMODE,
                              os.pread(fd, 32, 0).decode()]
                finally:
                    os.close(fd)
        end = now()
        return dict(request=request, hit=hit, evicted=evicted, log=log, result=result,
                    begin=start, end=end, ns=end-start)

    def shutdown(self):
        for channel, _ in self.live.values():
            channel.close()
        return [[role, pid, os.waitstatus_to_exitcode(os.waitpid(pid, 0)[1])]
                for role, (_, pid) in self.live.items()]


def workload(cfg):
    for g, binding in enumerate(cfg["bindings"]):
        if g:
            yield ["bind", g, binding]
        for _ in range(2):
            for client in "AB":
                for path in cfg["paths"]:
                    yield ["resolve", client, g if client == "A" else 0, "member", "r", path]
        for who, access in [("guest", "r"), ("guest", "r"), ("member", "w")]:
            yield ["resolve", "A", g, who, access, "/data/report"]


def main():
    cfg, source = inputs()
    emit(dict(source=source, run=sys.argv[2]))
    with tempfile.TemporaryDirectory(dir=".") as folder:
        base = Path(folder)
        for role, payload in cfg["files"].items():
            (base / role).write_text(payload)
        for block, order in enumerate(cfg["orders"]):
            for mode in order:
                arm = Arm(base, cfg, mode)
                emit(dict(block=block, mode=mode, setup=arm.setup))
                try:
                    for i, req in enumerate(workload(cfg)):
                        emit(dict(index=i, **arm.step(req)))
                finally:
                    emit(dict(exits=arm.shutdown()))
    emit(dict(removed=not base.exists()))


if __name__ == "__main__":
    main()
