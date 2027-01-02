"""Run pinned MCP fixtures against a newly built stock server."""
import gzip
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
import tempfile
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "VCG-MODULAR-WAVE-01"))
import capture as wave

PLAN = json.loads((HERE / "protocol.json").read_bytes())
REG = "d6bebc8d84126507c4aba6a7a9465a35d0a34988"


def collect(server, z3, output):
    subprocess.run(["git", "-C", wave.ROOT, "diff", "--exit-code", REG, "--",
                    "draft/src", "draft/build", wave.HERE, HERE / "protocol.json"], check=True)
    wave.BODIES.update({k: v["canonicalBody"] for k, v in PLAN["bodies"].items()})
    raw = {"registration": REG, "seed": os.environ["PYTHONHASHSEED"],
           "python": platform.python_version(), "server": wave.digest(server),
           "z3": wave.digest(z3), "collector": wave.digest(__file__), "arms": {}}
    with tempfile.TemporaryDirectory() as scratch:
        for label, intent in (wave.PLAN["arms"] | PLAN["extra"]).items():
            directory = Path(scratch) / label
            directory.mkdir()
            case = raw["arms"][label] = {}
            try:
                with patch.dict(os.environ, Z3=str(z3), LC_ALL="C"):
                    proxy, streams = wave.traced_z3(directory)
                    with patch.dict(os.environ, Z3=str(proxy)), wave.server(
                            server, directory / "catalog", timeout=30) as client:
                        log = wave.Transcript(client, streams)
                        case["transcript"] = log.entries
                        if label.startswith("call_"):
                            wave.state_case(log, "call_reference" if label in PLAN["extra"] else label, intent)
                        elif label.startswith("position_"):
                            wave.loop_case(log, label)
                        else:
                            wave.scalar_case(log, label)
            except Exception as error:
                case["failure"] = repr(error)
                raise
            finally:
                wave.shutdown_suite_daemons()
                output.write_bytes(gzip.compress(json.dumps(raw, sort_keys=True).encode(), mtime=0))


if __name__ == "__main__":
    collect(*(Path(p).resolve() for p in sys.argv[1:]))
