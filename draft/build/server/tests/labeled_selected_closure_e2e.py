"""Resolve wave 9 labeled replay exceptions in isolated current selections."""
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from bootstrap_current_unified_boundary_e2e import archived_function_rows, check_source_identities
from unified_active_named_e2e import ROOTS, reauthor
from unified_duplicates_e2e import session
from unified_stdlib_byte_sequence_e2e import clean_git_package
from unified_wave9_named_e2e import BOOT, BUILTIN, DESCRIPTOR, DRAFT, EXTRA, FRAME, OPS, ROWS

FRAMING = "packages/profiles/linux-framing/"
CORE = "packages/profiles/linux-core/"


def groups(targets):
    # Equal version keys can have different imports. Never join these by version alone.
    common = [BUILTIN, FRAMING + "syscalls"]
    descriptors = [BUILTIN, DESCRIPTOR + "syscalls"]
    helpers = [OPS + "calculator_ops", OPS + "balance_ops"]
    applications = sorted(p for p in targets if p.startswith("examples/"))
    return {
        "core": common + [CORE + n for n in ("stdlib", "libc")],
        "numerical": [CORE + "libm"],
        "darwin": ["packages/profiles/darwin/stdlib"],
        "frames": [FRAME + "libc", FRAME + "linux_net"],
        "bootstrap": descriptors + [BOOT + "stdlib"],
        "framing": common + [FRAMING + "stdlib"],
        "linux": common + helpers + [OPS + "stdlib"] + [p for p in applications if "linux-x86_64" in p],
        "descriptors": descriptors + helpers + [DESCRIPTOR + "libc", DESCRIPTOR + "stdlib"]
                       + [p for p in applications if "linux-descriptors" in p],
    }


def exceptions(ledger):
    data = ledger.read_bytes()
    assert sha256(data).hexdigest() == "5829d23196beddc0d38fbdf1effeaad103d5eca49a87616a2d10a747888ec3f2"
    targets = defaultdict(dict)
    for row in json.loads(data):
        for target in row["targets"]:
            if target["trial"][0] != "exact":
                pins = targets[target["path"]]
                assert target["impl"] not in pins
                pins[target["impl"]] = (row["impl"], target)
    assert len(targets) == 20 and sum(map(len, targets.values())) == 145
    return targets


def replay(server, root, group, paths, store, targets):
    state = root / group / store
    selected = {}
    with session(server, state, store, shutdown_timeout=180) as client:
        for key in paths:
            source = DRAFT / key
            name = source.name
            path = clean_git_package(state.parent / (store + "-" + name),
                                     {"package_name": name, "package_path": source})
            pub = client.call("import_package", {"path": str(path)})
            expected = EXTRA.get(key) or ROWS.get(key)
            version = expected["version"] if expected else ROOTS[name]
            assert pub["version_hash"] == version
            if expected:
                assert expected["imports"] == pub["imports"]
            assert all(slot.endswith(":native_package") for slot in pub["imports"])
            imports = {slot.split(":")[0]: pin for slot, pin in pub["imports"].items()}
            assert all(selected[k][0] == v for k, v in imports.items())
            raw = client.call("inspect_spg", {"package_name": name, "mode": "raw"})
            tables = raw["tables"]
            wire = archived_function_rows(path)
            check_source_identities(tables, raw["manifest"], wire)
            selected[name] = (version, imports, tables, key)
            if key in targets and not (group == "descriptors" and key == OPS + "balance_ops"):
                reauthor(client, name, tables, {pin: wire[pin] for pin in targets[key]})
                print(store, group, key, len(targets[key]), pub["verification_status"], flush=True)
    return selected


def bindings(tables, version, pin):
    result = []
    row = tables["functions"][pin]
    for binding in tables["bindings"].values():
        if binding["implHash"] != pin:
            continue
        assert binding["versionHash"] == version
        interface = tables["interfaces"][binding["interfaceHash"]]
        assert interface["interfaceHash"] == binding["interfaceHash"]
        assert interface["functionSignatureHash"] == row["functionSignatureHash"]
        contract = interface["publicContractHash"]
        assert tables["contracts"][contract]["contractKind"] == "function"
        interface = dict(interface)
        if contract != row["providedContractHash"]:
            matches = [r for r in tables["verification_obligations"].values()
                       if r["kind"] == "public_refinement" and r["callerImplHash"] == pin
                       and r["publicContractHash"] == contract]
            assert matches
            interface["refinements"] = sorted(r["obligationHash"] for r in matches)
            rules = tables["contract_rules"].values()
            assert {r["kind"] for r in rules if r["contractHash"] == row["providedContractHash"]} == {"ensures"}
            if any(r["contractHash"] == contract for r in rules):
                assert interface["name"] in ("libm.sqrt", "libm.sqrtl", "libm.sqrt_f80", "libm.sqrt_f64")
                interface["check"] = "wave9_selected_sqrt_refinements"
            else:
                interface["check"] = "empty public rules"
        assert (binding["arch"], binding["os"]) == (row["arch"], row["os"])
        result.append(interface)
    return sorted(result, key=lambda i: i["interfaceHash"])


