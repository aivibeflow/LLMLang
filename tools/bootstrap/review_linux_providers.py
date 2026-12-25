"""Reconstruct the Linux comparison catalog and exercise current MCP scope.

The comparison identities are not ordinary function identities. No output of
this command is read by the verifier or used as a trust anchor.
"""

import argparse
import json
from pathlib import Path
import re
import sys
from tempfile import TemporaryDirectory

import regenerate_linux_io as io
import linux_provider_probe

sys.path.insert(0, str(io.ROOT / "tools"))
import check_syscall_projections as old

ACTIVE = set(io.OPERANDS) | set(io.METADATA) | {"lseek"}
SUMMARY = io.REVIEW.with_name("implementation-073-075-linux-catalog-candidate.json")


def table(name):
    return old.read(old.PACKAGES / "syscalls" / f"{name}.json")


def sources():
    return old.unique((f["implHash"], f) for f in table("functions"))


def candidate(report):
    old.check(report)
    manifest = table("manifest")
    registry = old.load_registry()
    provider = report["provider_version"]
    selected = report["selected_implementations"]
    inputs = old.digest(["llmlang-dependent-provider-inputs/v1", provider, {}])
    seek = old.read(io.LSEEK_REVIEW)
    metadata = old.read(io.METADATA_REVIEW)
    io.require(
        inputs == seek["builtin"]["provider_inputs_hash"] == metadata["builtin"]["provider_inputs_hash"],
        "builtin inputs drift",
    )
    signatures = old.unique(
        (r["functionSignatureHash"], r["functionSignatureContent"]) for r in table("function_signatures")
    )
    review = old.read(io.REVIEW)
    reviewed = {name: r["implementation_hash"] for name, r in review["descriptors"].items()}
    reviewed.update(
        {name: r["unified_candidate"]["implementation_hash"] for name, r in review["transfers"].items()}
    )
    reviewed.update({name: r["comparison"]["impl_hash"] for name, r in metadata["wrappers"].items()})
    reviewed["lseek"] = seek["wrapper"]["comparison"]["impl_hash"]
    functions = sources()
    identities, rows, edges = {}, {}, {}
    for pin, row in report["rows"].items():
        signature = signatures[row["signature"]]
        signature = re.sub(r"\b([IU])size\b", r"\1Size", signature)
        if row["mode"] == "ordinary":
            io.require(signature.endswith(" -> AbiResult"), "unexpected ordinary result")
            signature = signature.removesuffix("AbiResult") + "I64"
        # vfork retains its distinct comparison-only return convention.
        key = old.active_signature_hash(manifest, signature)
        function = dict(functions[pin], functionSignatureHash=key)
        identity = old.canonical_identity(function, row["projection"])
        identities[pin] = identity
        rows[pin] = dict(row, signature=key, prototype=signature, comparison=identity)
        for ref in old.references(row["projection"]):
            name = ref["qualified_interface"]
            binding = io.TARGET if name == "builtin.syscall" else {"arch": "", "os": ""}
            contract = ref["required_contract_hash"]
            interface = dict(
                name=name,
                version_hash=provider,
                interface_hash=ref["required_interface_hash"],
                required_contract_hash=contract,
            )
            edge = old.call_obligation(
                manifest,
                identity["impl_hash"],
                row["contract"],
                selected[name],
                contract,
                binding,
                interface,
                provider_inputs_hash=inputs,
            )
            edges[edge["obligation_hash"]] = edge
    io.require(
        {r["name"]: r["comparison"]["impl_hash"] for r in rows.values() if r["name"] in ACTIVE} == reviewed,
        "active comparisons differ",
    )
    catalog = old.candidate_catalog(registry, identities, selected)
    boundaries = old.boundary_rows(manifest, catalog)
    projection = old.selected_manifest(dict(rows=rows, canonical_identities=identities), table, registry, catalog)
    io.require(len(edges) == 359 and len(boundaries) == len(rows) == 358, "incomplete candidate")
    return dict(
        schema="llmlang-linux-comparison-review/v1",
        target=io.TARGET,
        admission=False,
        historical_snapshot=report["package_snapshot"],
        historical_catalog=report["historical_catalog"],
        builtin=dict(version_hash=provider, imports={}, implementations=selected, provider_inputs_hash=inputs),
        rows=rows,
        catalog=catalog,
        boundaries=boundaries,
        obligations=edges,
        selection=projection,
    )


