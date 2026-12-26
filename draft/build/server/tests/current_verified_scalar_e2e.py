"""Install the Linux scalar adapter around a checked 35-member pair before publishing test units."""

from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from typing import NamedTuple
import argparse
import json
import os
import shutil
import subprocess

from jsonschema import Draft202012Validator

from bootstrap_callable_body_e2e import ERROR_ABI, INTERNAL, build
from bootstrap_stock_launcher_process_e2e import session
from current_compiler_selfbuild import FIXTURE, digest, run
from current_compiler_widths_e2e import RECEIPT, PACKAGE, publish_inputs
from unified_cycle_e2e import publish, verify
from unified_duplicates_e2e import create
from unified_size_spelling_e2e import apply, public_function
from unified_stdlib_byte_sequence_e2e import clean_git_package

ADAPTER = Path(__file__).resolve().parents[3] / "src/server/verified_scalar/adapter.rs"


def adapter_source(original, issuer):
    marker = "fn main () { use std :: os :: unix :: ffi :: OsStringExt"
    assert original.count(marker) == 1
    source = original.replace(marker, marker.replace("fn main", "fn sealed_main"))
    source += f"""
const VERIFIED_HOST:[u8;32]={list(bytes.fromhex(issuer))};
#[path={json.dumps(str(ADAPTER))}] mod verified_adapter;
fn main() {{
    if verified_adapter::selected() {{
        std::process::exit(verified_adapter::launch().unwrap_or(1));
    }}
    sealed_main()
}}
"""
    return source


def link_flags(deps):
    args = [
        os.getenv("RUSTC", "rustc"),
        "--edition=2021",
        "--target=x86_64-unknown-linux-gnu",
        "--cap-lints=allow",
        "-C",
        "overflow-checks=yes",
        "-C",
        "opt-level=0",
        "-L",
        "dependency=" + str(deps["rustix"].parent),
    ]
    for name, path in deps.items():
        args += ["--extern", name + "=" + str(path)]
    return args


def install(server, base, work, cargo_log):
    expected = json.loads(FIXTURE.read_bytes())
    assert json.loads((base / "selfbuild.json").read_bytes()) == expected
    sources = [base.parent / "stage1.rs", base / "runtime.rs"]
    for path, key in zip([*sources, base / "owned.rs"], ["seed", "runtime", "owned"]):
        assert digest(path.read_bytes()) == expected[key]
    shutil.copyfile(base / "owned.rs", work / "owned.rs")
    deps = {}
    for line in cargo_log.read_text().splitlines():
        r = json.loads(line)
        if r["reason"] == "compiler-artifact":
            name = r["target"]["name"]
            if name == "sha2" or (name == "rustix" and "net" in r["features"]):
                deps[name] = Path(r["filenames"][0])
    assert deps.keys() == {"rustix", "sha2"}
    issuer = digest(server.read_bytes())

    def link(item):
        stage, path = item
        source = adapter_source(path.read_text(), issuer)
        unit = work / (stage + ".rs")
        unit.write_text(source)
        binary = work / stage
        args = link_flags(deps)
        subprocess.run([*args, unit, "-o", binary], cwd=work, check=True, timeout=180)
        assert digest(run([binary, base / "bundle"], work)) == expected["owned"]
        run([binary, "--verified-scalar-session"], work, 1)
        run([binary, INTERNAL, "0" * 64, "(a: I32) -> I32", "{return a;}"], work, 1)
        return (stage, digest(binary.read_bytes()))

    with ThreadPoolExecutor(2) as pool:
        stages = dict(pool.map(link, zip(("stage1", "stage2"), sources)))
    assert len(set(stages.values())) == 2
    result = dict(issuer=issuer, stages=stages, version=expected["version"], owned=expected["owned"])
    (work / "frozen.json").write_text(json.dumps(result, indent=2) + "\n")
    print("Frozen", result, flush=True)
    return result


OTHER = "ordered_gap"
EMIT = "emit_verified_scalar_unit"


