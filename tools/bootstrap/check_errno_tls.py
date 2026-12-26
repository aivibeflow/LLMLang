"""Linux hosted errno through seven ordinary scalar C exports in a separate fixture."""
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

from check_linux_descriptors import RECEIPT, evidence, verify, workspace

from check_public_errno_calls import (
    BASE, GROUP, NAME, OPERATIONS, PINS, ROLES, VERSIONS, author, frames, imports, inspect,
    io, package_tables, scalar,
)

TARGET = dict(target="linux-x86_64", artifact_kind="c_shared")
SOURCE = io.ROOT / "draft/src/server/native_errno_provider.rs"
SONAME = "libllmlang_context_v1_" + sha256(SOURCE.read_bytes()).hexdigest() + ".so"


def check_providers(c, pubs, paths):
    # Reconstruct the primitive digest from the ordered v3 inputs. The
    # companion SONAME separately uses just native_errno_provider.rs.
    files = ("native native_runtime native_runtime_std native_small_float native_f80 native_simd "
             "builtin native_atomic_runtime native_host_thread native_pthread native_local_tasks "
             "c_abi native_errno native_errno_provider native_errno_start native_start").split()
    sources = [(SOURCE.parent / (stem + ".rs")).read_bytes().decode() for stem in files]
    preimage = json.dumps(["llmlang-primitive-runtime/v3", *sources],
                          ensure_ascii=False, separators=(",", ":")).encode()
    runtime = "sha256:" + sha256(preimage).hexdigest()
    expected = json.loads(RECEIPT.read_bytes())
    for name in VERSIONS:
        report = verify(c, workspace(c, name))["report"]["report"]
        built = io.build(c, pubs[name], False)
        assert "runtime_provider" not in built and built["verification_status"] == "unchecked"
        row = evidence(name, paths[name], package_tables(c, name), report, built)
        assert row == expected[name]
        if name == "builtin":
            slots = {b["primitive"]: b for b in report["primitive_boundaries"]
                     if b["primitive"].endswith("_errno_slot")}
            assert set(slots) == {"builtin__libc_thread_errno_slot", "builtin__libc_task_errno_slot"}
            assert all(b["primitive_runtime_digest"] == runtime for b in slots.values())
    return runtime


def export(role, interface):
    return dict(op="put_export", interface=interface,
                declaration=dict(abi="linux-x86_64-sysv", symbol="llmlang_c_"+role))


def build(c, pub, optimize, expected=None):
    args = dict(TARGET, package_name=NAME, expected_version_hash=pub["version_hash"],
                expected_imports=pub["imports"], optimize=optimize)
    if expected:
        args["expected_build_inputs"] = expected
    result = c.call("build_package", args)
    assert result["verification_status"] == "unchecked"
    assert result["exports"] == {"observer.forward_"+r: "llmlang_c_"+r for r in ROLES}
    inputs = result["build_inputs"]
    assert inputs["generated_header_sha256"] == sha256(Path(result["header"]).read_bytes()).hexdigest()
    provider = result["runtime_provider"]
    assert provider == dict(soname=SONAME, artifact=str(Path(result["artifact"]).with_name(SONAME)))
    for path, label in [(result["artifact"], "(NEEDED)"), (provider["artifact"], "(SONAME)")]:
        elf = subprocess.check_output(["readelf", "-d", path], text=True)
        links = [line for line in elf.splitlines() if "libllmlang_context_" in line]
        assert len(links) == 1 and label in links[0] and "["+SONAME+"]" in links[0], links
    if expected:
        assert inputs == expected
    else:
        for key, stale in [("generated_source_sha256", "f"*64), ("generated_header_sha256", "0"*64)]:
            failure = c.call("build_package", dict(args, expected_build_inputs=inputs | {key: stale}),
                             succeeds=False)
            assert failure["code"] == "MissingDependency", failure
        wrong = deepcopy(inputs)
        dst, = [b for b in wrong["bindings"] if b["impl_hash"] == PINS["libc.close"]["implementation"]]
        dst["impl_hash"] = PINS["libc.fsync"]["implementation"]
        failure = c.call("build_package", dict(args, expected_build_inputs=wrong), succeeds=False)
        assert failure["code"] == "MissingDependency", failure
    return result


def preparation(work, builds):
    # glibc-only witness. A linked executable has DT_NEEDED but calls no
    # selector before the worker samples its own provider TLS state.
    provider = Path(builds[0]["runtime_provider"]["artifact"])
    cc = ["cc", "-O2", "-Wall", "-Wextra", "-Werror", "-fno-builtin-malloc", "-pthread",
          "-I", work, Path(__file__).with_name("errno_prepared_witness.c"), "-ldl"]
    results = {}
    for mode, links in [
        ("late", []),
        ("prelinked", ["-Wl,--no-as-needed", provider, "-Wl,-rpath,"+str(provider.parent)]),
    ]:
        path = work / ("probe-"+mode)
        subprocess.run([*cc, *links, "-o", path], check=True)
        elf = subprocess.check_output(["readelf", "-d", path], text=True)
        assert elf.count(SONAME) == int(bool(links))
        for level, built in zip(("O0", "O3"), builds):
            observed = subprocess.check_output([path, built["artifact"], provider], text=True, timeout=15)
            rows = [list(map(int, line.split())) for line in observed.splitlines()]
            assert len(rows) == 4 and all(len(r) == 3 for r in rows)
            assert all(present in (0, 1) and repeated == 0 for present, first, repeated in rows), rows
            if links:
                assert rows == [[1, 0, 0]] * 4, rows
            results[mode+"-"+level] = rows
    (work/"preparation.json").write_text(json.dumps(results, sort_keys=True)+"\n")
    print("unchecked [block present, first malloc calls, repeated malloc calls]", results)


