"""Capture exact MCP requests, responses and Z3 streams for the fixed benign cases."""

import argparse
from hashlib import file_digest
import json
import os
from pathlib import Path
import platform
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PLAN = json.loads((HERE / "protocol.json").read_bytes())
BODIES = {key: obj["canonicalBody"] for key, obj in json.loads((HERE / "bodies.json").read_bytes()).items()}
sys.path.insert(0, str(ROOT / "draft/build/server/tests"))

from associated_operations_target import PLAIN, borrow, function, publish_as, version
from mcp_e2e import apply_request, local, published_verification_runs, scope, server, shutdown_suite_daemons
from package_certificates_target import traced_z3
from state_exclusive_call_target import projected_record, projected_state_contract, projected_state_rule
from state_mutation_target import binary, field


class Transcript:
    def __init__(self, session, streams):
        self.session = session
        self.streams = streams
        self.entries = []

    def call(self, name, request):
        before = {path: path.stat().st_size for path in self.streams.iterdir()}
        result = self.session.client.call_tool(name, request)
        response = result.get("structuredContent")
        if response is None:
            response = json.loads(result["content"][0]["text"])
        wires = []
        for path in sorted(self.streams.iterdir()):
            delta = path.read_bytes()[before.get(path, 0):]
            if delta:
                wires.append(delta.decode("utf-8"))
        self.entries.append({"tool": name, "request": request, "isError": result.get("isError", False),
                             "response": response, "solverStreams": wires})
        return response

    def apply(self, workspace, key, operations):
        return self.call("apply_change_set", apply_request(workspace["workspace_id"], workspace["revision"], key,
                                                           operations))

    def inspect(self, workspace):
        return self.call("inspect_spg", {"workspace_id": workspace["workspace_id"]})

    def finish(self, candidate, warm=False):
        self.inspect(candidate)
        self.call("verify_workspace", scope(candidate))
        if warm:
            self.call("verify_workspace", scope(candidate))
        commit = self.call("commit_workspace", scope(candidate))
        if package := commit.get("package_path"):
            self.entries[-1]["publishedRuns"] = list(published_verification_runs(package))


def state_case(capture, label, arm):
    profile = PLAN["stateProtocol"]
    package = profile["package"]
    workspace = capture.call("create_package", {"name": package, "language_version": profile["languageVersion"]})
    leaf = f"Structure<{package}.Leaf>"
    owner = f"Structure<{package}.Owner>"
    lower = [*profile["path"], "lower"]
    upper = [*profile["path"], "upper"]
    leaf_rules = projected_state_contract([["lower"], ["upper"]], [
        projected_state_rule("invariant", "write", binary("le", field("upper"), {"op": "int", "value": 2})),
        projected_state_rule("invariant", "operation_exit", binary("le", field("lower"), field("upper"))),
    ]) | {"id": "leaf_rules"}
    owner_rules = projected_state_contract([lower, upper, ["reserve"]], [
        projected_state_rule("invariant", "write", binary("le", field("lower") | {"path": lower},
                                                         {"op": "int", "value": 1})),
        projected_state_rule("transition", "operation_exit", binary("eq", field("reserve", "after"),
                                                                     field("reserve", "before"))),
    ]) | {"id": "owner_rules"}
    for rules in (leaf_rules, owner_rules):
        rules["state_signature"]["compatibility"] = "static"
    declaration = capture.apply(workspace, "providers", [
        version("1"), PLAIN, leaf_rules, owner_rules,
        *projected_record("leaf", f"{package}.Leaf", [("lower", "I64"), ("upper", "I64")],
                          contract=local("leaf_rules")),
        *projected_record("branch", f"{package}.Branch", [("base", {"struct_impl_hash": local("leaf")})]),
        *projected_record("owner", f"{package}.Owner", [("reserve", "I64")],
                          [{"name": "left", "struct_impl_hash": local("branch")}], local("owner_rules")),
        function("provider", f"(self: {borrow(leaf, 'exclusive')}) -> Unit", BODIES[arm["provider"]]),
        *publish_as("provider"),
    ])
    if "identities" not in declaration:
        return
    ids = declaration["identities"]
    body = BODIES[arm["caller"]].replace("@provider@", ids["provider"]).replace("@plain@", ids["plain"])
    candidate = capture.apply(declaration, label, [
        PLAIN, function("caller", f"(self: {borrow(owner, 'exclusive')}) -> Unit", body), *publish_as("caller"),
    ])
    if "identities" in candidate:
        capture.finish(candidate, warm=label == "call_reference")


