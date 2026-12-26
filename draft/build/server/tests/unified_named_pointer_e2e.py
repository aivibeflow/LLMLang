"""Restore both pointer adapter routes from ordinary MCP publications and clean Git."""

import copy
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

from mcp_e2e import local
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create, session
from unified_named_writers_e2e import function, race, stage
from unified_size_spelling_e2e import apply, digest
from unified_stdlib_byte_sequence_e2e import clean_git_package


POINTER = "CConstPtr<U8>"
CALLBACK = f"CFunction<{POINTER},{POINTER}>"
API = f"unsafe (address: {POINTER}) -> {CALLBACK}"
FOREIGN = f"unsafe (left: {CALLBACK}, right: {CALLBACK}, address: {POINTER}) -> {CALLBACK}"
TARGET = {"arch": "x86_64", "os": "linux"}
POLICIES = {"archive": "static_library_only", "dynamic": "shared_library_only"}


def unary(name):
    return f"unsafe ({name}: {POINTER}) -> {POINTER}"


def base():
    return [{"op": "put_contract", "id": "plain", "rules": []},
            {"op": "set_version", "version": "1", "expected_version": None}]


def interface(name, signature, contract=local("plain"), owner="vendor"):
    return {"op": "put_interface", "id": name + "_api", "name": owner + "." + name,
            "signature": signature, "public_contract": contract}


def binding(name, **scope):
    return {"op": "bind", "interface": local(name + "_api"), "implementation": local(name),
            "expected_implementation": None, **scope}


def providers(work):
    for key in POLICIES:
        src = work / (key + ".c")
        obj = src.with_suffix(".o")
        choice = "a" if key == "archive" else "b"
        src.write_text(f"""typedef const unsigned char *P;
typedef P (*Fn)(P);
Fn ptr_{key}(Fn a, Fn b, P n) {{
    if (!a || !b || a(n)!=n || b(n)!=n || a(0) || b(0)) return 0;
    return {choice};
}}
""")
        subprocess.run(["cc", "-fPIC", "-Werror", "-c", src, "-o", obj], check=True)
        if key == "archive":
            result = work / "libptr_archive.a"
            subprocess.run(["ar", "rcs", result, obj], check=True)
        else:
            result = work / "libptr_dynamic.so"
            subprocess.run(["cc", "-shared", obj, "-o", result], check=True)
        yield result


def vendor(client, named):
    ops = base() + [interface("pick", unary("remote")),
                    function("pick", unary("remote"), "{ remote }", local("plain")), binding("pick")]
    for key, policy in POLICIES.items():
        name = "ptr_" + key
        foreign = {"foreign": {"library": name, "symbol": name, "type": policy, "callingConvention": "C"}}
        ops.extend([interface(name, FOREIGN), {"op": "put_import", "library": name, "type": policy},
                    {**function(name, FOREIGN, foreign, local("plain")), **TARGET}, binding(name, **TARGET)])
    ws = create(client, "vendor")
    bad = copy.deepcopy(ops)
    bad[-2]["canonical_body"]["foreign"]["callingConvention"] = "unknown"
    apply(client, ws, "wrong-convention", bad, succeeds=False)
    if named:
        for op in ops:
            if op["op"] == "put_function" and op["id"].startswith("ptr_"):
                d = op["canonical_body"]["foreign"]
                op["canonical_body"] = (f'extern "C" from "{d["library"]}" /* callback */ '
                                        f'using {d["type"]} symbol "{d["symbol"]}";')
    return publish(client, stage(client, ws, "provider", *ops))


def author(client, version, variable):
    ops = base() + [interface("pick", unary("remote")),
                    {"op": "put_import", "library": "vendor", "type": "native_package", "version": version}]
    ops.extend(interface("ptr_" + key, FOREIGN) for key in POLICIES)
    setup = stage(client, create(client, "client"), "setup", *ops)
    plain = setup["identities"]["plain"]
    ops = [function("identity", unary("leaf"), "{ return leaf; }", plain)]
    for name in ("leaf", "remote"):
        signature = f'unsafe (x: {POINTER}, visit: Callable<{unary(name)}, "{plain}">) -> {POINTER}'
        ops.append(function(name, signature, "{ unsafe { visit(x) } }", plain))
    for index, source in enumerate(("{ return *leaf; }", "{ visit(x) }", "{ unsafe { visit(other) } }")):
        bad = copy.deepcopy(ops)
        bad[index]["canonical_body"] = source
        apply(client, setup, f"invalid-{index}", bad, succeeds=False)
    defs = stage(client, setup, "defs", *ops)
    leaf = defs["identities"]["identity"]
    ops = []
    for name, target in [("leaf", f'call("{leaf}", "{plain}", {variable})'),
                         ("remote", f"vendor::pick({variable})")]:
        pin = defs["identities"][name]
        source = f'{{ unsafe {{ call("{pin}", "{plain}", x, |{variable}| {target}) }} }}'
        ops.append(function(name, unary("x"), source, plain))
    bad = copy.deepcopy(ops)
    bad[0]["canonical_body"] = bad[0]["canonical_body"].replace(leaf, "f" * 64)
    apply(client, defs, "absent-target", bad, succeeds=False)
    apps = stage(client, defs, "applications", *ops)
    targets = apps["identities"]
    thunks = [f'CFunction(|{variable}| call("{targets[key]}", "{plain}", {variable}))'
              for key in ("leaf", "remote")]
    ops = []
    for key in POLICIES:
        source = f"{{ return unsafe {{ vendor::ptr_{key}({thunks[0]}, {thunks[1]}, address) }}; }}"
        ops.extend([{**function(key, API, source, plain), **TARGET}, interface(key, API, plain, "client"),
                    binding(key, **TARGET), {"op": "put_export", "interface": local(key + "_api"),
                    "declaration": {"abi": "linux-x86_64-sysv", "symbol": "llmlang_c_" + key}}])
    bad = copy.deepcopy(ops)
    bad[0]["canonical_body"] = bad[0]["canonical_body"].replace(f", {variable}))", ", address))")
    apply(client, apps, "capture", bad, succeeds=False)
    bound = stage(client, apps, "bound", *ops)
    evidence = verify(client, bound)["dependency_upgrade"]["checks"]
    receipts = sorted((row["implementation_proof"]["native_resolution"] for row in evidence
                       if "native_resolution" in row["implementation_proof"]), key=lambda row: row["impl_hash"])
    assert len(receipts) == 2
    for receipt in receipts:
        pins, = receipt["pointer_callbacks"].values()
        assert [pins[str(i)]["impl_hash"] for i in range(2)] == [targets[k] for k in ("leaf", "remote")]
    return publish(client, bound), receipts


