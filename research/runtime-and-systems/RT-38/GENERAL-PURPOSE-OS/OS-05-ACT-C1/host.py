"""Force a second caller to enter while the elected owner awaits readiness."""
from concurrent.futures import Future, ThreadPoolExecutor
import errno
import json
import os
from pathlib import Path
import subprocess
import sys
from threading import Event, Lock, get_native_id
from pin import provenance


def closed(fd):
    try:
        os.fstat(fd)
    except OSError as error:
        return error.errno == errno.EBADF
    return False


class Binding:
    def __init__(self):
        self.lock = Lock()
        self.wire = Lock()
        self.ticket = None
        self.child = None
        self.generation = 0

    def stop(self):
        proc = self.child
        fds = [proc.stdin.fileno(), proc.stdout.fileno()]
        proc.stdin.close()
        status = proc.wait(timeout=3)
        proc.stdout.close()
        self.child = None
        self.ticket = None
        return [proc.pid, status, fds, [closed(fd) for fd in fds]]

    def lookup(self, client, fault, entered, release):
        with self.lock:
            leader = self.ticket is None
            if leader:
                self.ticket = Future()
                self.generation += 1
            ticket = self.ticket
            self.entries.append([client, get_native_id(), self.generation, leader, ticket.done()])
            if not leader:
                entered.set()
        if leader:
            proc = self.child = subprocess.Popen(
                [sys.executable, "-B", "service.py", str(self.generation)],
                stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
            entered.set()
            if not release.wait(3):
                raise TimeoutError("second admission")
            proc.stdin.write("fail\n" if fault else "go\n")
            proc.stdin.flush()
            ready = proc.stdout.readline().strip()
            self.launch = [proc.pid, self.generation, ready]
            if not ready:
                with self.lock:
                    self.cleanup = self.stop()
                    ticket.set_result(None)
            else:
                ticket.set_result(proc)
        proc = ticket.result(timeout=5)
        if proc is None:
            return [client, "EACTIVATE"]
        with self.wire:
            proc.stdin.write(client + " /net/socket\n")
            proc.stdin.flush()
            return [client, proc.stdout.readline().strip()]

    def wave(self, request):
        self.entries, self.launch, self.cleanup = [], None, None
        first, second = Event(), Event()
        with ThreadPoolExecutor(max_workers=2) as pool:
            a, b = request["order"]
            one = pool.submit(self.lookup, a, request["fault"], first, second)
            if not first.wait(3):
                raise TimeoutError("first admission")
            two = pool.submit(self.lookup, b, request["fault"], second, second)
            replies = [one.result(), two.result()]
        return dict(request=request, entries=self.entries, launch=self.launch,
                    cleanup=self.cleanup, replies=replies, bound=self.ticket is not None,
                    alive=self.child is not None and self.child.poll() is None)


if __name__ == "__main__":
    meta = provenance()
    binding = Binding()
    try:
        for n, spec in enumerate(json.loads(Path("fixture.json").read_text()), 1):
            print(json.dumps(dict(meta, wave=n, **binding.wave(spec)), sort_keys=True), flush=True)
    finally:
        if binding.child is not None:
            print(json.dumps(dict(meta, shutdown=binding.stop()), sort_keys=True), flush=True)
