"""Replay the local Linux syscall example dependencies and reproduce ordinary refusals."""

import argparse
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import subprocess

from syscall_example_steps import PACKAGE, STEPS, operations
import current_linux_examples as group
from current_linux_examples import DRAFT, BASE, PROVIDERS, byte, io, package_tables, session, verify
import active_linux_net_boundary_e2e as net
from unified_cycle_e2e import entry
from unified_first_block_e2e import current_spelling

ROOT = DRAFT / "packages/profiles/linux-syscall-examples"
VERSIONS = {
    PACKAGE: "28dce4556338c343ebfcfc9d1807c9129960c86bcdb9d25cea24c6888a82bbc7",
    "libc": "e0027bf6c35811422fd591b5c2d2d70c33942bdcf31cbf4cd718bd0b294d9023",
    "linux_net": "e7342b19f2109daf475b70cfa1df718122e7aa7298e2c9f51875179e3d49e091",
}


def native(work, builds, level):
    # Standalone rlibs share a Rust crate identity. Feed the exact scalar
    # outputs to the formatter witness as little-endian signed words.
    words = b""
    for name, mode in ((PACKAGE, "steps"), ("libc", "diagnostic"), ("linux_net", "network")):
        built = builds[name]
        source = work / (mode + ".rs")
        uses = [
            f"use restored::{symbol} as {role.split('.')[-1]};" for role, symbol in built["exports"].items()
        ]
        source.write_text(
            "\n".join(uses) + "\n" + Path(__file__).with_name("syscall_example_witness.rs").read_text()
        )
        executable = source.with_suffix("")
        subprocess.run(
            [
                "rustc",
                "--edition=2021",
                "--extern",
                "restored=" + built["artifact"],
                "--cfg",
                mode,
                "-C",
                f"opt-level={level}",
                str(source),
                "-o",
                str(executable),
            ],
            check=True,
            timeout=60,
        )
        words = subprocess.run(
            [executable], input=words, stdout=subprocess.PIPE, check=True, timeout=20
        ).stdout


def read(path, table):
    return json.loads((path / (table + ".json")).read_bytes())


def archived_roles():
    roles = {}
    for pkg in ("syscalls", "builtin", "stdlib", "linux_net", "libc"):
        path = DRAFT / "packages" / pkg
        interfaces = {i["interfaceHash"]: i["name"] for i in read(path, "interfaces")}
        for b in read(path, "bindings"):
            name = interfaces[b["interfaceHash"]]
            roles[b["implHash"]] = name if "." in name else pkg + "." + name
    for path in sorted((DRAFT / "examples").glob("000[4-8]-*")):
        (fn,) = read(path, "functions")
        refs = {}
        for r in read(path, "verification_obligations"):
            if r["kind"] == "call_compatibility":
                assert r["callerImplHash"] == fn["implHash"]
                pin = r["calleeImplHash"]
                refs[roles[pin]] = pin
        yield path, fn, refs


MISSING = {
    "0004": set(),
    "0005": set(),
    "0006": {"pipe2", "poll"},
    "0007": {"fork", "execve", "exit", "wait4"},
    "0008": {"socket", "bind", "listen", "getsockname", "connect", "accept"},
}


def refusal(c, ws, label, ops):
    err = io.apply(c, ws, label, ops, succeeds=False)
    assert err["code"] in ("InvalidArguments", "ValidationFailed"), err
    assert c.call("inspect_workspace", dict(workspace_id=ws["workspace_id"]))["revision"] == ws["revision"]
    print(label, err["code"], err["message"][:150], flush=True)
    return err


FIRST_REFUSAL = {
    "0004": "echo transfer still requires standard descriptor rights and application frame evidence",
    "0005": "copy transfer still requires pathname ownership, descriptor rights and application frame evidence",
    "0006": "pipe frame still requires pipe2 and poll contracts and descriptor ownership",
    "0007": "child frame still requires pointer lifetimes and process contracts",
    "0008": "socket frame still requires address output bounds, socket contracts and descriptor ownership",
}


