"""Print exact labeled selections and comparison candidates, never migration inputs."""
from collections import Counter, defaultdict
import argparse
from hashlib import sha256
import json

from bootstrap_current_unified_boundary_e2e import (
    MAGIC, archived_function_rows, frames, independent_decoder, wire_spans,
)
from labeled_named_catalog_e2e import DRAFT, WAVE, read


def records(path, table, tags):
    decode = independent_decoder()
    for block in frames((path / (table + ".dump")).read_bytes()):
        raw = decode(MAGIC + block)
        yield tuple(raw[slice(*span)].decode() for span in wire_spans(raw, tags))


def profiles():
    for p in WAVE["unified"]:
        path = DRAFT / p
        tags = (1, 2) if p.endswith("/darwin_io") else (1, 2, 3)
        imports = list(records(path, "imports", tags))
        signatures = dict(records(path, "function_signatures", (1, 2)))
        interfaces = {i: n for i, n, *_ in records(path, "interfaces", (2, 3, 4, 5))}
        names = defaultdict(list)
        versions = set()
        for version, interface, pin, arch, os in records(path, "bindings", (2, 3, 4, 6, 7)):
            versions.add(version)
            names[pin].append(interfaces[interface])
        assert len(versions) == 1, p
        for pin, (sig, body, contract, arch, os, _) in archived_function_rows(path).items():
            yield dict(path=p, impl=pin, imports=imports, version=next(iter(versions)), names=sorted(names[pin]),
                       signature=signatures[sig], body=body, contract=contract, scope=[arch, os])