def reject_extra_effects(c, ws):
    for role in ROLES:
        sig, predicate, _ = OPERATIONS[role]
        source = "{ return libc::" + role + predicate[predicate.index("("):] + "; }"
        fn, _, _ = io.public_function(NAME, "forward_"+role, sig, source)
        for i, extra in enumerate((
            dict(kind="ensures", predicate="allocation_free()"),
            dict(kind="ensures", predicate="nonblocking()"),
            dict(kind="only_features", allowed_features=[]),
        )):
            contract = dict(io.PLAIN, rules=[dict(kind="ensures", predicate=predicate), extra])
            scalar.reject(c, ws, f"{role}-effect-{i}",
                          [contract, dict(fn, provided_contract=io.local("plain"))])


def native(work, builds):
    headers = [Path(b["header"]).read_bytes() for b in builds]
    assert headers[0] == headers[1] and b"errno_location" not in headers[0]
    (work/"observer.h").write_bytes(headers[0])
    exe = work/"tls"
    linked = work/"linked"
    provider = Path(builds[0]["runtime_provider"]["artifact"])
    cc = ["cc", "-O2", "-Wall", "-Wextra", "-Werror", "-pthread", "-I", work,
          Path(__file__).with_name("errno_tls_witness.c"), "-ldl"]
    subprocess.run([*cc, "-o", exe], check=True)
    subprocess.run([*cc, "-DLINKED", provider, "-Wl,-rpath,"+str(provider.parent), "-o", linked], check=True)
    for path, count in [(exe, 0), (linked, 1)]:
        assert subprocess.check_output(["readelf", "-d", path], text=True).count(SONAME) == count
    for i, build_result in enumerate(builds):
        cmd = [exe, build_result["artifact"], builds[1-i]["artifact"]]
        subprocess.run(cmd, check=True, timeout=15)
        subprocess.run([linked, *cmd[1:]], check=True, timeout=15)
        for code in (0, 1, 4, 4095):
            trace = work/f"inject-{i}-{code}"
            subprocess.run(["strace", "-qq", "-e", "trace=fsync", "-e", f"inject=fsync:retval={-code}",
                            "-o", trace, *cmd, str(code)], check=True, timeout=15)
            line, = trace.read_text().splitlines()
            assert line.startswith("fsync(-1)") and "INJECTED" in line


def run(server, work, store):
    paths = {n: io.clean_git_package(work/n, dict(package_name=n, package_path=(BASE if n=="builtin" else GROUP)/n))
             for n in VERSIONS}
    with frames.graph_session(server, work/"author", store) as c:
        pubs = imports(c, paths)
        assert {n:p["version_hash"] for n,p in pubs.items()} == VERSIONS
        runtime = check_providers(c, pubs, paths)
        failed = c.call("build_package", dict(TARGET, package_name="libc"), succeeds=False)
        assert "no selected C exports" in failed["message"], failed
        for role in ("errno_location", "close"):
            scalar.reject(c, workspace(c, "libc"), "direct-"+role,
                          [export(role, PINS["libc."+role]["interface"])])
        ws = author(c, pubs["libc"])
        reject_extra_effects(c, ws)
        ops = [export(r, ws["identities"]["forward_"+r+"_api"]) for r in ROLES]
        wrong = deepcopy(ops[0])
        wrong["declaration"]["signature"] = dict(parameters=["off_t"], result="int")
        scalar.reject(c, ws, "wrong-width", [wrong])
        scalar.reject(c, ws, "wrong-location", [export("errno_location", ops[0]["interface"])])
        ws = io.apply(c, ws, "exports", ops)
        checks = inspect(c, ws, pubs["libc"])
        pub = io.publish(c, ws)
        paths[NAME] = io.clean_git_package(work/NAME, pub)
        original = package_tables(c, NAME)
        expected = build(c, pub, False)["build_inputs"]
        print(store, "published", pub["version_hash"], flush=True)
    with frames.graph_session(server, work/"recover", store) as c:
        restored = imports(c, paths)
        tables = package_tables(c, NAME)
        for field in ("functions", "bindings", "interfaces", "verification_runs", "verification_obligations"):
            assert tables[field] == original[field]
        assert inspect(c, workspace(c, NAME), restored["libc"]) == checks
        builds = [build(c, restored[NAME], False, expected), build(c, restored[NAME], True)]
        native(work, builds)
        preparation(work, builds)
        receipt = dict(runtime=runtime, version=pub["version_hash"], pins=VERSIONS, provider=SONAME, checks=checks,
                       source=expected["generated_source_sha256"], header=expected["generated_header_sha256"])
        (work/"receipt.json").write_text(json.dumps(receipt, indent=2, sort_keys=True)+"\n")
        print(store, "O0/O3 recovered, unchecked C observations passed")


if __name__ == "__main__":
    _, server, work, store = sys.argv
    if not __debug__ or Path(work).exists() or store not in ("file", "sqlite"):
        raise SystemExit("requires assertions, fresh output and file or sqlite")
    run(Path(server).resolve(), Path(work).resolve(), store)
