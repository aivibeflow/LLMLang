"""Make a dev-only copy of unchanged frozen tooling, never consuming Echo input values."""
from pathlib import Path
from shutil import copyfile
import argparse
import json
from hashlib import file_digest

DEV = {"balance-release-success-marker", "balance-release-refusal-marker"}
EXPECTED_SERVER="54c44787f1867483036717251693a39d325849f6870aa89d5b8fac0329865d3a"
BASE="848245533bd2979ae7fc65f5af3157510a13f7b8"
TOOLING=("gate.py","audit_gate.py","native_judge.py")
def sha(path):
    with path.open("rb") as f:
        return file_digest(f,"sha256").hexdigest()

class PrefixOnly:
    """Read the first two exact top-level JSON entries with unbuffered reads."""
    def __init__(self, name):
        self.f=name.open("rb",buffering=0)
    def nonspace(self):
        while (b:=self.f.read(1)) in [b" ",b"\r",b"\t",b"\n"]:pass
        assert b
        return b
    def string(self,first):
        assert first==b'"'
        raw=bytearray(first)
        esc=False
        while (b:=self.f.read(1)):
            raw.extend(b)
            if esc:esc=False
            elif b==b"\\": esc=True
            elif b==b'"':return json.loads(raw)
        raise AssertionError("unterminated key")
    def container(self,first):
        assert first in [b"[",b"{"]
        raw=bytearray(first); depth=1; esc=False; in_string=False
        while (b:=self.f.read(1)):
            raw.extend(b)
            if in_string:
                if esc:esc=False
                elif b==b"\\":esc=True
                elif b==b'"':in_string=False
            elif b==b'"':in_string=True
            elif b in [b"[",b"{"]:depth+=1
            elif b in [b"]",b"}"]:depth-=1
            if depth==0:return json.loads(raw)
        raise AssertionError("unterminated value")
    def dev_data(self):
        try:
            assert self.nonspace()==b"{"
            vals={}
            for i in (0,1):
                if i:assert self.nonspace()==b","
                label=self.string(self.nonspace())
                assert label in DEV and label not in vals
                assert self.nonspace()==b":"
                vals[label]=self.container(self.nonspace())
            assert set(vals)==DEV
            return vals
        finally:self.f.close()

def main():
    p=argparse.ArgumentParser()
    p.add_argument("frozen",type=Path);p.add_argument("dest",type=Path)
    a=p.parse_args(); assert not a.dest.exists(); a.dest.mkdir()
    lock=json.loads((a.frozen/"pins.json").read_bytes())
    assert lock["server_sha256"]==EXPECTED_SERVER and lock["commit"]==BASE
    original_count=len(lock["files"])
    omitted_names={"0002-echo"}
    lock["files"]={path:d for path,d in lock["files"].items()
                   if not any(part.removesuffix(".md") in omitted_names for part in Path(path).parts)}
    assert len(lock["files"])<original_count
    (a.dest/"pins.json").write_text(json.dumps(lock,sort_keys=True,indent=2)+"\n")
    vals={}
    for f in ("projects.json","baseline-cases.json"):
        vals[f]=PrefixOnly(a.frozen/f).dev_data()
        (a.dest/f).write_text(json.dumps(vals[f],indent=2)+"\n")
    assert all(p["split"]=="dev" and p["package"]=="0010-balance-transfer" for p in vals["projects.json"].values())
    marks={f:sha(a.frozen/f) for f in TOOLING}
    for f in TOOLING:
        copyfile(a.frozen/f,a.dest/f)
        assert sha(a.dest/f)==marks[f]
    print(json.dumps({"release_ids":list(vals["projects.json"]),"proof_and_audit_scripts_exact_sha256":marks,
                      "pinned_source_files_count":len(lock["files"]),
                      "excluded_heldout_file_count":original_count-len(lock["files"]),
                      "holdout_fixture_values_materialized":False,
                      "notes":"Exact read-only gated modules; prefix-only dev fixture projection; no model invocation."},sort_keys=True,indent=2))
if __name__=="__main__":main()
