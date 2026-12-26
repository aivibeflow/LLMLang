"""Portable, unchanged errno tails with explicitly Linux-only export bindings."""
import json
from pathlib import Path
import subprocess
import sys

from check_linux_descriptors import BASE, GROUP, OPERATIONS, RECEIPT, VERSIONS, frames, io, package_tables, scalar, verify
from check_sum_calls import hashed
from active_size_closure import catalog

ROLES = ("close", "lseek", *scalar.ROLES)
NAME = "observer"
PINS = json.loads(RECEIPT.read_bytes())["libc"]["selected"]


def imports(c, paths):
    pubs = {}
    for name, path in paths.items():
        pubs[name] = c.call("import_package", dict(path=str(path)))
    return pubs


def subset(c, pubs):
    # Change the provider publication, preserving all seven actual implementations.
    ws = scalar.link(c, "libc", [
        (pubs["builtin"], ["libc_task_errno_slot", "libc_thread_errno_slot"]),
        (pubs["syscalls"], ROLES),
    ])
    for role in ROLES:
        signature, predicate, body = OPERATIONS[role]
        contract = dict(io.PLAIN, rules=[dict(kind="ensures", predicate=predicate)])
        ws = io.apply(c, ws, role, [contract, *io.linux_function("libc", role, signature, "{ unsafe " + body + " }")])
        assert ws["identities"][role] == PINS["libc." + role]["implementation"]
    verify(c, ws)
    return io.publish(c, ws)


def author(c, pub, *, unrestricted=False):
    package = "unrestricted" if unrestricted else NAME
    ops = [dict(op="put_import", type="native_package", library="libc", version=pub["version_hash"])]
    for role in ROLES:
        sig, predicate, _ = OPERATIONS[role]
        ops += [dict(op="put_contract", id=role, rules=[dict(kind="ensures", predicate=predicate)]),
                dict(op="put_interface", id=role+"_api", name="libc."+role, signature=sig,
                     public_contract=io.local(role))]
    ws = io.apply(c, io.create(c, package), "interfaces", ops)
    ops = []
    for role in ROLES:
        sig, predicate, _ = OPERATIONS[role]
        contract = ws["identities"][role]
        assert contract == PINS["libc." + role]["contract"]
        assert ws["identities"][role+"_api"] == PINS["libc." + role]["interface"]
        source = "{ return libc::" + role + predicate[predicate.index("("):] + "; }"
        fn, api, binding = io.public_function(package, "forward_"+role, sig, source)
        fn["provided_contract"] = api["public_contract"] = contract
        if not unrestricted:
            if role == "dup3":
                changed = source.replace("oldfd, newfd", "newfd, oldfd")
                scalar.reject(c, ws, "swapped", [dict(fn, canonical_body=changed)])
                scalar.reject(c, ws, "width", [dict(fn, signature=sig.replace("I32", "I64", 1))])
            for i, extra in enumerate(("result == 0", "allocate_descriptor(fd)", "linux_x86_64()")):
                stronger = dict(io.PLAIN, rules=[dict(kind="ensures", predicate=p) for p in (predicate, extra)])
                scalar.reject(c, ws, f"{role}-stronger-{i}", [stronger, dict(fn, provided_contract=io.local("plain"))])
            binding.update(io.TARGET)
        ops.extend((fn, api, binding))
    return io.apply(c, ws, "calls", ops)


def inspect(c, ws, pub):
    result = verify(c, ws)
    report = result["report"]["report"]
    assert report["status"] == "PARTIALLY_VERIFIED" and report["primitive_boundaries"] == []
    assert len(report["syscall_checks"]) == 2 * len(ROLES)
    edges = [e for e in result["dependency_upgrade"]["checks"] if e["caller_package"] == NAME]
    assert len(edges) == len(ROLES)
    rows = {}
    for edge in edges:
        role = edge["qualified_interface"]
        pin = PINS[role]
        assert edge["candidate_version"] == pub["version_hash"]
        assert edge["target"] == io.TARGET and edge["binding_scope"] == ["x86_64", "linux"]
        assert edge["status"] == "VERIFIED" and edge["obligation"] == "dependency_compatibility"
        assert edge["impl_hash"] == pin["implementation"]
        assert edge["required_contract_hash"] == edge["candidate_contract_hash"] == edge["provided_contract_hash"] == pin["contract"]
        assert edge["required_interface_hash"] == edge["candidate_interface_hash"] == pin["interface"]
        provider = edge["implementation_proof"]
        assert provider["status"] == "CHECKED_CONDITIONAL" and provider["operation"] == role
        assert edge["assumptions"] == provider["assumptions"] and edge["assumptions"]
        proof = edge["public_forward"]
        assert set(proof) == {"required", "projection", "predicate", "query_hash", "rule_hash", "caller_impl_hash"}
        assert proof["caller_impl_hash"] == edge["caller_impl_hash"]
        ref = proof["required"]
        assert ref == dict(package_slot="libc", qualified_interface=role, required_interface_hash=pin["interface"],
                           required_contract_hash=pin["contract"], function_signature_hash=edge["function_signature_hash"])
        predicate = OPERATIONS[role.split(".")[1]][1]
        assert proof["predicate"] == predicate
        args = predicate.split("(")[1][:-1].split(", ")
        assert proof["projection"] == [["return", {"package_call":ref, "arguments":[["var", a] for a in args]}]]
        data = dict(proof)
        query = data.pop("query_hash")
        assert query == hashed("llmlang-public-errno-forward/v1", ws["manifest"]["language_version"],
                               ws["manifest"]["language_component_registry_digest"], data)
        checks = [r for r in report["syscall_checks"] if r["implementation_hash"] == edge["caller_impl_hash"]]
        assert sorted(r["kind"] for r in checks) == ["body_conformance", "public_refinement"]
        assert all(r["status"] == "PROVED_UNDER_ASSUMPTION" and r["public_forward"] == proof for r in checks)
        rows[role] = dict(caller=edge["caller_impl_hash"], public_query=query,
                          provider_query=provider["query_hash"], context=edge["verification_context_hash"])
    assert set(rows) == {"libc." + r for r in ROLES}
    return rows


