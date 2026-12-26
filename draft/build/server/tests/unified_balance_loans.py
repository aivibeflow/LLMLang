"""Supplemental 0010 fixture. Materialize a settled result, never a managed transaction."""
from functools import reduce
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from unified_multiple_parents import TARGET, apply, clean_git_package, create, local, public_function, publish, scope, session
from unified_invariant_constructor import ABI

NAME = "settled_balance"
ACCOUNT = {"initial": "U64", "balance": "U64"}
JOURNAL = {"entries": "I64", "debit": "U64", "credit": "U64"}
LEAVES = {**{side+"."+k: ty for side in ("source", "destination") for k, ty in ACCOUNT.items()},
          **{"journal."+k: ty for k, ty in JOURNAL.items()}, "amount": "U64", "status": "I64"}


def binary(op, left, right):
    return dict(op="binary", operator=op, left=left, right=right)


def number(n):
    return dict(op="int", value=n)


def field(path):
    return dict(op="field", role="self", path=path.split("."), state="current")


def settlement():
    """All comparisons are mathematical. Contract integer literals fit I64."""
    src, after, dst, credited, entries, debit, credit, amount, status = map(field, LEAVES)
    zero, one, two = map(number, range(3))
    high = number(2**63-1)
    maximum = binary("add", binary("add", high, high), one)

    def both(*parts):
        return reduce(lambda x, y: binary("and", x, y), parts)

    def eq(a, b):
        return binary("eq", a, b)

    enough = binary("le", amount, src)
    total = binary("add", dst, amount)
    insufficient = both(binary("gt", amount, src), eq(status, one))
    overflow = both(enough, binary("gt", total, maximum), eq(status, two))
    refused = both(binary("or", insufficient, overflow), eq(after, src), eq(credited, dst),
                   eq(entries, zero), eq(debit, zero), eq(credit, zero))
    success = both(enough, binary("le", total, maximum), eq(status, zero), eq(entries, one),
                   eq(debit, amount), eq(credit, amount), eq(after, binary("sub", src, debit)),
                   eq(credited, binary("add", dst, credit)))
    return both(binary("gt", amount, zero), binary("or", refused, success),
                eq(binary("add", src, dst), binary("add", after, credited)))


def component(name, fields, view, predicate, boundary="operation_exit"):
    full = NAME+"."+name.title()
    paths = [{"path": path.split("."), "type": ty} for path, ty in view.items()]
    nested = [dict(name=k, options=[dict(layout_hash=local(ty+"layout"))])
              for k, ty in fields.items() if ty.islower()]
    members = [dict(name=k, type=dict(struct_impl_hash=local(ty)) if ty.islower() else ty)
               for k, ty in fields.items()]
    return [
        dict(op="put_state_contract", id=name+"rules", kind="structure",
             state_signature=dict(compatibility="static", roles=[dict(name="self",shape=dict(fields=paths))]),
             rules=[dict(kind="invariant", check_boundary=boundary, predicate=predicate)]),
        dict(op="put_structure", id=name, name=full, parents=[], fields=members,
             copy_policy="forbidden", contract_hash=local(name+"rules")),
        dict(op="put_structure_layout", id=name+"layout", target_abi_profile=ABI, structure=local(name), fields=nested),
        dict(op="put_structure_type", id=name+"type", layout=local(name+"layout")),
        dict(op="bind_structure", name=full, structure=local(name), expected_structure=None, **TARGET),
    ]


def definitions():
    fields = dict(source="account", destination="account", journal="journal", amount="U64", status="I64")
    count = binary("and", binary("ge", field("entries"), number(0)), binary("le", field("entries"), number(1)))
    return [dict(op="put_contract", id="plain", rules=[]),
            *component("account", ACCOUNT, ACCOUNT, binary("ge", field("balance"), number(0))),
            *component("journal", JOURNAL, JOURNAL, count, "write"),
            *component("receipt", fields, LEAVES, settlement())]


WRITES = " ".join(f"out.{k} = view.{k};" for k in LEAVES)


def operation(ids, name, writes=WRITES):
    record = '{"struct_impl_hash":"' + ids["receipt"] + '"}'
    shared = '{"borrow":"shared","type":' + record + '}'
    exclusive = '{"borrow":"exclusive","type":' + record + '}'
    own = name == "take"
    signature = f'(view: {shared}, out: {record if own else exclusive}) -> {record if own else "I64"}'
    source = "{ " + writes + (" return out; }" if own else " return out.status; }")
    rows = public_function(NAME, name, signature, source)
    rows[0]["provided_contract"] = rows[1]["public_contract"] = ids["plain"]
    rows[0].update(TARGET)
    rows[2].update(TARGET)
    return rows


def check(c, ws, ids):
    result = c.call("verify_workspace", scope(ws))["report"]
    assert result["ok"], str(result)[:550]
    for name in ("take","write"):
        rows = [r for r in result["report"]["state_mutation_checks"] if r["implementation_hash"] == ids[name]]
        assert len(rows) == 12 and all(r["status"] == "VERIFIED" for r in rows)
        assert all(r["loan_update"]["transfer"] == (1 if name == "take" else None) for r in rows)
        assert sorted((r["component_path"],r["check_boundary"]) for r in rows if r["check_boundary"] != "whole_input") == [
            ([], "operation_exit"), (["destination"],"operation_exit"), (["journal"],"write"), (["source"],"operation_exit")]


def run(binary, work, store):
    with session(binary, work/"author", store) as c:
        ws = apply(c,create(c,NAME),"defs",definitions())
        ids = ws["identities"].copy()
        for name in ("write","take"):
            ws = apply(c,ws,name,operation(ids,name))
            ids[name] = ws["identities"][name]
        check(c,ws,ids)
        pub = publish(c,ws)
        print(store, pub["version_hash"], ids["receipt"], ids["receiptrules"], flush=True)
        clean_git_package(work/"git",pub)
    with session(binary, work/"cold", store) as c:
        restored = c.call("import_package", dict(path=str(work/"git"/"checkout"/NAME)))
        assert restored["version_hash"] == pub["version_hash"]
        check(c,c.call("open_workspace",dict(package_name=NAME)),ids)
        for key, writes, boundary in [
            ("wrong", WRITES.replace("view.destination.balance", "view.source.balance"), "operation_exit"),
            ("prefix", "out.journal.entries = 2i64; "+WRITES, "write"),
            ("credit", WRITES.replace("view.journal.credit", "0u64"), "operation_exit"),
            ("rollback", WRITES.replace("view.journal.entries", "1i64"), "operation_exit"),
        ]:
            ws = c.call("open_workspace",dict(package_name=NAME))
            change = operation(ids,"write",writes)
            change[2]["expected_implementation"] = ids["write"]
            bad = apply(c,ws,key,change)
            result = c.call("verify_workspace",scope(bad))["report"]
            assert not result["ok"]
            failed = [r for r in result["report"]["state_mutation_checks"] if r["status"] == "REJECTED"]
            assert len(failed) == 1 and failed[0]["check_boundary"] == boundary and failed[0]["parameter_index"] == 1
            assert c.call("commit_workspace",scope(bad),succeeds=False)["code"] == "VerificationFailed"
            print(store,key,"rejected",flush=True)


if __name__ == "__main__":
    with TemporaryDirectory() as root:
        for backend in ("file","sqlite"):
            run(Path(sys.argv[1]).resolve(), Path(root)/backend, backend)
