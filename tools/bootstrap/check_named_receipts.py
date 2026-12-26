"""Check all current stdlib input directives and the corresponding stock bodies via ordinary MCP."""

import json
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
import sys

import check_descriptor_executables as exe
from check_descriptor_bootstrap import (
    COMPILER,
    FRAME,
    COMBINED,
    GROUP,
    INPUTS,
    ORIGINAL,
    archived_function_rows,
    cc,
    check_source_identities,
    framing,
    io,
    restore,
    source,
)

ROLES = {FRAME: {"read_file", "write_bytes"}, COMPILER: {"run_frame", "main"}}
HEADER = f"// stdlib {framing.OPEN_STDLIB} inputs {INPUTS[True]}\n"
STALE = HEADER.replace(INPUTS[True], "0" * 64)
TRIVIA = "/* owner /* // stdlib inside block */ */\n// reader\n"


def inspect(client, name, path):
    raw = client.call("inspect_spg", dict(package_name=name, mode="raw"))
    check_source_identities(raw["tables"], raw["manifest"], archived_function_rows(path))
    return raw["tables"]


def exercise(client, path, descriptor, versions, work):
    name = path.name
    t = inspect(client, name, path)
    ws = client.call("open_workspace", dict(package_name=name))
    ids = {}
    ops = []
    for binding in t["bindings"].values():
        role = t["interfaces"][binding["interfaceHash"]]["name"].split(".")[-1]
        if role not in ROLES[name]:
            continue
        pin = ids[role] = binding["implHash"]
        row = t["functions"][pin]
        text = row["canonicalBody"]
        assert text.startswith(HEADER) == descriptor
        body = text.removeprefix(HEADER)
        assert body.startswith("{")
        prefix = HEADER if descriptor else ""
        op = dict(
            op="put_function",
            id=role,
            signature=t["function_signatures"][row["functionSignatureHash"]]["functionSignatureContent"],
            canonical_body=prefix + TRIVIA + body,
            provided_contract=row["providedContractHash"],
            arch=row["arch"],
            os=row["os"],
        )
        # Both the first misplaced directive and a second conflicting one
        # used to disappear when the parser discarded leading comments.
        bad = dict(op, canonical_body=prefix + TRIVIA + STALE + body)
        err = io.apply(client, ws, f"bad-{role}-0", [bad], succeeds=False)
        assert "receipt" in err["message"], err
        ops.append(op)
    assert ids.keys() == ROLES[name]
    staged = io.apply(client, ws, "preamble", ops)
    assert staged["identities"] == ids and staged["revision"] == ws["revision"] + 1
    replay = io.apply(
        client,
        staged,
        "printed",
        [dict(op, canonical_body=t["functions"][ids[op["id"]]]["canonicalBody"]) for op in ops],
    )
    assert replay["identities"] == ids
    print(work, name, "accepted", ids, flush=True)
    pub = io.publish(client, replay)
    assert pub["version_hash"] == versions[name]
    return io.clean_git_package(work / name, pub), t


def run(server, work, store, descriptor):
    receipt = json.loads(exe.RECEIPT.read_bytes())
    versions = {**COMBINED, **{n: receipt[n]["version"] for n in ROLES}} if descriptor else ORIGINAL
    paths = {
        n: GROUP / n if descriptor and n in ROLES else source(n, descriptor)
        for n in ("builtin", "syscalls", "stdlib", *ROLES)
    }
    with cc.session(server, work / "initial", store, request_timeout=600) as c:
        for path in paths.values():
            restore(c, path, versions)
        output = {n: exercise(c, paths[n], descriptor, versions, work) for n in ROLES}
    with cc.session(server, work / "recovered", store, request_timeout=600) as c:
        for name, path in paths.items():
            if name not in output:
                restore(c, path, versions)
                continue
            fresh, t = output[name]
            restore(c, fresh, versions)
            assert (fresh / "functions.dump").read_bytes() == (path / "functions.dump").read_bytes()
            recovered = inspect(c, name, fresh)
            for key in (
                "functions",
                "function_signatures",
                "contracts",
                "contract_rules",
                "interfaces",
                "bindings",
                "imports",
                "verification_obligations",
            ):
                assert recovered[key] == t[key], key
    return {n: (p / "functions.dump").read_bytes() for n, (p, t) in output.items()}


if __name__ == "__main__":
    server, work = map(lambda p: Path(p).resolve(), sys.argv[1:])
    work.mkdir(parents=True)
    with ThreadPoolExecutor(2) as pool:
        for descriptor in (False, True):
            jobs = [
                pool.submit(run, server, work / str(descriptor) / store, store, descriptor)
                for store in ("file", "sqlite")
            ]
            assert jobs[0].result() == jobs[1].result()
            print("recovered", "descriptor" if descriptor else "stock", flush=True)