def roster():
    current = list(profiles())
    assert len(current) == 625
    reports = DRAFT / "reports"
    numerical = read(reports, "implementation-080-composed")["numerical"]["pins"]
    residual = read(reports, "implementation-080-linux-residuals")
    private = {v: k for k, v in residual["historical_private"].items()}
    comparison = {(r["package"], r["impl_hash"]): r for r in
                  read(DRAFT / "build/server/tests/fixtures", "package_equivalence_snapshot")["rows"]}
    entries = read(reports, "implementation-080-entry-matrix")
    darwin = read(DRAFT / "build/server/tests/fixtures", "darwin_publication")
    darwin_files = {v["labeled"]: v for v in darwin["refusals"]["candidates"].values()}
    for p in WAVE["labeled"]:
        path = DRAFT / p
        package = read(path, "package")
        dependencies = read(path, "manifest")["dependencies"]
        version, = [v["versionHash"] for v in read(path, "versions")
                    if v["version"] == package["selection"]["version"]]
        interfaces = {r["interfaceHash"]: r["name"] for r in read(path, "interfaces")}
        names = defaultdict(list)
        for r in read(path, "bindings"):
            if r["versionHash"] == version:
                names[r["implHash"]].append(interfaces[r["interfaceHash"]])
        reached = set(names)
        edges = [(r["callerImplHash"], r["calleeImplHash"])
                 for r in read(path, "verification_obligations") if r["kind"] == "call_compatibility"]
        while new := {b for a, b in edges if a in reached} - reached:
            reached.update(new)
        signatures = {r["functionSignatureHash"]: r["functionSignatureContent"]
                      for r in read(path, "function_signatures")}
        for row in read(path, "functions"):
            pin = row["implHash"]
            source = row["canonicalBody"]
            scope = [row["arch"], row["os"]]
            sig = signatures[row["functionSignatureHash"]]
            role = "bound" if names[pin] else "private" if pin in reached else "detached"
            aliases = {n if "." in n else package["name"] + "." + n for n in names[pin]}
            if p == "examples/0003-calculator" and not aliases:
                op = {"+": "add", "-": "sub", "*": "mul", "/": "div"}[source.split()[3]]
                aliases.add("calculator_ops." + op)
            if p == "examples/0010-balance-transfer" and not aliases:
                if "amount == 0u64" in source:
                    aliases.add("balance_ops.transfer")
                elif "debit != credit" in source:
                    aliases.add("balance_ops.audit")
                elif "return 1;" in source:
                    aliases.add("balance_ops.status")
            targets = []
            for t in current:
                if p == "packages/libm":
                    match = numerical.get(pin) == t["impl"]
                elif pin in private or (p == "examples/0010-balance-transfer" and not aliases):
                    helper = "/libc" if pin in private else "/balance_ops"
                    match = t["path"].endswith(helper) and not t["names"] and t["signature"] == sig
                else:
                    match = aliases.intersection(t["names"]) and (scope == t["scope"] or scope == ["", ""])
                if match:
                    targets.append(t)
            old = comparison[p, pin]
            declarations = []
            reason = None
            if not isinstance(source, str):
                assert old["status"] == "DECLARATION"
                declaration, = targets
                assert declaration["impl"] == darwin["darwin_io"]["declarations"][pin]["implementation"]
                declarations, targets = targets, []
                reason = "foreign import object, no executable body"
            elif not targets:
                if role == "detached":
                    assert p == "packages/syscalls"
                    reason = "detached syscall, no selected interface or reachable caller"
                elif p == "packages/syscalls":
                    name, = names[pin]
                    group, = [k for k, v in residual["syscall_groups"].items()
                              if name.removeprefix("syscalls.") in v]
                    reason = "no selected syscall adapter for " + group
                elif p == "packages/libc":
                    name, = names[pin]
                    group, = [k for k, v in residual["libc_remaining"].items() if name in v]
                    reason = "missing libc protocol for " + group
                elif p == "packages/libm":
                    assert "asm_" in source
                    reason = "hardware path outside selected numerical profile"
                elif pin in darwin_files:
                    reason = darwin_files[pin]["message"]
                elif p == "packages/stdlib":
                    assert names[pin] == ["stdlib.io.read_exact"] and scope == ["x86_64", "linux"]
                    reason = "missing outside-loan frame on returning errors"
                else:
                    refusal = entries[path.name]
                    assert refusal["implementation"] == pin
                    reason = "no selected complete entry: " + refusal["entry_refusal"]
            assert bool(old.get("body_hash")) == isinstance(source, str)
            yield dict(path=p, impl=pin, names=sorted(names[pin]), role=role, signature=sig,
                       source=source, version=version, snapshot=package["snapshot_id"], scope=scope,
                       contract=row["providedContractHash"], comparison=old.get("body_hash"),
                       dependencies=dependencies,
                       targets=targets, declarations=declarations, exclusion=reason)


def annotate(rows, log):
    """Join the actual results, rejecting omitted, repeated or extraneous trials."""
    trials = {}
    for line in log:
        if line.startswith("labeled-trial "):
            old, path, current, result = json.loads(line.split(" ", 1)[1])
            key = old, path, current
            assert key not in trials
            trials[key] = result
    for row in rows:
        for target in row["targets"]:
            target["trial"] = trials.pop((row["impl"], target["path"], target["impl"]))
    assert not trials


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--log", type=argparse.FileType("r"))
    args = parser.parse_args()
    rows = list(roster())
    assert len(rows) == 602
    assert Counter(r["role"] for r in rows) == {"bound": 580, "private": 19, "detached": 3}
    assert sum(bool(r["declarations"]) for r in rows) == 10
    assert sum(bool(r["targets"]) for r in rows) == 209
    if args.log:
        annotate(rows, args.log)
    # Bind every source, alias, selection, import, copied comparison and exclusion.
    expected = ("06eaf31fc93d6cff1f2db57f9ac5ae555a46ee18d2a0daae6eb426189ff22b16" if args.log else
                "4fed0736505d7f274ddf253c1b28e82ff191f76f08e16a8a59aba1bee75d7a97")
    data = json.dumps(rows, sort_keys=True) + "\n"
    assert sha256(data.encode()).hexdigest() == expected
    print(data, end="")