def run(server, work, store):
    paths = {n: io.clean_git_package(work/n, dict(package_name=n, package_path=(BASE if n=="builtin" else GROUP)/n))
             for n in VERSIONS}
    with frames.graph_session(server, work/"author", store) as c:
        pub = imports(c, paths)["libc"]
        unbound = author(c, pub, unrestricted=True)
        failed = c.call("verify_workspace", io.scope(unbound))
        assert not failed["report"]["ok"], failed
        assert failed["failures"] and all(f["target"] != io.TARGET for f in failed["failures"])
        print(store, "unrestricted refused", len(failed["failures"]), flush=True)
        c.call("commit_workspace", io.scope(unbound), succeeds=False)
        ws = author(c, pub)
        evidence = inspect(c, ws, pub)
        assert inspect(c, ws, pub) == evidence
        published = io.publish(c, ws)
        paths[NAME] = io.clean_git_package(work/NAME, published)
        tables = package_tables(c, NAME)
        for key, fn in tables["functions"].items():
            assert fn["arch"] == fn["os"] == ""
            assert scalar.old.semantic_identity(fn, fn["semanticBody"]) == dict(impl_hash=key, body_hash=fn["bodyHash"])
        assert len(tables["verification_obligations"]) == 14
        assert {r["status"] for r in tables["verification_runs"].values()} == {"PROVED_UNDER_ASSUMPTION"}
        assert {r["obligationHash"] for r in tables["verification_runs"].values()} == set(tables["verification_obligations"])
        for b in tables["bindings"].values():
            assert [b["arch"],b["os"]] == ["x86_64","linux"]
        print(store, "published", published["version_hash"], len(tables["verification_runs"]), flush=True)
    with frames.graph_session(server, work/"recover", store) as c:
        restored = imports(c, paths)
        assert restored[NAME]["version_hash"] == published["version_hash"]
        for field in ("functions","bindings","interfaces","verification_obligations","verification_runs"):
            assert package_tables(c, NAME)[field] == tables[field]
        assert inspect(c, c.call("open_workspace",dict(package_name=NAME)), pub) == evidence
        for level in ("O0","O3"):
            build = io.build(c, restored[NAME], level=="O3")
            assert build["verification_status"] == "unchecked"
            uses = "".join(f"use restored::{v} as {k.split('forward_')[-1]};\n" for k,v in build["exports"].items())
            src = Path(__file__).with_name("public_errno_calls_witness.rs").read_text()
            exe = io.compile_witness(work, build, level, "observer", uses+src)
            cwd = work / level
            cwd.mkdir()
            subprocess.run([exe], cwd=cwd, check=True, timeout=15)
            scalar.injections(work, level, exe)
        print(store,"recovered and executed",flush=True)
    with frames.graph_session(server, work/"replacement", store) as c:
        pubs = imports(c, {k:paths[k] for k in ("builtin","syscalls")})
        other = subset(c,pubs)
        assert other["version_hash"] != pub["version_hash"]
        failed = c.call("import_package",dict(path=str(paths[NAME])),succeeds=False)
        assert failed["code"] == "MissingDependency", failed
        ws = author(c, other)
        changed = inspect(c, ws, other)
        for role, row in evidence.items():
            assert row["context"] != changed[role]["context"]
            assert dict(row,context=changed[role]["context"]) == changed[role]
        revised = io.publish(c,ws)
        assert revised["version_hash"] == published["version_hash"]
        current = package_tables(c, NAME)
        for field in ("functions","bindings","interfaces","verification_obligations"):
            assert current[field] == tables[field], field
        assert current["imports"] != tables["imports"]
        assert io.build(c,revised,True)["verification_status"] == "unchecked"
        print(store, "replacement",other["version_hash"],"caller obligations preserved",flush=True)
        catalog.refuse(c, revised, optimize=True, expected_build_inputs=build["build_inputs"])
    return dict(caller=published["version_hash"], libc=pub["version_hash"], replacement=other["version_hash"],
                obligations=sorted(tables["verification_obligations"]), checks=evidence,
                replacement_contexts={role:row["context"] for role,row in changed.items()})


if __name__ == "__main__":
    assert __debug__
    root = Path(sys.argv[2]).resolve()
    root.mkdir()
    proofs = run(Path(sys.argv[1]).resolve(), root, sys.argv[3])
    (root/"proofs.json").write_text(json.dumps(proofs,indent=2,sort_keys=True)+"\n")
