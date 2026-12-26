"""Empty-state setup check. No study inputs, tool calls or verification."""
from hashlib import file_digest
from pathlib import Path
from tempfile import TemporaryDirectory
import json
import os
import shutil
import stat
import subprocess
import sys
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
BUILD = ROOT / "research/toolchain-and-collaboration/RT-11/PRIMED-ARCHIVE-WITHDRAWAL-01"
sys.path[:0] = [str(ROOT / "draft/build/server" / d) for d in ("tests", ".")]
from mcp_test_daemon import daemon
from mcp_e2e import connect_http


def digest(p):
    with Path(p).open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def environment():
    b = json.loads((BUILD / "qualified-build.json").read_bytes())
    assert b["exit"] == 0 and digest(BUILD / "qualification.json") == b["qualification_sha256"]
    tools = {"server": b["binary"], **{k: b["tools"][k] for k in ("boogie", "z3", "dotnet")}}
    paths = {name: Path(tool["path"]) for name, tool in tools.items()}
    for name, path in paths.items():
        assert os.access(path, os.X_OK) and digest(path) == tools[name]["sha256"]
        if name != "server":
            assert Path(shutil.which(name)).samefile(path)
    driver, = (paths["boogie"].parent / ".store").rglob("BoogieDriver.dll")
    launcher = paths["server"].parents[2] / "with-tools.sh"
    paths.update(driver=driver, launcher=launcher, python=Path(sys.executable),
                 **{k: Path(shutil.which(k)) for k in ("cp", "tee", "sh", "timeout")})
    return {k: dict(path=str(p), sha256=digest(p)) for k, p in paths.items()}


def private(state):
    s = state.lstat()
    return dict(path=str(state), owner=s.st_uid, euid=os.geteuid(),
                mode=oct(stat.S_IMODE(s.st_mode)), directory=stat.S_ISDIR(s.st_mode),
                empty=not any(state.iterdir()))


def check(row):
    assert row["directory"] and row["empty"]
    assert row["owner"] == row["euid"] and row["mode"] == "0o700"


if __name__ == "__main__":
    assert __debug__
    start = time.monotonic_ns()
    tools = environment()
    result = dict(tools=tools, python=sys.version, script=digest(__file__),
                  revision=subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip())
    with TemporaryDirectory() as d:
        state = Path(d) / "warm"
        state.mkdir(mode=0o700)
        result["before"] = private(state)
        check(result["before"])
        env = dict(os.environ, BOOGIE=tools["boogie"]["path"], Z3=tools["z3"]["path"], LC_ALL="C")
        with daemon(tools["server"]["path"], "--state-store", "json", "--state-dir", state,
                    env=env) as (url, token):
            with connect_http(url, token=token, timeout=10) as client:
                result["protocol"] = client.server["protocolVersion"]
                result["ready"] = True
        result["daemon_exit"] = 0  # daemon() asserts exit zero and empty stdout
        result["after"] = private(state)
        result["elapsed_ns"] = time.monotonic_ns() - start
        print(json.dumps(result, indent=2))
