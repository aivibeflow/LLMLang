"""Use only an extracted draft tree, never the repository's server."""

import hashlib, os, shutil, subprocess, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
PIN = "0fc8baf6988f36760b8086f334a5d7acd3333ed8"
work = Path(sys.argv[1]).resolve()
server = work / "native/draft/build/server"
if len(sys.argv) == 2:
    work.mkdir()
    (work / "native").mkdir()
    archive = subprocess.check_output(["git", "archive", PIN, "draft"], cwd=HERE.parents[3])
    subprocess.run(["tar", "xf", "-"], input=archive, cwd=work / "native", check=True)
else:
    assert sys.argv[2:] == ["overlay"]
source = server / "../../src/server/lib.rs"
assert (
    hashlib.sha256(source.read_bytes()).hexdigest()
    == "84d0aa8bd6e3a7fc2cc111f07075dab923adc11824f129debf73c6979d134288"
)


def build(name, *args):
    subprocess.run(
        ["cargo", "build", "--offline", "--locked", "--bin", "llmlang-server", *args],
        cwd=server,
        env=os.environ | {"CARGO_PROFILE_DEV_DEBUG": "0"},
        check=True,
    )
    shutil.copy2(server / "target/debug/llmlang-server", work / name)


conformance = ["--features", "unified-conformance"]
if len(sys.argv) == 2:
    build("default")
    build("stock", *conformance)
anchor = "        let failures = if portable.is_none() {"
text = source.read_text()
assert text.count(anchor) == 1
source.write_text(text.replace(anchor, (HERE / "hook.rs").read_text() + anchor))
build("strict", *conformance)