def loop_case(capture, label):
    profile = PLAN["loopProtocol"]
    workspace = capture.call("create_package", {"name": profile["package"], "language_version": profile["languageVersion"]})
    declared = local("position_contract")
    candidate = capture.apply(workspace, label, [
        version("1"),
        {"op": "put_contract", "id": "position_contract",
         "rules": [{"kind": "ensures", "predicate": profile["predicate"]}]},
        function("position_iter", "<T>(value: MutIterator<T>, predicate: CallableMut<T,Bool>) -> Option<Usize>",
                 BODIES[label], declared),
        *publish_as("position_iter", "stdlib.position_iter", declared),
    ])
    if "identities" in candidate:
        capture.finish(candidate)


def scalar_case(capture, label):
    profile = PLAN["recursionProtocol"]
    workspace = capture.call("create_package", {"name": "rank_wave", "language_version": profile["languageVersion"]})
    workspace_request = {"workspace_id": workspace["workspace_id"]}
    capture.call("inspect_workspace", workspace_request)
    zero = local("zero")
    candidate = capture.apply(workspace, label, [
        version("1"), {"op": "put_contract", "id": "zero",
                       "rules": [{"kind": "ensures", "predicate": profile["contract"]}]},
        function("leaf", profile["signature"], BODIES["scalar_leaf"], zero),
        function("count", profile["signature"], BODIES[label], zero),
        *publish_as("count", contract=zero),
    ])
    capture.call("inspect_workspace", workspace_request)
    if "identities" in candidate:
        capture.inspect(candidate)


def digest(path):
    with Path(path).open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("z3", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("registration")
    args = parser.parse_args()
    identity = {name: digest(path.resolve(strict=True)) for name, path in (("server", args.server), ("z3", args.z3))}
    assert identity == {name: PLAN["toolchain"][name + "Sha256"] for name in identity}, identity
    assert platform.python_version() == PLAN["toolchain"]["python"]
    assert platform.machine() == "x86_64" and platform.system() == "Linux"
    baseline = PLAN["baseline"]
    for path, expected, obj in (("draft/src/server", "serverTree", "tree"),
                                ("draft/src/library", "libraryTree", "tree"),
                                ("draft/build/server/Cargo.lock", "cargoLockBlob", "blob")):
        assert subprocess.check_output(["git", "-C", ROOT, "rev-parse", f"{baseline}:{path}"],
                                       text=True).strip() == PLAN[expected], (path, obj)
    subprocess.run(["git", "-C", ROOT, "diff", "--exit-code", baseline, "--", "draft/src", "draft/build/server",
                    "draft/build/library"], check=True)
    observation = {"baseline": baseline, "registration": args.registration, "seed": os.environ["PYTHONHASHSEED"],
                   "tools": identity, "captureSha256": digest(__file__), "protocolSha256": digest(HERE / "protocol.json"),
                   "bodiesSha256": digest(HERE / "bodies.json"), "arms": {}}
    args.output.parent.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(dir=args.output.parent, prefix="wave-") as directory:
        scratch = Path(directory)
        for label, arm in PLAN["arms"].items():
            case = scratch / label
            case.mkdir()
            serial = {"transcript": []}
            observation["arms"][label] = serial
            try:
                with patch.dict(os.environ, Z3=str(args.z3.resolve()), LC_ALL="C"):
                    proxy, streams = traced_z3(case)
                    with patch.dict(os.environ, Z3=str(proxy)), server(args.server.resolve(), case / "catalog",
                                                                       timeout=30) as client:
                        capture = Transcript(client, streams)
                        serial["transcript"] = capture.entries
                        if label.startswith("call_"):
                            state_case(capture, label, arm)
                        elif label.startswith("position_"):
                            loop_case(capture, label)
                        else:
                            scalar_case(capture, label)
            except Exception as error:
                serial["captureError"] = f"{type(error).__name__}: {error}"
            finally:
                shutdown_suite_daemons()
                args.output.write_text(json.dumps(observation, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
