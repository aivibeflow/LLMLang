"""Verify every fixed-width instantiation of an ordinary arithmetic provider."""

import argparse
import json
import operator
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from mcp_e2e import apply_request, local, read_object, scope, server, shutdown_suite_daemons
import run_timing


EDITION = "2.5.8.1.1"
INTEGER_TYPES = ("I8", "I16", "I32", "I64", "U8", "U16", "U32", "U64")
OPERATORS = {"add": "+", "sub": "-", "mul": "*"}
GENERIC_SIGNATURE = "<T>(value: FixedInteger<T>, other: T) -> Option<T>"


def export(name, signature, body, contract, public_contract=None):
    interface = name + "_api"
    return [
        {"op": "put_function", "id": name, "signature": signature,
         "canonical_body": body, "provided_contract": contract},
        {"op": "put_interface", "id": interface, "name": name,
         "public_contract": public_contract if public_contract is not None else contract},
        {"op": "bind", "interface": local(interface), "implementation": local(name),
         "expected_implementation": None},
    ]


def author(client, name, version, operations):
    workspace = client.call("create_package", {"name": name, "language_version": EDITION})
    return client.call("apply_change_set", apply_request(
        workspace["workspace_id"], 0, version, [
            {"op": "set_version", "version": version, "expected_version": None},
            *operations,
        ]))


def author_generic_provider(client, *, mutant=False):
    operations = []
    for operation, operator in OPERATORS.items():
        expression = f"value {operator} other"
        contract = f"{operation}_contract"
        operations.append({"op": "put_contract", "id": contract, "rules": [
            {"kind": "ensures", "predicate": f"result == {expression}"},
            {"kind": "error_declaration", "error_label": "ArithmeticOverflow"},
            {"kind": "error_guard", "error_label": "ArithmeticOverflow",
             "predicate": f"{expression} < integer_min or {expression} > integer_max"},
        ]})
        public_contract = None
        if operation == "mul":
            operations.append({"op": "put_contract", "id": "public_mul", "rules": [
                {"kind": "ensures", "predicate": True},
                {"kind": "error_declaration", "error_label": "ArithmeticOverflow"},
            ]})
            public_contract = local("public_mul")
        if mutant and operation == "add":
            operator = "-"
        operations.extend(export(
            f"stdlib.checked_{operation}", GENERIC_SIGNATURE,
            f"{{ return try_arithmetic(value {operator} other); }}", local(contract), public_contract,
        ))
    version = "test-generic-checked-mutant" if mutant else "test-generic-checked"
    return author(client, "stdlib", version, operations)


def typed_bounds(kind):
    width = int(kind[1:])
    if kind.startswith("I"):
        limit = 1 << (width - 1)
        return -limit, limit - 1
    return 0, (1 << width) - 1


def selected_providers(package):
    metadata = json.loads((package / "package.json").read_text())
    version = metadata["selection"]["version"]
    versions = json.loads((package / "versions.json").read_text())
    version_hash, = (row["versionHash"] for row in versions if row["version"] == version)
    interfaces = json.loads((package / "interfaces.json").read_text())
    functions = json.loads((package / "functions.json").read_text())
    signatures = json.loads((package / "function_signatures.json").read_text())
    bindings = json.loads((package / "bindings.json").read_text())
    providers = {}
    for operation in OPERATORS:
        name = f"stdlib.checked_{operation}"
        interface, = (row["interfaceHash"] for row in interfaces if row["name"] == name)
        implementation, = (row["implHash"] for row in bindings
                           if row["interfaceHash"] == interface and row["versionHash"] == version_hash)
        function, = (row for row in functions if row["implHash"] == implementation)
        signature, = (row["functionSignatureContent"] for row in signatures
                      if row["functionSignatureHash"] == function["functionSignatureHash"])
        if signature != GENERIC_SIGNATURE:
            raise ValueError(f"{name} requires {GENERIC_SIGNATURE}")
        providers[name] = function
    return metadata, providers