def checked_emitter(c):
    (tool,) = [tool for tool in c.request("tools/list")["tools"] if tool["name"] == EMIT]
    schema = tool["outputSchema"]
    for spec in (tool["inputSchema"], schema):
        Draft202012Validator.check_schema(spec)
    inputs = Draft202012Validator(tool["inputSchema"])
    outputs = Draft202012Validator(schema)
    errors = Draft202012Validator({"$defs": schema["$defs"], "$ref": "#/$defs/ToolError"})

    def emit(request, *, succeeds=True, malformed=False):
        if malformed:
            assert not succeeds and not inputs.is_valid(request)
        else:
            inputs.validate(request)
        result = c.client.call_tool(EMIT, request)
        assert result.get("isError", False) == (not succeeds), result
        value = json.loads(result["content"][0]["text"])
        if succeeds:
            # Validate the complete wire response before normalizing run-specific counters.
            assert value == result["structuredContent"]
            outputs.validate(value)
            assert not outputs.is_valid({k: v for k, v in value.items() if k != "cache_stats"})
            assert not outputs.is_valid(dict(value, extra=True))
            assert not outputs.is_valid(dict(value, unit_digest="bad"))
            for invalid in ({"hits": -1, "misses": 0}, {"hits": 0}, {"hits": 0, "misses": 0, "extra": 0}):
                broken = dict(value["cache_stats"], verdicts=invalid)
                assert not outputs.is_valid(dict(value, cache_stats=broken))
        else:
            assert "structuredContent" not in result
            assert value == result["_meta"]["llmlang/toolError"]
            errors.validate(value)
            assert "rust" not in value
            assert not errors.is_valid({k: v for k, v in value.items() if k != "code"})
        return value

    return emit


class Unit(NamedTuple):
    path: Path
    pins: dict
    version: str


def second(server, work, *, unchecked=False, replacement=False):
    name = "unchecked_gap" if unchecked else OTHER
    with session(server, work / ("author-" + name)) as c:
        ws = create(c, name)
        sig = "(left: U64, right: U64) -> U64"
        pins = {}
        for role in ("gap", "reverse"):
            if role == "gap":
                body = "{ if left < right { return right - left; } return right; }"
                rules = ["left >= right or result == right - left", "left < right or result == right"]
            else:
                body = f'{{ return call("{pins["gap"]}", "{contract}", right, left); }}'
                rules = ["right >= left or result == left - right", "right < left or result == left"]
            if replacement:
                if role == "gap":
                    body = body.replace("return right;", "return left;")
                    rules[1] = "left < right or result == left"
                else:
                    rules[1] = "right < left or result == right"
            ops = [
                dict(
                    op="put_contract",
                    id="plain",
                    rules=[] if unchecked else [dict(kind="ensures", predicate=p) for p in rules],
                ),
                *public_function(name, role, sig, body),
            ]
            ws = apply(c, ws, role, ops)
            pins[role] = ws["identities"][role]
            if role == "gap":
                contract = ws["identities"]["plain"]
        report = verify(c, ws)["report"]["report"]
        if not unchecked:
            assert report["status"] == "VERIFIED" and len(report["checks"]) == 2
            assert report["calls"] == [
                dict(
                    caller_impl_hash=pins["reverse"],
                    callee_impl_hash=pins["gap"],
                    required_contract_hash=contract,
                )
            ]
        else:
            assert report["status"] != "VERIFIED"
        pub = publish(c, ws)
        path = clean_git_package(work / ("published-" + name), pub)
        return Unit(path, pins, pub["version_hash"])


def native_output(work, stage, pins, source, *, replacement=False):
    otherwise = "l" if replacement else "r"
    a, b = ("llmlang_source_" + pins[r] for r in ("gap", "reverse"))
    driver = f"""
fn main(){{
    let values=[0u64,1,2,3,256,1<<32,1<<63,u64::MAX-1,u64::MAX];
    for x in values {{
        for y in values {{
            let oracle=|l:u64,r:u64| if l<r {{r.abs_diff(l)}} else {{{otherwise}}};
            assert_eq!({a}(x,y),Ok(oracle(x,y)));
            assert_eq!({b}(x,y),Ok(oracle(y,x)));
        }}
    }}
}}
"""
    exe = build(work, "ordered-" + stage, ERROR_ABI + source + driver.encode(), 0)
    assert run([exe], work) == b""


