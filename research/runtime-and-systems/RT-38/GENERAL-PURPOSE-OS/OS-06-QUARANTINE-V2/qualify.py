"""Environment only. No study inputs, parser imports or child launches."""
import fcntl
from hashlib import sha256
import json
import os
from pathlib import Path
import platform
import sys


def identity():
    names = ("F_ADD_SEALS", "F_GET_SEALS", "F_SEAL_SEAL", "F_SEAL_SHRINK",
             "F_SEAL_GROW", "F_SEAL_WRITE")
    return dict(executable=sys.executable, resolved=str(Path(sys.executable).resolve()),
                binary=sha256(Path(sys.executable).read_bytes()).hexdigest(),
                system=platform.system(), kernel=platform.release(), machine=platform.machine(),
                python=platform.python_version(), implementation=platform.python_implementation(),
                fcntl=fcntl.__spec__.origin, allow=os.MFD_ALLOW_SEALING,
                constants={name: getattr(fcntl, name) for name in names})


def probe():
    env = identity()
    fd = os.memfd_create("environment-only", os.MFD_ALLOW_SEALING)
    try:
        before = fcntl.fcntl(fd, fcntl.F_GET_SEALS)
        flags = fcntl.F_SEAL_GROW | fcntl.F_SEAL_SHRINK | fcntl.F_SEAL_WRITE | fcntl.F_SEAL_SEAL
        result = fcntl.fcntl(fd, fcntl.F_ADD_SEALS, flags)
        after = fcntl.fcntl(fd, fcntl.F_GET_SEALS)
        size = os.fstat(fd).st_size
    finally:
        os.close(fd)
    if (before, flags, result, after, size) != (0, 15, 0, 15, 0):
        raise SystemExit("Empty memfd qualification failed")
    return dict(environment=env, before=before, mask=flags, add_result=result, after=after, size=size)


if __name__ == "__main__":
    print(json.dumps(probe(), sort_keys=True, indent=2))
