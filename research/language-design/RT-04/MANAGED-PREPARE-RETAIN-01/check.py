"""Exercise ordered re-admission and the ordinary provider forwarding guard."""
import ctypes
import json
import os
from pathlib import Path
import runpy
from string import Template
import subprocess
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
OLD = runpy.run_path(str(HERE.parent / "NOMINAL-MANAGED-HANDOFF-01" / "check.py"))
BODIES = {name: value["canonicalBody"] for name, value in json.loads((HERE / "bodies.json").read_text()).items()}
for_name = ("function", "publish_as", "version", "apply", "publish", "local", "read_object", "scope", "digest")
function, publish_as, version, apply, publish, local, read_object, scope, digest = (OLD[name] for name in for_name)
PACKAGE = OLD["PACKAGE"]
BASELINE = (HERE / "baseline").read_text().strip()


def variants(client, prior, pins):
    current = client.call("open_workspace", {"snapshot_id": prior["snapshot_id"]})
    workspace, revision = current["workspace_id"], current["revision"]
    type_spec = OLD["managed_argument"]({"domain":pins["open_domain"], "record": pins["open_record"]},
                                         "owned", OLD["MAPS"]["open"])
    sig = f"(receiver: {type_spec}) -> {type_spec}"
    add = apply(client, workspace, revision, "direct", [
        version("2", "1"), OLD["PLAIN"], function("direct_forward", sig, BODIES["direct"]),
        *publish_as("direct_forward"),
    ])
    failures = {}
    for mode in ("alias", "delegated"):
        err = apply(client, workspace, add["revision"], mode,
                    [function("general_forward", sig, BODIES[mode], add["identities"]["plain"])], succeeds=False)
        assert err["code"] == "ValidationFailed" and "directly return its owned region parameter" in err["message"], err
        failures[mode] = err
    variant_a = apply(client, workspace, add["revision"], "amount-two", [
        {"op":"put_contract", "id":"proposal_contract",
         "rules":[{"kind":"ensures", "predicate":"2 <= result <= 3"}]},
        function("proposal", "() -> I64", BODIES["proposal_one"], local("proposal_contract")),
        *publish_as("proposal", contract=local("proposal_contract")),
    ])
    first, _ = publish(client, variant_a)
    ids = variant_a["identities"]
    previous = client.call("open_workspace", {"snapshot_id": first["snapshot_id"]})
    operation = publish_as("proposal", contract=ids["proposal_contract"])[1]
    operation.update(interface=ids["proposal_api"], expected_implementation=ids["proposal"])
    variant_b = apply(client, previous["workspace_id"], previous["revision"], "amount-three", [
        version("3", "2"), function("proposal", "() -> I64", BODIES["proposal_two"], ids["proposal_contract"]),
        operation,
    ])
    second, _ = publish(client, variant_b)
    assert variant_b["identities"]["proposal"] != ids["proposal"]
    return [(first, ids["proposal"]), (second, variant_b["identities"]["proposal"])], failures


def run_consumer(client, index, publication, proposal, pins, implementations):
    workspace = client.call("create_package", {"name": f"prepare_retain_{index}", "language_version": OLD["EDITION"]})
    body = Template(BODIES["entry"]).substitute(pins)
    change = apply(client, workspace["workspace_id"], 0, "prepare-and-consume", [
        version("1"), OLD["PLAIN"],
        {"op":"pin_dependency","name":PACKAGE,"version":publication["version"],"expected_version":None},
        function("entry", "(drift: I64) -> I64", body), *publish_as("entry"),
        {"op":"put_export","interface":local("entry_api"),
         "declaration":{"abi":"linux-x86_64-sysv","symbol":"llmlang_c_prepare_retain"}},
    ])
    native, publication_state = publish(client, change)
    entry = change["identities"]["entry"]
    row = read_object(client, f"llmlang://snapshot/{native['snapshot_id']}/object/functions/{entry}")
    edges = {edge["uri"].split("/")[-1] for edge in row["outgoing"] if edge["relation"] == "Callee"}
    assert edges == set(implementations.values()) | {proposal}, edges
    source = row["row"]["canonical_body"]
    assert source.index("let candidate = region_admit") < source.index(":: open_consume")
    observations = {}
    for level in (0, 3):
        built = client.call("build_package", {"snapshot_id":native["snapshot_id"],"target":"linux-x86_64",
                                              "artifact_kind":"c_shared","optimize":bool(level)})
        artifact = Path(built["artifact"])
        try:
            query = ctypes.CDLL(str(artifact)).llmlang_c_prepare_retain
            query.argtypes, query.restype = [ctypes.c_int64], ctypes.c_int64
            values = [query(drift) for drift in (0, 1)]
            assert values == ([9, 9] if index == 0 else [9 + 16 + 32*6 + 512*7 + 8192*6, 9]), values
            observations[str(level)] = {"artifact_sha256":digest(artifact), "values":values,
                                        "build_status":built["verification_status"]}
        finally:
            artifact.unlink()
    return {"snapshot":native["snapshot_id"],"proposal":proposal,"callees":sorted(edges),
            "canonicalBody":source,"verification":publication_state,"observations":observations}


def main():
    executable = Path(os.environ["LLMLANG_SERVER_RESEARCH"])
    assert digest(executable) == OLD["SERVER_SHA"]
    assert not subprocess.check_output(["git", "-C", ROOT, "diff", "--name-only", OLD["SERVER_SOURCE"],
                                        BASELINE, "--", "draft/src/server", "draft/src/library"])
    with TemporaryDirectory(prefix="rt04-prepare-") as scratch:
        try:
            with OLD["server"](executable, Path(scratch)) as client:
                prior, pins, implementations, _ = OLD["provider"](client)
                providers, refused = variants(client, prior, pins)
                consumers = [run_consumer(client, i, p, proposal, pins, implementations)
                             for i, (p, proposal) in enumerate(providers)]
        finally:
            OLD["shutdown_suite_daemons"]()
    print(json.dumps({"baseline":BASELINE,"server_sha256":digest(executable),"refusals":refused,
                      "consumers":consumers}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
