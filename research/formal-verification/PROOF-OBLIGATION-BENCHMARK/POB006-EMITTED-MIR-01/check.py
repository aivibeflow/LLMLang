"""Capture the ordinary process traces and compiler MIR of the same Rust input."""
import argparse
import gzip
import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from c_import_target import make_archive
from mcp_e2e import scope, server, stop_suite_daemon


PREVIOUS = HERE.parent / "POB006-ORDERED-PROCESS-01"
OLD = runpy.run_path(str(PREVIOUS / "check.py"))


def gate(binary, state, route, sources, archive, mir_root, output):
    original = Path(shutil.which(os.environ.get("RUSTC", "rustc"))).resolve()
    env = {"RUSTC": str(HERE / "mirror-rustc.py"), "POB006_REAL_RUSTC": str(original),
           "POB006_MIR_ROOT": str(mir_root)}
    try:
        with patch.dict(os.environ, env), server(binary, state) as client:
            client.install_archives(archive)
            changed, pins = OLD["author"](client, route, route, sources, archive)
            report = client.call("verify_workspace", {**scope(changed), "run_process_cases": True})["report"]
            assert report["ok"] and report["report"]["process_status"] == "PASSED", report
            assert report["report"]["formal_status"] == "ASSUMPTIONS_RECORDED"
            metadata, = list(mir_root.glob("*.json"))
            ledger = json.loads(metadata.read_bytes())
            (output / f"{route}.mir.gz").write_bytes(gzip.compress(metadata.with_suffix(".mir").read_bytes(), mtime=0))
            return {"pins": pins, "identities": ledger, "formal_status": report["report"]["formal_status"],
                    "process_cases":report["report"]["process_cases"],
                    "primitive_boundaries":report["report"].get("primitive_boundaries", []),
                    "observer_source_sha256": OLD["digest"]((PREVIOUS / "observer.c").read_bytes()),
                    "observer_archive_sha256": OLD["digest"](archive.read_bytes())}
    finally:
        stop_suite_daemon(state)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", required=True, type=Path)
    output = parser.parse_args().output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    binary = Path(os.environ["LLMLANG_SERVER_RESEARCH"])
    assert OLD["digest"](binary.read_bytes()) == OLD["PLAN"]["server_sha256"]
    baseline = (HERE / "baseline").read_text().strip()
    assert not subprocess.check_output(["git","-C", ROOT,"diff","--name-only",OLD["PLAN"]["server_source"],
                                        baseline,"--","draft/src/server","draft/src/library"])
    sources = {k:v["canonicalBody"] for k,v in json.loads(
        (HERE.parent / "POB006-NATIVE-OWNERS-01" / "bodies.json").read_bytes()).items()}
    with TemporaryDirectory(prefix="pob006-mir-") as temp:
        work = Path(temp)
        archive = make_archive(work, "pob006_process_events", (PREVIOUS / "observer.c").read_text(), "-O2")
        result = {}
        for route in ("reference","deferred"):
            ir = work / (route + "-mir")
            ir.mkdir()
            result[route] = gate(binary, work/route, route, sources, archive, ir, output)
    (output / "replay.json").write_text(json.dumps(result, indent=2, sort_keys=True) + "\n")