def resolve(selected, name, call):
    _, imports, tables, _ = selected[name]
    callee = call["calleeImplHash"]
    required = call["callerRequiredContractHash"]
    assert tables["contracts"][required]["contractKind"] == "function"
    provider, = [k for k in (name, *imports) if callee in selected[k][2]["functions"]]
    version, _, source, path = selected[provider]
    provided = source["functions"][callee]["providedContractHash"]
    assert required == provided, (name, callee, required, provided)
    assert source["contracts"][provided]["contractKind"] == "function"
    public = bindings(source, version, callee)
    if provider != name:
        assert imports[provider] == version and public
    return dict(obligation=call, provider=path, version=version, provided=provided, interfaces=public)


def evidence(selected, targets, group):
    for name, (version, imports, tables, path) in selected.items():
        if path not in targets or (group == "descriptors" and path == OPS + "balance_ops"):
            continue
        obligations = sorted(tables["verification_obligations"].values(), key=lambda r: r["obligationHash"])
        for pin, (old, target) in targets[path].items():
            assert version == target["version"]
            assert imports == {k: v for k, kind, v in target["imports"] if kind == "native_package"}
            row = tables["functions"][pin]
            signature = tables["function_signatures"][row["functionSignatureHash"]]
            assert signature["functionSignatureContent"] == target["signature"]
            assert [row["arch"], row["os"]] == target["scope"]
            assert row["bodyHash"] == target["body"]
            assert row["providedContractHash"] == target["contract"]
            assert tables["contracts"][target["contract"]]["contractKind"] == "function"
            public = bindings(tables, version, pin)
            assert sorted(i["name"] for i in public) == target["names"]
            parents = []
            if not public:
                for r in obligations:
                    if r.get("calleeImplHash") == pin and r["kind"] == "call_compatibility":
                        caller = bindings(tables, version, r["callerImplHash"])
                        if caller:
                            parents.append(dict(caller=caller, edge=resolve(selected, name, r)))
                assert parents, (path, pin)
            calls = [resolve(selected, name, r) for r in obligations
                     if r["callerImplHash"] == pin and r["kind"] == "call_compatibility"]
            yield dict(labeled=old, path=path, version=version, imports=imports, implementation=pin,
                       body=row["bodyHash"], signature=row["functionSignatureHash"], scope=target["scope"],
                       provided=target["contract"], interfaces=public, parents=parents, calls=calls)


def combine(selections, targets):
    rows = []
    for group, (file, sqlite) in selections:
        assert file == sqlite, group
        rows.extend(evidence(file, targets, group))
    assert len(rows) == 145
    assert len({r["labeled"] for r in rows}) == 87
    assert len({r["implementation"] for r in rows}) == 88
    assert {(r["path"], r["implementation"]) for r in rows} == {
        (path, pin) for path, pins in targets.items() for pin in pins}
    public = [i for r in rows for i in r["interfaces"]]
    calls = [c for r in rows for c in r["calls"]]
    historical = {r["labeled"] for r in rows}
    assert historical.isdisjoint(r["implementation"] for r in rows)
    assert historical.isdisjoint(c["obligation"]["calleeImplHash"] for c in calls)
    assert len(public) == 166 and len(calls) == 270
    print("public", Counter(i.get("check", "identical") for i in public))
    print("calls", Counter("local" if c["provider"] == r["path"] else "import"
                           for r in rows for c in r["calls"]))
    print("distinct call obligations", len({c["obligation"]["obligationHash"] for c in calls}))
    data = json.dumps(rows, sort_keys=True, separators=(",", ":")) + "\n"
    assert sha256(data.encode()).hexdigest() == "2be1928cf73e38d6e21ecbcd92c5986c949e8bef2e3a3fc620f2f64e63d02990"
    return data


def collect(server, targets):
    with TemporaryDirectory() as tmp, ThreadPoolExecutor(max_workers=2) as pool:
        for group, paths in groups(targets).items():
            jobs = [pool.submit(replay, server, Path(tmp), group, paths, s, targets) for s in ("file", "sqlite")]
            yield group, [job.result() for job in jobs]


if __name__ == "__main__":
    server = Path(sys.argv[1]).resolve(strict=True)
    targets = exceptions(Path(sys.argv[2]))
    result = combine(collect(server, targets), targets).encode()
    print(sha256(result).hexdigest())
    Path(sys.argv[3]).write_bytes(result)