def read(client, name):
    rows = client.call("inspect_spg", {"package_name": name, "mode": "raw"})["tables"]
    texts = []
    for key, row in rows["functions"].items():
        assert row["canonicalTextVersion"] == 1
        assert digest("llmlang-semantic-ast/v1", row["semanticBody"]) == row["bodyHash"]
        payload = {"function_signature_hash": row["functionSignatureHash"], "body_hash": row["bodyHash"],
                   "provided_contract_hash": row["providedContractHash"]}
        if row.get("arch") or row.get("os"):
            payload.update(arch=row["arch"], os=row["os"])
        assert digest("llmlang-implementation/v2", payload) == key == row["implHash"]
        texts.append(row["canonicalBody"])
    if name == "vendor":
        assert "{ return remote; }" in texts
        for key, policy in POLICIES.items():
            assert f'extern "C" from "ptr_{key}" using {policy} symbol "ptr_{key}";' in texts
    else:
        assert "{ return leaf; }" in texts and texts.count("{ unsafe { visit(x) } }") == 2
        assert sum("vendor::pick(" in text for text in texts) == 1
        assert sum("CFunction(" in text for text in texts) == 2
    return rows


def check(binary, work):
    libs = list(providers(work))
    candidates = []
    for variable in ("payload", "address_arg"):
        root = work / variable
        with session(binary, root / "state") as client:
            client.install_archives(*libs)
            provider = vendor(client, named=bool(candidates))
            package, receipts = author(client, provider["version_hash"], variable)
            checkouts = [clean_git_package(root / p["package_name"], p) for p in (provider, package)]
            rows = [read(client, name) for name in ("vendor", "client")]
            assert sum(f"|{variable}|" in row["canonicalBody"] for row in rows[1]["functions"].values()) == 4
            pins = {k: package[k] for k in ("version_hash", "imports")}
            candidates.append((checkouts, rows, pins, receipts))
    first, second = candidates
    assert first[2] == second[2]
    assert first[1][0] == second[1][0]
    for table in ("functions", "function_signatures"):
        assert (first[0][0] / (table + ".dump")).read_bytes() == (second[0][0] / (table + ".dump")).read_bytes()
    for table in ("bindings", "function_signatures", "interfaces", "imports"):
        assert first[1][1][table] == second[1][1][table]
    assert first[1][1]["functions"].keys() == second[1][1]["functions"].keys()
    for i, store in enumerate(("file", "sqlite")):
        state = work / store
        paths, rows, pins, receipts = candidates[i]
        with session(binary, state, store) as client:
            client.install_archives(*libs)
            for path, expected in zip(paths, rows, strict=True):
                published = client.call("import_package", {"path": str(path)})
                assert read(client, path.name) == expected
                assert published["package_name"] == path.name
                live = state / "packages" / path.name / "@unified"
                assert (live / "functions.dump").read_bytes() == (path / "functions.dump").read_bytes()
        winner, _ = race(binary, state, store, [entry[0][1] for entry in candidates], current=pins)
        assert winner == i
        with session(binary, state, store) as client:
            assert read(client, "client") == rows[1]
            request = {"target": "linux-x86_64", "package_name": "client", "artifact_kind": "c_shared",
                       "expected_native_resolutions": receipts}
            bad = copy.deepcopy(request)
            bad["expected_native_resolutions"][0]["pointer_callbacks"] = {}
            assert client.call("build_package", bad, succeeds=False)["code"] == "MissingDependency"
            source = state / "client.c"
            source.write_text("""typedef const unsigned char *P;
typedef P (*Fn)(P);
int main(void) {
    unsigned char n=7;
    Fn a=llmlang_c_archive(&n), b=llmlang_c_dynamic(&n);
    return !a || !b || a(&n)!=&n || b(&n)!=&n || a(0) || b(0);
}
""")
            for optimize in (False, True):
                result = client.call("build_package", dict(request, optimize=optimize))
                assert result["verification_status"] == "unchecked"
                assert result["verification_context"]["foreign_assumptions"] == "ASSUMED"
                subprocess.run(["cc", "-Werror", "-include", result["header"], source,
                                result["artifact"], "-o", state / "test"], check=True)
                subprocess.run([state / "test"], check=True)
            print(store, "restored and ran both named pointer adapters")


if __name__ == "__main__":
    with TemporaryDirectory() as root:
        check(Path(sys.argv[1]).resolve(), Path(root))
