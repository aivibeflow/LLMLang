"""Compile verified held-out scalar members in a separately sealed File/Linux build."""

from concurrent.futures import ThreadPoolExecutor
import argparse
import json
from pathlib import Path
import shutil
import subprocess

from bootstrap_callable_body_e2e import ERROR_ABI, INTERNAL, build as link_driver, requested_scope
from bootstrap_current_unified_boundary_e2e import (
    archived_function_rows,
    check_source_identities,
    check_link_selection,
    independent_decoder,
)
from bootstrap_package_entry_e2e import check_members, create_controls
from bootstrap_checked_unified_seed_e2e import select_bindings
from bootstrap_spg_framing_e2e import MAGIC, frame, frames, literal
from bootstrap_stock_launcher_process_e2e import COMPILER, session
from current_compiler_catalog_e2e import CURRENT, DEPENDENCIES, FIXTURE, PROVIDERS, bundle_inputs, providers
from current_compiler_selfbuild import FIXTURE as SELFBUILD, digest, run, rebuild_owned
from mcp_e2e import scope
from stage0_kernel_e2e import link_kernel
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create
from unified_first_block_e2e import package_tables, open_workspace
from unified_size_spelling_e2e import apply, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package

PACKAGE = "scalar_inputs"
RECEIPT = FIXTURE.with_name("compiler_widths.json")
CASES = {
    "byte_step": ("U8", "if left < right { return left; } return left - right;", "left", "left - right"),
    "wide_gap": (
        "U64",
        "if left < right { return right - left; } return left - right;",
        "right - left",
        "left - right",
    ),
    "signed_high": ("I32", "if left < right { return right; } return left;", "right", "left"),
    "step_reverse": ("U8", None, "right", "right - left"),
}


def operations(package, role, source):
    width, _, yes, no = CASES[role]
    a, b = ("right", "left") if role == "step_reverse" else ("left", "right")
    rules = [
        dict(kind="ensures", predicate=f"{a} >= {b} or result == {yes}"),
        dict(kind="ensures", predicate=f"{a} < {b} or result == {no}"),
    ]
    signature = f"(left: {width}, right: {width}) -> {width}"
    return [
        dict(op="put_contract", id="plain", rules=rules),
        *public_function(package, role, signature, source),
    ]


def stage(client, package, ws, held=None, *, negative=False):
    pins = {}
    for role, (_, body, _, _) in CASES.items():
        if held is not None:
            source = held["functions"][pins_for(held, PACKAGE)[role]]["canonicalBody"]
        elif body:
            source = "{ " + body + " }"
        else:
            source = f'{{ return call("{pins["byte_step"]}", "{contract}", right, left); }}'
        if negative and role == "step_reverse":
            for label, old, message in (
                ("provider", pins["byte_step"], "missing exact implementation row"),
                ("contract", contract, "nonidentical required contract"),
            ):
                changed = source.replace(old, "0" * 64)
                error = apply(client, ws, label, operations(package, role, changed), succeeds=False)
                assert error["code"] == "InvalidArguments" and message in error["message"]
            bad = source.replace("right, left", "right, missing")
            error = apply(client, ws, "unbound", operations(package, role, bad), succeeds=False)
            assert error["code"] == "InvalidArguments" and "unresolved local" in error["message"]
            error = apply(
                client, ws, "syntax", operations(package, role, "{ return left ** right; }"), succeeds=False
            )
            assert error["code"] == "ValidationFailed" and "unsupported scalar expression" in error["message"]
            wrong = apply(
                client, ws, "swapped", operations(package, role, source.replace("right, left", "left, right"))
            )
            result = client.call("verify_workspace", scope(wrong))["report"]
            assert not result["ok"] and result["report"]["status"] == "REJECTED"
            assert (
                client.call("commit_workspace", scope(wrong), succeeds=False)["code"] == "VerificationFailed"
            )
            return None
        ws = apply(client, ws, role, operations(package, role, source))
        pins[role] = ws["identities"][role]
        if role == "byte_step":
            contract = ws["identities"]["plain"]
    return ws


def pins_for(t, name):
    by_name = {t["interfaces"][b["interfaceHash"]]["name"]: b["implHash"] for b in t["bindings"].values()}
    return {role: by_name[name + "." + role] for role in CASES}