def selected_operands(c, tables):
    """Recover the selected wrappers without assuming any application owns their operands."""
    t = tables["syscalls"]
    selected = {}
    for binding in t["bindings"].values():
        if (binding["arch"], binding["os"]) != ("x86_64", "linux"):
            continue
        name = t["interfaces"][binding["interfaceHash"]]["name"].removeprefix("syscalls.")
        assert name not in selected
        selected[name] = dict(implementation_hash=binding["implHash"])
    checked = io.check_named_syscalls(c, selected)
    assert {"openat", "read", "write", "close"} <= checked.keys()
    row = t["functions"][checked["openat"]["implementation_hash"]]
    call = row["semanticBody"]["body"]["statements"][0]["value"]
    assert call["signature"]["abi_operands"][2] == dict(kind="c_string_address")
    print("typed selected wrappers", sorted(checked), flush=True)


def prefix_mutations(c, candidate, number, ops):
    mutations = {
        "0004": [
            ("0_u8; 8192", "256_u8; 8192", "integer literal outside u8 range"),
            ("8192", "18446744073709551615", "exceeds addressable object size"),
        ],
        "0005": [
            ("args[1]", "args[0]", "ordered pathname arguments"),
            ("Err(_) => return 2", "Err(_) => return 0", "conversion failure exit 2"),
            ("AT_FDCWD, destination", "AT_FDCWD, source", "ordered openat operands"),
            ("O_EXCL", "O_TRUNC", "ordered openat operands"),
            ("close(input as U32)", "close(output as U32)", "input cleanup on output failure"),
            ("close(output as U32)", "close(input as U32)", "output then input cleanup"),
            ("args[1]", "args[2]", "pathname argument index exceeds guarded count"),
            ("&args[0]", "&mut args[0]", "expected a checked argument conversion"),
            ("let destination =", "let source =", "shadow a live owned result"),
            ("Ok(path) => path", "Ok(path) => other", "expected a checked argument conversion"),
        ],
        "0006": [("pipe2(", "other_pipe(", "unsafe call other_pipe lacks")],
        "0007": [(r'c"/bin/sh"', r'c"\x2fbin/sh"', FIRST_REFUSAL["0007"])],
        "0008": [("socket(", "other_socket(", "paired address and length")],
    }
    if number in ("0004", "0005"):
        mutations[number].extend((old, new, "suffix progress and retry exits") for old, new in (
            ("&mut buffer, capacity", "&mut buffer, capacity + 1"),
            ("sent..count", "0..count"),
            ("count - sent", "count"),
            ("sent +=", "sent ="),
            ("written == -EINTR", "written == -1"),
            ("count == -EINTR", "count == 0"),
            ("sent < count", "sent <= count"),
        ))
    if number == "0005":
        mutations[number].extend([
            ("break 'copy 1", "return 1", "suffix progress and retry exits"),
            ("break 'copy written", "break 'transfer written", "suffix progress and retry exits"),
            ("if result != 0", "if result == 0", "status priority"),
            ("break 'transfer output_closed", "break 'transfer input_closed", "status priority"),
        ])
    mutations["0006"].extend((a, b, "two I32 slots") for a, b in [
        ("-1_i32; 2", "-1_i32; 1"), ("&mut fds[0]", "&mut fds[1]"),
        ("fd: fds[0]", "fd: fds[1]"), ("entry, 1, 10)", "entry, 2, 10)"),
        ("entry, 1, 1000", "entry, 0, 1000"), ("&mut byte, 1", "&mut byte, 2"),
        ("close(fds[1]", "close(fds[0]"),
    ])
    mutations["0007"].extend((a, b, "ordered path and argv") for a, b in [
        ('c"exit 23", null', 'c"exit 23"'), ('c"-c"', 'c"-x"'),
        ("[null]", "[path]"), ("&args, &environment", "&environment, &args"),
        ("&mut status", "&status"), ("wait4(child", "wait4(status"),
    ])
    mutations["0008"].extend((a, b, "paired address and length") for a, b in [
        ("sockaddr_in_loopback(0)", "sockaddr_in_loopback(1)"),
        ("sockaddr>, address_size", "sockaddr>, 15"),
        ("&mut address_size", "&mut client"),
        ("connect(client, &mut address", "connect(client, &mut status"),
        ("listener, null, null", "listener, null, &mut address_size"),
        ("[0_u8; 19]", "[0_u8; 18]"), ("&mut bytes[count..]", "&mut bytes[..]"),
        ("server >= 0", "server > 0"), ("close(client", "close(server"),
    ])
    for index, (old, new, reason) in enumerate(mutations[number]):
        changed = deepcopy(ops)
        body = changed[0]["canonical_body"]
        assert old in body
        changed[0]["canonical_body"] = body.replace(old, new, 1)
        err = refusal(c, candidate, f"prefix-{number}-{index}", changed)
        assert reason in err["message"], err
        if number == "0007" and index == 0:
            check_frame(number, changed[0]["canonical_body"], {}, err["verification"]["linux_frame"])
        elif number in ("0006", "0007", "0008"):
            assert "linux_frame" not in err.get("verification", {})
            assert "descriptor_ownership" not in err.get("verification", {})


