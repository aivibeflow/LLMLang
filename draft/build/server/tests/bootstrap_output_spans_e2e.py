"""Cold replay of a maintained compiler publication, without reauthoring its rows."""
import argparse
from contextlib import contextmanager
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

from bootstrap_stock_launcher_process_e2e import COMPILER, execute, mode_three, render
from mcp_e2e import TestSession, connect_http
from mcp_test_daemon import daemon
from unified_cycle_e2e import verify
from unified_size_spelling_e2e import digest as semantic_hash
from unified_first_block_e2e import open_workspace, package_tables


@contextmanager
def session(server, work, store):
    with daemon(server, "--state-dir", work / "state", "--state-store", store,
                env={**os.environ, "RUSTC": str(work / "capture")}, startup_timeout=900, shutdown_timeout=90) as (url, token):
        with connect_http(url, token=token, timeout=1800) as client:
            yield TestSession(client, work / "state")


def save(path, value):
    path.write_text(json.dumps(value, sort_keys=True))


def replay(server, draft, work, store):
    work.mkdir(parents=True)
    fixture = json.loads((draft / "build/server/tests/fixtures/compiler_publication.json").read_bytes())
    rustc = shutil.which(os.environ.get("RUSTC", "rustc"))
    wrapper = work / "capture"
    wrapper.write_text(f"""#!{sys.executable}
import os, sys
from pathlib import Path
source = Path(sys.argv[-1])
if source.name == "package.rs":
    Path({str(work / 'linked.rs')!r}).write_bytes(source.read_bytes())
os.execv({rustc!r}, [{rustc!r}, *sys.argv[1:]])
""")
    wrapper.chmod(0o700)
    request = dict(package_name=COMPILER, target="linux-x86_64",
                   expected_version_hash=fixture["version"], expected_imports=fixture["imports"])
    with session(server, work, store) as client:
        for name in ("builtin", "syscalls", "stdlib", COMPILER):
            root = draft / "packages"
            package = (root if name == COMPILER else root / "profiles/linux-framing") / name
            pub = client.call("import_package", {"path": str(package)})
            print("Imported", name, pub["version_hash"], flush=True)
        assert pub["version_hash"] == fixture["version"] and pub["imports"] == fixture["imports"]
        table = package_tables(client, COMPILER)
        save(work / "rows.json", table)
        for field, value in [("expected_imports", {"stdlib:native_package": "0"*64}),
                             ("expected_version_hash", "0"*64)]:
            refused = client.call("build_package", {**request, field: value}, succeeds=False)
            assert refused["code"] == "MissingDependency", refused
        first = client.call("build_package", {**request, "optimize": False})
        save(work / "first.json", first)
        # Later builds reuse the same server artifact path.
        shutil.copy(first["artifact"], work / "first.bin")
        shutil.copy(work / "linked.rs", work / "first.rs")
        print("Built O0", flush=True)
        report = verify(client, open_workspace(client, COMPILER))["report"]["report"]
        save(work / "report.json", report)
        print("Verified", flush=True)
    with session(server, work, store) as client:
        assert package_tables(client, COMPILER) == table
        inputs = first["build_inputs"]
        stale = {**inputs, "generated_source_sha256": "0"*64}
        refused = client.call("build_package", {**request, "optimize": False, "expected_build_inputs": stale}, succeeds=False)
        assert refused["code"] == "MissingDependency", refused
        for label, args in [("repeat", dict(optimize=False, expected_build_inputs=inputs)),
                            ("optimized", dict(optimize=True))]:
            built = client.call("build_package", {**request, **args})
            save(work / (label + ".json"), built)
            shutil.copy(work / "linked.rs", work / (label + ".rs"))
            print("Built", label, flush=True)
    controls(work, fixture, rustc)


def digest(value):
    return hashlib.sha256(value).hexdigest()


def hashed(value):
    return digest(json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode())