def verify_specializations(client, package):
    """Check the selected providers' exact bodies against independent arithmetic models."""
    metadata, providers = selected_providers(package)
    operations = []
    subjects = {}
    for operation, operator in OPERATORS.items():
        name = f"stdlib.checked_{operation}"
        body = providers[name]["canonicalBody"]
        expression = f"value {operator} other"
        for kind in INTEGER_TYPES:
            low, high = typed_bounds(kind)
            specialized_name = f"integer_specializations.{operation}_{kind.lower()}"
            contract = specialized_name + "_contract"
            operations.append({"op": "put_contract", "id": contract, "rules": [
                {"kind": "ensures", "predicate": f"result == {expression}"},
                {"kind": "error_declaration", "error_label": "ArithmeticOverflow"},
                {"kind": "error_guard", "error_label": "ArithmeticOverflow",
                 "predicate": f"{expression} < {low} or {expression} > {high}"},
            ]})
            operations.extend(export(
                specialized_name, f"(value: {kind}, other: {kind}) -> Option<{kind}>",
                body, local(contract),
            ))
            subjects[specialized_name] = (name, kind)
    applied = author(client, "integer_specializations", metadata["snapshot_id"], operations)
    checked = client.call("verify_workspace", scope(applied))["report"]["report"]
    checks = {
        checked["identities"][proof["function"]]["implementation_hash"]: proof
        for proof in checked["checks"]
    }
    evidence = {
        "schema": "llmlang-experimental/generic-arithmetic-specializations/v1",
        "provider_snapshot_id": metadata["snapshot_id"],
        "provider_version": metadata["selection"]["version"],
        "providers": {
            name: {"implementation_hash": row["implHash"],
                   "provided_contract_hash": row["providedContractHash"], "specializations": []}
            for name, row in providers.items()
        },
        "status": checked["status"],
    }
    for specialized_name, (name, kind) in subjects.items():
        identity = applied["identities"][specialized_name]
        proof = checks[identity]
        evidence["providers"][name]["specializations"].append({
            "type_arguments": {"T": kind},
            "specialized_implementation_hash": identity,
            "contract_hash": applied["identities"][specialized_name + "_contract"],
            "body_conformance": proof["body"],
            "public_refinement": proof["refinement"],
            "body_counterexamples": proof.get("body_counterexamples", []),
            "proof": proof,
        })
    return evidence


def observe_published_specializations(client, provider, directory):
    built = client.call("build_package", {
        "snapshot_id": provider["snapshot_id"], "target": "linux-x86_64", "optimize": False,
    })
    operations = {"add": operator.add, "sub": operator.sub, "mul": operator.mul}
    assertions = []
    for name, calculate in operations.items():
        export = built["exports"][f"stdlib.checked_{name}"]
        for kind in INTEGER_TYPES:
            suffix = kind.lower()
            low, high = typed_bounds(kind)
            edges = {low, low + 1, 0, 1, high - 1, high}
            if low < 0:
                edges.add(-1)
            for left in sorted(edges):
                for right in sorted(edges):
                    value = calculate(left, right)
                    expected = f"Some({value}{suffix})" if low <= value <= high else "None"
                    assertions.append(f"assert_eq!({export}(&({left}{suffix}), {right}{suffix}), {expected});")
    source = directory / "published_integers.rs"
    source.write_text("use llmlang_native::*;\nfn main() {\n" + "\n".join(assertions) + "\n}\n", encoding="utf-8")
    executable = source.with_suffix("")
    subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", str(source),
                    "--extern", f"llmlang_native={built['artifact']}", "-o", str(executable)], check=True)
    subprocess.run([executable], check=True, timeout=10)
    return {"target": "linux-x86_64", "snapshot_id": provider["snapshot_id"],
            "specializations": len(operations) * len(INTEGER_TYPES), "observations": len(assertions)}


def check_generic_import(client, provider):
    declarations = [
        {"op": "pin_dependency", "name": "stdlib", "version": provider["version"],
         "expected_version": None},
        {"op": "put_contract", "id": "plain", "rules": []},
    ]
    cases = []
    for kind in INTEGER_TYPES:
        rust = kind.lower()
        cases.append(f"""
            {{
                let mut value = 40{rust};
                let _ = stdlib::checked_add(value, 2{rust});
                let mut borrowed = &mut value;
                let _ = stdlib::checked_add(borrowed, 2{rust});
                let mut nested = &mut borrowed;
                let _ = stdlib::checked_sub(nested, 1{rust});
                let receiver = &mut nested;
                let _ = stdlib::checked_mul(receiver, 2{rust});
            }}
        """)
    declarations.extend(export(
        "generic_checked_consumer.main", "() -> ExitStatus",
        "{\n" + "\n".join(cases) + "\n0\n}", local("plain"),
    ))
    snapshot = client.call("commit_workspace", scope(author(
        client, "generic_checked_consumer", "test-borrowed-integers", declarations,
    )))
    client.call("build_package", {
        "snapshot_id": snapshot["snapshot_id"], "target": "linux-x86_64",
    })
    return {
        "caller_snapshot_id": snapshot["snapshot_id"],
        "integer_types": list(INTEGER_TYPES),
        "receiver_depths": [0, 1, 2, 3],
        "status": "PASSED",
    }


