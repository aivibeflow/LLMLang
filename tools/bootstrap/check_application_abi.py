"""Refusal-only application ABI replay and narrow pipe2/poll memory checks."""
from concurrent.futures import ThreadPoolExecutor
from copy import deepcopy
import json
from pathlib import Path
import shutil
import sys

import check_connect_guard as guard
import check_syscall_examples as ex

io = ex.io
digest = guard.digest
PIN = "7ac885a17a6fdc78e088dda5da3f867d6743fbae03709e9a25adecb8af9dd037"
SCOPE = "llmlang-application-abi-review/v1"


def primitive(t):
    fn = t["functions"][PIN]
    (b,) = (r for r in t["bindings"].values() if r["implHash"] == PIN)
    api = t["interfaces"][b["interfaceHash"]]
    sig = fn["functionSignatureHash"]
    assert not t["imports"] and b["versionHash"] == ex.group.raw.BASE["builtin"]
    assert fn["bodyHash"] == "c529afadfe2b2a3ef29b3ddc6d942192c74f802d9c3394d9ef701a800b235abd"
    assert fn["primitiveReference"] == "sha256:21897e1982b774950870dddc43d15732340ad77b0f85287ff59062d0210690b7"
    assert fn["canonicalBody"] == io.BODY
    assert t["function_signatures"][sig]["functionSignatureContent"] == io.SIGNATURE
    assert api["functionSignatureHash"] == sig and api["name"] == "builtin.syscall"
    required = api["publicContractHash"]
    assert required == fn["providedContractHash"]
    assert (b["os"], b["arch"]) == (fn["os"], fn["arch"]) == ("linux", "x86_64")
    (ob,) = (r for r in t["verification_obligations"].values() if r.get("callerImplHash") == PIN)
    assert ob["kind"] == "body_conformance"
    runs = [r for r in t["verification_runs"].values() if r["obligationHash"] == ob["obligationHash"]]
    assert runs and all(r["status"] == "ASSUMED" for r in runs)
    inputs = digest(["llmlang-dependent-provider-inputs/v1", b["versionHash"], {}])
    interface = dict(name=api["name"], version_hash=b["versionHash"], interface_hash=api["interfaceHash"],
                     required_contract_hash=required)
    binding = dict(target_arch=b["arch"], binding_arch=b["arch"], target_os=b["os"], binding_os=b["os"],
                   interface=interface, provider_inputs_hash=inputs)
    edge = dict(callee_impl_hash=PIN, required_contract_hash=required, binding=binding)
    return dict(edge=edge, signature=sig, body=fn["bodyHash"], reference=fn["primitiveReference"],
                obligation=ob, assumed_runs=sorted(r["runId"] for r in runs))


def expected(role, row, fn, provider):
    signature = fn["signature"]
    args = [text.split(": ") for text in signature.removeprefix("(").removesuffix(") -> I64").split(", ")]
    words = [row["number"]]
    for name, ty in args:
        via = {"I32": "sign_extend_i32", "U32": "zero_extend_u32"}.get(ty)
        if via is None:
            assert "MutPtr" in ty
            via = "require_null_zero" if role == "accept" else "require_valid_address"
        words.append([name, ty, via])
    outcome = row["labeled_outcome"]
    assert outcome["kind"] == "value_range" and outcome["canFail"]
    plan = dict(role=role, signature=signature, source=fn["canonical_body"],
                registers="rax rdi rsi rdx r10 r8 r9".split(), words=words + [0] * (7 - len(words)),
                proposed_effects=row["labeled_effects"], proposed_result=outcome["meaning"],
                success=[int(outcome["minSuccess"]), int(outcome["maxSuccess"])], errno=[-4095, -1])
    plan["return"] = "unchanged_rax_i64"
    return dict(plan=plan, primitive=provider["edge"], signature_hash=provider["signature"],
                status="PROPOSAL_ONLY", kernel_checked=False, memory_checked=False,
                wrapper_admitted=False, native_checked=False, owners_issued=0)


