"""Offline receipt verification; no solver run, heap loading, or network access."""
import hashlib
import json
import re
import runpy
import zipfile
from collections import Counter
from pathlib import Path

HERE = Path(__file__).resolve().parent
ZIP = HERE / "hosted-artifact.zip"
DIGEST = "c7b9b134edc021fdc3cda99465e80908cdf6d76a36e9b18eeb04880043a48868"
HEAP = "f719a4b013365dc5144b84e3819ecd81dae9e164eb923d2686ac0e4d6d51b346"
PREP = runpy.run_path(str(HERE / "prepare.py"))


def need(predicate, label):
    if not predicate:
        raise ValueError(label)


def audit(p, manifest, host, proof):
    local = PREP["expected_receipt"]()
    PREP["compare_documents"](local, p)
    PREP["compare_design"](local["execspec_projection"], p["execspec_projection"])
    need(p["selected_session"] == "ASpec" and p["source_commits"] == PREP["EXEC"]["PINS"] and
         p["source_trees"] == local["source_trees"], "wrong subject")
    files = {**p["execspec_projection"]["files"], **p["tracked"], **p["generated"]}
    expected = "".join(f"{files[path]['sha256']}  {path}\n" for path in sorted(files))
    need(len(files) == p["fresh_manifest_entries"] == 96 and manifest == expected.encode()
         and hashlib.sha256(manifest).hexdigest() == p["proof_input_manifest_sha256"], "manifest")
    need(proof in host and "selected_container_exit=0" in host.splitlines(), "container disposition")
    roots = ["src/" + n + "/ROOT" for n in ("Pure", "FOL", "HOL", "Tools")]
    need(Counter(re.findall(r"^(.+): OK$", proof, re.M)) == Counter([*roots, *files]), "input checks")
    need(Counter(re.findall(r"^(.+): OK$", host, re.M)) == Counter([*roots, *files, *files]), "host checks")
    for opt in ["architecture=X64", "effective_skip_proofs=false", "effective_quick_and_dirty=false",
                "effective_document_variants=<>", "selected_aspec_exit=0"]:
        need(proof.splitlines().count(opt) == 1, opt)
    events = re.findall(r"^(Building|Finished) (\w+) (?:\.\.\.|\(\d+:\d+:\d+ elapsed time,.*\))$", proof, re.M)
    need(events == [(e, s) for s in ["Word_Lib", "ASpec"] for e in ["Building", "Finished"]], "session events")
    rows = re.findall(r"^(Word_Lib|ASpec): theory ([\w.-]+) 100% ", proof, re.M)
    need(("ASpec", "ASpec.ArchDecode_A") in rows and ("ASpec", "ASpec.Syscall_A") in rows, "theory milestones")
    need(bool(re.search(rf"^{HEAP}  /[^\n]+/ASpec$", proof, re.M)), "missing recorded heap digest")
    return {"built": [s for e, s in events if e == "Finished"], "prepared_files": len(files),
            "theory_completions": dict(Counter(s for s, _ in rows)),
            "execspec_imports_inside_aspec": sum(s == "ASpec" and n.startswith("ExecSpec.") for s, n in rows),
            "cgroup_memory_peak_bytes": int(re.search(r"^cgroup_metric=memory.peak\n(\d+)$", proof, re.M)[1])}


def main():
    need(hashlib.sha256(ZIP.read_bytes()).hexdigest() == DIGEST, "ZIP identity")
    with zipfile.ZipFile(ZIP) as z:
        p = json.loads(z.read("prepared/preparation.json"))
        m = z.read("prepared/proof-inputs.sha256")
        h, a = [z.read(n).decode() for n in ("proof/host.log", "proof/aspec.log")]
    print(json.dumps(audit(p, m, h, a), sort_keys=True))
    for old, new in [("effective_skip_proofs=false", "effective_skip_proofs=true"),
                     ("Building ASpec ...", "Building ExecSpec ..."), ("ASpec.Syscall_A 100%", "ASpec.Syscall_A 99%")]:
        try:
            audit(p, m, h.replace(old, new), a.replace(old, new))
        except ValueError:
            continue
        raise ValueError("unexpectedly accepted: " + new)
    print("Three post-extraction mutation controls rejected.")


if __name__ == "__main__":
    main()