def environment(server, root):
    frozen = json.loads((root / "frozen.json").read_bytes())
    # Reject a partial roster before consulting any inherited stage variables.
    expected = json.loads(FIXTURE.read_bytes())
    assert set(frozen) == {"issuer", "version", "owned", "stages"}
    assert frozen["version"] == expected["version"] and frozen["owned"] == expected["owned"]
    assert set(frozen["stages"]) == {"stage1", "stage2"}
    assert len(set(frozen["stages"].values())) == 2
    assert digest((root / "owned.rs").read_bytes()) == expected["owned"]
    assert digest(server.read_bytes()) == frozen["issuer"]
    env = os.environ.copy()
    for stage, pin in frozen["stages"].items():
        assert digest((root / stage).read_bytes()) == pin
        key = "LLMLANG_VERIFIED_" + stage.upper()
        env[key] = str(root / stage)
        env[key + "_SHA256"] = pin
    return env


def check(server, root, work):
    env = environment(server, root)
    expected = json.loads(RECEIPT.read_bytes())
    held, path, proof = publish_inputs(server, work)
    assert proof == expected["independent"]
    other = second(server, work)
    bad = second(server, work, unchecked=True)
    new = work / "replacement"
    new.mkdir()
    changed = second(server, new, replacement=True)
    assert other.version == "483a927df0e56e889a929d984af9c794b76e0c521a3b2cb1a17177049700a4c2"
    assert changed.version == "0ca4b3b3879742fd834887402beabe867ff5fb96687ec3bdf959e472c9fb96fa"
    pins = (*held["functions"], *other.pins.values(), *changed.pins.values())
    assert len(set(pins)) == 8
    for stage in ("stage1", "stage2"):
        image = (root / stage).read_bytes()
        assert all(pin.encode() not in image for pin in pins)
        run([root / stage, other.path], work, 1)
    baseline = None
    for backend in ("file", "sqlite"):
        directory = work / backend
        directory.mkdir()
        results = replay(server, env, directory, backend, expected, path, other, bad, changed)
        if baseline:
            assert baseline == results
        baseline = results
    assert env == environment(server, root)
    (work / "results.json").write_text(json.dumps(baseline, indent=2, sort_keys=True) + "\n")


