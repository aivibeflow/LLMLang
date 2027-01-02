"""Exercise Linux descriptor access modes in disposable client directories."""
from contextlib import ExitStack
import errno
import fcntl
import json
import os
from pathlib import Path
import platform
from tempfile import TemporaryDirectory

from pin import provenance


def probe(base, stack, fixture):
    for name, contents in fixture["files"].items():
        path = base / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(contents.encode())
        path.chmod(0o400 if path.name == "next" else 0o600)

    def acquire(*args, **kwargs):
        fd = os.open(*args, **kwargs)
        stack.callback(os.close, fd)
        return fd

    roots = {c: acquire(base / c, os.O_RDONLY | os.O_DIRECTORY) for c in "AB"}
    handles = {}

    def inspect(fd):
        st = os.fstat(fd)
        return [st.st_dev, st.st_ino, st.st_mode & 0o777, st.st_nlink,
                fcntl.fcntl(fd, fcntl.F_GETFL) & os.O_ACCMODE, os.pread(fd, 3, 0).decode()]

    def act(op, name, *args):
        if op == "open":
            client, mode = args
            flags = {"r": os.O_RDONLY, "rw": os.O_RDWR}[mode]
            handles[name] = acquire("data/report", flags, dir_fd=roots[client])
        elif op == "replace":
            os.replace("data/next", "data/report", src_dir_fd=roots[name], dst_dir_fd=roots[name])
        elif op == "chmod":
            os.fchmod(handles[name], int(args[0], 8))
        elif op == "write":
            return os.pwrite(handles[name], args[0].encode(), 0)
        else:
            raise ValueError(op)
        return 0

    for i, request in enumerate(fixture["steps"], 1):
        try:
            result = act(*request)
        except OSError as exc:
            result = errno.errorcode[exc.errno]
        yield dict(step=i, request=request, result=result,
                   handles={k: inspect(fd) for k, fd in handles.items()})


if __name__ == "__main__":
    meta = provenance()
    if platform.system() != "Linux" or os.geteuid() == 0:
        raise SystemExit("Requires a non-root Linux owner")
    with TemporaryDirectory(dir="/tmp") as tmp, ExitStack() as resources:
        for row in probe(Path(tmp), resources, json.loads(Path("fixture.json").read_text())):
            print(json.dumps(dict(meta, **row), sort_keys=True), flush=True)
