"""Follow a joined field borrow into an exact cross-package mutation."""
import sys
from pathlib import Path
from tempfile import TemporaryDirectory

from mcp_e2e import local
from unified_parent_record import (TARGET, apply, create, declaration, invariant, public_function,
                                   run_native_witness, scope, session)


def operation(owner, ids, name, signature, source):
    ops = public_function(owner, name, signature, source)
    ops[0]["provided_contract"] = ops[1]["public_contract"] = ids["plain"]
    ops[0].update(TARGET)
    ops[2].update(TARGET)
    return ops


def borrow(pin, mode="exclusive"):
    return '{"borrow":"' + mode + '","type":{"struct_impl_hash":"' + pin + '"}}'


def layout(owner, bounded):
    group = declaration(owner, "group", "tag", [("first", "leaf"), ("second", "leaf")])
    root = declaration(owner, "root", "total", [("group", "group")])
    if owner in ("strict", "published"):
        group[1]["copy_policy"] = root[1]["copy_policy"] = "copyable"
    root[1]["fields"].insert(0, {"name": "dst", "type": {"struct_impl_hash": local("leaf")}})
    root[2]["fields"].append({"name": "dst", "options": [{"layout_hash": local("leaflayout")}]})
    rule = invariant("rootrules", ["dst", "amount"], "le" if bounded else "ge")
    if bounded:
        rule["rules"][0]["predicate"]["right"]["value"] = 5
    rule["rules"][0]["check_boundary"] = "write"
    root[0] = rule
    return group + root


def check_boundaries(client, work):
    # The same shared source can feed both destinations. Its aliases end at
    # this call. Each rule has its own boundary, even within one contract.
    for owner, interval in [("strict", "write"), ("published", "operation_exit")]:
        leaf = declaration(owner, "leaf", "amount")
        leaf[1]["copy_policy"] = "copyable"
        rows = layout(owner, False)
        state = rows[0]
        paths = [[parent, "amount"] for parent in ["first", "second"]]
        shape = state["state_signature"]["roles"][0]["shape"]["fields"]
        shape.extend({"path": path, "type": "I64"} for path in paths)
        left, right = [{"op": "field", "role": "self", "state": "current", "path": path} for path in paths]
        state["rules"][0]["check_boundary"] = "write"
        state["rules"].append({"kind": "invariant", "check_boundary": interval,
                               "predicate": {"op": "binary", "operator": "eq", "left": left, "right": right}})
        base = apply(client, create(client, owner), "base", [
            {"op": "put_contract", "id": "plain", "rules": []}, *leaf, *rows,
        ])
        ids = base["identities"]
        leaf, group, root = ids["leaf"], ids["group"], ids["root"]
        immutable, mutable = borrow(leaf, "shared"), borrow(leaf)
        sig = f"(x: {immutable}, a: {mutable}, y: {immutable}, b: {mutable}) -> Unit"
        copy = operation(owner, ids, "duplicate", sig, "{ a.amount = x.amount; b.amount = y.amount; }")
        source = f"""{{
            Record_{root} {{
                group: Record_{group} {{
                    first: Record_{leaf} {{ amount: 7i64 }},
                    second: Record_{leaf} {{ amount: 7i64 }}, tag: 1i64
                }},
                dst: Record_{leaf} {{ amount: 1i64 }}, total: 2i64
            }}
        }}"""
        make = operation(owner, ids, "make", '() -> {"struct_impl_hash":"' + root + '"}', source)
        providers = apply(client, base, "providers", make + copy)
        args = "&p.dst, &mut p.group.first, &p.dst, &mut p.group.second"
        def call(args):
            return operation(owner, ids, "reset", f"(p: {borrow(root)}) -> Unit",
                             f"{{ {owner}::duplicate({args}) }}")
        alias = args.replace("&p.dst, &mut p.group.second", "&p.group.first, &mut p.group.second")
        refusal = apply(client, providers, "alias", call(alias), succeeds=False)
        assert "overlapping" in refusal["message"], refusal
        draft = apply(client, providers, "copy", call(args))
        report = client.call("verify_workspace", scope(draft))
        assert report["report"]["ok"] == (interval == "operation_exit"), report
        checks = report["report"]["report"]["state_mutation_checks"]
        rows = [c for c in checks if c["implementation_hash"] == draft["identities"]["reset"]
                and c["component_path"] == ["group"]]
        assert all(c["shared_arguments"] == [0, 2] for c in rows), rows
        if interval == "write":
            [bad] = [r for r in rows if r["status"] == "REJECTED"]
            assert bad["write"] == ["group", "first", "amount"] and bad["reads"] == [["dst", "amount"]], bad
            assert bad["after"]["group.first.amount"] != bad["after"]["group.second.amount"]
            assert client.call("commit_workspace", scope(draft), succeeds=False)["code"] == "VerificationFailed"
            continue
        assert sorted(r["check_boundary"] for r in rows) == ["operation_exit", "write", "write"], rows
        client.call("commit_workspace", scope(draft))
        for level in [0, 3]:
            built = client.call("build_package", {"package_name": owner, "target": "linux-x86_64", "optimize": bool(level)})
            make, reset = (built["exports"][owner + "." + name] for name in ("make", "reset"))
            run_native_witness(work, built, level, "reset", f"""
fn main() {{
    let mut p = llmlang_native::{make}();
    llmlang_native::{reset}(&mut p);
    assert_eq!((p.group.first.amount, p.group.second.amount, p.dst.amount), (1, 1, 1));
}}""")


