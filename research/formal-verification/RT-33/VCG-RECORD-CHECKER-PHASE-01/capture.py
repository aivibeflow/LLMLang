"""Capture independently gateable ordinary cold/warm construction measurements."""

from argparse import ArgumentParser
from hashlib import file_digest
import json
import os
from pathlib import Path
import shlex
from shutil import copyfile
import subprocess
import sys
from tempfile import TemporaryDirectory
import time
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
FIXTURE = json.loads((HERE / "fixture.json").read_bytes())
PLAN = json.loads((HERE / "protocol.json").read_bytes())
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))

from associated_operations_target import function, publish_as, version
from mcp_e2e import apply_request, local, published_verification_runs, read_endpoint, scope, server, stop_suite_daemon
from state_exclusive_call_target import projected_record, projected_state_contract, projected_state_rule
from state_mutation_target import binary, field


def digest(path):
    with Path(path).open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def author(client, arm):
    name, edition = (FIXTURE[key] for key in ("package", "languageVersion"))
    fields = [(item["name"], item["type"]) for item in FIXTURE["fields"]]
    state = projected_state_contract([[name] for name, _ in fields], [projected_state_rule(
        "invariant", FIXTURE[arm]["boundary"], binary(FIXTURE[arm]["operator"], field("items"), field("reserved"))
    )])
    for declared, (_, current) in zip(state["state_signature"]["roles"][0]["shape"]["fields"], fields, strict=True):
        declared["type"] = current
    subject = FIXTURE["function"]
    work = client.call("create_package", {"name": name, "language_version": edition})
    ops = [
        version(arm), {"op": "put_contract", "id": "plain", "rules": []}, state,
        *projected_record("tray", name + "." + FIXTURE["record"], fields, contract=local("rules")),
        function(subject, FIXTURE["signature"], FIXTURE["canonicalBody"]), *publish_as(subject),
    ]
    request = apply_request(work["workspace_id"], work["revision"], arm, ops)
    edited = client.call("apply_change_set", request)
    return edited, request


def wrapper(root, tools):
    observer = root / "z3-observer"
    wires = root / "z3-wire"
    workers = root / "z3-pid"
    wires.mkdir()
    workers.mkdir()
    actual = shlex.quote(str(tools["z3"]))
    observer.write_text(
        '#!/bin/sh\n'
        'if test "$*" = "-in -smt2"; then\n'
        f'  tee {shlex.quote(str(wires))}/$$ | sh -c \'printf "%s\\n" "$$" > "$1"; shift; exec "$@"\' '
        f'launch-z3 {shlex.quote(str(workers))}/$$ {actual} "$@"\n'
        '  exit "$?"\n'
        'fi\n'
        f'exec {actual} "$@"\n'
    )
    observer.chmod(0o700)
    environment = {"Z3": str(observer), "LLMLANG_TIMING_JOURNAL": str(root / "journal.jsonl"),
                   "CHILD_LOG": str(root / "children.jsonl")}
    for key in ("cvc5", "carcara"):
        tool = root / key
        copyfile(HERE / "observe.py", tool)
        tool.chmod(0o700)
        environment["LLMLANG_CERTIFICATE_" + key.upper()] = str(tool)
        environment["ACTUAL_" + key.upper()] = str(tools[key])
    return environment, wires, workers


def journal(path):
    return [json.loads(line) for line in path.read_text().splitlines()] if path.exists() else []


def rss(pid):
    try:
        text = Path(f"/proc/{pid}/status").read_text()
    except FileNotFoundError:
        return None
    line, = [line for line in text.splitlines() if line.startswith("VmHWM:")]
    return int(line.split()[1])


def checkpoint(root, wires, workers, pid):
    return {
        "journal": len(journal(root / "journal.jsonl")),
        "children": len(journal(root / "children.jsonl")),
        "wire_sizes": {path.name: path.stat().st_size for path in wires.iterdir()},
        "daemon_peak_kib": rss(pid),
        "z3_peaks_kib": [value for path in sorted(workers.iterdir())
                         if (value := rss(int(path.read_text()))) is not None],
    }