def matches(receipt, original, domain):
    return receipt == dict(query=original, query_hash=digest([domain, original]))


def abi(c, tables):
    inventory = guard.inventory(tables["syscalls"])
    assert inventory == guard.packet("074-connect-guard")["inventory"]
    provider = primitive(tables["builtin"])
    ws = c.call("open_workspace", dict(package_name="syscalls"))
    missing = io.apply(c, ws, "wrong-version", [dict(op="put_import", library="builtin",
                                                    type="native_package", version="0" * 64)], succeeds=False)
    assert missing["code"] == "MissingDependency" and ex.group.raw.BASE["builtin"] in missing["message"]
    assert c.call("inspect_workspace", dict(workspace_id=ws["workspace_id"]))["revision"] == ws["revision"]
    archive = {r["implHash"]: r["canonicalBody"] for r in ex.read(ex.DRAFT / "packages/syscalls", "functions")}
    rows = {}
    for name in sorted(ex.MISSING["0006"] | ex.MISSING["0008"]):
        row = inventory["missing"][name]
        sig = row["labeled_signature"].replace("AbiResult", "I64")
        source = archive[row["labeled_binding"]["implHash"]]
        if name == "socket":
            sig, source = sig.replace("type:", "socket_kind:"), source.replace(", type,", ", socket_kind,")
        fn, api, binding = io.linux_function("syscalls", name, sig, source)
        original = expected(name, row, fn, provider)
        names = [w[0] for w in original["plan"]["words"][1:] if w]
        assert source.split() == ("{ builtin::syscall(" + str(row["number"]) + ", " + ", ".join(names) + ") }").split()
        err = ex.refusal(c, ws, name + "-candidate", [io.PLAIN, fn])
        receipt = err.get("verification", {}).get("application_abi")
        assert matches(receipt, original, SCOPE), (name, err, original)
        ex.refusal(c, ws, name + "-public", [io.PLAIN, fn, api, binding])
        bad = dict(number=dict(canonical_body=source.replace(str(row["number"]), "999", 1)),
                   order=dict(canonical_body=source.replace(names[0] + ", " + names[1],
                                                           names[1] + ", " + names[0])),
                   target=dict(arch="aarch64"), role=dict(id="wrong_role"),
                   result=dict(signature=sig.replace("I64", "U64")),
                   parameter=dict(signature=sig.replace("I32", "U64", 1)),
                   fallback=dict(canonical_body=source.replace(")", "); builtin::trap()")))
        for label, change in bad.items():
            altered = dict(fn, **change)
            assert altered != fn
            failure = ex.refusal(c, ws, name + "-" + label, [io.PLAIN, altered])
            assert "application_abi" not in failure.get("verification", {})
        for path in ("primitive.binding.provider_inputs_hash", "primitive.binding.interface.version_hash",
                     "primitive.callee_impl_hash", "plan.words", "plan.proposed_effects", "plan.errno"):
            stale = deepcopy(receipt)
            dest = stale["query"]
            *prefix, key = path.split(".")
            for part in prefix:
                dest = dest[part]
            dest[key] = "0" * 64
            stale["query_hash"] = digest([SCOPE, stale["query"]])
            assert not matches(stale, original, SCOPE)
        assert not matches(dict(receipt, query_hash="0" * 64), original, SCOPE)
        rows[name] = dict(plan=original["plan"], query_hash=receipt["query_hash"],
                          refused=sorted(bad), admission=err["message"])
    return dict(primitive=provider, candidates=rows, current=inventory["current_version"])


def graph_at(directory):
    graph = {}
    for name in (*ex.group.raw.BASE, "linux_net"):
        pub = (dict(package_name=name, version_hash=ex.VERSIONS[name], imports={}, package_path=ex.ROOT / name)
               if name == "linux_net" else dict(ex.group.selected(name), package_path=ex.BASE / name))
        graph[name] = dict(pub, package_path=io.clean_git_package(directory / "git" / name, pub))
    return graph