def check_frame(number, body, edges, frame):
    raw = json.dumps(["llmlang-linux-frame-source/v1", body], separators=(",", ":")).encode()
    assert frame["source_hash"] == sha256(raw).hexdigest()
    assert frame["application_admitted"] is False and sorted(frame["missing"]) == sorted(MISSING[number])
    if number == "0006":
        assert frame["kind"] == "pipe" and frame["slot_offsets"] == [0, 4] and frame["pair_bytes"] == 8
        assert frame["poll_count"] == 1 and frame["timeouts"] == [10, 1000]
        assert frame["required_pollfd"] == dict(fields=["I32", "I16", "I16"], offsets=[0, 4, 6], size=8, align=4)
        assert frame["close_slots"] == [1, 0] and not frame["exclusive_pair_loan"]
    elif number == "0007":
        assert frame["kind"] == "child" and frame["path"] == list(b"/bin/sh\0")
        assert frame["argv"] == [list(s + b"\0") for s in (b"sh", b"-c", b"exit 23")] + [None]
        assert frame["envp"] == [None] and frame["pointer_table_bytes"] == [32, 8]
        assert frame["wait_status_bytes"] == 4 and not frame["pointer_lifetime_checked"]
    else:
        assert frame["kind"] == "socket" and frame["payload_bytes"] == 19
        assert frame["length_slot_bytes"] == 4 and not frame["returned_length_checked"]
        assert frame["close_order"] == ["server", "client", "listener"]
        selected = frame["selected_layout"]
        assert "layout" in selected, selected
        layout = selected["layout"]
        assert frame["version"] == layout["owner_version_hash"] == VERSIONS["linux_net"]
        assert layout["declaration_hash"] == net.RECORD and layout["type_hash"] == net.TYPE
        assert layout["layout_hash"] == net.LAYOUT and layout["geometry"]["size"] == 16
        for role in ("linux_net.sockaddr_in_loopback", "linux_net.sockaddr_in_size"):
            edge = edges[role]
            assert selected[role] == edge["selected"] and edge["public"] == edge["provided"]
            assert frame["requirements"][role] == dict(
                package_slot="linux_net", qualified_interface=role, required_interface_hash=edge["interface"],
                required_contract_hash=edge["public"], function_signature_hash=edge["signature"],
            )