def exercise(server, work, packet):
    review = old.read(io.REVIEW)
    with io.session(server, work / "state") as client:
        builtin = io.author_builtin(client, review["descriptor_catalog"])
        io.require(builtin["version_hash"] == packet["builtin"]["version_hash"], "unexpected builtin version")
        staged = io.apply(
            client,
            io.create(client, "syscalls"),
            "retain-builtin",
            [
                io.PLAIN,
                dict(op="put_import", library="builtin", type="native_package", version=builtin["version_hash"]),
                dict(
                    op="put_interface",
                    id="raw",
                    name="builtin.syscall",
                    signature=io.SIGNATURE,
                    public_contract=io.local("plain"),
                ),
                dict(
                    op="put_interface",
                    id="trap",
                    name="builtin.trap",
                    signature=dict(io.WRAPPERS)["trap"],
                    public_contract=io.local("plain"),
                ),
            ],
        )
        functions = sources()
        refused = {}
        for pin, row in packet["rows"].items():
            name = row["name"]
            if name in ACTIVE:
                continue
            op = io.linux_function("syscalls", "candidate", row["prototype"], functions[pin]["canonicalBody"])[0]
            error = io.apply(client, staged, f"candidate-{row['number']}", [io.PLAIN, op], succeeds=False)
            io.require(error["code"] in ("InvalidArguments", "ValidationFailed"), str(error))
            refused[name] = dict(code=error["code"], message=error["message"])
        io.require(
            len(refused) == 349
            and client.call("inspect_workspace", {"workspace_id": staged["workspace_id"]})["revision"]
            == staged["revision"],
            "unexpected syscall staging",
        )
        checkout = io.clean_git_package(work, builtin)
    with io.session(server, work / "cold") as client:
        restored = client.call("import_package", dict(path=str(checkout)))
        io.require(
            restored["version_hash"] == builtin["version_hash"] and restored["imports"] == {}, "cold builtin drift"
        )
        syscalls, pins = io.author_syscalls(
            client, restored, review, old.read(io.LSEEK_REVIEW), metadata=old.read(io.METADATA_REVIEW)
        )
        io.require(
            syscalls["version_hash"] == "e827c23eea2c12aad0b060fb77ce0e52331ef04db0886ba8633af48b8f4dfe7d"
            and syscalls["imports"] == {"builtin:native_package": builtin["version_hash"]},
            "active syscall package drift",
        )
        io.check_named_syscalls(client, pins)
        linux_provider_probe.exercise(client, work, packet, old)
    return refused


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("projection", type=Path)
    parser.add_argument("server", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    packet = candidate(old.read(args.projection))
    with TemporaryDirectory() as d:
        refused = exercise(args.server.resolve(), Path(d), packet)
    summary = dict(
        schema=packet["schema"],
        target=packet["target"],
        admission=False,
        builtin=packet["builtin"],
        historical_snapshot=packet["historical_snapshot"],
        historical_catalog=packet["historical_catalog"],
        packet_digest=old.digest(packet),
        catalog_digest=old.digest(packet["catalog"]),
        comparison_version=old.digest(packet["selection"], domain="llmlang-selected-publication/v1"),
        comparison_rules=len(packet["boundaries"]),
        comparison_edges=len(packet["obligations"]),
        bindings=len(packet["selection"]["bindings"]),
        modes=dict(old.Counter(r["mode"] for r in packet["rows"].values())),
        ordinary_active=sorted(ACTIVE),
        refused=len(refused),
    )
    with args.output.open("x") as output:
        json.dump(dict(summary=summary, comparison=packet, refusals=refused), output, sort_keys=True, indent=2)
    io.require(summary == old.read(SUMMARY), "candidate has changed, review before replacing its receipt")
    print(json.dumps(summary, sort_keys=True))


if __name__ == "__main__":
    main()