def exercise(server, work):
    with session(server, work / "author") as client:
        check_boundaries(client, work)
        leaf = declaration("cells", "leaf", "amount")
        plain = {"op": "put_contract", "id": "plain", "rules": []}
        base = apply(client, create(client, "cells"), "base", [plain] + leaf)
        ids = base["identities"]
        pin = ids["leaf"]
        copy = operation("cells", ids, "copy", f'(src: {borrow(pin, "shared")}, dst: {borrow(pin)}) -> Unit',
                         "{ dst.amount = src.amount; }")
        provider = apply(client, base, "define", copy)
        publication = client.call("commit_workspace", scope(provider))
        slot = {"op": "put_import", "type": "native_package", "library": "cells",
                "version": publication["version_hash"]}
        requirement = dict(copy[1], public_contract=local("plain"))
        for owner, bounded in [("joined", False), ("bounded", True)]:
            base = apply(client, create(client, owner), "require",
                         [plain, *leaf[:-1], slot, requirement, *layout(owner, bounded)])
            ids = base["identities"]
            group, root = ids["group"], ids["root"]
            source = f"""{{
                Record_{root} {{
                    group: Record_{group} {{
                        first: Record_{pin} {{ amount: 7i64 }},
                        second: Record_{pin} {{ amount: 3i64 }}, tag: 1i64
                    }},
                    dst: Record_{pin} {{ amount: 1i64 }}, total: 2i64
                }}
            }}"""
            make = operation(owner, ids, "make", '() -> {"struct_impl_hash":"' + root + '"}', source)
            sig = f"(p: {borrow(root)}, choose: Bool) -> Unit"
            joined = """{
                let src = if choose { &p.group.first } else { &p.group.second };
                cells::copy(src, &mut p.dst)
            }"""
            exclusive = """{
                let dst = if choose { &mut p.group.first } else { &mut p.group.second };
                cells::copy(&p.dst, dst)
            }"""
            for i, bad in enumerate([
                joined.replace("&p.group.first", "&p.dst"),
                joined.replace("&p.group.second", "&p.dst"),
                exclusive.replace("&mut p.group.second", "&mut p.dst"),
                joined.replace("&p.group.second", "&p.group.missing"),
                joined.replace("&p.group.second", "p.group.second"),
                joined.replace("&p.group.first", "&mut p.group.first"),
                joined.replace("else { &p.group.second }", ""),
                joined.replace("src, &mut p.dst", "src, src"),
                joined.replace("&mut p.dst", "&p.dst"),
            ]):
                refusal = apply(client, base, "bad" + str(i), operation(owner, ids, "read", sig, bad), succeeds=False)
                if i < 3:
                    assert "overlapping" in refusal["message"], refusal
            calls = operation(owner, ids, "read", sig, joined) + operation(owner, ids, "write", sig, exclusive)
            draft = apply(client, base, "calls", make + calls)
            report = client.call("verify_workspace", scope(draft))
            assert report["report"]["ok"] != bounded, report
            checks = report["report"]["report"]["state_mutation_checks"]
            rows = [r for r in checks if r["implementation_hash"] == draft["identities"]["read"]]
            assert {r["guard_value"] for r in rows} == {False, True}, rows
            for row in rows:
                side = "first" if row["guard_value"] else "second"
                assert row["callee_impl_hash"] == provider["identities"]["copy"]
                assert row["shared_arguments"] == [0] and row["reads"] == [["group", side, "amount"]], row
                assert row["writes"] == [["dst", "amount"]]
            if bounded:
                failed = [r for r in rows if r["status"] == "REJECTED"]
                assert len(failed) == 2 and all(r["component_path"] == [] for r in failed), failed
                for row in failed:
                    side = "first" if row["guard_value"] else "second"
                    assert row["before"]["dst.amount"] <= 5
                    assert row["after"]["dst.amount"] == row["before"][f"group.{side}.amount"] > 5
                assert client.call("commit_workspace", scope(draft), succeeds=False)["code"] == "VerificationFailed"
            else:
                package = client.call("commit_workspace", scope(draft))
    with session(server, work / "cold", "sqlite") as client:
        for item in [publication, package]:
            assert client.call("import_package", {"path": item["package_path"]})["version_hash"] == item["version_hash"]
        for level in [0, 3]:
            built = client.call("build_package", {"package_name": "joined", "target": "linux-x86_64", "optimize": bool(level)})
            make, read, write = (built["exports"]["joined." + n] for n in ("make", "read", "write"))
            run_native_witness(work, built, level, "joined", f"""
fn main() {{
    for flag in [false, true] {{
        let mut p = llmlang_native::{make}();
        llmlang_native::{read}(&mut p, flag);
        let value = if flag {{ 7 }} else {{ 3 }};
        assert_eq!(p.dst.amount, value);
        llmlang_native::{write}(&mut p, !flag);
        assert_eq!((p.group.first.amount, p.group.second.amount), (value, value));
    }}
}}""")


if __name__ == "__main__":
    with TemporaryDirectory() as directory:
        exercise(Path(sys.argv[1]).resolve(), Path(directory))