def evidence(response, fixture):
    def proof(name, key, tag):
        row = fixture["rows"][name]
        item = response["ordinary_" + key][row["implementation"]]
        assert item["status"] == "CHECKED_LINKED_RUST"
        assert item["subject"]["body_hash"] == row["body"]
        assert item["digest"] == hashed([tag, item["subject"]])
        return item

    launcher = proof("main", "compiler_launcher", "llmlang-ordinary-launcher/v1")
    renderer = proof("render_reserved", "reserved_renderer", "llmlang-reserved-renderer-linked-rust/v1")
    assert renderer["subject"]["source_capacity"]["reference_lengths"]["one_output_maximum_bytes"] == 164931
    assert launcher["subject"]["helper_capacity"]["fixed"] == 164942
    identities = {}
    for name, kind, tag in [("project_helper", "helper", "llmlang-ordinary-project-helper/v1"),
                            ("run_frame", "frame", "llmlang-ordinary-run-frame-linked-rust/v1")]:
        consumer = proof(name, name, tag)
        assert launcher["subject"][kind + "_receipt"] == consumer["digest"]
        span = consumer["output_spans"]
        row = fixture["rows"][name]
        context = span["context"]
        assert context["publication_inputs"] == dict(version_hash=fixture["version"], imports=fixture["imports"])
        assert context["implementation_hash"] == row["implementation"]
        assert context["contract_hash"] == row["contract"]
        assert context["body_hash"] == row["body"]
        assert context["renderer_digest"] == renderer["digest"]
        assert context["consumer_digest"] == consumer["digest"]
        assert context["rust_sha256"] == launcher["subject"]["rust_sha256"] == renderer["subject"]["rust_sha256"]
        wire = ("(define-fun bound () Int 164931)\n(define-fun width () Int 13)\n"
                "(define-fun literal () Int 10)\n(define-fun fixed () Int 11)\n")
        source = Path(__file__).resolve().parents[3] / "src/server/startup_frame/output_spans"
        assert hashed(wire + (source / (kind + ".smt2")).read_text()) == context["conditions_hash"]
        check, = span["checks"]
        assert check["kind"] == context["kind"] == kind + "_spans" and check["status"] == "VERIFIED"
        assert span["query_hash"] == check["query_hash"] == hashed(["llmlang-compiler-output-spans/v1", context])
        identities[kind] = span["query_hash"]
    return identities


def trace(artifact, observer):
    single = b"LSW\0c\0\0\0\0"
    paired = b"LSC\0\t" + single + single
    args, data, expected = mode_three()
    outer = 164942 + len(args[1]) + len(args[2])
    for argv, payload, size, output in [
        ([], single, 164931, render(single, False, 255)),
        ([], paired, 329862, render(single, True, 255) + render(single, False, 0)),
        (args, data, outer, expected), (args, data, 164931, expected),
    ]:
        env = {**os.environ, "LD_PRELOAD": str(observer), "LLMLANG_TEST_WATCH_BYTES": str(size)}
        if size == outer:
            denied = subprocess.run([artifact, *argv], input=payload, capture_output=True, timeout=20,
                                    env={**env, "LLMLANG_TEST_DENY_BYTES": "164931"})
            assert (denied.returncode, denied.stdout, denied.stderr) == (
                2, b"", b"reserved\nlauncher reservation denied\nreleased\n"), denied
        with open("/dev/full", "wb") as full:
            failed = subprocess.run([artifact, *argv], input=payload, env=env, stdout=full,
                                    stderr=subprocess.PIPE, timeout=20)
            assert (failed.returncode, failed.stderr) == (2, b"reserved\nreleased\n"), failed
        retry = subprocess.run([artifact, *argv], input=payload, capture_output=True, env=env, timeout=20)
        assert (retry.returncode, retry.stdout, retry.stderr) == (0, output, b"reserved\nreleased\n"), retry


