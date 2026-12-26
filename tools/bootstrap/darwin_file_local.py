"""Project scalar lemmas from checked File sources into a disposable MCP test package.

No production package imports these bindings. Each contract describes a
local expression or a single branch, never a foreign call or a whole loop.
"""

from itertools import product
import re

import regenerate_linux_io as io
from bootstrap_current_unified_boundary_e2e import archived_function_rows, check_source_identities
from unified_cycle_e2e import publish, scope, verify
from unified_first_block_e2e import package_tables

PACKAGE = "darwin_file_lemmas"
TARGET = dict(arch="aarch64", os="macos")
LOOPS = ("read_exact", "write_all")
TRANSFERS = ("read", "write")
COMMON = {1: "PermissionDenied", 13: "PermissionDenied", 30: "PermissionDenied", 4: "Interrupted",
          28: "StorageFull", 69: "StorageFull", 45: "Unsupported", 78: "Unsupported", 102: "Unsupported"}


def project(requests, tables):
    # The caller first checks each complete typed request against the server,
    # all nominal pins, actual declarations and normalized labeled body.
    source = {k: re.sub(r"(?:Constant|Record)_[a-f0-9]{64}", "T", "".join(r["named"].split()))
              for k, r in requests.items()}
    cases = {}

    def add(name, owners, signature, body, requires, ensures):
        assert name not in cases and all(owner in source for owner in owners)
        cases[name] = dict(owners=owners, signature=signature, body="{ " + body + " }",
                           requires=requires, ensures=ensures)

    for name, buffer in zip(LOOPS, ("dst", "src")):
        text = source[name]
        assert "letmuttransferred=0u64;" in text and f"slice::len({buffer})asU64" in text
        assert "whiletransferred<length" in text and f"{buffer}[transferredasUSize..]" in text
        assert "=>transferred+=count," in text and "Err(T::Interrupted)=>continue," in text
        assert "Err(cause)=>returnErr(T{cause,transferred})" in text and text.endswith("Ok(())}")
    assert "Ok(T::Eof|T::EmptyRequest)=>returnErr(T{cause:T::UnexpectedEof,transferred,})" in source["read_exact"]
    add("length", LOOPS, "(length: USize) -> U64", "return length as U64;", [], ["result == length"])
    add("suffix", LOOPS, "(transferred: U64, length: U64) -> USize", "return transferred as USize;",
        ["transferred < length"], ["result == transferred", "result < length"])
    add("advance", LOOPS, "(transferred: U64, count: U64, length: U64) -> U64",
        "return transferred + count;", ["transferred < length", "count > 0", "count <= length - transferred"],
        ["result == transferred + count", "result <= length", "result > transferred",
         "length - result < length - transferred"])
    add("partial", LOOPS, "(transferred: U64, length: U64) -> U64", "return transferred;",
        ["transferred < length"], ["result == transferred", "result < length"])
    add("finished", LOOPS, "(transferred: U64, length: U64) -> U64", "return transferred;",
        ["transferred <= length", "transferred >= length"], ["result == length"])

    for name, zero in zip(TRANSFERS, ("Ok(T::Eof)", "Err(T::WriteZero)")):
        text = source[name]
        assert text.index("ifcount==0") < text.index("ifcount>2147483647{2147483647}else{count}")
        assert text.index("ifresult<0i64") < text.index(f"ifresult==0i64{{return{zero};}}") < text.index("resultasU64")
    add("cap", TRANSFERS, "(count: USize) -> USize",
        "if count > 2147483647usize { return 2147483647usize; } return count;", ["count > 0"],
        ["result > 0", "result <= count", "result <= 2147483647", "count > 2147483647 or result == count",
         "count <= 2147483647 or result == 2147483647"])
    add("positive", TRANSFERS, "(amount: I64, requested: USize) -> U64", "return amount as U64;",
        ["amount > 0", "amount <= requested"], ["result == amount", "result > 0", "result <= requested"])
    seek = source["seek"]
    assert "ifoffset>9223372036854775807u64{returnErr(T::InvalidInput);}(offsetasI64,0i32)" in seek
    assert "T::Current(offset)=>(offset,1i32),T::End(offset)=>(offset,2i32)" in seek
    assert seek.index("ifposition<0i64") < seek.index("Ok(positionasU64)")
    add("start", ["seek"], "(offset: U64) -> I64", "return offset as I64;",
        ["offset <= 9223372036854775807"], ["result == offset", "result >= 0"])
    add("position", ["seek"], "(position: I64) -> U64", "return position as U64;",
        ["position >= 0"], ["result == position"])
    opened = source["open"]
    assert "iflength==0{returnErr(T::NotFound);}iflength>=1024{returnErr(T::InvalidInput);}" in opened
    assert "letmutnative_path=[0u8;1024];letmutindex:USize=0;whileindex<length" in opened
    assert "letbyte=path[index];ifbyte==0{returnErr(T::InvalidInput);}native_path[index]=byte;index=index+1;" in opened
    add("copy_step", ["open"], "(index: USize, length: USize) -> USize", "return index + 1usize;",
        ["index < length", "length < 1024"], ["result == index + 1", "result <= length", "result < 1024",
                                              "length - result < length - index"])
    # Enumerate local flags and mode decoding only. Nothing here validates
    # the system stat layout or whether the provider initialized metadata.
    assert "letflags=0x01020004i32|access|creation|truncate|append;" in opened
    assert "T::ReadOnly=>0i32,T::WriteOnly=>1i32,T::ReadWrite=>2i32" in opened
    assert "T::OpenExisting=>0i32,T::OpenOrCreate=>0x0200i32,T::CreateNew=>0x0a00i32" in opened
    assert "ifoptions.truncate{0x0400i32}else{0i32}" in opened and "ifoptions.append{0x0008i32}else{0i32}" in opened
    assert "options.access==T::ReadOnly&&(options.creation!=T::OpenExisting||options.truncate||options.append)" in opened
    flags = set()
    for a, c, t, p in product(range(3), (0, 512, 2560), (0, 1024), (0, 8)):
        if a == 0 and (c or t or p):
            continue
        value = 0x01020004 | a | c | t | p
        assert value == 0x01020004 + a + c + t + p < 2**31
        flags.add(value)
    assert len(flags) == 25
    assert opened.count("((metadata[0]>>32)&0o170000u64)!=0o100000u64") == 2
    assert all((m & 0o170000 == 0o100000) == (m >> 12 == 8) for m in range(65536))

    enums = next(r for r in tables["constants"].values() if r["name"] == "stdlib.IoError")
    tags = {v["name"]: i for i, v in enumerate(enums["canonicalDeclaration"]["enumeration"]["variants"])}
    arms = "matchunsafe{*darwin_io::errno_location()}asI64{"
    users = sorted(name for name, text in source.items() if arms in text)
    assert len(users) == 8
    add("errno_widen", users, "(code: I32) -> I64", "return code as I64;", [], ["result == code"])

    def mapping(name, owners, expected):
        # Decode actual match arms, then check against an independent table.
        body = []
        for owner in owners:
            for match in source[owner].split(arms)[1:]:
                if owner == "open" and match.startswith("2i64"):
                    continue
                cases_text, default = match.split("_=>T::", 1)
                assert default.startswith("Other,}")
                branches = []
                for branch in cases_text.rstrip(",").split(","):
                    numbers, kind = branch.split("=>T::")
                    for n in numbers.split("|"):
                        branches.append(f"if code == {n} {{ return {tags[kind]}i32; }}")
                assert not body or branches == body
                body = branches
        assert body
        body.append(f"return {tags['Other']}i32;")
        ensures = [f"code != {n} or result == {tags[k]}" for n, k in expected.items()]
        ensures.append(" or ".join([f"code == {n}" for n in expected] + [f"result == {tags['Other']}"]))
        add(name, owners, "(code: I64) -> I32", " ".join(body), [], ensures)

    mapping("common_errno", ["read", "write", "close", "open"], COMMON)
    mapping("seek_errno", ["seek"], COMMON | {22: "InvalidInput", 84: "InvalidInput", 29: "Unsupported"})
    mapping("stream_errno", ["stdin", "stdout", "stderr"], COMMON | {9: "InvalidAccess"})
    # For a failed open, status and regular describe only the conditional
    # stat result. Leave both unconstrained and never read native memory.
    exceptional = opened.split(arms, 1)[1].split("1i64|13i64|30i64", 1)[0]
    assert exceptional.startswith("2i64=>T::NotFound,17i64ifoptions.creation==T::CreateNew=>T::AlreadyExists,"
                                  "21i64=>T::NotRegularFile,63i64|92i64=>T::InvalidInput,error@(6i64|19i64|102i64)=>")
    assert "ifstatus==0&&((metadata[0]>>32)&0o170000u64)!=0o100000u64{T::NotRegularFile}" in exceptional
    assert "elseiferror==102i64{T::Unsupported}else{T::Other}" in exceptional
    special = {2: "NotFound", 21: "NotRegularFile", 63: "InvalidInput", 92: "InvalidInput"}
    body = [f"if code == {n}i64 {{ return {tags[k]}i32; }}" for n, k in special.items()]
    body.append(f"if code == 17i64 {{ if created {{ return {tags['AlreadyExists']}i32; }} }}")
    checks = [f"code != {n} or result == {tags[k]}" for n, k in (COMMON | special).items() if n != 102]
    checks += [f"code != 17 or not created or result == {tags['AlreadyExists']}",
               f"code != 17 or created or result == {tags['Other']}"]
    for n in (6, 19, 102):
        fallback = tags["Unsupported" if n == 102 else "Other"]
        body.append(f"if code == {n}i64 {{ if status == 0i32 {{ if regular {{ return {fallback}i32; }} "
                    f"return {tags['NotRegularFile']}i32; }} return {fallback}i32; }}")
        checks += [f"code != {n} or status != 0 or regular or result == {tags['NotRegularFile']}",
                   f"code != {n} or (status == 0 and not regular) or result == {fallback}"]
    all_codes = sorted(set(COMMON) | set(special) | {6, 17, 19})
    checks.append(" or ".join([f"code == {n}" for n in all_codes] + [f"result == {tags['Other']}"]))
    body.append(cases["common_errno"]["body"][2:-2])
    add("open_errno", ["open"], "(code: I64, created: Bool, status: I32, regular: Bool) -> I32",
        " ".join(body), [], checks)
    return cases