def check_transfer(name, body, entry_row, report):
    def digest(value):
        return sha256(json.dumps(value, sort_keys=True, separators=(",", ":")).encode()).hexdigest()

    receipt = deepcopy(report)
    providers = receipt.pop("providers")
    expected = providers.pop("query_hash")
    assert receipt["source_hash"] == digest(["llmlang-transfer-source/v1", body])
    assert expected == digest(["llmlang-bounded-transfer/v1", ["x86_64", "linux"], name, receipt, providers])
    assert receipt["copy"] == name.startswith("0005")
    capacity = 16384 if receipt["copy"] else 8192
    assert receipt["capacity"] == capacity
    assert receipt["syscalls_version"] == entry_row["imports"]["syscalls"]
    assert receipt["application_admitted"] is False
    assert providers["status"] == "CHECKED_CONDITIONAL", providers
    assert providers["variables"] == ["sent", "positive_read_count", "written"]
    assert providers["positive_write_bounds"] == [
        dict(coefficients=lhs, upper=rhs) for lhs, rhs in (
            ([-1, 0, 0], 0), ([1, -1, 0], -1), ([0, 1, 0], capacity),
            ([0, 0, -1], -1), ([1, -1, 1], 0),
        )
    ]
    for role in ("syscalls.read", "syscalls.write"):
        edge = entry_row["edges"][role]
        assert receipt["requirements"][role] == dict(
            package_slot="syscalls", qualified_interface=role, required_interface_hash=edge["interface"],
            required_contract_hash=edge["public"], function_signature_hash=edge["signature"],
        )
        call = providers["calls"][role]
        assert call["implementation"] == edge["selected"]
        assert call["binding"]["interface"]["interface_hash"] == edge["interface"]
        assert edge["provided"] == edge["public"] == call["binding"]["interface"]["required_contract_hash"]
        correspondence = call["correspondence"]
        assert correspondence["status"] == "CONDITIONAL"
        assert correspondence["ordinary_implementation_hash"] == edge["selected"]
        reading = role == "syscalls.read"
        frame = dict(kind="preserve_read_suffix", buffer_parameter=1, count_parameter=2)
        assert correspondence["conditional_transfer"] == dict(
            buffer_parameter=1, count_parameter=2, requires_writable_buffer=reading,
            result=dict(errno_range=[-4095, -1], success_cap=0x7ffff000),
            successful_read_frame=frame if reading else None,
        )


