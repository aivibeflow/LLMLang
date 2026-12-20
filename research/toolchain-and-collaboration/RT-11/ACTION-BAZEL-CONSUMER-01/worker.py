"""Execute one fully enumerated research input action with the selected host compiler."""

import argparse
from hashlib import file_digest, sha256
import json
from pathlib import Path
from shutil import copyfile
import subprocess
from tempfile import TemporaryDirectory

COMPONENTS = ("syntax", "core_semantics", "type_system", "effects_execution", "modules_packages")
FLAGS = ("-std=c17", "-O2", "-ffreestanding", "-nostdinc", "-Wall", "-Wextra", "-Werror", "-fno-ident")


def identity(path):
    """Identify one exact file without allocating memory for whole tool binaries."""
    with path.open("rb") as source:
        return {"bytes": path.stat().st_size, "sha256": file_digest(source, "sha256").hexdigest()}


def main():
    """Check the selected tool image, consume the ordered map and compile the native object."""
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("input", "header", "registry", "tool", "object", "receipt"):
        parser.add_argument(key, type=Path)
    parser.add_argument("--trace", type=Path)
    args = parser.parse_args()
    tool = json.loads(args.tool.read_bytes())
    path = Path(tool["path"])
    assert identity(path) == tool["identity"]
    names = args.registry.read_text().splitlines()
    assert sorted(names) == sorted(COMPONENTS)
    order = sum((index + 1) * (COMPONENTS.index(name) + 1) for index, name in enumerate(names))
    with TemporaryDirectory(prefix="rt11-worker-") as scratch:
        scratch = Path(scratch)
        copyfile(args.input, scratch / "action.c")
        copyfile(args.header, scratch / "choice.h")
        env = {"LC_ALL": "C", "PATH": "/usr/bin:/bin"}
        argv = [str(path), *FLAGS, f"-DORDER_WEIGHT={order}"]
        dependencies = subprocess.check_output([*argv, "-M", "action.c"], cwd=scratch, env=env, text=True)
        assert dependencies.split() == ["action.o:", "action.c", "choice.h"]
        command = [*argv, "-c", "action.c", "-o", "choice.o"]
        if args.trace:
            command = ["/usr/bin/strace", "-f", "-qq", "-s", "256", "-e", "trace=openat,execve",
                       "-o", str(args.trace), *command]
        subprocess.run(command, cwd=scratch, env=env, check=True, timeout=40)
        copyfile(scratch / "choice.o", args.object)
    registry = sha256(b"LLMLANG\0language-component-registry\0")
    for name in names:
        encoded = name.encode()
        registry.update(len(encoded).to_bytes(4, "big") + encoded)
    receipt = {"inputs": {key: identity(getattr(args, key)) for key in ("input", "header", "registry", "tool")},
               "compiler": tool, "compiler_flags": list(FLAGS), "order_weight": order, "registry_digest": registry.hexdigest(),
               "discovered_project_inputs": ["action.c", "choice.h"], "object": identity(args.object)}
    args.receipt.write_text(json.dumps(receipt, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    main()
