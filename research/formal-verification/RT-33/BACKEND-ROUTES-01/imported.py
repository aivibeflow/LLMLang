"""Replay published package tables with no local verification provenance."""
import gzip
import json
import os
from pathlib import Path
import sys
import tempfile

import capture as cap
import audit


def run(exe, boogie, solver, seed, destination, registration):
    data = audit.assemble(seed)
    result = {"registration": registration, "seed": seed, "cases": {}}
    for name, binary in dict(server=exe, boogie=boogie, z3_a=solver).items():
        assert data["tools"][name] == cap.legacy.digest(binary)
    with tempfile.TemporaryDirectory(dir=destination.parent) as tmp:
        root = Path(tmp)
        proxy, wrappers, streams = cap.legacy.setup_observers(root, boogie, {"A": solver})
        os.environ.update(BOOGIE=str(proxy), Z3=str(wrappers["A"]), LC_ALL="C")
        result["wrappers"] = [proxy.read_text(), wrappers["A"].read_text()]
        for family in ("sequence", "stdlib"):
            original = data["cases"][family + "-base"]["fresh"]["events"][-1]
            source = root / ("source-" + family)
            producer = {}
            cap.phase(exe, source, streams, wrappers["A"], family, "base", producer, {})
            candidate = producer["events"][-1]
            package = Path(candidate["response"]["package_path"])
            for name, rows in original["package"].items():
                if not name.startswith("verification_runs") and name != "package.json":
                    assert rows == candidate["package"][name], name
            state = root / (family + "-catalog")
            record = result["cases"][family] = {"producer": producer}
            try:
                with cap.m.server(exe, state, state_store="json", timeout=90) as client:
                    log = cap.Trace(client, streams)
                    record["events"] = log.entries
                    if family == "stdlib":
                        for name in ("builtin", "darwin_io", "syscalls"):
                            log.call("import_package", {"path": str(cap.ROOT / "draft/packages" / name)})
                    loaded = log.call("import_package", {"path": str(package)})
                    assert loaded["snapshot_id"] == candidate["response"]["snapshot_id"]
                    work = log.call("open_workspace", {"snapshot_id": loaded["snapshot_id"]})
                    log.inspect(work)
                    record["before"] = cap.receipts(state)
                    log.call("verify_workspace", cap.m.scope(work))
                    record["after"] = cap.receipts(state)
                    log.call("verify_workspace", cap.m.scope(work))
                    log.inspect(work)
                    log.call("commit_workspace", cap.m.scope(work))
                    record["final"] = cap.receipts(state)
            except Exception as error:
                record["error"] = repr(error)
            finally:
                cap.m.stop_suite_daemon(state)
                with gzip.open(destination, "wt") as output:
                    json.dump(result, output, sort_keys=True)


if __name__ == "__main__":
    run(*(Path(p).resolve() for p in sys.argv[1:4]), sys.argv[4], Path(sys.argv[5]).resolve(), sys.argv[6])