def replay(server, env, work, backend, expected, path, original, unchecked, replacement):
    from current_compiler_widths_e2e import native

    proof = expected["independent"]
    other, pins, version = original
    bad, _, bad_version = unchecked
    changed, new_pins, new_version = replacement
    results = {}
    stats = []
    with session(server, work / "inputs", backend, env=env) as c:
        emit = checked_emitter(c)
        for directory, wanted in ((path, proof["version"]), (other, version), (bad, bad_version)):
            pub = c.call("import_package", dict(path=str(directory)))
            assert pub["version_hash"] == wanted

        def reject(request, *, malformed=False):
            error = emit(request, succeeds=False, malformed=malformed)
            assert "rust" not in error and error["code"] in (
                "InvalidArguments",
                "ValidationFailed",
                "MissingDependency",
            ), error

        for name, v in ((PACKAGE, proof["version"]), (OTHER, version)):
            first = None
            for stage in ("stage1", "stage2"):
                request = dict(package_name=name, expected_version_hash=v, target="linux-x86_64", stage=stage)
                if first:
                    request["expected_unit_digest"] = first["unit_digest"]
                result = emit(request)
                stats.append(result.pop("cache_stats"))
                evidence = result["evidence"]
                assert evidence["profile"] == "verified-scalar/v2/linux-x86_64/portable/import-free/ticket242"
                assert len(evidence["toolchains"]) == 1 and len(evidence["registry"]) == 64
                assert evidence["compiler_status"] == "unchecked"
                assert len(evidence["obligations"]) == 2 * len(evidence["bindings"]) + 1
                assert all(
                    len(o["verification_context_hash"]) == 64 for o in evidence["obligations"].values()
                )
                data = result["rust"].encode()
                assert result["stage_sha256"] == env["LLMLANG_VERIFIED_" + stage.upper() + "_SHA256"]
                assert result["rust_sha256"] == digest(data)
                assert result["evidence"]["version"] == v and result["evidence"]["input_status"] == "VERIFIED"
                if first:
                    for key in ("rust", "unit_digest", "evidence"):
                        assert first[key] == result[key]
                else:
                    first = result
                if name == PACKAGE:
                    # Verify exact member boundaries and every pinned emission.
                    chunks = [b"pub fn " + chunk for chunk in data.split(b"pub fn ")[1:]]
                    parts = dict(zip(sorted(expected["members"]), chunks, strict=True))
                    assert b"".join(parts.values()) == data
                    assert {k: digest(x) for k, x in parts.items()} == expected["rust"]
                    native(work, stage, parts, expected["members"])
                else:
                    assert digest(data) == "6e39425f21c6aca6a8601008fc6372bf8a417036106af88fd3b6d89017967917"
                    native_output(work, stage, pins, data)
                print(backend, stage, name, digest(data), len(data), flush=True)
            results[name] = first
        for stage in ("stage1", "stage2"):
            valid = dict(request, stage=stage)
            for delta in (
                dict(target="macos-aarch64"),
                dict(stage="external"),
                dict(receipt=first["evidence"]),
                dict(expected_version_hash="bad"),
                dict(expected_unit_digest="bad"),
                dict(expected_unit_digest=None),
            ):
                reject(dict(valid, **delta), malformed=True)
        reject({k: v for k, v in request.items() if k != "stage"}, malformed=True)
        for delta in (
            dict(expected_version_hash=proof["version"]),
            dict(expected_unit_digest=results[PACKAGE]["unit_digest"]),
            dict(
                package_name="unchecked_gap", expected_version_hash=bad_version, expected_unit_digest="0" * 64
            ),
        ):
            reject(dict(request, **delta))
        reject(
            dict(
                package_name="unchecked_gap",
                expected_version_hash=bad_version,
                target="linux-x86_64",
                stage="stage1",
            )
        )
        # A/B/A on a single daemon, then switch back to B. Neither the unit
        # nor any provider or verdict may leak across invocation boundaries.
        a = dict(request, package_name=PACKAGE, expected_version_hash=proof["version"])
        reject(a)
        again = emit(dict(a, expected_unit_digest=results[PACKAGE]["unit_digest"], stage="stage1"))
        stats.append(again.pop("cache_stats"))
        assert again == results[PACKAGE]
        # Both state backends expose the same live SPG publication layout.
        for filename in (
            "functions.dump",
            "bindings.dump",
            "verification_obligations.dump",
            "verification_runs.dump",
        ):
            disk = work / "inputs" / "packages" / OTHER / "@unified" / filename
            saved_bytes = disk.read_bytes()
            try:
                disk.write_bytes(saved_bytes[:-1])
                error = emit(request, succeeds=False)
                assert "rust" not in error
            finally:
                disk.write_bytes(saved_bytes)
        # Even a complete valid same-name publication differs from the active
        # snapshot until installed through the ordinary replacement protocol.
        live = work / "inputs" / "packages" / OTHER / "@unified"
        saved = work / "saved"
        live.rename(saved)
        try:
            shutil.copytree(changed, live)
            reject(request)
        finally:
            shutil.rmtree(live)
            saved.rename(live)
        assert emit(request)["rust"] == results[OTHER]["rust"]
        updated = c.call(
            "import_package", dict(path=str(changed), expected_current=dict(version_hash=version, imports={}))
        )
        assert updated["version_hash"] == new_version
        reject(request)
        reject(dict(request, expected_version_hash=new_version))
        fresh = dict(
            package_name=OTHER, expected_version_hash=new_version, target="linux-x86_64", stage="stage1"
        )
        new = emit(fresh)
        stats.append(new.pop("cache_stats"))
        for field in ("snapshot", "version", "query", "obligations", "bindings"):
            assert new["evidence"][field] != results[OTHER]["evidence"][field]
        assert new["unit_digest"] != results[OTHER]["unit_digest"]
        assert (
            new["rust_sha256"]
            == digest(new["rust"].encode())
            == "ba59e0ae5ed3dced04861557a269da714baf1cdd677e8e6987d018584fcffc72"
        )
        contexts = set()
        for result, unit in ((results[OTHER], original), (new, replacement)):
            evidence = result["evidence"]
            assert {b["impl_hash"] for b in evidence["bindings"].values()} == set(unit.pins.values())
            rows = evidence["obligations"].values()
            (edge,) = [o for o in rows if o["kind"] == "call_compatibility"]
            assert edge["caller_impl_hash"] == unit.pins["reverse"]
            assert edge["callee_impl_hash"] == unit.pins["gap"]
            (public,) = [
                o
                for o in rows
                if o["kind"] == "public_refinement" and o["caller_impl_hash"] == unit.pins["gap"]
            ]
            assert public["public_contract_hash"] == edge["caller_required_contract_hash"]
            current = {o["verification_context_hash"] for o in rows}
            assert len(current) == 5 and contexts.isdisjoint(current)
            contexts.update(current)
        native_output(work, "replacement", new_pins, new["rust"].encode(), replacement=True)
        results["replacement"] = new
    with session(server, work / "inputs", backend, env=env) as c:
        emit = checked_emitter(c)
        reopened = emit(dict(fresh, stage="stage2", expected_unit_digest=new["unit_digest"]))
        stats.append(reopened.pop("cache_stats"))
        assert reopened == dict(new, stage_sha256=env["LLMLANG_VERIFIED_STAGE2_SHA256"])
        native_output(work, "replacement-reopened", new_pins, reopened["rust"].encode(), replacement=True)
        assert "rust" not in emit(request, succeeds=False)
    # Place intact local verdicts under different keys. Unlike changed
    # publication bytes, invalid cache entries must cause fresh solver work.
    receipts = sorted((work / "inputs" / "proof-cache").iterdir())
    assert len(receipts) == 8
    payloads = [r.read_bytes() for r in receipts]
    assert len(set(payloads)) == len(receipts)
    for r, payload in zip(receipts, payloads[1:] + payloads[:1], strict=True):
        r.write_bytes(payload)
    with session(server, work / "inputs", backend, env=env) as c:
        emit = checked_emitter(c)
        recovered = emit(dict(fresh, expected_unit_digest=new["unit_digest"]))
        stats.append(recovered.pop("cache_stats"))
        assert recovered == new
        assert stats[-1]["verdicts"] == dict(hits=0, misses=2)
        assert stats[-1]["boogie_batches_started"] > 0
    for cold, warm, count in [(0, 1, 4), (2, 3, 2)]:
        assert stats[cold]["verdicts"] == dict(hits=0, misses=count)
        assert stats[warm]["verdicts"] == dict(hits=count, misses=0)
        assert stats[warm]["boogie_batches_started"] == 0
    (work / "cache.json").write_text(json.dumps(stats, indent=2) + "\n")
    wrong = dict(env, LLMLANG_VERIFIED_STAGE1_SHA256=env["LLMLANG_VERIFIED_STAGE2_SHA256"])
    with session(server, work / "wrong-image", backend, env=wrong) as c:
        emit = checked_emitter(c)
        c.call("import_package", dict(path=str(other)))
        error = emit(dict(request, stage="stage1"), succeeds=False)
        assert "rust" not in error and "changed scalar compiler" in error["message"]
    return results


def main():
    if not __debug__:
        raise RuntimeError("enable assertions")
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "base", "cargo_log", "output"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    root = args.output.resolve()
    root.mkdir(parents=True)
    server = args.server.resolve(strict=True)
    install(server, args.base.resolve(strict=True), root, args.cargo_log.resolve(strict=True))
    work = root / "inputs-test"
    work.mkdir()
    check(server, root, work)


if __name__ == "__main__":
    main()