def blocked(c, tables, *, only=None, mutations=False, socket_probe=None, descriptor_probe=None):
    ws = c.call("open_workspace", dict(package_name="syscalls"))
    package = DRAFT / "packages/syscalls"
    funcs = {r["implHash"]: r for r in read(package, "functions")}
    sigs = {
        r["functionSignatureHash"]: r["functionSignatureContent"]
        for r in read(package, "function_signatures")
    }
    families = list(archived_roles())
    assert [path.name[:4] for path, _, _ in families] == list(MISSING)
    assert only is None or only in MISSING
    matrix = {}
    for path, fn, refs in families:
        if only is not None and path.name[:4] != only:
            continue
        edges = {}
        matrix[path.name] = dict(implementation=fn["implHash"], edges=edges)
        declarations = [io.PLAIN]
        seen = {}
        absent = set()
        for role, pin in sorted(refs.items()):
            edge = edges[role] = dict(archive_impl=pin)
            pkg, short = role.split(".", 1)
            t = tables[pkg]
            matches = [a for a in t["interfaces"].values() if a["name"] == role]
            if not matches:
                assert pkg == "syscalls"
                absent.add(short)
                f = funcs[pin]
                sig = sigs[f["functionSignatureHash"]].replace("AbiResult", "I64")
                err = refusal(
                    c, ws, short, [io.PLAIN, *io.linux_function(pkg, short, sig, f["canonicalBody"])]
                )
                edge["missing_role"] = err["message"]
                if short == "socket":
                    # Even without the archived parameter spelling 'type', the
                    # unreviewed number cannot become an ordinary provider.
                    safe_sig = sig.replace("type: I32", "socket_kind: I32")
                    body = f["canonicalBody"].replace(", type,", ", socket_kind,")
                    assert safe_sig != sig and body != f["canonicalBody"]
                    refusal(
                        c, ws, "socket-renamed", [io.PLAIN, *io.linux_function(pkg, short, safe_sig, body)]
                    )
                continue
            (api,) = matches
            (binding,) = (
                b
                for b in t["bindings"].values()
                if b["interfaceHash"] == api["interfaceHash"]
                and b["arch"] in ("", "x86_64")
                and b["os"] in ("", "linux")
            )
            assert binding["implHash"] in t["functions"]
            edge.update(
                interface=api["interfaceHash"],
                signature=api["functionSignatureHash"],
                public=api["publicContractHash"],
                selected=binding["implHash"],
                provided=t["functions"][binding["implHash"]]["providedContractHash"],
                scope=[binding["arch"], binding["os"]],
            )
            rules = [
                dict(kind=r["kind"], predicate=r["predicate"]["expression"])
                for r in t["contract_rules"].values()
                if r["contractHash"] == api["publicContractHash"]
            ]
            signature = t["function_signatures"][api["functionSignatureHash"]]["functionSignatureContent"]
            if rules:
                declarations.append(dict(io.PLAIN, id=short + "_contract", rules=rules))
            declarations.append(
                dict(
                    op="put_interface",
                    name=role,
                    id=short + "_api",
                    signature=signature,
                    public_contract=io.local(short + "_contract" if rules else "plain"),
                )
            )
            seen[short + "_api"] = api["interfaceHash"]
        assert absent == MISSING[path.name[:4]], (path, absent)
        imports = [
            dict(op="put_import", type="native_package", library=k, version=(VERSIONS | group.VERSIONS)[k])
            for k in read(path, "manifest")["dependencies"]
        ]
        matrix[path.name]["imports"] = {item["library"]: item["version"] for item in imports}
        initial = io.create(c, path.name)
        if path.name.startswith("0008"):
            wrong = [
                dict(op, version=net.CONSTRUCTOR_ONLY) if op["library"] == net.PACKAGE else op
                for op in imports
            ]
            error = io.apply(c, initial, "constructor-only", wrong, succeeds=False)
            assert error["code"] == "MissingDependency", error
        candidate = io.apply(c, initial, "pins", imports)
        if path.name.startswith("0008"):
            (declaration,) = (r for r in net.operations() if r["op"] == "put_structure")
            declarations = [
                declaration,
                dict(
                    op="put_structure_layout",
                    id="layout",
                    structure=io.local("address"),
                    target_abi_profile=net.ABI,
                    fields=[],
                ),
                dict(op="put_structure_type", id="type", layout=io.local("layout")),
            ] + declarations
            seen.update({"address": net.RECORD, "layout": net.LAYOUT, "type": net.TYPE})
            for label, change in (
                ("wrong-role", dict(name="linux_net.other")),
                ("wrong-contract", dict(public_contract=io.local("plain"))),
            ):
                altered = deepcopy(declarations)
                (api,) = (a for a in altered if a.get("name") == "linux_net.sockaddr_in_loopback")
                api.update(change)
                refusal(c, candidate, label, altered)
        if mutations and path.name.startswith("0005"):
            # Reproduce the exact proposal with the converter requirement
            # missing before testing its remaining continuation boundary.
            (sig,) = read(path, "function_signatures")
            bare = entry(path.name, "main", sig["functionSignatureContent"],
                         current_spelling(fn["canonicalBody"]), io.local("plain"))
            for i in (0, 2):
                bare[i].update(io.TARGET)
            error = refusal(c, candidate, "missing-path-pin", [io.PLAIN, *bare])
            assert "requires the exact stdlib.cstring_from_bytes prototype" in error["message"], error
            for role in ("syscalls.openat", "syscalls.close", "syscalls.read", "syscalls.write"):
                missing = [op for op in declarations if op.get("name") != role]
                assert len(missing) + 1 == len(declarations)
                partial = io.apply(c, io.create(c, "missing_" + role.split(".")[1]), "pins", imports)
                partial = io.apply(c, partial, "requirements", missing)
                error = refusal(c, partial, "missing-" + role, [io.PLAIN, *bare])
                assert f"requires the exact {role} prototype" in error["message"], error
        candidate = io.apply(c, candidate, "requirements", declarations)
        assert all(candidate["identities"][key] == v for key, v in seen.items())
        assert candidate["identities"]["plain"] == fn["providedContractHash"]
        (signature,) = read(path, "function_signatures")
        body = current_spelling(fn["canonicalBody"])
        # The archived label and break can straddle the first cast in
        # current_spelling's character-literal pattern. Update just this cast.
        if path.name.startswith("0008"):
            body = body.replace("written as Usize;", "written as USize;")
        if path.name.startswith("0004"):
            body = body.replace("count as Usize;", "count as USize;")
        if path.name[:4] in ("0004", "0005"):
            original = entry(
                path.name, "main", signature["functionSignatureContent"], body, fn["providedContractHash"]
            )
            for i in (0, 2):
                original[i].update(io.TARGET)
            err = refusal(c, candidate, path.name + "-owned", original)
            matrix[path.name]["owned_diagnostic_refusal"] = err["message"]
            var = "error" if path.name.startswith("0004") else "result"
            old = f"""let diagnostic = libc::errno_message(-{var});
        unsafe {{ syscalls::write(2, &diagnostic[..], slice::len(diagnostic)) }};"""
            if var == "error":
                old = old.replace("\n        ", "\n    ")
            assert old in body
            body = body.replace(
                old,
                f"""if {var} >= -4095 && {var} < 0 {{
                let mut diagnostic = [0u8; 27];
                let used = libc::errno_message(-{var}, &mut diagnostic);
                if used > 0 && used <= 27 {{
                    unsafe {{ syscalls::write(2, &diagnostic[..used], used) }};
                }}
            }}""",
            )
        ops = entry(
            path.name, "main", signature["functionSignatureContent"], body, fn["providedContractHash"]
        )
        for i in (0, 2):
            ops[i].update(io.TARGET)
        if mutations:
            prefix_mutations(c, candidate, path.name[:4], ops)
        err = refusal(c, candidate, path.name, ops)
        assert err["code"] == "ValidationFailed" and err["message"] == FIRST_REFUSAL[path.name[:4]], err
        matrix[path.name]["entry_refusal"] = err["message"]
        if path.name[:4] in ("0004", "0005"):
            report = err["verification"]["bounded_transfer"]
            check_transfer(path.name, body, matrix[path.name], report)
            matrix[path.name]["transfer"] = report
        else:
            report = err["verification"]["linux_frame"]
            check_frame(path.name[:4], body, edges, report)
            if descriptor_probe is not None:
                descriptor_probe(c, candidate, ops, err["verification"])
            if path.name.startswith("0008") and socket_probe is not None:
                matrix[path.name]["guarded"] = socket_probe(c, candidate, ops, report)
            matrix[path.name]["frame"] = report
    return matrix


