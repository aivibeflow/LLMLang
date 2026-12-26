"""Inspect BOOLEAN-ROWS-01 receipts offline. Does not invoke the measured tools."""
import hashlib
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
data = json.loads((HERE / "evidence.json").read_text())
records = data["commands"]
expected = ("pins platform rustc python cargo archive verus z3 checkout clean dependencies "
            "sources proof tests copy before diff mutant").split()
if not __debug__:
    raise RuntimeError("Run without -O")
assert [r["name"] for r in records] == expected
by_name = {r["name"]: r for r in records}
previous = 0
for r in records:
    assert r["total_seconds"] >= previous + r["elapsed_seconds"] - 1e-6
    assert r["elapsed_seconds"] >= 0
    previous = r["total_seconds"]
    assert previous <= 900
    assert r["exit"] == (1 if r["name"] == "mutant" else 0)
    if r["name"] in ("proof", "tests", "mutant"):
        print(r["name"], r["exit"], round(r["elapsed_seconds"], 3))
print("total seconds", round(previous, 3))


def logs(name):
    record = by_name[name]
    return record["stdout"] + record["stderr"]


for line in logs("pins").splitlines():
    sha, tree = line.split()
    assert f"`{sha}` | `{tree}`" in (HERE / "REPORT.md").read_text()
assert len(logs("pins").splitlines()) == 4
assert logs("archive").split()[0] == "eadaef1792343e7bb8c220d63411d228d898085f5a66bca79e15754cf443b365"
assert "1.100.1" in logs("rustc") and "3.12." in logs("python")
assert "0.2026.12.20.7c69201" in logs("verus") and "4.16.0" in logs("z3")
assert not logs("clean") and not logs("before")
for line in logs("sources").splitlines():
    digest, path = line.split()
    assert hashlib.sha256((ROOT / path).read_bytes()).hexdigest() == digest
settings = data["settings"]
assert [settings[k] for k in ("CARGO_NET_OFFLINE", "CARGO_BUILD_JOBS",
                              "CARGO_PROFILE_TEST_DEBUG")] == ["true", "2", "0"]
proof = ["python3", str((HERE / "prove.py").relative_to(ROOT)), settings["VERUS"]]
assert by_name["proof"]["argv"] == by_name["mutant"]["argv"] == proof
assert by_name["proof"]["cwd"] == by_name["tests"]["cwd"] != by_name["mutant"]["cwd"]
assert by_name["tests"]["argv"] == [
    "cargo", "test", "--locked", "--manifest-path", "draft/build/server/Cargo.toml",
    "--lib", "boolean_certificates::"]
assert "4 verified, 0 errors" in logs("proof")
assert "2 passed; 0 failed" in logs("tests")
for test in ("checks_the_entire_domain_and_the_exact_query",
             "replay_only_annotates_a_complete_refutation_of_the_parsed_wire"):
    assert f"test boolean_certificates::tests::{test} ... ok" in logs("tests")
changes = [line for line in logs("diff").splitlines() if line.startswith(("+", "-"))]
assert changes == ["--- a/draft/src/server/boolean_rows.rs", "+++ b/draft/src/server/boolean_rows.rs",
                   "-    let mut row = 0;", "+    let mut row = 1;"]
assert "3 verified, 1 errors" in logs("mutant")
assert "error: invariant not satisfied before loop" in logs("mutant")
assert "r < row ==> !#[trigger] satisfies(eval, r, assertions)" in logs("mutant")
assert "0 <= r < row ==>" in logs("mutant")
