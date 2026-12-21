"""Exercise archive admission through the actual compiled Linux compiler process."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
import os
import re
from pathlib import Path
import shutil
import subprocess

from bootstrap_checked_unified_seed_e2e import PROFILE, select_bindings
from bootstrap_callable_body_e2e import emission_controls, requested_scope, syntax_controls
from bootstrap_current_unified_boundary_e2e import (
    archived_function_rows, bundle_inputs, check_link_selection, check_source_identities,
    independent_decoder, probe, record_compiler_inputs, stored_value,
)
from bootstrap_first_block_validator_leaves_e2e import DEPENDENCIES, restore
from bootstrap_stock_launcher_process_e2e import COMPILER, session
from bootstrap_spg_framing_e2e import MAGIC, frame, frames, literal
from stage0_kernel_e2e import link_kernel
from unified_first_block_e2e import package_tables

INDEX = "stage0-bundle.pb"


def create_controls(directory, bundle, index, previous):
    def clone(name):
        return shutil.copytree(bundle, directory / name, copy_function=os.link)

    def replace(path, value):
        path.unlink()
        path.write_bytes(value)

    cases = {"exact": (bundle, 0)}
    version = clone("wrong-root-index")
    changed = {**index, "package": {**index["package"], "version_hash": "0" * 64}}
    replace(version / INDEX, stored_value(changed))
    cases["wrong-root-index"] = (version, 1)

    provider = clone("wrong-provider-index")
    imports = [{**dep, "version_hash": "0" * 64} if dep["package_name"] == "stdlib" else dep
               for dep in index["dependencies"]]
    replace(provider / INDEX, stored_value({**index, "dependencies": imports}))
    cases["wrong-provider-index"] = (provider, 1)

    missing = clone("missing-transitive-provider")
    shutil.rmtree(missing / "syscalls")
    cases["missing-transitive-provider"] = (missing, 1)

    wrong = clone("wrong-provider-content")
    replace(wrong / "stdlib" / "functions.dump", (bundle / "builtin" / "functions.dump").read_bytes())
    cases["wrong-provider-content"] = (wrong, 1)

    malformed = clone("malformed-index")
    replace(malformed / INDEX, b"\x00")
    cases["malformed-index"] = (malformed, 1)

    body = clone("changed-named-source")
    files = archived_function_rows(previous)
    assert files != archived_function_rows(bundle / COMPILER)
    replace(body / COMPILER / "functions.dump", (previous / "functions.dump").read_bytes())
    cases["changed-named-source"] = (body, 1)

    same = clone("changed-text-same-claimed-identity")
    dump = same / COMPILER / "functions.dump"
    blocks = frames(dump.read_bytes())
    decode = independent_decoder()
    for index, block in enumerate(blocks):
        raw = decode(MAGIC + block)
        needle = b"{ if capacity < length { return 0_i32 ; } return 1_i32 ; }"
        if needle in raw:
            assert raw.count(needle) == 1
            changed = raw.replace(needle, needle.replace(b"capacity", b"Capacity"))
            assert len(changed) == len(raw)
            blocks[index] = frame(literal(changed), len(changed), digest=block[8:40])
            break
    else:
        raise AssertionError("exact capacity named body missing")
    replace(dump, MAGIC + b"".join(blocks))
    cases["changed-text-same-claimed-identity"] = (same, 1)

    scope = clone("changed-binding-scope")
    bindings = scope / COMPILER / "bindings.dump"
    payload = bindings.read_bytes()
    assert b"linux" in payload
    registered = payload.replace(b"linux", b"macos", 1)
    replace(bindings, registered)
    cases["changed-binding-scope"] = (scope, 1)

    link = clone("symlinked-archive-member")
    path = link / COMPILER / "functions.dump"
    path.unlink()
    path.symlink_to(bundle / COMPILER / "functions.dump")
    cases["symlinked-archive-member"] = (link, 1)
    return cases


def check_members(graph, archived, receipt):
    expected = {}
    for binding in graph["bindings"].values():
        interface = graph["interfaces"][binding["interfaceHash"]]
        name = interface["name"]
        assert name not in expected
        expected[name] = (graph["functions"][binding["implHash"]], [binding["arch"], binding["os"]])
    assert receipt.keys() == expected.keys()
    for name, (row, scope) in expected.items():
        subject = receipt[name]
        assert subject["binding_scope"] == scope
        sig, body, contract, arch, os_name, named = archived[row["implHash"]]
        assert subject["implementation"] == row["implHash"]
        assert subject["signature"] == sig and subject["body"] == body and subject["contract"] == contract
        assert subject["scope"] == [arch, os_name]
        assert subject["signature_text"] == graph["function_signatures"][sig]["functionSignatureContent"]
        assert subject["named_sha256"] == sha256(named.encode()).hexdigest()
    for caller, callees in {
        "layout": ["stride"], "run_frame": ["validator", "render_reserved"],
        "project_helper": ["validator", "render_reserved"],
    }.items():
        subject = receipt[f"{COMPILER}.{caller}"]
        selected = {(call["callee_impl_hash"], call["required_contract_hash"]) for call in subject["calls"]}
        for callee in callees:
            expected = receipt[f"{COMPILER}.{callee}"]
            assert (expected["implementation"], expected["contract"]) in selected, caller


def run_controls(executable, cases, pin, members, directory, observer, denied_bytes, owner=False):
    results = {}
    for name, (bundle, expected) in cases.items():
        args = ["--check-package", bundle, pin]
        results[name], outcome = probe(executable, args, directory, name)
        assert (outcome.returncode, outcome.stdout, outcome.stderr) == (expected, b"", b""), name
    bundle = cases["exact"][0]
    results["wrong-requested-version"], outcome = probe(
        executable, ["--check-package", bundle, "0" * 64], directory, "wrong-requested-version",
    )
    assert (outcome.returncode, outcome.stdout, outcome.stderr) == (1, b"", b"")
    results["own-package-compile"], outcome = probe(executable, [bundle], directory, "own-package-compile")
    assert (outcome.returncode, outcome.stdout, outcome.stderr) == (1, b"", b"")

    scalar = r"[IU](?:8|16|32|64|Size)"
    ty = rf"(?:{scalar}|Bool|ByteSlice|ByteVec|Allocation<U8>)"
    borrow = r"(?:\[U8\]|Allocation<U8>)" if owner else r"\[U8\]"
    parameter = rf'[a-zA-Z_][a-zA-Z_0-9]*: (?:{ty}|"&mut {borrow}")'
    structural_result = re.escape('{"result":["Allocation<U8>","U8"]}')
    prototype = re.compile(rf"\((?:{parameter}(?:, {parameter})*)?\) -> (?:{ty}|{structural_result})")
    typed = {}
    for name, subject in members.items():
        subject_args = [bundle, pin, name, subject["implementation"], requested_scope(subject["scope"])]
        _, accepted = probe(executable, ["--check-package-member", *subject_args], directory, f"member-{name}")
        assert (accepted.returncode, accepted.stdout, accepted.stderr) == (0, b"", b""), name
        expected = 0 if prototype.fullmatch(subject["signature_text"]) else 1
        _, decoded = probe(executable, ["--check-package-callable", *subject_args], directory, f"callable-{name}")
        assert (decoded.returncode, decoded.stdout, decoded.stderr) == (expected, b"", b""), name
        typed[name] = expected == 0
    results["typed-roster"] = typed
    cases = {
        "capacity": (0, "(length: I32, capacity: I32) -> I32", ["", ""]),
        "convert_reserved_output": (0, "(owner: Allocation<U8>) -> ByteVec", ["x86_64", "linux"]),
        "main": (1, "(args: LaunchArgs) -> ExitStatus", ["x86_64", "linux"]),
        "reserve_output": (0, None, ["x86_64", "linux"]),
    }
    for leaf, (status, signature, scope) in cases.items():
        name = f"{COMPILER}.{leaf}"
        subject = members[name]
        assert signature is None or subject["signature_text"] == signature
        assert subject["scope"] == scope
        args = ["--check-package-callable", bundle, pin, name, subject["implementation"], requested_scope(scope)]
        results[f"typed-{leaf}"], outcome = probe(executable, args, directory, f"typed-{leaf}")
        assert (outcome.returncode, outcome.stdout, outcome.stderr) == (status, b"", b""), name
    wrong_name = f"{COMPILER}.capacity"
    wrong_pin = members[f"{COMPILER}.convert_reserved_output"]["implementation"]
    results["wrong-selected-member"], outcome = probe(
        executable, ["--check-package-member", bundle, pin, wrong_name, wrong_pin, "portable"],
        directory, "wrong-selected-member",
    )
    assert (outcome.returncode, outcome.stdout, outcome.stderr) == (1, b"", b"")
    results["wrong-requested-scope"], outcome = probe(
        executable, ["--check-package-member", bundle, pin, wrong_name,
                     members[wrong_name]["implementation"], "linux-x86_64"], directory, "wrong-requested-scope",
    )
    assert (outcome.returncode, outcome.stdout, outcome.stderr) == (1, b"", b"")
    env = {**os.environ, "LD_PRELOAD": str(observer), "LLMLANG_TEST_DENY_BYTES": str(denied_bytes)}
    denied = subprocess.run([
        executable, "--check-package-callable", bundle, pin, wrong_name, members[wrong_name]["implementation"], "portable",
    ], env=env, capture_output=True, timeout=20)
    assert (denied.returncode, denied.stdout, denied.stderr) == (2, b"", b"launcher reservation denied\n"), denied
    results["member-allocation-denial"] = {"status": denied.returncode, "bytes": denied_bytes}
    results["package-allocation-denial"] = package_allocation_denial(executable, bundle, observer, denied_bytes)
    return results


def package_allocation_denial(executable, bundle, observer, denied_bytes):
    env = {**os.environ, "LD_PRELOAD": str(observer), "LLMLANG_TEST_DENY_BYTES": str(denied_bytes)}
    denied = subprocess.run([executable, bundle], env=env, capture_output=True, timeout=20)
    assert (denied.returncode, denied.stdout, denied.stderr) == (2, b"", b"launcher reservation denied\n"), denied
    return {"status": denied.returncode, "bytes": denied_bytes, "output_bytes": len(denied.stdout)}


def replay(server, stage0, catalog, receipt, previous, observer, output):
    base = json.loads((catalog / "replay.json").read_bytes())
    saved = json.loads(receipt.read_bytes())
    older = json.loads(previous.read_bytes())
    root = saved["publication"]
    archive = Path(saved["archive"])
    bundle = output / "checked-bundle"
    bundle.mkdir()
    index = bundle_inputs(bundle, catalog, base, archive, root)
    index["profile"] = PROFILE
    (bundle / INDEX).write_bytes(stored_value(index))
    cases = create_controls(output, bundle, index, Path(older["archive"]))
    independent_pins = {
        path.relative_to(bundle).as_posix(): {"bytes": len(raw), "sha256": sha256(raw).hexdigest()}
        for path in bundle.rglob("*") if path.is_file()
        for raw in [path.read_bytes()]
    }
    archived = archived_function_rows(archive)
    callable_evidence = saved["evidence"]["subject"].get("bootstrap_callable", {})
    owner = callable_evidence.get("version") == "bootstrap-callable/v5"
    raw_lengths = dict(zip(archived, (len(frame) for frame in frames((archive / "functions.dump").read_bytes())), strict=True))
    publication_index = {"package": root, "dependencies": [
        {"package_name": name, **base["publications"][name]} for name in DEPENDENCIES
    ]}

    def cold(store):
        work = output / store
        work.mkdir()
        with session(server, work / "state", store, env=record_compiler_inputs(work)) as client:
            assert client.call("inspect_spg", {})["packages"] == []
            restore(client, catalog, base, owner=(archive, root))
            graph = package_tables(client, COMPILER)
            providers = {name: package_tables(client, name) for name in DEPENDENCIES}
            evidence = []
            for level in (0, 3):
                built = client.call("build_package", {
                    "package_name": COMPILER, "target": "linux-x86_64", "optimize": level == 3,
                    "expected_version_hash": root["version_hash"], "expected_imports": root["imports"],
                })
                manifest = built["build_inputs"]
                check_source_identities(graph, manifest, archived)
                check_link_selection(manifest, publication_index, {COMPILER: graph, **providers})
                entry = built["bootstrap_package_entry"]
                assert entry["bundle"] == index
                assert entry["files"] == independent_pins
                assert entry["rust_sha256"] == manifest["generated_source_sha256"]
                proof = built["ordinary_compiler_launcher"][saved["main"]["implHash"]]
                assert proof["status"] == "CHECKED_LINKED_RUST"
                original = saved["evidence"]["subject"]
                for field in ("body_hash", "named_record_digest", "rust_sha256", "calls",
                              "bootstrap_source_token_profile", "owned_linux_projections"):
                    assert proof["subject"][field] == original[field], field
                check_members(graph, archived, entry["members"])
                folder = work / f"o{level}"
                folder.mkdir()
                denied_bytes = raw_lengths[entry["members"][f"{COMPILER}.capacity"]["implementation"]]
                results = run_controls(built["artifact"], cases, root["version_hash"], entry["members"],
                                       folder, observer, denied_bytes, owner)
                if entry.get("callable_emission"):
                    unit = (work / f"{entry['rust_sha256']}.rs").read_bytes()
                    results["owned-emission"] = emission_controls(
                        built["artifact"], unit, cases, root["version_hash"], entry["members"], folder, observer, level, owner,
                    )
                evidence.append({"entry": entry, "build": manifest, "results": results})
                print(f"{store} O{level}: admitted {len(independent_pins)} exact bundle files", flush=True)
            return evidence, select_bindings(graph["interfaces"], manifest["bindings"], len(archived))

    with ThreadPoolExecutor(max_workers=2) as pool:
        (file, selection), (sqlite, other_selection) = pool.map(cold, ("file", "sqlite"))
    assert file == sqlite and selection == other_selection
    binding_selection = output / "binding-selection.json"
    binding_selection.write_text(json.dumps(selection, sort_keys=True) + "\n")
    _, seeded = probe(stage0, [bundle, "--binding-selection", binding_selection], output, "standalone-stage0")
    assert (seeded.returncode, seeded.stderr) == (0, b""), seeded.stderr
    digest = file[0]["entry"]["rust_sha256"]
    for store in ("file", "sqlite"):
        assert (output / store / f"{digest}.rs").read_bytes() == seeded.stdout
    for level in (0, 3):
        folder = output / f"stage1-o{level}"
        folder.mkdir()
        binary = link_kernel(folder, seeded.stdout, level=level, short_diagnostics=True)
        result = run_controls(binary, cases, root["version_hash"], file[0]["entry"]["members"], folder,
                              observer, file[0]["results"]["member-allocation-denial"]["bytes"], owner)
        if file[0]["entry"].get("callable_emission"):
            result["owned-emission"] = emission_controls(
                binary, seeded.stdout, cases, root["version_hash"], file[0]["entry"]["members"], folder, observer, level, owner,
            )
            if level == 0:
                syntax_controls(seeded.stdout, folder, owner)
        assert result == file[0]["results"]
        print(f"Stage 1 O{level}: admitted exact bundle and refused mutations", flush=True)
    measured = file[0]["results"].get("owned-emission", {})
    coverage = {}
    for name, subject in file[0]["entry"]["members"].items():
        leaf = name.removeprefix(f"{COMPILER}.")
        if leaf not in measured:
            continue
        named = archived[subject["implementation"]][-1].encode()
        result = measured[leaf]
        coverage[name] = {
            "implementation": subject["implementation"], "scope": subject["scope"],
            "named_bytes": len(named), "calls": len(subject["calls"]),
            "status": result["status"], "rust_bytes": result["stdout_size"],
            "rust_sha256": result["stdout_sha256"] if result["status"] == 0 else None,
        }
    (output / "package-entry.json").write_text(json.dumps({
        "file": file, "sqlite": sqlite, "callable_coverage": coverage, "stage2_linked": False,
    }, sort_keys=True, indent=2) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for argument in ("server", "stage0", "catalog", "receipt", "previous", "observer", "output"):
        parser.add_argument(argument, type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("the replay requires Python assertions")
    args.output.mkdir()
    replay(*(getattr(args, key).resolve(strict=True) for key in
             ("server", "stage0", "catalog", "receipt", "previous", "observer", "output")))