def proof(table, name, report):
    pins = pins_for(table, name)
    assert pins.keys() == CASES.keys() and len(set(pins.values())) == 4
    assert report["status"] == ("VERIFIED" if name == PACKAGE else "PARTIALLY_VERIFIED")
    assert report["scalar_status"] == "VERIFIED" and report["boogie_summary"]["errors"] == 0
    assert len(report["checks"]) == 4
    assert {report["identities"][c["function"]]["implementation_hash"] for c in report["checks"]} == set(
        pins.values()
    )
    for check in report["checks"]:
        assert check["body"] == check["refinement"] == "verified"
        subject = report["identities"][check["function"]]
        assert (
            subject["provided_contract_hash"]
            == subject["required_or_public_contract_hash"]
            == table["functions"][subject["implementation_hash"]]["providedContractHash"]
        )
    contract = table["functions"][pins["byte_step"]]["providedContractHash"]
    assert report["calls"] == [
        dict(
            caller_impl_hash=pins["step_reverse"],
            callee_impl_hash=pins["byte_step"],
            required_contract_hash=contract,
        )
    ]
    obligations = {
        k: o for k, o in table["verification_obligations"].items() if o.get("callerImplHash") in pins.values()
    }
    for role, pin in pins.items():
        kinds = sorted(o["kind"] for o in obligations.values() if o["callerImplHash"] == pin)
        assert kinds == sorted(
            ["body_conformance", "public_refinement"]
            + (["call_compatibility"] if role == "step_reverse" else [])
        )
    (edge,) = [o for o in obligations.values() if o["kind"] == "call_compatibility"]
    assert edge["calleeImplHash"] == pins["byte_step"] and edge["callerRequiredContractHash"] == contract
    runs = [r for r in table["verification_runs"].values() if r["obligationHash"] in obligations]
    assert {r["obligationHash"] for r in runs} == set(obligations) and all(
        r["status"] == "VERIFIED" for r in runs
    )
    return dict(query=report["boogie_source_sha256"], obligations=sorted(obligations))


def publish_inputs(server, work):
    with session(server, work / "negative") as client:
        stage(client, PACKAGE, create(client, PACKAGE), negative=True)
    with session(server, work / "scalar") as client:
        ws = stage(client, PACKAGE, create(client, PACKAGE))
        report = verify(client, ws)["report"]["report"]
        held = publish(client, ws)
        assert not held["imports"]
        path = clean_git_package(work / "held", held)
        original = package_tables(client, PACKAGE)
        expected = proof(original, PACKAGE, report)
    with session(server, work / "restore") as client:
        assert client.call("import_package", dict(path=str(path)))["version_hash"] == held["version_hash"]
        table = package_tables(client, PACKAGE)
        assert table["functions"] == original["functions"]
        reopened = verify(client, open_workspace(client, PACKAGE))["report"]["report"]
        assert proof(table, PACKAGE, reopened) == expected
    return table, path, dict(version=held["version_hash"], **expected)


def compose(server, work, held):
    base = json.loads(FIXTURE.read_bytes())
    paths = {
        n: clean_git_package(work / n, dict(package_name=n, package_path=PROVIDERS / n)) for n in DEPENDENCIES
    }
    with session(server, work / "author", request_timeout=1800) as client:
        providers(client, paths)
        old = client.call("import_package", dict(path=str(CURRENT)))
        assert old["version_hash"] == base["version"] and old["imports"] == base["imports"]
        ws = stage(client, COMPILER, open_workspace(client, COMPILER), held)
        report = verify(client, ws)["report"]["report"]
        pub = publish(client, ws)
        assert pub["version_hash"] != base["version"] and pub["imports"] == base["imports"]
        table = package_tables(client, COMPILER)
        assert pins_for(table, COMPILER) == pins_for(held, PACKAGE)
        for key, row in held["functions"].items():
            assert table["functions"][key] == row
        assert set(table["functions"]) == {r["implementation"] for r in base["rows"].values()} | set(
            held["functions"]
        )
        paths[COMPILER] = clean_git_package(work / COMPILER, pub)
        result = proof(table, COMPILER, report)
    print("Published comparison", pub["version_hash"], flush=True)
    return paths, pub, table, dict(version=pub["version_hash"], **result)


