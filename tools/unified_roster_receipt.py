"""Compare the v2 Linux summary against separately pinned cold MCP observations."""
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess

from check_plans import require

SCHEMA = "llmlang-current-linux-publication-roster/v2"
WITNESS = "llmlang-current-linux-cold-observations/v1"
LEVELS = ("O0", "O3")
STORES = ("file", "sqlite")
TARGET = {"arch": "x86_64", "os": "linux"}
LOCK = "draft/build/server/Cargo.lock"


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def digest(value):
    return sha(json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False,
                          allow_nan=False).encode())


def context(pins, server, expected):
    import check_unified_acceptance as audit
    parents = audit.check_pins(pins)
    require(sha(Path(server).read_bytes()) == expected, "wrong conformance server")
    rustc = os.environ.get("RUSTC", "rustc")
    return dict(pins=pins, parents=parents, repository="aivibeflow/LLMLang", pr=1069,
                subject="draft" if pins["candidate"] == pins["pr_head"] else "test-merge",
                tree=audit.git("rev-parse", pins["candidate"] + "^{tree}").decode().strip(),
                cargo_lock_sha256=sha(audit.git("cat-file", "blob", pins["candidate"] + ":" + LOCK)),
                server_sha256=expected, rustc=subprocess.check_output([rustc, "--version"]).decode().strip(),
                rustc_verbose=subprocess.check_output([rustc, "-vV"]).decode().strip())


def check_build(name, build, level, active, context):
    pkg = active[name]
    require(build["package_name"] == name and build["version_hash"] == pkg["version_hash"]
            and build["imports"] == pkg["imports"] and build["target"] == "linux-x86_64"
            and build["optimize"] is (level == "O3") and build["language_version"] == "2.5.8.1.1"
            and build["runtime_profile"] == "auto" and build["artifact_kind"] == "native"
            and build["rustc"] == context["rustc"] and build["native_resolutions"] == []
            and all(build[key] is None for key in ("pinned_heavy_loop", "pinned_heavy_policy", "pinned_heavy_quantum_ns"))
            and all(re.fullmatch("[0-9a-f]{64}", build[key]) for key in (
                "language_component_registry_digest", "generated_source_sha256")), "wrong build " + name)
    reachable, edges = {name}, set()
    for edge in build["resolved_dependencies"]:
        owner, dep = edge["importer"], edge["library"]
        require((owner, dep) not in edges and active[owner]["imports"][dep + ":native_package"]
                == edge["version_hash"] == active[dep]["version_hash"]
                and edge["imports"] == active[dep]["imports"], "wrong dependency")
        edges.add((owner, dep))
    for _ in range(len(active)):
        reachable |= {dep for owner, dep in edges if owner in reachable}
    require(all(owner in reachable for owner, _ in edges), "unreachable dependency")
    chosen, selected = set(), set()
    for row in build["bindings"]:
        owner, interface, impl = row["package_name"], row["interface_hash"], row["impl_hash"]
        require(owner in reachable and (owner, interface) not in chosen and impl in active[owner]["rows"],
                "invalid binding")
        chosen.add((owner, interface))
        if owner == name:
            selected.add(impl)
    return selected