def phase(client, edited, root, wires, workers, pid):
    before = checkpoint(root, wires, workers, pid)
    call = scope(edited)
    start = time.monotonic_ns()
    reply = client.call("verify_workspace", call)
    elapsed = time.monotonic_ns() - start
    after = checkpoint(root, wires, workers, pid)
    streams = []
    for path in sorted(wires.iterdir()):
        delta = path.read_bytes()[before["wire_sizes"].get(path.name, 0):]
        if delta:
            streams.append(delta.decode())
    return {"elapsed_ns": elapsed, "before": before, "after": after, "request": call, "reply": reply,
            "z3_streams": streams, "spans": journal(root / "journal.jsonl")[before["journal"]:],
            "children": journal(root / "children.jsonl")[before["children"]:]}


def run_arm(tools, root, arm):
    root.mkdir()
    env, wires, workers = wrapper(root, tools)
    catalog = root / "catalog"
    try:
        with patch.dict(os.environ, env), server(tools["server"], catalog, state_store="json", timeout=35) as client:
            pid = read_endpoint(catalog)["pid"]
            edited, authored = author(client, arm)
            inspect = {"workspace_id": edited["workspace_id"]}
            source = client.call("inspect_spg", inspect)["tables"]
            cold = phase(client, edited, root, wires, workers, pid)
            first_table = client.call("inspect_spg", inspect)["tables"]
            warm = phase(client, edited, root, wires, workers, pid)
            second_table = client.call("inspect_spg", inspect)["tables"]
            actual = client.client.call_tool("commit_workspace", scope(edited))
            reply = actual.get("structuredContent")
            if reply is None:
                reply = json.loads(actual["content"][0]["text"])
            published = list(published_verification_runs(reply["package_path"])) if reply.get("package_path") else []
            return {"authored": authored, "identities": edited["identities"], "source": source,
                    "cold": cold, "warm": warm, "cold_obligations": first_table["verification_obligations"],
                    "warm_obligations": second_table["verification_obligations"],
                    "commit": {"error": actual.get("isError", False), "reply": reply, "published_runs": published}}
    finally:
        stop_suite_daemon(catalog)


def main():
    parser = ArgumentParser(description=__doc__)
    for name in ("server", "z3", "cvc5", "carcara", "output"):
        parser.add_argument(name, type=Path)
    parser.add_argument("registration")
    parser.add_argument("--qualification", type=Path)
    args = parser.parse_args()
    tools = {key: getattr(args, key).resolve(strict=True) for key in ("server", "z3", "cvc5", "carcara")}
    hashes = {key: digest(path) for key, path in tools.items()}
    assert hashes == {key: PLAN["tools"][key] for key in tools}
    assert sys.version_info[:3] == (3, 12, 14)
    baseline = PLAN["baseline"]
    for filename, key in (("draft/src/server", "serverTree"), ("draft/src/library", "libraryTree"),
                          ("draft/build/server/Cargo.lock", "cargoLockBlob")):
        observed = subprocess.check_output(["git", "-C", ROOT, "rev-parse", f"{baseline}:{filename}"],
                                           text=True).strip()
        assert observed == PLAN[key], filename
    subprocess.run(["git", "-C", ROOT, "diff", "--exit-code", baseline, "--", "draft/src", "draft/build/server",
                    "draft/build/library"], check=True)
    cpu = min(os.sched_getaffinity(0))
    os.sched_setaffinity(0, {cpu})
    result = {"baseline": baseline, "registration": args.registration, "tools": hashes, "cpu": cpu,
              "protocolSha256": digest(HERE / "protocol.json"), "fixtureSha256": digest(HERE / "fixture.json"),
              "captureSha256": digest(__file__), "observerSha256": digest(HERE / "observe.py"), "pairs": []}
    args.output.parent.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(dir=args.output.parent, prefix="phase-") as tmp:
        root = Path(tmp)
        if args.qualification is None:
            result["qualification_only"] = True
            orders = [("positive", "negative")]
        else:
            from audit import qualify
            record = json.loads(args.qualification.read_bytes())
            assert record["qualification_only"] and record["registration"] == args.registration
            result["qualification"] = qualify(record, tools["carcara"])
            result["qualification_sha256"] = digest(args.qualification)
            assert result["qualification"]["exact_valid"] and result["qualification"]["changed_refused"]
            orders = [("positive", "negative") if i % 2 == 0 else ("negative", "positive") for i in range(6)]
        for i, order in enumerate(orders):
            outcome = {"index": i, "order": order}
            for arm in order:
                outcome[arm] = run_arm(tools, root / (f"{i}-{arm}"), arm)
            result["pairs"].append(outcome)
            args.output.write_text(json.dumps(result, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