def direct(work, rustc, level, linked, rows):
    # Only the test entry is replaced. Exercise the emitted symbols with a
    # nonempty prefix, which cannot be passed on the launcher command line.
    helper, reserve, convert = ["llmlang_source_" + rows[name]["implementation"]
                                for name in ("project_helper", "reserve_output", "convert_reserved_output")]
    frame = b"LSW\0c\0\0\0\0"
    suffix = render(frame, False, 255)[len(b"pub fn scalar"):]
    runner = work / f"boundary_{level}.rs"
    assert "fn main ()" in linked
    runner.write_text(linked.replace("fn main ()", "fn prior_main ()", 1) + f"""
fn main() {{
    if std::env::args().len() > 1 {{
        for error in [1u8, 2, 19, 255] {{
            assert!(matches!({reserve}(u64::MAX, error).unwrap(), Err(code) if code == error));
        }}
        return;
    }}
    for a in [b"".as_slice(), b"impl"] {{
        for b in [b"".as_slice(), b"contract"] {{
            let prefix = [0u8, 255, 33];
            let mut expected = prefix.to_vec();
            expected.extend_from_slice(b"fn pinned_");
            expected.extend_from_slice(a);
            expected.push(b'_');
            expected.extend_from_slice(b);
            expected.extend_from_slice(&{list(suffix)});
            for cap in [prefix.len(), expected.len()-1, expected.len(), expected.len()+17] {{
                let mut owner = {reserve}(cap as u64, 19).unwrap().unwrap();
                for byte in prefix {{ llmlang_allocation_push(&mut owner, byte).unwrap(); }}
                assert_eq!({helper}(b"", a, b, &mut owner).unwrap(), 1);
                let status = {helper}(&{list(frame)}, a, b, &mut owner).unwrap();
                let fits = cap >= expected.len();
                assert_eq!(status, if fits {{0}} else {{2}});
                assert_eq!(llmlang_allocation_capacity(&owner), cap);
                let bytes = {convert}(owner).unwrap();
                assert_eq!(bytes.as_slice(), if fits {{&expected[..]}} else {{&prefix[..]}});
            }}
        }}
    }}
}}
""")
    exe = runner.with_suffix("")
    subprocess.run([rustc, "--edition=2021", "-Awarnings", "-C", "overflow-checks=yes",
                    "-C", f"opt-level={level}", runner, "-o", exe], timeout=180, check=True)
    for args in ([], ["overflow"]):
        subprocess.run([exe, *args], check=True, timeout=20)


def controls(work, fixture, rustc):
    read = lambda key: json.loads((work / (key + ".json")).read_bytes())
    table = read("rows")
    assert len(table["functions"]) == len(table["bindings"]) == len(fixture["rows"]) == 35
    for binding in table["bindings"].values():
        name = table["interfaces"][binding["interfaceHash"]]["name"].removeprefix(COMPILER + ".")
        row = fixture["rows"][name]
        assert binding["implHash"] == row["implementation"]
        actual = table["functions"][binding["implHash"]]
        assert semantic_hash("llmlang-semantic-ast/v1", actual["semanticBody"]) == actual["bodyHash"]
        assert semantic_hash("llmlang-implementation/v2", {
            "function_signature_hash": actual["functionSignatureHash"], "body_hash": actual["bodyHash"],
            "provided_contract_hash": actual["providedContractHash"],
            **({"arch": actual["arch"], "os": actual["os"]} if actual["arch"] or actual["os"] else {}),
        }) == binding["implHash"]
        assert (actual["bodyHash"], actual["providedContractHash"], digest(actual["canonicalBody"].encode())) == (
            row["body"], row["contract"], row["named"])
    first = read("first")
    expected = evidence(first, fixture)
    print("Verified span identities", expected, flush=True)
    assert read("repeat")["build_inputs"] == first["build_inputs"]
    for key in ("report", "repeat", "optimized"):
        assert evidence(read(key), fixture) == expected
    observer = work / "observer.so"
    hook = Path(__file__).with_name("fixtures") / "bootstrap_launcher_reservation_fault.rs"
    subprocess.run([rustc, "--edition=2021", "--crate-type=cdylib", "--cfg", "trace_echo",
                    hook, "-o", observer], check=True, timeout=60)
    for label, level in [("first", 0), ("optimized", 3)]:
        built = read(label)
        linked = (work / (label + ".rs")).read_bytes()
        assert digest(linked) == built["build_inputs"]["generated_source_sha256"] == built["bootstrap_package_entry"]["rust_sha256"]
        assert built["verification_status"] == fixture["status"] == "unchecked"
        inputs = built["build_inputs"]
        assert inputs["optimize"] == bool(level)
        assert inputs["generated_source_sha256"] == fixture["seed"]
        assert len(inputs["bindings"]) == 49
        assert inputs == {**first["build_inputs"], "optimize": bool(level)}
        artifact = work / "first.bin" if level == 0 else built["artifact"]
        execute(artifact, observer, work)
        trace(artifact, observer)
        direct(work, rustc, level, linked.decode(), fixture["rows"])
        print("Checked O" + str(level), flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    for key in ("server", "draft", "work"):
        parser.add_argument(key, type=Path)
    parser.add_argument("--store", choices=["file", "sqlite"], required=True)
    args = parser.parse_args()
    replay(args.server.resolve(), args.draft.resolve(), args.work.resolve(), args.store)