def verify(data, witness, pins, parents, tree, lock, server_sha256):
    """Keep the historical inventory check separate so probes cannot count as maintained packages."""
    require(data["schema"] == SCHEMA and data["target"] == TARGET and witness["schema"] == WITNESS,
            "wrong evidence schema")
    ctx = witness["context"]
    require(ctx["repository"] == "aivibeflow/LLMLang" and ctx["pr"] == 1069
            and ctx["subject"] == ("draft" if pins["candidate"] == pins["pr_head"] else "test-merge"),
            "wrong subject")
    require(ctx == data["context"] and ctx["pins"] == pins and ctx["parents"] == parents
            and ctx["tree"] == tree and ctx["cargo_lock_sha256"] == lock
            and ctx["server_sha256"] == server_sha256 and re.fullmatch("[0-9a-f]{64}", server_sha256)
            and ctx["rustc_verbose"].splitlines()[0] == ctx["rustc"], "wrong candidate or toolchain")
    active = {k: v["current"] for k, v in data["packages"].items() if v["current"] is not None}
    require(active and set(witness["stores"]) == set(STORES) and data["omitted_packages"]
            == sorted(data["packages"].keys() - active.keys()), "wrong roster coverage")
    for store in STORES:
        records = witness["stores"][store]
        require(records.keys() == active.keys(), "changed cold package set")
        for name, pkg in active.items():
            record, rows = records[name], pkg["rows"]
            require(digest(record) == pkg["cold_sha256"][store], "changed cold evidence " + name)
            tables = record["tables"]
            functions = tables["functions"]
            version = tables["versions"][pkg["version_hash"]]
            require(version["versionHash"] == pkg["version_hash"] and functions.keys() == rows.keys()
                    and {k: v["version"] for k, v in tables["imports"].items()} == pkg["imports"]
                    and record["archive_files"]["functions.dump"] == pkg["functions_dump_sha256"],
                    "changed publication")
            members = set(version["selectedManifest"]["implementations"])
            require(members <= rows.keys() and pkg["outside_manifest"] == sorted(rows.keys() - members),
                    "changed membership")
            require(set(record["builds"]) == set(pkg["build_inputs"]) == set(LEVELS), "missing build")
            require(set(pkg["omitted_as_binding"]) == set(LEVELS) and set(pkg["cold_sha256"]) == set(STORES),
                    "unexpected observation dimensions")
            for level in LEVELS:
                observed = record["builds"][level]
                build = observed["inputs"]
                require(observed["verification_status"] == pkg["verification_status"] == "unchecked"
                        and re.fullmatch("[0-9a-f]{64}", observed["artifact_sha256"])
                        and digest(build) == digest(pkg["build_inputs"][level]), "substituted build")
                selected = check_build(name, build, level, active, ctx)
                require(selected == {k for k, r in rows.items() if level in r["selected_as_binding"]}
                        and pkg["omitted_as_binding"][level] == sorted(rows.keys() - selected),
                        "incorrect selection accounting")
                for b in build["bindings"]:
                    owner = records[b["package_name"]]["tables"]
                    candidates = [item for item in owner["bindings"].values()
                                  if item["interfaceHash"] == b["interface_hash"]
                                  and all(row[k] in ("", v) for row in (item, owner["functions"][item["implHash"]])
                                          for k, v in TARGET.items())]
                    rank = lambda row: bool(row["arch"]) + bool(row["os"])
                    best = max(map(rank, candidates))
                    binding, = (c for c in candidates if rank(c) == best)
                    require(binding["implHash"] == b["impl_hash"], "wrong target binding")
            first = pkg["build_inputs"]["O0"]
            require(first["language_component_registry_digest"] ==
                    pkg["build_inputs"]["O3"]["language_component_registry_digest"], "registry drift")
            for key, row in rows.items():
                fn = functions[key]
                interfaces = [
                    {"name": tables["interfaces"][b["interfaceHash"]]["name"],
                     "contract": tables["interfaces"][b["interfaceHash"]]["publicContractHash"],
                     "scope": [b["arch"], b["os"]]}
                    for b in tables["bindings"].values() if b["implHash"] == key
                ]
                require(interfaces == row["interfaces"], "changed public interface")
                obligations = sorted(h for h, o in tables["verification_obligations"].items()
                                     if o.get("callerImplHash") == key)
                require(fn["implHash"] == key and [fn["arch"], fn["os"]] == row["scope"]
                        and fn["bodyHash"] == row["body_hash"] and fn["functionSignatureHash"] == row["signature"]
                        and fn["providedContractHash"] == row["contract"] and obligations == row["caller_obligations"]
                        and row["premises_sha256"] == digest([tables["verification_obligations"][h] for h in obligations]),
                        "changed identity or caller premise")
                named = fn.get("canonicalTextVersion") == 1
                require(row["versioned_named_text"] is named and row["source_sha256"]
                        == (sha(fn["canonicalBody"].encode()) if named else None), "changed named source")
                signature = tables["function_signatures"][row["signature"]]["functionSignatureContent"]
                preimage = (f'llmlang-function-signature/v2\0{first["language_version"]}\0'
                            f'sha256:{first["language_component_registry_digest"]}\0{signature}')
                require(sha(preimage.encode()) == row["signature"], "wrong signature or registry")
                if named:
                    identity = {"function_signature_hash": row["signature"], "body_hash": row["body_hash"],
                                "provided_contract_hash": row["contract"]}
                    if any(row["scope"]):
                        identity.update(arch=fn["arch"], os=fn["os"])
                    raw = json.dumps(identity, sort_keys=True, separators=(",", ":"), ensure_ascii=False)
                    require(sha(b"llmlang-implementation/v2\0" + raw.encode()) == key, "wrong implementation")
                    raw = json.dumps(fn["semanticBody"], sort_keys=True, separators=(",", ":"), ensure_ascii=False)
                    require(sha(b"llmlang-semantic-ast/v1\0" + raw.encode()) == row["body_hash"], "changed AST")
    return {"stores": list(STORES), "levels": list(LEVELS), "server_sha256": server_sha256,
            "provenance": "pinned cold observations, unchecked builds, independent origin review required"}