def memory(c, tables, probe=None):
    data = {}

    def inspect(client, ws, ops, diagnostic):
        assert "pipe_memory" not in diagnostic and not diagnostic["linux_frame"]["exclusive_pair_loan"]
        original = ops[0]["canonical_body"]
        candidate = (original.replace("&mut fds[0], O_CLOEXEC) } < 0", "&mut fds, 524288) } != 0")
                     .replace("POLLIN", "1").replace("revents: 0 }", "revents: 0, }")
                     .replace("unsafe { poll(&mut entry, 1, 1000) }",
                                                     "{ entry.revents = 0; unsafe { poll(&mut entry, 1, 1000) } }"))

        def reject(label, body):
            altered = deepcopy(ops)
            altered[0]["canonical_body"] = body
            return ex.refusal(client, ws, label, altered).get("verification", {})

        result = reject("whole-array", candidate)
        mem = result["pipe_memory"]
        if probe is not None:
            probe(client, ws, ops, candidate, diagnostic, result)
        scope = "llmlang-conditional-pipe-memory/v1"
        q = mem["query"]
        assert matches(mem, q, scope)
        assert q["source_hash"] == digest(["llmlang-linux-frame-source/v1", candidate])
        assert q["kernel_premises"] == "ASSUMED" and result["linux_frame"]["exclusive_pair_loan"]
        assert q["pipe2"] == dict(local="fds", align=4, write=[0, 8], ordered_on_success=["reader", "writer"],
                                 errno_write_subsets=256)
        assert q["poll"] == dict(local="entry", align=4, read=[0, 8], write=[6, 8], reader_slot=0,
                                timeouts_ms=[10, 1000], errno_write_subsets_per_call=4)
        assert not any(q[k] for k in ("whole_process_restart_exclusion_checked", "raw_correspondence_checked",
                                      "protected_storage_checked", "native_checked", "application_admitted"))
        assert q["release"] == "final_return_only" and q["internal_restart"] == "retain_exclusive_loan"
        assert q["error_output"] == "discard" and not q["explicit_restart_in_body"]
        assert result["descriptor_ownership"]["conditional_paths"] == 21
        assert result["descriptor_ownership"]["source_hash"] == q["source_hash"]
        edits = [
            ("&mut fds,", "&mut fds[0],"), ("-1_i32; 2", "-1_i32; 1"), ("524288", "0"),
            ("!= 0 { return 1;", "!= 0 { unsafe { close(fds[0] as U32) }; return 1;"),
            ("let mut entry", "let alias = &mut fds; let mut entry"),
            ("fd: fds[0]", "fd: fds[1]"), ("events: 1", "events: 2"),
            ("revents: 0", "revents: 1"), ("entry, 1, 10)", "entry, 2, 10)"),
            ("entry.revents = 0;", "entry.fd = fds[1];"),
            ("entry, 1, 1000", "entry, 1, 999"), ("== 1\n        && entry", "!= 0\n        && entry"),
            ("let output_closed", "unsafe { restart_syscall() }; let output_closed"),
            ("let output_closed", "unsafe { builtin::syscall(219) }; let output_closed"),
            ("close(fds[1]", "close(fds[0]"),
        ]
        for i, (old, new) in enumerate(edits):
            assert old in candidate, (old, candidate)
            failure = reject("whole-edit-" + str(i), candidate.replace(old, new, 1))
            assert not {"pipe_memory", "descriptor_ownership", "pipe_lowering"} & failure.keys()
        stale = deepcopy(mem)
        stale["query"]["source_hash"] = diagnostic["linux_frame"]["source_hash"]
        stale["query_hash"] = digest([scope, stale["query"]])
        assert not matches(stale, q, scope)
        data.update(candidate=candidate, memory=mem, refused=edits)

    ex.blocked(c, tables, only="0006", mutations=True, descriptor_probe=inspect)
    assert data
    return data


