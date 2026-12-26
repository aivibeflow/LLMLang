"""Check a length-guarded 0008 proposal and inventory the selected syscall coverage."""
from concurrent.futures import ThreadPoolExecutor
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

import check_syscall_examples as ex

REPORTS = ex.DRAFT / "reports"
ROLE = "0008-syscall-tcp-echo"
NUMBERS = dict(pipe2=293, poll=7, fork=57, execve=59, exit=60, wait4=61, socket=41, bind=49,
               listen=50, getsockname=51, connect=42, accept=43)
GUARD = "!= 0 || address_size != 16"
OPERAND = "connect(client, &mut address as MutPtr<sockaddr>, "
PURE = "{ if raw " + GUARD + "i32 { return 0i32; } return 16i32; }"
POST = ("(result == 16 and raw == 0 and address_size == 16) or "
        "(result == 0 and (raw != 0 or address_size != 16))")


# Conditional on listener acquisition and the preceding successful setup.
# These are cleanup decisions over observations, never descriptor capabilities.
DEPTH = ("{ if raw " + GUARD + "i32 { return 1i32; } if client < 0i32 { return 1i32; } "
         "if server < 0i32 { return 2i32; } return 3i32; }")
DEPTH_POST = ("(result == 1 and (raw != 0 or address_size != 16 or client < 0)) or "
              "(result == 2 and raw == 0 and address_size == 16 and client >= 0 and server < 0) or "
              "(result == 3 and raw == 0 and address_size == 16 and client >= 0 and server >= 0)")
STATUS = ("{ if raw " + GUARD + "i32 { return 1i32; } if exchanged == false { return 1i32; } "
          "if server_close < 0 { return 1i32; } if client_close < 0 { return 1i32; } "
          "if listener_close < 0 { return 1i32; } return 0i32; }")
STATUS_POST = ("(result == 0 or result == 1) and ((result == 0) == (raw == 0 and address_size == 16 "
               "and exchanged and server_close >= 0 and client_close >= 0 and listener_close >= 0))")