def prepare(server, stage0, linker, work, paths, pub, table, held, held_path):
    wire = archived_function_rows(paths[COMPILER])
    index, bundle, selection, bindings = bundle_inputs(work, paths, pub["version_hash"], pub["imports"], wire)
    with ThreadPoolExecutor(1) as pool, session(server, work / "cold", request_timeout=1800) as client:
        job = pool.submit(
            subprocess.run,
            [stage0, bundle, "--binding-selection", bindings],
            capture_output=True,
            timeout=900,
        )
        providers(client, paths)
        restored = client.call("import_package", dict(path=str(paths[COMPILER])))
        assert restored["version_hash"] == pub["version_hash"] and restored["imports"] == pub["imports"]
        tables = {n: package_tables(client, n) for n in paths}
        for key in ("functions", "interfaces", "bindings", "verification_obligations", "verification_runs"):
            assert tables[COMPILER][key] == table[key], key
        request = dict(
            package_name=COMPILER,
            target="linux-x86_64",
            optimize=False,
            expected_version_hash=pub["version_hash"],
            expected_imports=pub["imports"],
        )
        bad = client.call(
            "build_package",
            dict(request, expected_version_hash=json.loads(FIXTURE.read_bytes())["version"]),
            succeeds=False,
        )
        assert bad["code"] == "MissingDependency", bad
        built = client.call("build_package", request)
        assert built["verification_status"] == "unchecked"
        inputs = built["build_inputs"]
        entry = built["bootstrap_package_entry"]
        assert entry["bundle"] == index
        check_source_identities(table, inputs, wire)
        check_source_identities(held, inputs, archived_function_rows(held_path))
        check_link_selection(inputs, index, tables, extra_members=held["functions"])
        check_members(table, wire, entry["members"])
        active = select_bindings(table["interfaces"], inputs["bindings"], 39)
        assert sorted(active["bindings"], key=lambda r: r["interface"]) == sorted(
            selection["bindings"], key=lambda r: r["interface"]
        )
        assert entry["files"] == {
            f.relative_to(bundle).as_posix(): dict(bytes=len(data), sha256=digest(data))
            for f in bundle.rglob("*")
            if f.is_file()
            for data in [f.read_bytes()]
        }
        result = job.result()
        assert not result.returncode and not result.stderr, result.stderr[:300]
        assert digest(result.stdout) == inputs["generated_source_sha256"] == entry["rust_sha256"]
    compiler = link_kernel(work, result.stdout, level=0, short_diagnostics=True)
    seed = work / "stage1.rs"
    record = work / "entry.json"
    record.write_text(json.dumps(entry, sort_keys=True))
    data = run([linker, "--prepare", record, COMPILER + ".main", seed], work)
    handoff = json.loads(data)
    assert set(handoff["selected"]) == {"llmlang_source_" + pin for pin in wire}
    assert set(handoff["hosted"]) == {
        "llmlang_source_" + entry["members"][COMPILER + "." + n]["implementation"]
        for n in ("run_frame", "main")
    }
    assert not any(f"fn {symbol} " in handoff["runtime"] for symbol in handoff["selected"])
    fresh = work / "selfbuild"
    fresh.mkdir()
    shutil.copy2(compiler, fresh / "stage1")
    shutil.copytree(bundle, fresh / "bundle")
    (fresh / "runtime.json").write_bytes(data)
    return fresh, entry, digest(data)


def native(root, stage, parts, members):
    names = {role: "llmlang_source_" + row["implementation"] for role, row in members.items()}
    driver = """
fn main() {{
    let once = |x:u8,y:u8| x.checked_sub(y).unwrap_or(x);
    for x in 0..=u8::MAX {{
        for y in 0..=u8::MAX {{
            assert_eq!({byte_step}(x,y), Ok(once(x,y)));
            assert_eq!({step_reverse}(x,y), Ok(once(y,x)));
        }}
    }}
    let wide = [0,1,255,256,1u64<<32,1<<63,u64::MAX-1,u64::MAX];
    for x in wide {{
        for y in wide {{ assert_eq!({wide_gap}(x,y), Ok(x.abs_diff(y))); }}
    }}
    let signed = [i32::MIN,i32::MIN+1,-2,-1,0,1,i32::MAX-1,i32::MAX];
    for x in signed {{
        for y in signed {{ assert_eq!({signed_high}(x,y), Ok(x.max(y))); }}
    }}
}}
""".format(**names)
    program = ERROR_ABI + b"\n".join(parts.values()) + driver.encode()
    binary = link_driver(root, "oracle-" + stage, program, 0)
    assert run([binary], root) == b""