def operations(cases, package=PACKAGE):
    ops = []
    for name, case in cases.items():
        rules = [dict(kind=kind, predicate=p) for kind in ("requires", "ensures") for p in case[kind]]
        key = "rules_" + name
        fn, api, link = io.public_function(package, name, case["signature"], case["body"])
        fn["provided_contract"] = api["public_contract"] = io.local(key)
        ops.extend([dict(op="put_contract", id=key, rules=rules), fn | TARGET, api, link | TARGET])
    return ops


def controls(client, cases):
    from copy import deepcopy

    changes = {}
    for name, premise in (("zero", "count > 0"), ("excess", "count <= length - transferred")):
        change = deepcopy(cases["advance"])
        change["requires"].remove(premise)
        changes[name] = change
    for name, original, before, after in [
            ("skip", "copy_step", "1usize", "2usize"),
            ("wrong_errno", "seek_errno", "29i64", "31i64"),
            ("wrong_open", "open_errno", "status == 0i32", "status == 1i32"),
            ("wrong_partial", "partial", "return transferred", "return length")]:
        change = deepcopy(cases[original])
        change["body"] = change["body"].replace(before, after, 1)
        assert change != cases[original]
        changes[name] = change
    package = "darwin_file_mutations"
    staged = io.apply(client, io.create(client, package), "mutations", operations(changes, package))
    report = client.call("verify_workspace", scope(staged))["report"]
    assert not report["ok"] and report["report"]["status"] == "REJECTED"
    proof = report["report"]
    failed = {}
    for check in proof["checks"]:
        pin = proof["identities"][check["function"]]["implementation_hash"]
        name, = [n for n in changes if staged["identities"][n] == pin]
        assert check["body"] == "error", check
        examples = check["body_counterexamples"]
        assert examples and all(e["status"] == "confirmed-source" for e in examples), examples
        for e in examples:
            args = e["arguments"]
            if name == "zero":
                assert args["count"] == 0
            if name == "excess":
                assert args["count"] > args["length"] - args["transferred"]
        failed[name] = sorted({e["kind"] for e in examples})
    assert failed.keys() == changes.keys()
    refusal = client.call("commit_workspace", scope(staged), succeeds=False)
    assert refusal["code"] == "VerificationFailed"
    return failed


