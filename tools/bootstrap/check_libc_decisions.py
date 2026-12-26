"""Stage private portable pthread decisions. Only the standalone witness adds probe bindings."""

import argparse
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

import regenerate_linux_io as io
from unified_cycle_e2e import verify

PINS = {
    "probe_create": "29b71b77b0ede32e25c033e311c3646ace3a67f19ccee3e2870770abe413d3a9",
    "probe_join": "9f7ae7b0059efb7020e8a4c38267d8afa8fed9d5b2cc53ebb2901c842f3d0fbf",
    "probe_output": "eb500bc722d251c6256e79ef6f4cd5abb326ffa4ff11c269399b2af21d722d4f",
}


def table(name):
    return json.loads((io.ROOT / "draft/packages/libc" / f"{name}.json").read_text())


def stage(client, workspace, *, probes=False):
    signatures = {r["functionSignatureHash"]: r["functionSignatureContent"] for r in table("function_signatures")}
    decisions = {r["implHash"]: r for r in table("functions") if "total_scalar" in r["canonicalBody"]}
    io.require(set(decisions) == set(PINS.values()), "unexpected libc decision membership")
    ops = []
    for name, pin in PINS.items():
        row = decisions[pin]
        signature = signatures[row["functionSignatureHash"]]
        source = row["canonicalBody"]
        rules = [
            dict(kind=r["kind"], predicate=r["predicate"]["expression"])
            for r in table("contract_rules")
            if r["contractHash"] == row["providedContractHash"]
        ]
        contract = dict(op="put_contract", id=name + "_rules", rules=rules)
        function = dict(
            op="put_function",
            id=name,
            signature=signature,
            canonical_body=source,
            provided_contract=io.local(contract["id"]),
        )
        wrong = source.replace("0i32", "1i32").replace("35i32", "34i32")
        io.require(wrong != source, "missing negative control")
        for case, rule, body in (("changed", contract, wrong), ("empty", dict(contract, rules=[]), source)):
            refusal = io.apply(
                client, workspace, name + case, [rule, dict(function, canonical_body=body)], succeeds=False
            )
            io.require(
                refusal["code"] in ("InvalidArguments", "ValidationFailed") and "portable total helper" in str(refusal),
                str(refusal),
            )
        ops.extend([contract, function])
        if not probes:
            continue
        ops.extend(
            [
                dict(
                    op="put_interface",
                    id=name + "_api",
                    name="libc." + name,
                    signature=signature,
                    public_contract=io.local(contract["id"]),
                ),
                dict(
                    op="bind",
                    interface=io.local(name + "_api"),
                    implementation=io.local(name),
                    expected_implementation=None,
                ),
            ]
        )
    return io.apply(client, workspace, "libc-decisions", ops)


def author(client):
    staged = stage(client, io.create(client, "libc"), probes=True)
    io.require(verify(client, staged)["report"]["report"]["status"] == "VERIFIED", "decision proof failed")
    return io.publish(client, staged)


def run(server, work):
    with io.session(server, work / "author") as client:
        package = author(client)
        checkout = io.clean_git_package(work, package)
    with io.session(server, work / "cold") as client:
        restored = client.call("import_package", dict(path=str(checkout)))
        io.require(
            restored["version_hash"] == package["version_hash"]
            and restored["imports"] == package["imports"] == {},
            "decision package drift",
        )
        for level in ("O0", "O3"):
            built = client.call(
                "build_package",
                dict(
                    package_name="libc",
                    target="linux-x86_64",
                    optimize=level == "O3",
                    expected_imports={},
                    expected_version_hash=package["version_hash"],
                ),
            )
            exports = built["exports"]
            io.require(set(exports) == {"libc." + name for name in PINS}, "unexpected decision bindings")
            executable = io.compile_witness(
                work,
                built,
                level,
                "decisions",
                f"""
use restored::{{{exports['libc.probe_create']} as create, {exports['libc.probe_join']} as join,
                {exports['libc.probe_output']} as output}};
fn main() {{
    for a in [false,true] {{
        assert_eq!(join(a),if a {{35}} else {{3}});
        for status in [i32::MIN,-1,0,1,i32::MAX] {{
            assert_eq!(output(status,a),a && status==0);
        }}
        for b in [false,true] {{
            for attrs in [false,true] {{
                assert_eq!(create(a,b,attrs),if !a || !b {{22}} else if attrs {{95}} else {{0}});
            }}
        }}
    }}
}}
""",
            )
            subprocess.run([executable], check=True, timeout=10)
        print("Verified test-only libc decision bindings at O0/O3", package["version_hash"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--server", type=Path, required=True)
    with TemporaryDirectory() as directory:
        run(parser.parse_args().server.resolve(), Path(directory))