def forged_call(root, bundle, caller):
    """Reverse argument order without updating the claimed identities."""
    path = shutil.copytree(bundle, root / "forged-call")
    dump = path / COMPILER / "functions.dump"
    source = archived_function_rows(bundle / COMPILER)[caller["implementation"]][-1].encode()
    changed = source.replace(b"right, left", b"left, right")
    assert changed != source
    blocks = frames(dump.read_bytes())
    decode = independent_decoder()
    for i, block in enumerate(blocks):
        raw = decode(MAGIC + block)
        if source in raw:
            assert raw.count(source) == 1
            blocks[i] = frame(literal(raw.replace(source, changed)), len(raw), digest=block[8:40])
            dump.write_bytes(MAGIC + b"".join(blocks))
            return path
    raise AssertionError("missing exact call source")


def replay(root, linker, entry, seal, expected, held_path):
    members = entry["members"]
    selected = {r: members[COMPILER + "." + r] for r in CASES}
    assert selected == expected["members"]
    pin = expected["combined"]["version"]
    assert entry["bundle"]["package"]["version_hash"] == pin
    baseline = json.loads(SELFBUILD.read_bytes())
    parts = rebuild_owned(root, linker, members, dict(version=pin, emitted=expected["owned"]), seal)
    full = b"".join(parts.values())
    assert len(full) == expected["owned_bytes"]
    maintained = {n: v for n, v in parts.items() if n in baseline["members"]}
    assert {n: digest(v) for n, v in maintained.items()} == baseline["members"]
    assert digest(b"".join(maintained.values())) == baseline["owned"]
    bundle = root / "bundle"
    cases = create_controls(root, bundle, entry["bundle"], held_path)
    assert sorted(k for k, (_, code) in cases.items() if code) == baseline["refusals"]
    forged = forged_call(root, bundle, selected["step_reverse"])
    for stage in ("stage1", "stage2"):
        binary = root / stage
        if stage == "stage2":
            assert run([binary, bundle], root) == full
        compiled = {}
        for role, row in selected.items():
            name = COMPILER + "." + role
            args = [
                "--emit-package-callable",
                bundle,
                pin,
                name,
                row["implementation"],
                requested_scope(row["scope"]),
            ]
            data = parts[name] if stage == "stage1" else run([binary, *args], root)
            assert data == parts[name] and digest(data) == expected["rust"][role]
            compiled[role] = data
        native(root, stage, compiled, selected)
        for path, status in cases.values():
            assert run([binary, "--check-package", path, pin], root, status) == b""
            if status:
                run([binary, path], root, status)
        caller = selected["step_reverse"]
        emit = [binary, "--emit-package-callable", bundle]
        name = COMPILER + ".step_reverse"
        for version, implementation, target in (
            (baseline["version"], caller["implementation"], "portable"),
            (pin, selected["byte_step"]["implementation"], "portable"),
            (pin, caller["implementation"], "linux-x86_64"),
        ):
            run([*emit, version, name, implementation, target], root, 1)
        run(
            [binary, "--emit-package-callable", forged, pin, name, caller["implementation"], "portable"],
            root,
            1,
        )
        run([binary, held_path], root, 1)
        run([binary, INTERNAL, caller["implementation"], caller["signature_text"], "{return left;}"], root, 1)
        print(stage, len(parts), digest(full), "131200 native assertions", flush=True)
    (root / "receipt.json").write_text(
        json.dumps(dict(**expected, handoff=seal, seed=entry["rust_sha256"]), sort_keys=True, indent=2) + "\n"
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--stage0", required=True, type=Path)
    parser.add_argument("--self-build-linker", required=True, type=Path)
    args = parser.parse_args()
    work = args.output.resolve()
    work.mkdir(parents=True)
    server = args.server.resolve(strict=True)
    linker = args.self_build_linker.resolve(strict=True)
    expected = json.loads(RECEIPT.read_bytes())
    held, path, independent = publish_inputs(server, work)
    assert independent == expected["independent"]
    paths, pub, table, combined = compose(server, work, held)
    assert combined == expected["combined"]
    root, entry, seal = prepare(
        server, args.stage0.resolve(strict=True), linker, work, paths, pub, table, held, path
    )
    replay(root, linker, entry, seal, expected, path)


if __name__ == "__main__":
    main()
