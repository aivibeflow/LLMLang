"""Record typed workspace result, actual resource events and matched fresh retry."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import runpy
import subprocess
import sys
import tempfile
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
PREVIOUS = Path("research/formal-verification/RT-33/RECORD-CLAIM-REUSE-01/check.py")


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def normalization(events, children):
    ledger = []
    for event in events:
        pid = event.pop("pid")
        if pid not in children:
            children[pid] = len(children)
        ledger.append({**event, "child": children[pid]})
    return ledger


def observe(client, work, setup, helper, commit=False, succeeds=True):
    from mcp_e2e import scope

    state, events, children = setup
    before = events.stat().st_size
    if commit:
        reply = client.call("commit_workspace", scope(work), succeeds=succeeds)
        if succeeds:
            from mcp_e2e import published_verification_runs
            runs = published_verification_runs(Path(reply["package_path"]))
            run_summary = sorted((row["kind"], run["status"], row["obligationHash"], "certificate" in run)
                                 for run, row in runs)
            verdict = {"published": True, "runs": run_summary}
        else:
            verdict = summarize(reply["verification"], work, helper)
            verdict.update({"published": False, "code": reply["code"]})
    else:
        verdict = summarize(client.call("verify_workspace", scope(work)), work, helper)
    transactions = normalization([json.loads(line) for line in events.read_bytes()[before:].splitlines()], children)
    cache = sorted(entry.name for entry in (state / "proof-cache").glob("*") if entry.is_file())
    return {"verdict": verdict, "backend": transactions, "cache_entries": len(cache)}


def summarize(verification, work, helper):
    report = verification["report"]["report"]
    rows = helper["selected_rows"](verification, work["identities"])
    return {"status": report["status"], "rows": rows, "reused_state_checks": report["reused_state_checks"],
            "check_stats": verification["cache_stats"],
            "failures": [failure["kind"] for failure in verification["failures"]]}


def tool_boundary(client):
    tools = client.request("tools/list")
    assert isinstance(tools, dict)
    return {item["name"]: item["inputSchema"] for item in tools["tools"]
            if item["name"] in ("verify_workspace", "commit_workspace")}


def ordinary(label, track, base, args, helper):
    from mcp_e2e import server, stop_suite_daemon

    work = base / (label + "-" + track)
    work.mkdir()
    state = work / "state"
    controls, events = work / "setting", work / "events.jsonl"
    controls.write_text("1" if track == "transition" else "0")
    events.touch()
    children = {}
    setup = state, events, children
    env = {"Z3": str(args.z3 if track == "direct" else base / "z3"), "LLMLANG_RESOURCE_TEST_Z3": str(args.z3),
           "LLMLANG_RESOURCE_TEST_SETTING": str(controls), "LLMLANG_RESOURCE_TEST_EVENTS": str(events)}
    try:
        with patch.dict(os.environ, env), server(args.server, state) as client:
            schema = tool_boundary(client)
            authored = helper["author"](client, label, "1")
            results = {"scope": authored["identities"], "schema": schema}
            if track == "transition":
                results["low_first"] = observe(client, authored, setup, helper)
                results["low_repeat"] = observe(client, authored, setup, helper)
                results["low_commit"] = observe(client, authored, setup, helper, commit=True, succeeds=False)
                controls.write_text("0")
            results["retry" if track == "transition" else "fresh"] = observe(client, authored, setup, helper)
            results["repeat"] = observe(client, authored, setup, helper)
            results["commit"] = observe(client, authored, setup, helper, commit=True, succeeds=(label != "wrong"))
    finally:
        stop_suite_daemon(state)
    return results


def wire_formula(transaction):
    request = transaction["request"]
    assert request[0] == "(reset)" and request[-2:] == ["(check-sat)", '(echo "llmlang-response-end")']
    return "\n".join(line for line in request if not line.startswith("(set-option :timeout ")) + "\n"


def exhaust(transaction, z3, label):
    script = wire_formula(transaction).split("(check-sat)")[0]
    query = "".join(f"(push 1)\n(assert (= record_input_0 {value}))\n(check-sat)\n(pop 1)\n"
                    for value in range(256))
    result = subprocess.run([z3, "-in", "-smt2"], input=script + query, capture_output=True, text=True,
                            timeout=15, check=True)
    assert not result.stderr
    replies = result.stdout.splitlines()
    assert replies == ["sat" if label == "wrong" else "unsat"] * 256
    return {"sat": replies.count("sat"), "unsat": replies.count("unsat"), "inputs": [0, 255]}


def actual_checks(events):
    return [event for event in events if event["event"] == "transaction" and "(check-sat)" in event["request"]]


def run(args):
    for name, expected in PROTOCOL["previous_pins"].items():
        assert digest(args.root / name) == expected, name
    assert digest(args.server) == PROTOCOL["server_sha256"]
    helper = runpy.run_path(str(args.root / PREVIOUS))
    results = {}
    with tempfile.TemporaryDirectory(prefix="typed-resource-") as temp:
        base = Path(temp)
        launcher = base / "z3"
        launcher.write_text(f"#!{sys.executable}\n" + (HERE / "backend.py").read_text())
        launcher.chmod(0o700)
        for label in ("A", "wrong"):
            transition = ordinary(label, "transition", base, args, helper)
            fresh = ordinary(label, "fresh", base, args, helper)
            direct = ordinary(label, "direct", base, args, helper)
            query = actual_checks(fresh["fresh"]["backend"])[0]
            results[label] = {"transition": transition, "fresh": fresh, "direct": direct,
                              "grounded": exhaust(query, args.z3, label)}
    return {"base": PROTOCOL["baseline"], "protocol_sha256": digest(HERE / "protocol.json"),
            "direct_control_protocol_sha256": digest(HERE / "direct-control-protocol.json"),
            "z3_sha256": digest(args.z3), "server_sha256": digest(args.server),
            "python": platform.python_version(), "results": results}


def main():
    parser = argparse.ArgumentParser()
    for key in ("root", "server", "z3", "evidence"):
        parser.add_argument(key, type=Path)
    args = parser.parse_args()
    for key in ("root", "server", "z3"):
        setattr(args, key, getattr(args, key).resolve())
    for folder in ("draft/build/server", "draft/build/server/tests"):
        sys.path.insert(0, str(args.root / folder))
    output = run(args)
    args.evidence.write_text(json.dumps(output, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    main()