def checked(client, package, cases, report):
    raw = client.call("inspect_spg", dict(package_name=PACKAGE, mode="raw"))
    tables = raw["tables"]
    rows = archived_function_rows(package)
    check_source_identities(tables, raw["manifest"], rows)
    assert report["status"] == report["scalar_status"] == "VERIFIED"
    assert not report["primitive_boundaries"] and not report["no_behavioral_obligations"]
    assert not tables["imports"] and len(rows) == len(cases) == len(report["checks"])
    verified = {}
    for check in report["checks"]:
        assert check["body"] == check["refinement"] == "verified"
        assert all(check["domains"][k]["status"] == "inhabited" for k in ("provided", "public"))
        identity = report["identities"][check["function"]]
        verified[identity["implementation_hash"]] = identity["provided_contract_hash"]
    assert verified.keys() == rows.keys()
    pins = {}
    for b in tables["bindings"].values():
        api = tables["interfaces"][b["interfaceHash"]]
        name = api["name"].removeprefix(PACKAGE + ".")
        pin = b["implHash"]
        signature, body, contract, arch, system, _ = rows[pin]
        assert b["arch"] == arch == "aarch64" and b["os"] == system == "macos"
        assert b["versionHash"] == VERSION and signature == api["functionSignatureHash"]
        assert verified[pin] == contract == api["publicContractHash"]
        pins[name] = dict(implementation=pin, body=body, contract=contract, owners=list(cases[name]["owners"]))
    assert pins.keys() == cases.keys()
    runs = tables["verification_runs"].values()
    obligations = tables["verification_obligations"]
    assert all(r["status"] == "VERIFIED" for r in runs)
    assert {r["obligationHash"] for r in runs} == obligations.keys()
    assert len(obligations) == 2 * len(cases)
    refusal = client.call("build_package", dict(package_name=PACKAGE, target="linux-x86_64", optimize=False,
                                               expected_version_hash=VERSION, expected_imports={}), succeeds=False)
    assert refusal["code"] == "MissingImplementation" and "no binding for (x86_64, linux)" in refusal["message"]
    return dict(version=VERSION, pins=pins, obligations=len(obligations), runs=len(runs),
                boogie=report["boogie_source_sha256"], linux=refusal["code"])


VERSION = "6ed61d856143c9b8fc129bf990e5f801a033c7d48de3f6a2f531c09fea3e5e1e"


def exercise(server, client, work, store, requests, candidates):
    cases = project(requests, package_tables(client, "stdlib"))
    failures = controls(client, cases)
    staged = io.apply(client, io.create(client, PACKAGE), "lemmas", operations(cases))
    proof = verify(client, staged)["report"]["report"]
    pub = publish(client, staged)
    assert pub["version_hash"] == VERSION and pub["imports"] == {}
    path = io.clean_git_package(work / "local-git", pub)
    result = checked(client, path, cases, proof)
    with io.session(server, work / "local-cold", store) as cold:
        restored = cold.call("import_package", dict(path=str(path)))
        assert restored["version_hash"] == VERSION and restored["imports"] == {}
        ws = cold.call("open_workspace", dict(package_name=PACKAGE))
        fresh = verify(cold, ws)["report"]["report"]
        assert checked(cold, path, cases, fresh) == result
    sources = {owner: candidates[owner]["source_digest"] for case in cases.values() for owner in case["owners"]}
    return dict(result, mutations=failures, sources=sources)