def generate(server, work):
    with session(server, work / "author") as c:
        ws = io.create(c, PACKAGE)
        ws = io.apply(c, ws, "decisions", [op for name in STEPS for op in operations(name)])
        report = verify(c, ws)["report"]["report"]
        assert report["status"] == "VERIFIED"
        for pub in (io.publish(c, ws), byte.author(c, "libc")):
            name = pub["package_name"]
            assert pub["version_hash"] == VERSIONS[name] and pub["imports"] == {}
            assert group.semantic_files(Path(pub["package_path"])) == group.semantic_files(ROOT / name)
    with session(server, work / "mutant") as c:
        changed = operations("advance")
        changed[1]["canonical_body"] = changed[1]["canonical_body"].replace("count == -4", "count == -5")
        bad = io.apply(c, io.create(c, PACKAGE), "bad-retry", changed)
        report = c.call("verify_workspace", io.scope(bad))["report"]
        assert not report["ok"], report["report"]["status"]
        failure = c.call("commit_workspace", io.scope(bad), succeeds=False)
        assert failure["code"] == "VerificationFailed", failure
        assert c.call("inspect_spg", {})["packages"] == []
    result = net.check_backend(server, work / "address", "file", True, False, "equality", levels=(0,))
    assert result["version_hash"] == VERSIONS[net.PACKAGE]
    assert group.semantic_files(result["archive"]) == group.semantic_files(ROOT / net.PACKAGE)


