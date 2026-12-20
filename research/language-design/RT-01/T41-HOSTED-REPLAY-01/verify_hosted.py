"""Check the recorded GitHub run against its exact archived result bytes."""
from hashlib import sha256
import json
from pathlib import Path
from zipfile import ZipFile

HERE = Path(__file__).resolve().parent
INPUT = HERE.parent / "T41-BINARY-ARITHMETIC-PATHS-01"


def main():
    data = json.loads((HERE / "hosted.json").read_bytes())
    job, = data["jobs"]
    assert job["name"] == "archived-proof" and job["conclusion"] == "success"
    assert data["run"]["status"] == "completed" and data["run"]["conclusion"] == "success"
    assert data["run"]["headSha"] == data["merge_checkout"]["parents"][1]
    expected = data["artifact"]
    raw = (HERE / "hosted-artifact.zip").read_bytes()
    assert len(raw) == expected["size_in_bytes"]
    assert "sha256:" + sha256(raw).hexdigest() == expected["digest"]
    with ZipFile(HERE / "hosted-artifact.zip") as archive:
        identical = {}
        for seed in (37, 91):
            pairs = {f"Captured-{seed}.lean": "Captured.lean", f"replay-{seed}.json": "evidence.json",
                     f"lean-{seed}.json": "lean.json"}
            for entry, source in pairs.items():
                assert archive.read(entry) == (INPUT / source).read_bytes()
                identical[entry] = sha256(archive.read(entry)).hexdigest()
        controls = archive.read("identity-controls.txt").decode().splitlines()
        assert controls == ["changed Lean input: refused identity mismatch",
                            "changed checker: refused identity mismatch"]
        lean = archive.read("lean-version.txt").decode().strip()
        python = archive.read("python-version.txt").decode().strip()
        assert lean == json.loads((INPUT / "lean.json").read_bytes())["lean"]
        assert python == "Python 3.12.14"
        assert archive.read("checkout.txt").decode().strip() == data["merge_checkout"]["sha"]
        assert sorted(archive.namelist()) == sorted((*identical, "checkout.txt", "identity-controls.txt",
                                                  "lean-version.txt", "python-version.txt"))
    print(json.dumps({"run": data["run"]["databaseId"], "archive_sha256": expected["digest"],
                      "checkout": data["merge_checkout"]["sha"], "exact_members": identical,
                      "controls": controls, "lean": lean, "python": python}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
