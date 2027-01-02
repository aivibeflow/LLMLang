"""Single HTTP MCP prerequisite check. Preserve the prefix on any failure."""
import hashlib
import json
import os
from pathlib import Path
import runpy
import shutil
import subprocess
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))
from required_boolean_replay_target import PACKAGES, connect_http, daemon

audit = runpy.run_path(str(HERE.parent / "SEQUENCE-REPLAY-01/audit.py"))
digest, one, check = (audit[k] for k in ("digest", "one", "check"))
config = json.loads((HERE / "manifest.json").read_text())
subjects = json.loads((HERE.parent / "BOOL-WIRE-REFINEMENT-01/service.json").read_text())["subjects"]


def git(*args):
    return subprocess.check_output(["git", *args], text=True).strip()


def sha(path):
    with open(path, "rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def log(**event):
    print(json.dumps(event, separators=(",", ":")), flush=True)


def row(reply, impl):
    return one(r for r in reply["report"]["report"]["sequence_checks"]
               if r["kind"] == "body_conformance" and r["implementation_hash"] == impl)


def key(subject, wire):
    manifest = subject["manifest"]
    return digest([audit["FORMAT"], manifest["language_version"],
                   manifest["language_component_registry_digest"], wire])


def run(client, state):
    def rpc(method, **params):
        start = time.monotonic_ns()
        log(method=method, params=params)
        result = client.request(method, **params)
        log(reply=result, ns=time.monotonic_ns() - start)
        return result

    def call(name, **args):
        return rpc("tools/call", name=name, arguments=args)

    def tool(name, **args):
        return audit["successful"](call(name, **args))

    def edit(snapshot, label):
        ws = tool("open_workspace", snapshot_id=snapshot)
        check(ws["revision"] == 0, "opening revision")
        wid = ws["workspace_id"]
        change = tool("apply_change_set", workspace_id=wid, expected_revision=0,
                      idempotency_key="history02-" + label, operations=config[label])
        check(change["revision"] == 1, "edit revision")
        return dict(workspace_id=wid, expected_revision=1), change["identities"]

    def stored(scope):
        uri = f"llmlang://workspace/{scope['workspace_id']}/verification/1"
        item = one(rpc("resources/read", uri=uri)["contents"])
        check(item["uri"] == uri, "wrong resource")
        return audit["read"](item["text"])

    def refuse(scope, pin):
        reply = call("verify_workspace", **scope, required_boolean_replay=pin)
        check(reply["isError"] is True and "structuredContent" not in reply
              and json.loads(one(reply["content"])["text"])["code"] == "RequiredEvidenceMissing",
              "stale pin accepted or wrong error")

    for package in config["imports"]:
        imported = tool("import_package", path=str(PACKAGES / package))
    scope, _ = edit(imported["snapshot_id"], "positive")
    dest = state / "packages/stdlib" / config["positive"][0]["version"]
    check(not dest.exists(), "publication collision")
    issued = tool("verify_workspace", **scope)
    discovered = tool("verify_workspace", **scope)
    old = {r["runId"] for r in json.loads((PACKAGES / "stdlib/verification_runs.json").read_text())}
    pins = {}
    for name, count in config["domains"].items():
        s = subjects[name]
        impl, wire = s["implementation"], s["wire"]
        fresh = row(issued, impl)
        check(issued["report"]["ok"] is True and fresh["solver_check"] is True
              and fresh["status"] == "VERIFIED" and "verification_run_reuse" not in fresh
              and fresh["certificate_evidence"]["source"] == "generated"
              and fresh["history_query_digest"] == key(s, wire), "not freshly issued")
        audit["validate_certificate"](fresh["checked_certificate"], bytes(s["payload"]), key(s, wire), count)
        audit["oracle"](name, wire)
        reuse = row(discovered, impl)["verification_run_reuse"]
        rid = reuse["run_id"]
        check(rid in issued["run_ids"] and rid not in old
              and reuse["obligation_hash"] != s["obligation_hash"], "old context or run")
        pins[name] = dict(format=audit["FORMAT"], implementation_hash=impl, run_id=rid,
                          obligation_hash=reuse["obligation_hash"], query_digest=key(s, wire),
                          query=dict(profile="sequence-bool/v1", wire=wire, rows=count,
                                     history_rows=config["history_rows"]))

    def replay(reply, metered):
        check(reply["workspace_id"] == scope["workspace_id"] and reply["revision"] == 1
              and reply["report"]["ok"] is True, "wrong verification")
        stats = reply["cache_stats"]
        check(stats.get("boolean_history_rows") == 6 if metered else
              "boolean_history_rows" not in stats, "meter")
        for name, pin in pins.items():
            r = row(reply, pin["implementation_hash"])
            reuse = r["verification_run_reuse"]
            check(reuse["run_id"] == pin["run_id"] and reuse["obligation_hash"] == pin["obligation_hash"]
                  and reuse["certificate_rechecked"] is True and reuse["solver_check_avoided"] is True
                  and r["solver_check"] is False and r["status"] == "VERIFIED"
                  and r["certificate_evidence"]["source"] == "replayed"
                  and r["history_query_digest"] == r["certificate_evidence"]["query_digest"] == pin["query_digest"],
                  "wrong replay")
            audit["validate_certificate"](r["checked_certificate"], bytes(subjects[name]["payload"]),
                                          pin["query_digest"], pin["query"]["rows"])

    replay(discovered, False)
    for name, pin in pins.items():
        current = tool("verify_workspace", **scope, required_boolean_replay=pin)
        replay(current, True)
        refuse(scope, dict(pin, run_id=subjects[name]["run_id"]))
        check(stored(scope) == current, "stale run replaced preview")
    committed = tool("commit_workspace", **scope)
    final = stored(scope)
    replay(final, False)
    info = tool("inspect_workspace", workspace_id=scope["workspace_id"])
    check(committed["package_path"] == str(dest) and info["state"] == "committed"
          and committed["revision"] == info["revision"] == 1
          and committed["cache_stats"] == final["cache_stats"], "commit")
    package = {k: json.loads((dest / (k + ".json")).read_text())
               for k in ("package", "verification_runs", "verification_obligations")}
    log(publication=package)
    check(package["package"]["snapshot_id"] == committed["snapshot_id"] == info["snapshot_id"]
          and package["package"]["selection"]["version"] == dest.name, "publication identity")
    for name, pin in pins.items():
        run = one(r for r in package["verification_runs"] if r["runId"] == pin["run_id"])
        obl = one(o for o in package["verification_obligations"] if o["obligationHash"] == pin["obligation_hash"])
        check(run["status"] == "VERIFIED" and run["obligationHash"] == pin["obligation_hash"]
              and digest(["llmlang-verification-run/v2", run["obligationHash"], run["status"],
                          run["toolchainDigest"], run["checkedAt"]]) == pin["run_id"]
              and obl["callerImplHash"] == pin["implementation_hash"] and obl["kind"] == "body_conformance"
              and digest(["llmlang-verification-obligation/v1", dict(kind=obl["kind"],
                         caller_impl_hash=obl["callerImplHash"], verification_context_hash=obl["verificationContextHash"])])
              == pin["obligation_hash"], "published record")
        audit["validate_certificate"](run["certificate"], bytes(subjects[name]["payload"]),
                                      pin["query_digest"], pin["query"]["rows"])

    bad, ids = edit(committed["snapshot_id"], "negative")
    changed = tool("verify_workspace", **bad)
    miss = row(changed, ids["miss"])
    wire = config["negative_wire"]
    check(ids["miss"] != pins["first"]["implementation_hash"] and miss["solver_check"] is True
          and miss["history_query_digest"] == key(subjects["first"], wire) != pins["first"]["query_digest"]
          and miss["status"] == "UNKNOWN" and "checked_certificate" not in miss
          and "verification_run_reuse" not in miss, "changed stream")
    result = subprocess.run([os.environ["Z3"], "-in", "-smt2"], input=wire + "\n(assert yielded)\n(check-sat)\n",
                            text=True, capture_output=True, timeout=10)
    log(solver=result.args, stdout=result.stdout, stderr=result.stderr, exit=result.returncode)
    check(result.returncode == 0 and not result.stderr and result.stdout.split() == ["sat"], "counterexample")
    refuse(bad, pins["first"])
    check(stored(bad) == changed, "changed report replaced")
    log(status="prerequisite-only", pins=pins)


def main(pin, binary):
    check(__debug__ and ROOT == Path.cwd() and git("rev-parse", "HEAD") == pin
          and git("rev-parse", "HEAD^") == config["base"] and not git("status", "--porcelain"), "checkout")
    for path, oid in config["inputs"].items():
        check(git("rev-parse", "HEAD:" + path) == oid, path)
    for name, expected in config["tools"].items():
        path = shutil.which(name)
        check(sha(path) == expected, name)
        if name != "python3":
            check(Path(os.environ[name.upper()]).resolve() == Path(path).resolve(), name)
    log(pin=pin, tree=git("rev-parse", "HEAD^{tree}"), binary=sha(binary), start=time.time_ns())
    with tempfile.TemporaryDirectory() as state, daemon(binary, "--state-dir", state) as (url, token):
        with connect_http(url, token=token, timeout=120) as client:
            run(client, Path(state))


if __name__ == "__main__":
    main(*sys.argv[1:])
