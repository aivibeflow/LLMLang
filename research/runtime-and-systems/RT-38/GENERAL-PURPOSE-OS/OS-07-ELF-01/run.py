"""Build the registered ELF once, then use the identical image in both arms."""

import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import zipfile

from pin import digest, identify


def emit(row):
    print(json.dumps(row), flush=True)


def main():
    rev, label, wheel = sys.argv[1:]
    cfg, source = identify(rev)
    wheel = Path(wheel).resolve()
    if wheel.name != cfg["wheel"] or digest(wheel.read_bytes()) != cfg["wheel_digest"]:
        raise ValueError("wheel")
    emit(dict(source=source, label=label, wheel=cfg["wheel_digest"]))
    with tempfile.TemporaryDirectory(dir=".") as temp:
        base = Path(temp).resolve()
        pkg = base / "package"
        with zipfile.ZipFile(wheel) as archive:
            archive.extractall(pkg)
        library = pkg / "unicorn/lib/libunicorn.so.2"
        if digest(library.read_bytes()) != cfg["library_digest"]:
            raise ValueError("library")
        sys.path.insert(0, str(pkg))
        import unicorn
        from service import execute
        if (unicorn.__version__ != "2.1.4" or not Path(unicorn.__file__).is_relative_to(pkg)
                or str(library) not in Path("/proc/self/maps").read_text()):
            raise ValueError("emulator profile")
        (base / "client.s").write_bytes(Path("client.s").read_bytes())
        for argv in [["/usr/bin/as", "--64", "client.s", "-o", "client.o"],
                     ["/usr/bin/ld", "-static", "--build-id=none", "-z", "noexecstack",
                      "-o", "client", "client.o"]]:
            proc = subprocess.run(argv, cwd=base, capture_output=True, timeout=5)
            emit(dict(command=argv, code=proc.returncode, out=proc.stdout.hex(), err=proc.stderr.hex()))
            proc.check_returncode()
        client = base / "client"
        image = client.read_bytes()
        elf = digest(image)
        emit(dict(image=elf, size=len(image), library=cfg["library_digest"]))
        if elf != cfg["image"]:
            raise ValueError("unregistered image")
        folder = base / "files"
        folder.mkdir()
        for specimen in cfg["files"]:
            content = bytes.fromhex(specimen)
            file = folder / "report"
            file.write_bytes(content)
            for arm in cfg["orders"][label]:
                if client.read_bytes() != image or file.read_bytes() != content:
                    raise ValueError("input changed")
                begin = time.monotonic_ns()
                if arm == "linux":
                    proc = subprocess.run([str(client)], cwd=folder, close_fds=True, env={},
                                          stdin=subprocess.DEVNULL, capture_output=True, timeout=3)
                    result = dict(stdout=proc.stdout.hex(), stderr=proc.stderr.hex(),
                                  exits=[proc.returncode])
                else:
                    result = execute(image, content)
                emit(dict(arm=arm, specimen=specimen, image=elf, result=result,
                          elapsed=time.monotonic_ns()-begin, after=file.read_bytes().hex(),
                          remaining=sorted(os.listdir(folder)), final=digest(client.read_bytes())))
    emit(dict(cleanup=not base.exists()))


if __name__ == "__main__":
    main()
