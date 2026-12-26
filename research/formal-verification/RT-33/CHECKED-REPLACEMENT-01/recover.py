"""Post-collection reproducibility check, starting only with retained package bytes."""

import base64, gzip, json, sys, tempfile
from pathlib import Path
from run import HERE, Trial, sha, work
sys.path.insert(0, str(HERE))
from audit import audit, readback, old, new, first, last

if not __debug__:
    raise SystemExit("requires assertions")
data = json.load(gzip.open(HERE / "raw.json.gz"))
audit(data, True)
result = {"stock": sha(work / "stock")}
for store in ["file", "sqlite"]:
    arm = data[store + "-strict"]
    events = {e["label"]: e for e in arm["events"]}
    for label, pin, impl in [("omission", old, first), ("commit", new, last)]:
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            package = root / "input"
            package.mkdir()
            for path, key in events[label]["after"].items():
                target = package / Path(path).name
                target.write_bytes(base64.b64decode(arm["files"][key], validate=True))
                assert sha(target) == key
            log = result.setdefault(store + "-" + label, {})
            trial = Trial(root / "reader", store, log)
            with trial.serve("stock"):
                receipt = trial.call("restore", "import_package", {"path": str(package)})
                assert receipt["version_hash"] == pin
            trial.cold("archive", pin)
            rows = {e["label"]: e for e in log["events"]}
            assert rows["restore"]["after"] == events[label]["after"]
            assert readback(rows, "archive", pin, impl) == readback(
                events, "preserved" if pin == old else "new", pin, impl
            )
Path(sys.argv[2]).write_bytes(gzip.compress(json.dumps(result, sort_keys=True).encode(), mtime=0))