def check_generic_checked_arithmetic(client):
    workspace = author_generic_provider(client)
    revision = scope(workspace)
    report = client.call("verify_workspace", revision)["report"]["report"]
    assert report["status"] == "VERIFIED", report
    inline = report["generic_arithmetic_checks"]
    assert len(inline) == 6, inline
    for group in inline:
        assert group["status"] == "VERIFIED", group
        assert [row["integer_type"] for row in group["specializations"]] == list(INTEGER_TYPES), group

    provider = client.call("commit_workspace", revision)
    package = Path(provider["package_path"])
    portable = json.loads((package / "verification_runs.json").read_text())
    assert len({row["obligationHash"] for row in portable}) == 6, portable
    assert all(row["status"] == "VERIFIED" for row in portable), portable
    uri = f"llmlang://workspace/{workspace['workspace_id']}/verification/{revision['expected_revision']}"
    committed_report = read_object(client, uri)
    checks = committed_report["report"]["report"]["generic_arithmetic_checks"]
    assert len(checks) == 6 and all(group["status"] == "VERIFIED" for group in checks), checks
    assert all(tuple(row["integer_type"] for row in group["specializations"]) == INTEGER_TYPES
               for group in checks), checks
    assert set(committed_report["run_ids"]) <= {run["runId"] for run in portable}

    evidence = verify_specializations(client, package)
    assert evidence["status"] == "VERIFIED", evidence
    for result in evidence["providers"].values():
        assert [row["type_arguments"]["T"] for row in result["specializations"]] == list(INTEGER_TYPES)
        assert all(row["body_conformance"] == row["public_refinement"] == "verified"
                   for row in result["specializations"]), result
    evidence["native_import"] = check_generic_import(client, provider)

    mutant = author_generic_provider(client, mutant=True)
    rejected = client.call("commit_workspace", scope(mutant), succeeds=False)
    assert rejected["code"] == "VerificationFailed", rejected
    report = rejected["verification"]["report"]["report"]
    assert report["status"] == "REJECTED", report
    implementation = mutant["identities"]["stdlib.checked_add"]
    addition, = (group for group in report["generic_arithmetic_checks"]
                 if group["implementation_hash"] == implementation and group["kind"] == "body_conformance")
    assert addition["status"] == "REJECTED", addition
    assert [row["integer_type"] for row in addition["specializations"]] == list(INTEGER_TYPES), addition
    for row in addition["specializations"]:
        assert any(witness["status"] == "confirmed-source"
                   for witness in row["proof"]["body_counterexamples"]), row
    evidence["negative_control"] = addition
    return evidence


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    parser.add_argument("--provider", type=Path, help="check an existing stdlib package")
    parser.add_argument("--dependency", type=Path, action="append", default=[],
                        help="import dependencies of the provider in order")
    parser.add_argument("--evidence-out", type=Path)
    args = parser.parse_args()
    with TemporaryDirectory() as state, run_timing.run("generic-checked-arithmetic"):
        try:
            with server(args.executable.resolve(), Path(state)) as client:
                if args.provider:
                    for dependency in args.dependency:
                        client.call("import_package", {"path": str(dependency.resolve())})
                    provider = args.provider.resolve()
                    imported = client.call("import_package", {"path": str(provider)})
                    evidence = verify_specializations(client, provider)
                    evidence["native_observations"] = observe_published_specializations(client, imported, Path(state))
                else:
                    evidence = check_generic_checked_arithmetic(client)
        finally:
            shutdown_suite_daemons()
    if args.evidence_out:
        args.evidence_out.write_text(json.dumps(evidence, indent=2, sort_keys=True) + "\n")
    if evidence["status"] != "VERIFIED":
        raise SystemExit(1)


if __name__ == "__main__":
    main()
