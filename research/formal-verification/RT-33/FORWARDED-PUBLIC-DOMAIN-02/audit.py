"""Check setup independently, then require the complete frozen V1 oracle."""
from copy import deepcopy
from hashlib import sha256
from pathlib import Path
import gzip
import json
import runpy
import sys

HERE = Path(__file__).resolve().parent
SETUP = json.loads((HERE / "setup.json").read_bytes())


def check(data):
    assert data["setup"] == sha256((HERE / "setup.json").read_bytes()).hexdigest()
    assert data["tools"] == SETUP["tools"]
    assert data["python"] == SETUP["python"]
    sessions = data["sessions"]
    names = ["warm"] + [lane + v for v in "12345" for lane in ("author", "fresh")]
    assert [Path(s["before"]["path"]).name for s in sessions] == names
    paths = {Path(s["before"]["path"]) for s in sessions}
    assert len(paths) == 11 and len({p.parent for p in paths}) == 1
    assert {Path(c["state"]) for c in data["cases"]} == paths
    for case in data["cases"]:
        name = case["lane"] + ("" if case["lane"] == "warm" else case["version"])
        assert Path(case["state"]).name == name
    for s in sessions:
        assert s["protocol"] == SETUP["protocol"] and s["daemon_exit"] == 0
        assert s["before"]["path"] == s["after"]["path"]
        assert s["before"]["empty"] is True
        for when in ("before", "after"):
            row = s[when]
            assert row["directory"] is True and row["mode"] == "0o700"
            assert row["owner"] == row["euid"] == SETUP["before"]["owner"]


if __name__ == "__main__":
    assert __debug__ and len(sys.argv) == 4
    assert sha256((HERE / "setup_check.py").read_bytes()).hexdigest() == SETUP["script"]
    for path in sys.argv[2:]:
        data = json.loads(gzip.decompress(Path(path).read_bytes()))
        check(data)
        for field, value in (("mode", "0o755"), ("owner", -1)):
            altered = deepcopy(data)
            altered["sessions"][0]["before"][field] = value
            try:
                check(altered)
            except AssertionError:
                print(Path(path).name, "rejected", field, file=sys.stderr)
            else:
                raise ValueError(field)
    runpy.run_path(str(HERE.parent / "FORWARDED-PUBLIC-DOMAIN-01/audit.py"), run_name="__main__")
