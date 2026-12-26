"""Build isolated, single-input controls for heavy_runtime_evidence.py on Linux."""
import os
from pathlib import Path
import shutil
import subprocess
import sys


VARIANTS = {
    "baseline": None,
    "unrelated": ("../../build/server/README.md", "#### Experimental pinned countdown",
                  "#### Experimental pinned countdown (documentation only)"),
    "placement": ("native/pinned_heavy_loop.rs", "let (__llmlang_control,",
                  "let _placement_witness: () = (); let (__llmlang_control,"),
    "policy": ("heavy_policy.rs", "impl Policy {", "impl Policy { /* policy input control */"),
    "invalid": ("heavy_policy.rs", "self.live.insert(grant.id, grant);", ""),
    "stack": ("native_fiber_stack.rs", '"mov [rdi + {rsp}], rsp",',
              '"mov [rdi + {rsp}], rsp # stack input control",'),
}


def build(output):
    output.mkdir()
    tree = output / "tree"
    tree.mkdir()
    repo = Path(__file__).resolve().parents[4]
    with subprocess.Popen(["git", "archive", "HEAD"], cwd=repo, stdout=subprocess.PIPE) as archive:
        subprocess.run(["tar", "-x", "-C", tree], stdin=archive.stdout, check=True)
        if archive.wait():
            raise RuntimeError("git archive failed")
    server = tree / "draft/build/server"
    env = dict(os.environ, CARGO_PROFILE_DEV_DEBUG="0", CARGO_PROFILE_DEV_CODEGEN_UNITS="128",
               CARGO_PROFILE_DEV_OPT_LEVEL="0", CARGO_TARGET_DIR=str(server / "target"))
    for name, change in VARIANTS.items():
        if change:
            path, marker, replacement = change
            source = tree / "draft/src/server" / path
            original = source.read_bytes()
            if original.count(marker.encode()) != 1:
                raise ValueError(f"expected one {name} marker")
            source.write_bytes(original.replace(marker.encode(), replacement.encode()))
        try:
            with (output / (name + ".log")).open("w") as log:
                subprocess.run(["cargo", "build", "--offline", "--locked", "--features",
                                "unified-conformance", "--bin", "llmlang-server"],
                               cwd=server, env=env, stdout=log, stderr=log, check=True)
            shutil.copy2(server / "target/debug/llmlang-server", output / name)
        finally:
            if change:
                source.write_bytes(original)


if __name__ == "__main__":
    build(Path(sys.argv[1]).resolve())