def scalar(c):
    # Domain checks on caller-supplied words, never evidence of an actual result.
    proofs = {}
    for name, upper in (("status", 0), ("descriptor", 2147483647), ("one_poll", 1)):
        proofs[name] = guard.prove(
            c, "domain_" + name, "(raw: I64) -> I32",
            "{ if raw < -4095i64 || raw > " + str(upper) + "i64 { return 2i32; } "
            "if raw < 0i64 { return 1i32; } return 0i32; }",
            f"(result == 2 and (raw < -4095 or raw > {upper})) or "
            f"(result == 1 and raw >= -4095 and raw < 0) or (result == 0 and raw >= 0 and raw <= {upper})",
            [("-4095i64", "-4096i64"), ("> ", ">= "), ("< 0i64", "<= 0i64")])
    return proofs


def replay(server, work, store, graph):
    with ex.session(server, work / store, store, request_timeout=600) as c:
        ex.group.restore(c, graph)
        tables = {key: ex.package_tables(c, key) for key in graph}
        result = abi(c, tables)
        result["pipe"] = memory(c, tables)
        result["scalar"] = scalar(c)
        # Positive supported protected storage control uses the real selected
        # fcntl and close. It has no authority to wrap an application integer.
        pub = io.author_stdio(c, graph["syscalls"], json.loads(io.REVIEW.read_text()))
        assert pub["imports"] == {"syscalls:native_package": result["current"]}
        result["supported_stdio_control"] = pub["version_hash"]
        ws = c.call("open_workspace", dict(package_name="stdlib"))
        t = ex.package_tables(c, "stdlib")
        for role in ("stdin", "dispose"):
            api, = (r for r in t["interfaces"].values() if r["name"].endswith("." + role))
            binding, = (b for b in t["bindings"].values() if b["interfaceHash"] == api["interfaceHash"])
            function = t["functions"][binding["implHash"]]
            result[role] = function["implHash"]
            sig = t["function_signatures"][function["functionSignatureHash"]]["functionSignatureContent"]
            source = function["canonicalBody"]
            if role == "dispose":
                edits = [source.replace("close (fd)", "close (other)"), source.replace("self ,", "other ,")]
            else:
                start = source.index("syscalls :: fcntl (")
                end = source.index(")", start) + 1
                edits = [source[:start] + replacement + source[end:] for replacement in
                         ("syscalls::socket(2, 524289, 0)", "syscalls::accept(listener, null, null)",
                          "syscalls::pipe2(&mut fds, 524288)", "fds[0]")]
            for i, edit in enumerate(edits):
                assert edit != source, source
                fn = io.linux_function("stdlib", role, sig, edit)[0]
                fn["provided_contract"] = function["providedContractHash"]
                failure = ex.refusal(c, ws, "storage-" + role + str(i), [fn])
                assert failure["code"] == "ValidationFailed"
                if role == "stdin" and i < 3:
                    assert "exact syscalls.fcntl duplication" in failure["message"]
                else:
                    assert "resource" in failure["message"]
        return result


def main(server, work):
    work.mkdir(parents=True)
    graph = graph_at(work)
    # A corrupted copy never reaches candidate projection. Do not edit the checkout.
    damaged = work / "damaged" / "builtin"
    shutil.copytree(graph["builtin"]["package_path"], damaged)
    history = damaged / "verification_runs.dump"
    history.write_bytes(history.read_bytes()[:-1])
    for store in ("file", "sqlite"):
        with ex.session(server, work / ("negative-" + store), store) as c:
            error = c.call("import_package", dict(path=str(damaged)), succeeds=False)
            print(store, "damage", error["code"], error["message"][:160])
            assert error["code"] == "ValidationFailed" and "invalid frame length" in error["message"]
            assert "application_abi" not in error.get("verification", {})
    with ThreadPoolExecutor(max_workers=2) as pool:
        runs = [pool.submit(replay, server, work, store, graph) for store in ("file", "sqlite")]
        a, b = [job.result() for job in runs]
    assert a == b
    (work / "abi.json").write_text(json.dumps(a, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("requires assertions")
    main(Path(sys.argv[1]).resolve(strict=True), Path(sys.argv[2]).resolve())
