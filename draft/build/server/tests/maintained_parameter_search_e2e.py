"""ADR-054 inventory oracle over the maintained unified publications."""
import argparse
from collections import Counter, defaultdict
from hashlib import sha256
import json
from pathlib import Path
import re
import time

from unified_framing_dispatch_e2e import graph_session as session
from unified_parameter_discovery import LINUX, exact, query

DRAFT = Path(__file__).resolve().parents[3]
CATALOG = json.loads(Path(__file__).with_name("fixtures").joinpath("maintained_feature_profiles.json").read_text())


def encode(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"))


def arguments(signature):
    # Independently read the canonical declarations used in this inventory.
    # JSON object commas and nested generic commas do not begin parameters.
    prefix, rest = signature.split("(", 1)
    if "<" in prefix:
        return None
    assert prefix in ("", "safe ", "unsafe "), signature
    params = rest.split(") -> ", 1)[0]
    if not params:
        return ()
    result = []
    for parameter in re.split(r", (?=[a-zA-Z_]\w*: )", params):
        name, value = parameter.split(": ", 1)
        assert name.isidentifier()
        item = json.loads(value) if value.startswith(('"', '{')) else value
        mode = "value"
        if isinstance(item, dict) and "borrow" in item:
            mode, item = item["borrow"], item["type"]
        elif isinstance(item, str) and item.startswith("&"):
            mode, item = ("exclusive", item[5:]) if item.startswith("&mut ") else ("shared", item[1:])
        result.append((encode(item), mode))
    return tuple(result)


def sort_key(row):
    return tuple(row.get(key, "") for key in ("package_name", "binding_version", "interface_name",
                                              "impl_hash", "function_signature_hash"))


def enumerate_rows(name, graph, target):
    system, arch = target.split("-")

    def accepts(row):
        return row["arch"] in ("", arch) and row["os"] in ("", system)

    owners = [name]
    for dep in graph[name]["tables"]["imports"].values():
        if dep["type"] == "native_package":
            assert graph[dep["library"]]["version_hash"] == dep["version"]
            owners.append(dep["library"])
    for owner in owners:
        tables = graph[owner]["tables"]
        version = graph[owner]["version_hash"]
        selected = {}
        for binding in tables["bindings"].values():
            if accepts(binding):
                key = binding["interfaceHash"]
                rank = int(bool(binding["arch"])) + int(bool(binding["os"]))
                assert key not in selected or selected[key][0] != rank
                if key not in selected or selected[key][0] < rank:
                    selected[key] = rank, binding
        bindings = defaultdict(list)
        for _, binding in selected.values():
            bindings[binding["implHash"]].append(binding)
        for pin, func in tables["functions"].items():
            if not accepts(func):
                continue
            key = func["functionSignatureHash"]
            signature = tables["function_signatures"][key]["functionSignatureContent"]
            args = arguments(signature)
            if args is None:
                continue
            row = dict(package_name=owner, version_hash=version, impl_hash=pin,
                       function_signature_hash=key, function_signature_content=signature)
            if owner == name:
                yield args, dict(row, contract_hash=func["providedContractHash"])
            for binding in bindings[pin]:
                interface = tables["interfaces"][binding["interfaceHash"]]
                assert interface["functionSignatureHash"] == key and binding["versionHash"] == version
                yield args, dict(row, binding_version=version, interface_hash=binding["interfaceHash"],
                                 interface_name=interface["name"], contract_hash=interface["publicContractHash"],
                                 binding_target={k: binding[k] for k in ("arch", "os")})


def search(c, name, graph, target):
    scope = dict(package_name=name)
    groups = defaultdict(list)
    for args, row in enumerate_rows(name, graph, target):
        groups[tuple(sorted(kind for kind, _ in args))].append((args, row))
    observed = []
    pages = 0
    for kinds, group in sorted(groups.items()):
        want = sorted((row for _, row in group), key=sort_key)
        parameters = [exact(json.loads(kind)) for kind in reversed(kinds)]
        result = []
        cursor = {}
        while True:
            page = query(c, scope, parameters, target=target, limit=7, **cursor)
            pages += 1
            result.extend(page["matches"])
            if "next_cursor" not in page:
                break
            assert len(page["matches"]) == 7 and len(result) < len(want)
            parameters.reverse()
            cursor = dict(cursor=page["next_cursor"])
        if result != want:
            raise AssertionError((name, kinds, [sort_key(r) for r in want if r not in result][:2],
                                  [sort_key(r) for r in result if r not in want][:2]))
        observed.extend(result)
    stats = Counter("local" if "interface_name" not in r else "public" if r["package_name"] == name
                    else "imported" for r in observed)
    assert stats["local"] == sum(arguments(graph[name]["tables"]["function_signatures"][
        f["functionSignatureHash"]]["functionSignatureContent"]) is not None
        for f in graph[name]["tables"]["functions"].values())
    return dict(stats, groups=len(groups), pages=pages,
                digest=sha256(encode(observed).encode()).hexdigest())


def replay(server, work, profile, store, restore):
    sources = CATALOG["profiles"][profile]
    root = work / profile / store
    state = root / "state"
    if restore:
        root.mkdir(parents=True)
        with session(server, state, store) as c:
            for source in sources:
                pub = c.call("import_package", dict(path=str(DRAFT / source)))
                assert pub["version_hash"] == CATALOG["pins"][source]
    target = "macos-aarch64" if profile == "darwin" else LINUX
    report = {}
    with session(server, state, store) as c:
        graph = {}
        for path in sources:
            name = Path(path).name
            graph[name] = c.call("inspect_spg", dict(package_name=name, mode="raw"))
            assert graph[name]["version_hash"] == CATALOG["pins"][path]
        for name in graph:
            start = time.monotonic()
            report[name] = search(c, name, graph, target)
            print(store, profile, name, report[name], round(time.monotonic() - start, 3), flush=True)
            assert c.call("inspect_spg", dict(package_name=name, mode="raw")) == graph[name]
    (root / "search.json").write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")
    return report


def check_inventory(profile, report):
    # Pin the complete ordered result digests separately from the dynamic
    # table oracle so an accidentally reduced publication cannot pass.
    # The original inventory predates the named compiler selfbuild and
    # the 44-row application stdlib. Keep those two graphs separate.
    report_name = ("implementation-054-wave11-search.json" if profile in ("linux-framing", "linux-examples")
                   else "implementation-054-maintained-search.json")
    evidence = json.loads((DRAFT / "reports" / report_name).read_text())[profile]
    expected = {name: {k: v for k, v in row.items() if k not in ("functions", "version_hash")}
                for name, row in evidence["roots"].items()}
    assert expected == report, profile
    for path in CATALOG["profiles"][profile]:
        assert evidence["roots"][Path(path).name]["version_hash"] == CATALOG["pins"][path]


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("--profile", choices=CATALOG["profiles"], action="append")
    parser.add_argument("--reopen", action="store_true")
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires assertions")
    roots = {str(item.parent.relative_to(DRAFT)) for base in ("examples", "packages")
             for item in (DRAFT / base).rglob("package.pb") if (item.parent / "functions.dump").is_file()}
    assert set(CATALOG["pins"]) == set().union(*CATALOG["profiles"].values()) == roots
    for profile in args.profile or CATALOG["profiles"]:
        file, sqlite = [replay(args.server.resolve(), args.work.resolve(), profile, store, not args.reopen)
                        for store in ("file", "sqlite")]
        assert file == sqlite
        check_inventory(profile, file)
