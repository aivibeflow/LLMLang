"""Check recorded previews against archived wires, package identities and state bytes."""

import base64
import copy
import gzip
import hashlib
import json
from pathlib import Path
import re
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
STDLIB = ROOT / "draft/packages/stdlib"
FORMAT = "llmlang-bool-enumeration/v1"
LABELS = ("first","zip","run_id","implementation_hash","obligation_hash","query_digest",
          "stale","damaged","fallback")


def check(test):
    if not test:
        raise ValueError("unexpected evidence")


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


def same(a, b):
    return json.dumps(a, sort_keys=True) == json.dumps(b, sort_keys=True)


def controls():
    raw = (HERE.parent/"BOOL-WIRE-REFINEMENT-01/service.json").read_bytes()
    check(digest(raw) == "d9e0b47162bee2e37cfec9d969ce460116429bc348b7ad83d0d392bcbbd71044")
    runs = json.loads((STDLIB/"verification_runs.json").read_bytes())
    obs = json.loads((STDLIB/"verification_obligations.json").read_bytes())
    pins = {}
    for name, source in json.loads(raw)["subjects"].items():
        manifest = source["manifest"]
        key = digest(json.dumps([FORMAT, manifest["language_version"],
                                manifest["language_component_registry_digest"], source["wire"]],
                                separators=(",", ":")).encode())
        run, = [r for r in runs if r["runId"] == source["run_id"]]
        obligation, = [o for o in obs if o["obligationHash"] == run["obligationHash"]]
        check(obligation["callerImplHash"] == source["implementation"])
        check(run["obligationHash"] == source["obligation_hash"])
        payload = base64.b64decode(run["certificate"]["payload"], validate=True)
        check(payload == key.encode()+bytes({"first":2,"zip":4}[name]) == bytes(source["payload"]))
        pins[name] = dict(format=FORMAT, implementation_hash=source["implementation"],
                          obligation_hash=source["obligation_hash"], run_id=source["run_id"],
                          query_digest=key)
    return pins


def verify(rows, sha, binary, ws, before, damaged, pins):
    check([r["case"] for r in rows] == list(LABELS))
    for row in rows:
        name = row["case"]
        check(row["sha"] == sha and row["binary"] == binary and "failure" not in row)
        check(type(row["ns"]) is int and row["ns"] > 0)
        check(row["before"] == (damaged if name in ("damaged","fallback") else before))
        args = dict(workspace_id=ws, expected_revision=int(name == "stale"))
        pin = dict(pins["zip"] if name == "zip" else pins["first"])
        if name in pin:
            pin[name] = pins["zip"][name]
        if name != "fallback":
            args["required_boolean_replay"] = pin
        check(same(row["args"], args))
        reply = row["reply"]
        text = json.loads(reply["content"][0]["text"])
        if name not in ("first","zip","fallback"):
            check(reply["isError"] is True and "structuredContent" not in reply)
            check(text["code"] == ("StaleRevision" if name == "stale" else "RequiredEvidenceMissing"))
            check(row["after"] == row["before"])
            continue
        check(reply["isError"] is False and same(reply["structuredContent"], text))
        check(text["report"]["ok"] is True and text["workspace_id"] == ws and text["revision"] == 0)
        check(row["after"] != row["before"])
        entry, = [obj for obj in text["report"]["report"]["sequence_checks"]
                  if obj.get("implementation_hash") == pin["implementation_hash"]
                  and obj.get("history_query_digest") == pin["query_digest"]]
        check(entry["kind"] == "body_conformance" and entry["status"] == "VERIFIED")
        if name == "fallback":
            check(entry["solver_check"] is True and "verification_run_reuse" not in entry)
        else:
            reuse = entry["verification_run_reuse"]
            check(reuse["certificate_rechecked"] is True and entry["solver_check"] is False)
            check(reuse["run_id"] == pin["run_id"] and reuse["obligation_hash"] == pin["obligation_hash"])
            check(entry["certificate_evidence"]["source"] == "replayed")
            check(entry["checked_certificate"]["format"] == FORMAT)
            check(base64.b64decode(entry["checked_certificate"]["payload"], validate=True)
                  == pin["query_digest"].encode()+bytes(2 if name == "first" else 4))


def main(sha, binary, directory):
    check(re.fullmatch("[0-9a-f]{40}", sha) and re.fullmatch("[0-9a-f]{64}", binary))
    out = Path(directory)
    setup = json.loads((out/"setup.json").read_bytes())
    check([item["name"] for item in setup] == ["import_package"]*4+["open_workspace"])
    check([Path(item["args"]["path"]).name for item in setup[:4]] ==
          ["builtin","syscalls","darwin_io","stdlib"])
    check(all(item["reply"]["isError"] is False for item in setup))
    ws = setup[-1]["reply"]["structuredContent"]["workspace_id"]
    seed = gzip.decompress((out/"seed.json.gz").read_bytes())
    state = json.loads(seed)
    pins = controls()
    table = state["workspaces"][ws]["program"]["tables"]["verification_runs"]
    cert = table[pins["first"]["run_id"]]["certificate"]
    cert["payload"] = base64.b64encode(pins["first"]["query_digest"].encode()+bytes([0,255])).decode()
    params = (sha, binary, ws, digest(seed), digest(json.dumps(state).encode()), pins)
    check({p.name for p in out.glob("*.json.gz")} == {"seed.json.gz"} | {n+".json.gz" for n in LABELS})
    rows = [json.loads(gzip.decompress((out/(n+".json.gz")).read_bytes())) for n in LABELS]
    verify(rows, *params)
    print("setup ns", sum(r["ns"] for r in setup))
    for r in rows:
        print(r["case"], r["ns"], r["reply"]["isError"])
    for kind in ("omit","duplicate","subject","revision","verdict","state"):
        trial = copy.deepcopy(rows)
        if kind == "omit":
            trial.pop()
        elif kind == "duplicate":
            trial.append(trial[0])
        elif kind == "subject":
            trial[0]["args"]["required_boolean_replay"]["query_digest"] = pins["zip"]["query_digest"]
        elif kind == "revision":
            trial[0]["sha"] = ""
        elif kind == "verdict":
            trial[0]["reply"]["isError"] = True
        else:
            trial[2]["after"] = ""
        try:
            verify(trial, *params)
        except ValueError:
            print("rejected", kind)
        else:
            raise ValueError(kind)


if __name__ == "__main__":
    main(*sys.argv[1:])
