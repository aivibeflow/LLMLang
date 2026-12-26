"""Live process resolver. Only the three fixed fixture names are opened."""
from contextlib import ExitStack
from pathlib import Path
from tempfile import TemporaryDirectory
import errno
import fcntl
import hashlib
import json
import os
import socket
import subprocess
import sys
import time

from setup_check import channel, identity, receive

HERE = Path(__file__).resolve().parent
G = json.loads((HERE / "graph.json").read_bytes())


def wire(x):
    return json.dumps(x, separators=(",", ":")).encode()


def client(fd):
    held = {}
    with socket.socket(fileno=fd) as s:
        while True:
            cmd = json.loads(s.recv(4096))
            if cmd == "stop":
                for item in held.values():
                    os.close(item)
                s.send(wire(list(held)))
                return
            s.send(wire(cmd))
            reply, fds, flags, _ = socket.recv_fds(s, 4096, 1)
            assert not flags
            status = json.loads(reply)
            assert len(fds) == int(status == "ok")
            if fds:
                held[str(cmd[0])] = fds[0]
            observed = {}
            for key, handle in held.items():
                st = os.fstat(handle)
                body = os.pread(handle, 4, 0)
                try:
                    written = os.pwrite(handle, body[:1], 0)
                except OSError as error:
                    written = errno.errorcode[error.errno]
                observed[key] = [st.st_dev, st.st_ino, body.decode(),
                                 fcntl.fcntl(handle, fcntl.F_GETFL) & os.O_ACCMODE, written]
            s.send(wire([status, observed]))


def service(name, path):
    for line in sys.stdin:
        q = json.loads(line)
        node, word = q["node"], q["word"]
        assert name in ("central", node)
        edge = G["nodes"][node].get(word, "missing")
        if edge.startswith("link:"):
            edge = "link:" + os.readlink(path / edge[5:])
        if edge == "file":
            obj, grant = G["roots"][q["principal"]][q["generation"]]
            edge = "file:" + obj + ":" + grant
        print(json.dumps([q, edge, os.getpid()]), flush=True)


def resolve(request, version, services, trace):
    number, who, path, need = request
    stack, todo, seen = ["root"], path[1:].split("/"), set()
    for _ in range(12):
        key = (tuple(stack), tuple(todo))
        if key in seen:
            return "ELOOP", None
        seen.add(key)
        word = todo.pop(0)
        if word == "..":
            if len(stack) == 1:
                return "EXDEV", None
            stack.pop()
            continue
        node = stack[-1]
        q = dict(index=number, principal=who, generation=version, node=node, word=word,
                 suffix=todo.copy(), rights=need)
        server = services.get("central") or services[node]
        server.stdin.write(wire(q) + b"\n")
        server.stdin.flush()
        ans = json.loads(server.stdout.readline())
        trace.append(ans)
        echoed, edge, pid = ans
        assert echoed == q and pid == server.pid
        op, _, arg = edge.partition(":")
        if op == "dir":
            stack.append(arg)
        elif op == "link":
            if arg.startswith("/"):
                stack = ["root"]
            todo = arg.lstrip("/").split("/") + todo
        elif op == "redirect":
            stack[-1], target = arg.split("/")
            todo.insert(0, target)
        elif op == "file":
            obj, grant = arg.split(":")
            assert not todo
            if not set(need) <= set(grant):
                return "EACCES", None
            return "ok", obj
        elif op == "grant" and not set(arg) <= set(need):
            return "EPERM", None
        else:
            return {"missing": "ENOENT", "deny": "EACCES"}[op], None
    return "ELOOP", None


def arm(kind, folder, emit):
    folder.mkdir(mode=0o700)
    for link, body in G["links"].items():
        (folder / link).symlink_to(body)
    files = {}
    for obj, body in G["objects"].items():
        path = folder / obj
        path.write_bytes(body.encode())
        st = path.stat()
        files[obj] = [st.st_dev, st.st_ino]
    with ExitStack() as stack:
        def spawn(*args, **opts):
            process = stack.enter_context(subprocess.Popen(
                [sys.executable, "-B", __file__, *args], **opts))
            stack.callback(process.kill)
            return process

        workers = {name: spawn("service", name, str(folder), stdin=subprocess.PIPE,
                               stdout=subprocess.PIPE)
                   for name in (["central"] if kind == "central" else G["nodes"])}
        clients = {}
        for who in G["roots"]:
            parent, child = channel()
            stack.enter_context(parent)
            with child:
                proc = spawn("client", str(child.fileno()), pass_fds=(child.fileno(),))
            clients[who] = parent, proc
        emit(dict(kind=kind, objects=files, services={k: p.pid for k, p in workers.items()},
                  clients={k: p.pid for k, (_, p) in clients.items()}))
        generation = dict(A=0, B=0)
        for i, (who, path, need) in enumerate(G["schedule"]):
            sock, proc = clients[who]
            sock.send(wire([i, who, path, need]))
            payload, creds = receive(sock)
            assert creds == (proc.pid, os.geteuid(), os.getegid())
            request = json.loads(payload)
            assert request == [i, who, path, need]
            trace = []
            start = time.monotonic_ns()
            if path == "@rebind":
                generation[who] += 1
                status, obj = "rebound", None
            else:
                status, obj = resolve(request, generation[who], workers, trace)
            elapsed = time.monotonic_ns() - start
            if obj:
                assert obj in files
                fd = os.open(folder / obj, os.O_RDONLY if need == "r" else os.O_RDWR)
                try:
                    socket.send_fds(sock, [wire(status)], [fd])
                finally:
                    os.close(fd)
            else:
                sock.send(wire(status))
            reply, sender = receive(sock)
            assert sender == creds
            emit(dict(request=request, creds=creds, hops=trace, generation=generation.copy(),
                      elapsed_ns=elapsed, response=json.loads(reply), sender=sender))
        closed = {}
        for key, (sock, proc) in clients.items():
            sock.send(wire("stop"))
            raw, sender = receive(sock)
            assert sender[0] == proc.pid
            closed[key] = [json.loads(raw), proc.wait(timeout=5)]
        for proc in workers.values():
            proc.stdin.close()
        emit(dict(closed=closed, exits={n: p.wait(timeout=5) for n, p in workers.items()}))


if __name__ == "__main__":
    if sys.argv[1] == "client":
        client(int(sys.argv[2]))
    elif sys.argv[1] == "service":
        service(sys.argv[2], Path(sys.argv[3]))
    else:
        _, revision, label, output = sys.argv
        assert __debug__ and label in ("first", "clean")
        assert subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip() == revision
        assert not subprocess.check_output(["git", "status", "--porcelain"])
        assert identity() == json.loads((HERE / "setup.json").read_bytes())["identity"]
        with open(output, "xb") as out, TemporaryDirectory() as tmp:
            def emit(row):
                out.write(wire(row) + b"\n")
                out.flush()
            emit(dict(revision=revision, label=label, environment=identity(), gid=os.getegid(),
                      hashes={n: hashlib.sha256((HERE / n).read_bytes()).hexdigest()
                              for n in ["graph.json", "run.py", "setup_check.py", "setup.json"]}))
            for kind in ("central", "delegated"):
                arm(kind, Path(tmp) / kind, emit)
