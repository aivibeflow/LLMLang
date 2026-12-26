"""Author and restore just the current Linux 0010 selection over ordinary MCP."""

import argparse
import json
from pathlib import Path
import runpy

import current_linux_examples as current

io = current.io
NAME = "0010-balance-transfer"
OPS = "balance_ops"
ENTRY = "c14e4400d7b64da083bd1f2b28bde8608a6694838892513c0029bf691135a2ca"
MANAGED = runpy.run_path(str(current.DRAFT / "examples" / NAME / "managed.py"))
ROLES = ("builtin", "syscalls", "stdlib", OPS, NAME)
MUTATIONS = [
    ("source, destination, amount, true", "destination, source, amount, true"),
    ("amount, false", "amount, true"),
    ("[(amount, amount)]", "[(amount, 0u64)]"),
    ("&entry[..0]", "&entry[..]"),
    ("source_after, destination_after, debit, credit", "source_after, source_after, debit, credit"),
    ("(source_after, destination_after, &entry[..])", "(destination_after, source_after, &entry[..])"),
]


def graph(work):
    paths = {}
    for name in ROLES:
        base = current.BASE if name in current.raw.BASE else current.PROGRAMS if name == NAME else current.PROVIDERS
        directory = base / name
        clone = io.clean_git_package(work / "git" / name, dict(package_name=name, package_path=directory))
        assert io.archive_files(directory) == io.archive_files(clone)
        paths[name] = clone
    return paths


def load(c, paths, names):
    for key in names:
        pub = c.call("import_package", dict(path=str(paths[key])))
        current.validate(key, pub)


def check_managed(c):
    """Exercise the separate publication gate without invoking a legacy driver."""
    m = MANAGED
    package = m["PACKAGE"]
    refused = c.call("create_package", dict(name=package, language_version=m["EXACT_EDITION"], unified=True),
                     succeeds=False)
    assert refused["code"] == "UnsupportedProfile" and "adoption" in refused["message"]
    ws = io.create(c, package)
    declarations = [dict(op="put_contract", id="plain", rules=[])]
    for op in m["declarations"](exact=True):
        if op["op"] == "bind_structure_type":
            key = op["chosen_type"]["local"].removesuffix("_type")
            op = dict(op="bind_structure", name=op["name"], structure=io.local(key),
                      expected_structure=None, **io.TARGET)
        declarations.append(op)
    ws = io.apply(c, ws, "defs", [*declarations, m["transfer_contract"]()])
    ids = ws["identities"]
    body = m["transfer_body"](ids["domain"], ids["ledger"])
    signature = f"(source: U64, destination: U64, amount: U64, inject_failure: Bool) -> Structure<{package}.TransferResult>"
    fn = dict(op="put_function", id="transfer", signature=signature, canonical_body=body,
              provided_contract=ids["plain"], **io.TARGET)
    err = io.apply(c, ws, "transaction", [fn], succeeds=False)
    assert "unsupported record initializer" in err["message"], err
    # Diagnostic reduction only. Do not stage a version missing the guards.
    tail = "{ match region_admit" + body.split("match region_admit", 1)[1]
    err = io.apply(c, ws, "managedtail", [dict(fn, canonical_body=tail)], succeeds=False)
    assert "expected a returned record literal" in err["message"], err
    alias = dict(mode="shared", domain_contract_hash=ids["domain"], record=dict(struct_impl_hash=ids["ledger"]),
                 role_mapping=dict(source="source", destination="source", journal="journal"))
    ty = json.dumps(dict(managed_region=alias), separators=(",", ":"))
    bad = dict(fn, signature=f"(view: {ty}) -> U64", canonical_body="{ region_read(view, |v| v.source.balance) }")
    err = io.apply(c, ws, "alias", [bad], succeeds=False)
    assert "distinct record members" in err["message"], err
    assert c.call("inspect_workspace", dict(workspace_id=ws["workspace_id"]))["revision"] == ws["revision"]
    print("Managed edition, body and role-alias gates retained", ids["domain"], flush=True)


def run(server, work, backend, stale):
    paths = graph(work)
    with current.session(server, work / "author", backend) as c:
        load(c, paths, ROLES[:-1])
        check_managed(c)
        if stale:
            err = c.call("import_package", dict(path=str(stale)), succeeds=False)
            assert "call obligations disagree" in err["message"], err
        pub = current.numeric.author(c, OPS, stdlib=current.search.VERSION, source_controls=MUTATIONS)
        current.validate(NAME, pub)
        assert current.semantic_files(Path(pub["package_path"])) == current.semantic_files(paths[NAME])
    with current.session(server, work / "cold", backend) as c:
        load(c, paths, ROLES)
        tables = {name: current.package_tables(c, name) for name in ROLES}
        ws = c.call("open_workspace", dict(package_name=OPS))
        helpers = current.verify(c, ws)["report"]["report"]
        entry = current.check_entry(c, NAME, tables[NAME])
        evidence = dict(application=tables[NAME], helpers=tables[OPS], scalar=helpers, entry=entry)
        (work / "evidence.json").write_text(json.dumps(evidence, sort_keys=True))
        for level in (0, 3):
            built = io.build(c, current.selected(NAME), level == 3)
            current.check_build(NAME, built, tables)
            current.numeric.observe(work, OPS, built["artifact"])
            (work / f"O{level}.json").write_text(json.dumps(built["build_inputs"], sort_keys=True))
        print(backend, "restored", ENTRY, flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("--store", choices=["file", "sqlite"], required=True)
    parser.add_argument("--stale", type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires Python assertions")
    run(args.server.resolve(), args.work.resolve(), args.store, args.stale and args.stale.resolve())