def digest(value):
    return sha256(json.dumps(value, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def packet(name):
    return json.loads((REPORTS / ("implementation-" + name + ".json")).read_bytes())


def inventory(t):
    # The labeled ABI fact is keyed by implementation, separate from the
    # ordinary interface's public contract. Neither can select a current row.
    path = ex.DRAFT / "packages/syscalls"
    rules = {r["predicate"]["syscallBoundary"]["implementationHash"]: r
             for r in ex.read(path, "contract_rules") if r["kind"] == "syscall_boundary"}
    functions = {r["implHash"]: r for r in ex.read(path, "functions")}
    interfaces = {r["interfaceHash"]: r for r in ex.read(path, "interfaces")}
    bindings = {r["implHash"]: r for r in ex.read(path, "bindings")}
    signatures = {r["functionSignatureHash"]: r["functionSignatureContent"]
                  for r in ex.read(path, "function_signatures")}
    old = packet("074-application-frames")["matrix"]
    missing = {}
    for name, row in old.items():
        for role, edge in row["edges"].items():
            if "missing_role" not in edge:
                continue
            short = role.removeprefix("syscalls.")
            assert short in ex.MISSING[name[:4]]
            pin = edge["archive_impl"]
            fn, rule, binding = functions[pin], rules[pin], bindings[pin]
            interface = interfaces[binding["interfaceHash"]]
            boundary = rule["predicate"]["syscallBoundary"]
            record = boundary["entry"]["recorded"]
            assert interface["name"] == role and record["syscall"] == short
            assert int(record["number"]) == NUMBERS[short]
            assert record["providedContractHash"] == fn["providedContractHash"] == interface["publicContractHash"]
            assert boundary["kernelCommit"] == "adc218676eef25575469234709c2d87185ca223a"
            assert boundary["assumptions"] == ["native_linux_x86_64", "no_return_interposition"]
            missing[short] = dict(labeled_binding=binding, labeled_public=interface["publicContractHash"],
                                  labeled_signature=signatures[fn["functionSignatureHash"]],
                                  labeled_boundary=rule["contractHash"], labeled_entry_digest=digest(record),
                                  number=NUMBERS[short], labeled_outcome=record["outcome"],
                                  labeled_effects=record["effects"], selected_public=None, selected_provider=None)
    selected = {}
    for b in t["bindings"].values():
        api = t["interfaces"][b["interfaceHash"]]
        row = t["functions"][b["implHash"]]
        assert (b["arch"], b["os"]) == ("x86_64", "linux")
        assert row["providedContractHash"] == api["publicContractHash"]
        assert row["functionSignatureHash"] == api["functionSignatureHash"]
        selected[api["name"].removeprefix("syscalls.")] = dict(implementation=b["implHash"],
            interface=b["interfaceHash"], public=api["publicContractHash"], signature=api["functionSignatureHash"])
    assert set(missing) == set(NUMBERS)
    assert not {a["name"] for a in t["interfaces"].values()} & {"syscalls." + n for n in missing}
    transfer = packet("073-075-linux-transfer-review")
    metadata = packet("073-075-linux-metadata-review")
    seek = packet("073-075-linux-lseek-review")
    scalar = packet("080-scalar-approved")
    separate = packet("080-scalar-publications")["syscalls"]
    assert set(selected) == set(transfer["transfers"]) | set(transfer["descriptors"]) | set(metadata["wrappers"]) | {"lseek"}
    assert set(scalar["wrappers"]) == set(separate["operations"]) == {"dup","dup3","fchmod","fsync","ftruncate"}
    assert not set(missing) & (set(selected) | set(separate["operations"]))
    catalogs = dict(transfer=transfer["proposed_catalog"]["digest"], descriptor=transfer["descriptor_catalog"]["digest"],
                    union=transfer["combined_catalog_digest"], metadata=metadata["catalog"]["digest"],
                    seek=seek["candidate_catalog"]["digest"], separate_scalars=scalar["catalog_digest"])
    registry = ex.DRAFT / "src/server/syscall_contracts"
    for key, pin in catalogs.items():
        file = {"separate_scalars": registry / "scalar.rs", "metadata": registry / "metadata.rs"}.get(
            key, registry.with_suffix(".rs"))
        assert pin in file.read_text()
    return dict(missing=missing, current=selected, current_version=ex.group.raw.BASE["syscalls"],
                catalogs=catalogs, separate_scalar_version=separate["version"])


def probe(c, candidate, ops, baseline):
    proposal = deepcopy(ops)
    text = proposal[0]["canonical_body"]
    for old, new in [("&mut address_size) } < 0", "&mut address_size) } " + GUARD),
                     (OPERAND + "address_size)", OPERAND + "16)")]:
        assert text.count(old) == 1
        text = text.replace(old, new)
    proposal[0]["canonical_body"] = text
    err = ex.refusal(c, candidate, "guarded", proposal)
    assert err["message"].startswith("guarded socket frame still requires")
    frame = err["verification"]["linux_frame"]
    assert frame["source_hash"] == digest(["llmlang-linux-frame-source/v1", text])
    assert frame["returned_length_checked"] and not frame["application_admitted"]
    assert frame["connect_guard"] == dict(required_status=0, required_length=16, connect_length=16,
                                           failure_before_client=True, failure_cleanup=["listener"], failure_status=1)
    selected = deepcopy(frame["selected_layout"])
    extent = selected.pop("connect_extent")
    assert selected == baseline["selected_layout"] and selected["layout"]["geometry"]["size"] == 16
    assert extent == dict(status="CHECKED_SOURCE_BOUND", bytes=16, source_hash=frame["source_hash"],
                         address_initialized_by_provider=False, foreign_access_authorized=False)
    refusals = [
        (GUARD, "< 0 || address_size != 16"), (GUARD, "!= 0 && address_size != 16"),
        (GUARD, "!= 0 || address_size > 16"), (GUARD, "!= 0 || address_size != 17"),
        (GUARD, "!= 0 || client != 16"), ("&mut address_size", "&mut status"),
        (OPERAND + "16)", OPERAND + "17)"), (OPERAND + "16)", OPERAND + "address_size)"),
        ("connect(client,", "connect(listener,"), ("break 'exchange;", "return 1;"),
        ("close(listener", "close(client"), ("client >= 0", "client > 0"),
    ]
    for i, (old, new) in enumerate(refusals):
        bad = deepcopy(proposal)
        assert old in text
        bad[0]["canonical_body"] = text.replace(old, new, 1)
        failure = ex.refusal(c, candidate, f"guard-{i}", bad)
        assert "paired address and length" in failure["message"] and "verification" not in failure
    return dict(frame=frame, rejected=refusals)


def prove(c, name, signature, source, post, controls):
    # Private pure obligation only. No interface, import, bind or publication.
    rejected = []
    for i, (old, new) in enumerate([("", ""), *controls]):
        w = ex.io.create(c, name + str(i))
        assert old in source
        body = source.replace(old, new, 1)
        fn = ex.io.linux_function(name, name, signature, body)[0]
        contract = dict(ex.io.PLAIN, rules=[dict(kind="ensures", predicate=post)])
        w = ex.io.apply(c, w, "guard", [contract, fn])
        result = c.call("verify_workspace", ex.io.scope(w))["report"]
        r = result["report"]
        if i:
            assert not result["ok"] and r["boogie_summary"]["errors"] > 0
            rejected.append(dict(old=old, new=new, errors=r["boogie_summary"]["errors"],
                                 boogie_sha256=r["boogie_source_sha256"]))
            # A private function has no export. The independent package
            # admission refusal is not evidence of the failed proof above.
            refused = c.call("commit_workspace", ex.io.scope(w), succeeds=False)
            assert refused["code"] == "ValidationFailed" and "select an export or entry point" in refused["message"]
            continue
        check, = r["checks"]
        identity = r["identities"][check["function"]]
        assert result["ok"] and check["body"] == check["refinement"] == "verified"
        assert identity["implementation_hash"] == w["identities"][name]
        assert identity["provided_contract_hash"] == w["identities"]["plain"]
        assert not r["calls"] and r["boogie_summary"]["errors"] == 0
        evidence = dict(source=source, signature=signature, post=post, identity=identity, summary=r["boogie_summary"],
                        boogie_sha256=r["boogie_source_sha256"], rejected=rejected)
    return evidence


def replay(server, work, graph, store):
    with ex.session(server, work / store, store, request_timeout=600) as c:
        ex.group.restore(c, graph)
        tables = {name: ex.package_tables(c, name) for name in graph}
        rows = inventory(tables["syscalls"])
        matrix = ex.blocked(c, tables, only="0008", socket_probe=probe)
        guarded = matrix[ROLE].pop("guarded")
        assert matrix[ROLE] == packet("074-application-frames")["matrix"][ROLE]
        proof = dict(
            extent=prove(c, "extent", "(raw: I64, address_size: I32) -> I32", PURE, POST,
                         [("!= 0", "< 0"), ("!= 16i32", "> 16i32"), ("||", "&&"), ("return 16i32", "return 17i32")]),
            depth=prove(c, "depth", "(raw: I64, address_size: I32, client: I32, server: I32) -> I32",
                        DEPTH, DEPTH_POST, [("client <", "client <="), ("server <", "client <")]),
            status=prove(c, "status", "(raw: I64, address_size: I32, exchanged: Bool, server_close: I64, "
                         "client_close: I64, listener_close: I64) -> I32", STATUS, STATUS_POST,
                         [("listener_close <", "client_close <"), ("server_close <", "server_close <=")]),
        )
        ex.proofs(c, "linux_net", tables["linux_net"])
        for level in (0, 3):
            network = ex.io.build(c, graph["linux_net"], bool(level))
            assert network["verification_status"] == "unchecked"
            folder = work / f"{store}-{level}"
            folder.mkdir()
            source = folder / "guard.rs"
            exports = network["exports"]
            source.write_text("\n".join(f"use restored::{s} as {k.split('.')[-1]};" for k,s in exports.items())
                              + "\nfn guard(raw:i64,address_size:i32)->i32 " + PURE + "\n"
                              + "fn depth(raw:i64,address_size:i32,client:i32,server:i32)->i32 " + DEPTH + "\n"
                              + "fn status(raw:i64,address_size:i32,exchanged:bool,server_close:i64,"
                                "client_close:i64,listener_close:i64)->i32 " + STATUS + "\n"
                              + Path(__file__).with_name("connect_guard_witness.rs").read_text())
            subprocess.run(["rustc", "--edition=2021", "--extern", "restored=" + network["artifact"],
                            "-C", f"opt-level={level}", source, "-o", folder / "guard"], check=True, timeout=60)
            subprocess.run([folder / "guard"], check=True, timeout=5)
            print(store, level, "guard comparison passed", flush=True)
        return dict(inventory=rows, guarded=guarded, private_proof=proof)


def main(server, work):
    work.mkdir(parents=True)
    graph = {}
    for name in (*ex.group.raw.BASE, "linux_net"):
        pub = (dict(package_name=name, version_hash=ex.VERSIONS[name], imports={}, package_path=ex.ROOT / name)
               if name == "linux_net" else dict(ex.group.selected(name), package_path=ex.BASE / name))
        graph[name] = dict(pub, package_path=ex.io.clean_git_package(work / "git" / name, pub))
    with ThreadPoolExecutor(max_workers=2) as pool:
        jobs = [pool.submit(replay, server, work, graph, store) for store in ("file", "sqlite")]
        file, sqlite = [job.result() for job in jobs]
    assert file == sqlite
    data = json.dumps(file, sort_keys=True, indent=2).encode()
    (work / "guard.json").write_bytes(data)
    print(sha256(data).hexdigest())


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("requires assertions")
    main(Path(sys.argv[1]).resolve(strict=True), Path(sys.argv[2]).resolve())