def proofs(c, name, t):
    ws = c.call("open_workspace", dict(package_name=name))
    r = verify(c, ws)["report"]["report"]
    assert r["status"] == "VERIFIED"
    if name == PACKAGE:
        assert len(r["checks"]) == len(STEPS)
        identities = [r["identities"][a["function"]] for a in r["checks"]]
        assert {i["implementation_hash"] for i in identities} == set(t["functions"])
        for row in identities:
            fn = t["functions"][row["implementation_hash"]]
            assert (
                fn["providedContractHash"]
                == row["provided_contract_hash"]
                == row["required_or_public_contract_hash"]
            )
        assert all(a["body"] == a["refinement"] == "verified" for a in r["checks"])
    else:
        if name == net.PACKAGE:
            checks = r["record_result_checks"]
            impl = net.CONSTRUCTOR
            (size,) = r["layout_size_checks"]
            p = size["platform_premise"]
            assert size["status"] == "VERIFIED"
            assert (
                p["declaration_hash"],
                p["type_hash"],
                p["layout_hash"],
                p["owner_version_hash"],
                p["geometry"]["size"],
            ) == (net.RECORD, net.TYPE, net.LAYOUT, VERSIONS[name], 16)
        else:
            checks = r["sequence_checks"]
            (impl,) = t["functions"]
        assert sorted((a["kind"], a["status"], a["implementation_hash"]) for a in checks) == [
            ("body_conformance", "VERIFIED", impl),
            ("public_refinement", "VERIFIED", impl),
        ]


def replay(server, work, store, graph, prior=None):
    evidence = {}
    with session(server, work / store, store) as c:
        group.restore(c, graph)
        print("restored", store, flush=True)
        tables = {k: package_tables(c, k) for k in graph}
        blocked(c, tables)
        for name in VERSIONS:
            proofs(c, name, tables[name])
        for level in (0, 3):
            builds = {}
            evidence[level] = {}
            for name in VERSIONS:
                pub = graph[name]
                built = io.build(c, pub, level == 3, prior[level][name] if prior else None)
                inputs = built["build_inputs"]
                assert built["verification_status"] == "unchecked" and inputs["resolved_dependencies"] == []
                assert {b["impl_hash"] for b in inputs["bindings"]} == set(tables[name]["functions"])
                assert len(inputs["bindings"]) == len(tables[name]["functions"])
                if level == 0:
                    group.check_source_identities(
                        tables[name], inputs, group.archived_function_rows(pub["package_path"])
                    )
                    stale = deepcopy(inputs)
                    other = "libc" if name != "libc" else PACKAGE
                    stale["bindings"][0]["impl_hash"] = next(iter(tables[other]["functions"]))
                    failure = c.call(
                        "build_package",
                        dict(
                            package_name=name,
                            expected_version_hash=VERSIONS[name],
                            expected_imports={},
                            target="linux-x86_64",
                            optimize=False,
                            expected_build_inputs=stale,
                        ),
                        succeeds=False,
                    )
                    assert (
                        failure["code"] == "MissingDependency"
                        and "recorded build inputs" in failure["message"]
                    ), failure
                builds[name] = built
                evidence[level][name] = inputs
            folder = work / "witness" / store / str(level)
            folder.mkdir(parents=True)
            native(folder, builds, level)
            print(store, level, "passed", flush=True)
    if prior:
        assert prior == evidence
    (work / (store + ".json")).write_text(json.dumps(evidence, sort_keys=True, indent=2) + "\n")
    return evidence


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("--refusals-only", action="store_true",
                        help="Use the stored providers to probe the five labeled applications without publishing or building")
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires Python assertions")
    server, work = args.server.resolve(), args.work.resolve()
    work.mkdir(parents=True)
    if not args.refusals_only:
        generate(server, work)
    graph = {}
    for name in (*group.raw.BASE, "stdlib", *VERSIONS):
        if name in VERSIONS:
            pub = dict(package_name=name, version_hash=VERSIONS[name], imports={}, package_path=ROOT / name)
        else:
            pub = dict(group.selected(name), package_path=(PROVIDERS if name == "stdlib" else BASE) / name)
        path = io.clean_git_package(work / "git" / name, pub)
        assert io.archive_files(path) == io.archive_files(pub["package_path"])
        graph[name] = dict(pub, package_path=path)
    if args.refusals_only:
        for store in ("file", "sqlite"):
            with session(server, work / store, store) as client:
                group.restore(client, graph)
                print("restored", store, flush=True)
                tables = {name: package_tables(client, name) for name in graph}
                selected_operands(client, tables)
                blocked(client, tables, mutations=True)
        return
    first = replay(server, work, "file", graph)
    replay(server, work, "sqlite", graph, first)


if __name__ == "__main__":
    main()
