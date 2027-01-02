"""Compare transfer and revocation at a Linux descriptor and a Cortex-M3 UART boundary."""

import argparse
from hashlib import sha256
import json
import multiprocessing
import os
from pathlib import Path
import platform
import runpy
import socket
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
RT37 = HERE.parents[2] / "runtime-and-systems/RT-37"
BOOT = RT37 / "cortex-m3-closure/run.py"
LINKER = RT37 / "cortex-m3-startup-retention/memory.ld"
ROUTES = ("possession", "recheck", "serialized")
CASES = ("unchanged", "ancestor_before_check", "ancestor_after_check", "unrelated_after_check",
         "ancestor_after_effect", "invalid_issuer", "excessive_scope", "child_after_check",
         "reissue_before_check")


def oracle():
    """Enumerate the ordered effect and authority events independently of both implementations."""
    return {
        "possession": ("E", "rE", "rE", "uE", "Er", "D", "D", "rE", "rE"),
        "recheck": ("E", "rD", "rE", "uE", "Er", "D", "D", "rE", "rD"),
        "serialized": ("E", "rD", "Er", "Eu", "Er", "D", "D", "Er", "rD"),
    }


def holder(channel, inherited):
    """Receive the scoped test descriptor or wait for the issuer's brokered result."""
    with channel:
        inherited.close()
        mode, descriptors, _, _ = socket.recv_fds(channel, 1, 1)
        if mode == b"D":
            assert not descriptors
            return
        if mode == b"B":
            assert not descriptors and channel.recv(1) in (b"E", b"D")
            return
        assert mode == b"F" and len(descriptors) == 1
        try:
            execute = channel.recv(1)
            if execute == b"E":
                assert os.write(descriptors[0], b"E") == 1
            else:
                assert execute == b"D"
            channel.sendall(execute)
        finally:
            os.close(descriptors[0])


def linux_cell(path, route, case):
    """Transfer one real fd, or retain it at an issuer that serializes mediated effects."""
    issuer, worker = socket.socketpair(socket.AF_UNIX, socket.SOCK_DGRAM)
    process = multiprocessing.get_context("fork").Process(target=holder, args=(worker, issuer))
    process.start()
    worker.close()
    issuer.settimeout(5)
    result = []
    trusted_issuer = 1
    issuer_id = 2 if case == "invalid_issuer" else trusted_issuer
    ancestor_scope, holder_scope = 0b11, 0b01
    requested_scope = 0b10 if case == "excessive_scope" else 0b01
    current = {"ancestor": (1, True), "child": (1, True), "other": (1, True)}
    issued = current.copy()
    register = path.open("wb", buffering=0)

    def update():
        field = "other" if case.startswith("unrelated") else "child" if case.startswith("child") else "ancestor"
        revision, _ = current[field]
        current[field] = (revision + 1, case == "reissue_before_check")
        result.append("u" if field == "other" else "r")

    try:
        scope_valid = not (requested_scope & ~(holder_scope & ancestor_scope))
        if issuer_id != trusted_issuer or not scope_valid:
            issuer.sendall(b"D")
            result.append("D")
        else:
            if route == "serialized":
                issuer.sendall(b"B")
            else:
                socket.send_fds(issuer, [b"F"], [register.fileno()])
                register.close()
            if case.endswith("before_check"):
                update()
            admitted = route == "possession" or all(issued[key] == current[key] for key in ("child", "ancestor"))
            pending = case.endswith("after_check")
            if pending and route != "serialized":
                update()
            response = b"E" if admitted else b"D"
            if route == "serialized":
                if admitted:
                    assert register.write(response) == 1
                issuer.sendall(response)
            else:
                issuer.sendall(response)
                assert issuer.recv(1) == response
            result.append(response.decode())
            if (pending and route == "serialized") or case.endswith("after_effect"):
                update()
        process.join(5)
        assert process.exitcode == 0, process.exitcode
    finally:
        issuer.close()
        register.close()
        if process.is_alive():
            process.terminate()
            process.join(5)
    observed = path.read_bytes()
    assert observed == (b"E" if "E" in result else b""), (route, case, observed, result)
    return "".join(result)


def command(*arguments):
    """Run one pinned build or version command."""
    return subprocess.check_output([str(a) for a in arguments], text=True, timeout=30)


def digest(path):
    """Hash exact source or executable bytes."""
    return sha256(path.read_bytes()).hexdigest()


def main():
    """Run the same labeled test schedules on real Linux and emulated Cortex-M3."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("clang", "linker", "qemu"):
        parser.add_argument(name, type=lambda arg: Path(arg).absolute())
    args = parser.parse_args()
    boot = runpy.run_path(str(BOOT))["boot"]
    expected = oracle()
    with TemporaryDirectory(prefix="llmlang-platform-issuer-") as directory:
        root = Path(directory)
        linux = {route: tuple(linux_cell(root / f"{route}-{case}", route, case) for case in CASES)
                 for route in ROUTES}
        objects = [root / "vectors.o", root / "issuer.o"]
        flags = ("-target", "arm-none-eabi", "-mcpu=cortex-m3", "-mthumb")
        command(args.clang, *flags, "-c", HERE / "start.S", "-o", objects[0])
        command(args.clang, *flags, "-ffreestanding", "-fno-builtin", "-Wall", "-Wextra", "-Werror", "-Os",
                "-c", HERE / "issuer.c", "-o", objects[1])
        image = root / "issuer.elf"
        command(args.linker, "-T", LINKER, "--no-undefined", "-o", image, *objects)
        trace = boot(args.qemu, image)
        fields = trace.removesuffix("!").split()
        assert len(fields) == len(CASES) * len(ROUTES) and trace.endswith("!"), trace
        cortex = {route: tuple(fields[index * len(CASES):(index + 1) * len(CASES)])
                  for index, route in enumerate(ROUTES)}
        assert linux == expected and cortex == expected, (linux, cortex, expected, trace)
        image_id = digest(image)
    print(json.dumps({"python": platform.python_version(), "kernel": platform.release(),
                      "tools": {name: {"version": command(path, "--version").splitlines()[0], "sha256": digest(path)}
                                for name, path in vars(args).items()},
                      "sources_sha256": {str(p.relative_to(HERE.parents[3])): digest(p)
                                         for p in (Path(__file__), HERE / "issuer.c", HERE / "start.S", BOOT, LINKER)},
                      "cases": CASES, "linux": linux, "cortex_m3": cortex, "cortex_image_sha256": image_id}, indent=2))


if __name__ == "__main__":
    main()
