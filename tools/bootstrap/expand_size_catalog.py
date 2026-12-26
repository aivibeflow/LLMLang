"""Rebuild additional Linux selections over an exact U149 publication receipt."""
import argparse
from hashlib import sha256
import json
from pathlib import Path
import re
import regenerate_size_roster as size
import regenerate_linux_catalog as linux

recipe = linux.recipe
compiler = linux.roster.COMPILER
providers = ("builtin", "syscalls", "stdlib")
index = size.DRAFT / "reports/implementation-080-size-roster-b1ae6e0d.json"


BASE_FILES = {
    "builtin": "b7dd62ab253841b8a3df161d8dee55b2122b532bd5d6f203e39ae9ce87773c0e",
    "syscalls": "382298f0097f01a40280f68806a6462087ced0a5c12d8500ad9e9a27765e2f98",
    "stdlib": "45e4aedd896b027cf8df770c869e51072d3d1c6c3b08dbd74ebf0ea59f5bf03c",
    compiler: "9edbae80c2751b45b694248947ca5954a575347c0566f6055c847af148a975bb",
}


def fingerprint(value):
    return sha256(json.dumps(value, sort_keys=True, separators=(",", ":")).encode()).hexdigest()


def semantics(path):
    return fingerprint({k: v for k, v in size.io.archive_files(path).items() if k not in size.io.HISTORY_FILES})


def checked_baseline(previous):
    recorded = size.read(index)
    # Server executables may differ. Require identical prior receipts after
    # isolating only that build-specific digest and verify package files too.
    actual = size.read(previous / "summary.json")
    ledger = size.read(previous / "linux.json")
    assert ledger["server_sha256"] == actual["server_sha256"]
    assert actual["receipt_sha256"].keys() == recorded["receipt_sha256"].keys()
    for name, digest in actual["receipt_sha256"].items():
        assert size.digest(previous / name) == digest
    ledger["server_sha256"] = actual["server_sha256"] = recorded["server_sha256"]
    canonical = json.dumps(ledger, sort_keys=True, separators=(",", ":")) + "\n"
    actual["receipt_sha256"]["linux.json"] = sha256(canonical.encode()).hexdigest()
    assert actual == recorded
    return ledger["packages"]


def prepare(previous, base):
    recorded = size.read(index)
    linux_rows = checked_baseline(previous)
    graph = {}
    for name in (*providers, compiler):
        assert semantics(previous / "linux" / name) == BASE_FILES[name]
        current = linux_rows[name]["current"]
        selection = recorded["active"][name]
        assert len(current["rows"]) == selection["implementations"]
        assert all(current[k] == selection[k] for k in ("imports", "version_hash"))
        graph[name] = dict(package_name=name, version_hash=selection["version_hash"],
                           imports=selection["imports"], package_path=previous / "linux" / name)
    recipe.export_catalog(base, graph.values())
    for name, pub in graph.items():
        assert size.io.archive_files(base / "catalog/packages" / name / "@unified") == size.io.archive_files(pub["package_path"])


def leaves(binary, base, store):
    catalog = base / "catalog"
    evidence = size.read(catalog / "replay.json")
    with recipe.session(binary, base / "author", store) as client:
        recipe.leaves.restore(client, catalog, evidence)
        publication, *_ = recipe.leaves.author(
            client, recipe.first.package_tables(client, compiler),
            stdlib=recipe.OPEN_STDLIB, component=recipe.OPEN_COMPONENT)
        archive = recipe.clean_git_package(base / "leaves/archive", publication)
        recipe.save(base / "leaves/receipt.json", {"publication": publication, "archive": str(archive)})


def floats(binary, work, store):
    import unified_libm_families_e2e as families
    work.mkdir()
    with recipe.session(binary, work / "author", store) as client:
        packet = work / "libm.json"
        records = families.author(client, additional=families.families(), packet=packet, extended=True, lanes=True)
        assert len(records) == 131
        doc = size.read(packet)
        assert doc["status"] == "PARTIALLY_VERIFIED"
        assert len(doc["boundaries"]) == 21 and all(r["status"] == "ASSUMED" for r in doc["boundaries"])
        assert doc["floating_checks"] == 365
    retain_floats(work)


def retain_floats(work):
    path = work / "author/packages/builtin/@unified"
    clone = recipe.clean_git_package(work / "git", {"package_name": "builtin", "package_path": path})
    assert size.io.archive_files(clone) == size.io.archive_files(path)


def dispatch(binary, base, work, store, pins=None):
    import unified_framing_dispatch_e2e as frames
    work.mkdir()
    report = frames.inventory()
    with frames.graph_session(binary, work / "author", store) as client:
        # The U149 comparison is the 53-export helper library. The
        # independently tested command and launcher are executable roots.
        packages, _, receipt = frames.author(client, base / "catalog", report, pins or {}, executable=False)
        assert len(report["active_pins"]) == 53
        assert not pins or pins == report["active_pins"]
        archive = recipe.clean_git_package(work / "git", packages[-1])
        assert size.io.archive_files(archive) == size.io.archive_files(Path(packages[-1]["package_path"]))
        size.save(work / "frame.json", {"report": report, "inputs": receipt})


def arithmetic(binary, base, work, store):
    import check_linux_arithmetic as helpers
    import unified_record_program_e2e as records
    work.mkdir()
    with recipe.session(binary, work / "author", store) as client:
        records.linux_providers(client, base / "catalog")
        graph = {n: helpers.author(client, n) for n in helpers.GROUPS}
        recipe.export_catalog(work, graph.values())


def launcher(binary, base, work, guarded, store):
    assert size.digest(guarded) == "a4fb8ffb86d11b532f457e25850026d78798cfe521c9b92bf8e7c05b55239d59"
    work.mkdir()
    recipe.regenerate_compiler(binary, base, guarded, work, store)


def selected(base, work, group):
    def pub(name, path, item):
        return {"package_name": name, "package_path": path,
                "version_hash": item["version_hash"], "imports": item["imports"]}

    graph = {}
    if group == "generics":
        item = size.read(work / "catalog/replay.json")["publications"]["stdlib"]
        path = work / "catalog/packages/stdlib/@unified"
        assert size.io.archive_files(path) == item["archive_files"]
        assert item["version_hash"] == GENERIC_VERSION and item["imports"] == {}
        return {"stdlib": pub("stdlib", path, item)}, ["stdlib"], size.read(work / "refusals.json")
    if group != "floats":
        known = size.read(index)["active"]
        for n in providers:
            path = base / "catalog/packages" / n / "@unified"
            assert semantics(path) == BASE_FILES[n]
            graph[n] = pub(n, path, known[n])
    if group == "launcher":
        receipt = size.read(work / "receipt.json")
        item = receipt["publication"]
        assert item["version_hash"] == recipe.OPEN_VERSION
        graph[compiler] = pub(compiler, work / "compiler/checkout" / compiler, item)
        return graph, [compiler], receipt
    if group == "dispatch":
        frame = linux.roster.FRAMING
        receipt = size.read(work / "frame.json")
        graph[frame] = pub(frame, work / "git/checkout" / frame, {
            "version_hash": receipt["report"]["version"], "imports": {"stdlib:native_package": recipe.OPEN_STDLIB}})
        return graph, [frame], receipt
    if group == "arithmetic":
        import check_linux_arithmetic as helpers
        saved = size.read(work / "catalog/replay.json")["publications"]
        assert saved.keys() == helpers.GROUPS.keys()
        for name, item in saved.items():
            path = work / "catalog/packages" / name / "@unified"
            assert size.io.archive_files(path) == item["archive_files"]
            assert helpers.GROUPS[name][2] == item["version_hash"]
            graph[name] = pub(name, path, item)
        return graph, list(helpers.GROUPS), {}
    assert group == "floats"
    receipt = size.read(work / "libm.json")
    prior = size.read(size.DRAFT / "reports/implementation-073-075-libm-lane-3e3f6860.json")
    for key in ("version", "implementations", "no_behavioral_obligations", "floating_checks", "lane_checks", "lane_contracts"):
        assert receipt[key] == prior[key], key
    graph["builtin"] = pub("builtin", work / "git/checkout/builtin", {"version_hash": receipt["version"], "imports": {}})
    return graph, ["builtin"], receipt


def refuse(client, item, **changes):
    request = dict(package_name=item["package_name"], target="linux-x86_64", optimize=False,
                   expected_version_hash=item["version_hash"], expected_imports=item["imports"])
    failure = client.call("build_package", request | changes, succeeds=False)
    assert failure["code"] == "MissingDependency", failure


def check_rows(client, item, built):
    name = item["package_name"]
    tables = recipe.first.package_tables(client, name)
    stored = linux.roster.archived_function_rows(item["package_path"])
    linux.roster.check_source_identities(tables, built["build_inputs"], stored)
    for pin, (signature, _, _, _, _, text) in stored.items():
        prototype = tables["function_signatures"][signature]["functionSignatureContent"]
        assert not re.search(r"\b(?:Usize|ISize|Isize|usize|isize)\b", prototype), pin
        # The compiler also carries archived source spellings as byte data.
        code = re.sub(r'"(?:[^"\\]|\\.)*"', '', text)
        assert not re.search(r"\b(?:Usize|ISize|Isize)\b", code), pin
    bindings = {e["impl_hash"] for e in built["build_inputs"]["bindings"] if e["package_name"] == name}
    assert bindings <= stored.keys()
    return {"version_hash": item["version_hash"], "imports": item["imports"],
            "semantic_files_sha256": semantics(item["package_path"]), "implementations": sorted(stored),
            "selected": sorted(bindings), "build_inputs": built["build_inputs"],
            "exports": built["exports"], "verification_status": built["verification_status"]}


def build_floats(client, item, expected):
    """Repeat only an identical request with strictly progressing deadline-only failures."""
    args = dict(package_name=item["package_name"], target="linux-x86_64", optimize=False, expected_imports=item["imports"],
                expected_version_hash=item["version_hash"])
    if expected is not None:
        args["expected_build_inputs"] = expected
    previous = -1
    subjects = None
    while True:
        reply = client.client.call_tool("build_package", args)
        if not reply.get("isError", False):
            return reply["structuredContent"]
        failure = reply["_meta"]["llmlang/toolError"]
        assert failure["code"] == "VerificationFailed", failure["message"]
        # The outer error describes the first missing proof. Require the
        # detailed report to show only unresolved deadline-limited checks.
        print(failure["message"], flush=True)
        verification = failure["verification"]
        report = verification["report"]["report"]
        checks = report["floating_checks"]
        current = sorted(tuple(str(check.get(key)) for key in (
            "implementation_hash", "kind", "contract_hash", "provided_contract_hash", "interface_hash"))
                         for check in checks)
        assert subjects is None or subjects == current
        subjects = current
        assert not verification["failures"] and report["status"] == "UNKNOWN"
        pending = [c for c in checks if c["status"] != "VERIFIED"]
        assert pending and all(c["status"] == "UNKNOWN" and (
            "time limit" in c.get("diagnostic", "") or "deadline" in c.get("diagnostic", "")) for c in pending)
        verified = len(checks) - len(pending)
        assert verified > previous, (verified, previous)
        print("Cold libm build deadline", verified, "of", len(checks), flush=True)
        previous = verified


def recover(binary, base, work, group, store, stage0, expected=None):
    import check_linux_arithmetic as helpers
    import unified_framing_dispatch_e2e as frames
    import unified_libm_families_e2e as families
    graph, targets, proof = selected(base, work, group)
    local = work / ("cold-" + store)
    local.mkdir()
    result = {}
    prior = size.read(index)["active"]
    with frames.graph_session(binary, local / "state", store) as client:
        linux.roster.restore(client, graph)
        for name in targets:
            item = graph[name]
            stale = prior[name]["version_hash"] if name in prior else helpers.GROUPS["stdlib"][2]
            assert stale != item["version_hash"]
            refuse(client, item, expected_version_hash=stale)
            if group in ("launcher", "dispatch"):
                refuse(client, item, expected_imports={"stdlib:native_package": helpers.EXTENDED})
            inputs = expected[name]["build_inputs"] if expected else None
            if group == "dispatch":
                assert inputs is None or inputs == proof["inputs"]
                inputs = proof["inputs"]
            built = (build_floats(client, item, inputs) if group == "floats"
                     else size.io.build(client, item, False, inputs))
            assert built["verification_status"] == "unchecked"
            row = check_rows(client, item, built)
            assert inputs is None or inputs == row["build_inputs"]
            for edge in row["build_inputs"]["resolved_dependencies"]:
                provider = graph[edge["library"]]
                assert graph[edge["importer"]]["imports"][edge["library"] + ":native_package"] == edge["version_hash"]
                assert (edge["version_hash"], edge["imports"]) == (provider["version_hash"], provider["imports"])
            wrong = dict(row["build_inputs"], bindings=[dict(b) for b in row["build_inputs"]["bindings"]])
            binding = next(b for b in wrong["bindings"] if b["package_name"] == name)
            binding["impl_hash"] = stale
            refuse(client, item, expected_build_inputs=wrong)
            if group == "launcher":
                assert len(row["implementations"]) == len(row["selected"]) == 35
                main = built["ordinary_compiler_launcher"][proof["main"]["implHash"]]
                assert main == proof["evidence"]
                linked = {}
                for kind, field in (("frame", "ordinary_run_frame"), ("helper", "ordinary_project_helper")):
                    (pin, child), = built[field].items()
                    assert pin in row["selected"] and child["status"] == "CHECKED_LINKED_RUST"
                    assert main["subject"][kind + "_receipt"] == child["digest"]
                    linked[kind] = child
                row["linked_receipts"] = linked
                linux.observe_compiler(client, graph, proof, built, local)
            elif group == "dispatch":
                assert set(row["implementations"]) == set(proof["report"]["active_pins"].values())
                # The in-process verifier uses tuples. JSON preserves order but
                # decodes the same triples as lists. Compare all three sets.
                evidence = dict(proof["report"])
                for field in ("package_sites", "vector_proofs"):
                    evidence[field] = list(map(tuple, evidence[field]))
                frames.check_edges(recipe.first.package_tables(client, name), evidence)
                assert evidence["active_edges"] == list(map(tuple, proof["report"]["active_edges"]))
                frames.check_bindings(client, row["build_inputs"])
                frames.witness(local, built, frames.archive(stage0, local))
            elif group == "generics":
                import subprocess
                assert set(row["implementations"]) == set(GENERIC_PINS.values())
                symbol = built["exports"]["stdlib.ok"]
                check = size.io.compile_witness(local, built, "O0", "option", f"""
use restored::{symbol} as ok;
fn main() {{
    assert_eq!(ok(Ok::<_, String>(1)), Some(1));
    assert_eq!(ok(Err::<u8, _>(String::from("error"))), None);
    assert_eq!(ok(Ok::<_, u8>(String::from("owned"))), Some(String::from("owned")));
}}
""")
                subprocess.run([check], check=True, timeout=10)
            elif group == "arithmetic":
                helpers.witness(local, name, built, "O0")
            else:
                assert set(row["implementations"]) == set(proof["implementations"].values())
                assert len(built["exports"]) == 151
                families.native(built, local)
                families.small_oracle(built, local)
                families.simd_oracle(built, local)
            result[name] = row
            print(store, name, len(row["implementations"]), len(row["selected"]), flush=True)
    assert expected is None or expected == result
    size.save(local / "replay.json", result)
    return result


GENERIC_VERSION = "745a08e817c75d226429067f57302be3652ae533e863a24d24254a36787d7f2c"
GENERIC_PINS = {
    "checked_add": "5e8596840885d783aabd722139fbbac0769392def749da160ba89a3e110ddb49",
    "checked_mul": "39330e8a8a93210c7da6d20e7f3aecb619b44f92d197d0a2a0ad3eeef5d1ef3b",
    "checked_sub": "b5e37518b6721d88d14f71a0b5123437ecd00a7e9fa54be38d3adfdd395eab43",
    "filter": "d06f1afad62b988c217bd955dfff8f5a9c9c5ea0e6a8ce1f59ac21ba60c05abc",
    "is_empty": "2c44de07399afa3c9970e7befdcbed51069b8403ae1d7062407a2e49eeb11d90",
    "iter": "5ecd24bdd0b10bca494c39e2a66fbd719fd63e87b55913e16c600b395e4d934f",
    "iter_mut": "a09c356c24cb7f23035d7b307b4c654c096fe21b052e35650d2231280eb66333",
    "next": "1eda5da52fce5accec677611290fdbdfe6ddb45040b5ed2d3ba64d56065949ac",
    "ok": "6e9922db409a09f8bfaccd7f7f1932b0553e9e388f60bf96f31aa54695984353",
    "position": "34f8dc74f48460e75a09a18d07ecc15231b1cfdff4f487ae95959d1fbb34d715",
    "split": "2d9ba7bbb0dadb2442456445f754abce47fde3272fbba3a44e297916297ca2dc",
    "zip": "cd15f9cc9ed2f8b17890de9654d0fbc00ba4c86c3efe296ebc17abf8d659f992",
}
# These checks use the original contracts. A strengthened sequence provider
# is a different publication even when it has the same interface name.
GENERIC_REFUSALS = {
    "and_then": ("ValidationFailed", "missing exact sequence provider postcondition"),
    # ByteVec join now requires the reviewed Linux trap and append provider.
    "join": ("ValidationFailed", "byte join requires its exact rule and Linux x86-64 scope"),
}


def generics(binary, work, store):
    from unified_cycle_e2e import verify
    io = size.io
    package = size.DRAFT / "packages/stdlib"
    sources = linux.roster.source_roster()["stdlib"]["historical_rows"]
    signatures = {r["functionSignatureHash"]: r["functionSignatureContent"]
                  for r in size.read(package / "function_signatures.json")}
    work.mkdir()
    refusals = {}
    with recipe.session(binary, work / "author", store) as client:
        workspace = io.create(client, "stdlib")
        for row in size.read(package / "functions.json"):
            if row["arch"] or row["os"]:
                continue
            original = row["implHash"]
            names = {b["name"] for b in sources[original]["interfaces"]}
            if not names & {"stdlib." + n for n in (*GENERIC_PINS, *GENERIC_REFUSALS)}:
                continue
            name, = names
            role = name.removeprefix("stdlib.")
            rules = []
            for r in size.read(package / "contract_rules.json"):
                if r["contractHash"] == row["providedContractHash"]:
                    rule = {"kind": r["kind"]}
                    if "predicate" in r:
                        rule["predicate"] = r["predicate"]["expression"]
                    if "errorLabel" in r:
                        rule["error_label"] = r["errorLabel"]
                    rules.append(rule)
            signature = signatures[row["functionSignatureHash"]].replace("Usize", "USize")
            source = row["canonicalBody"].replace("Usize", "USize")
            fn, api, bind = io.public_function("stdlib", role, signature, source)
            fn["provided_contract"] = api["public_contract"] = io.local("rule")
            changes = [{"op": "put_contract", "id": "rule", "rules": rules}, fn, api, bind]
            if role in GENERIC_PINS:
                workspace = io.apply(client, workspace, role, changes)
                assert workspace["identities"]["rule"] == row["providedContractHash"]
                assert workspace["identities"][role] == GENERIC_PINS[role], role
            else:
                result = io.apply(client, workspace, role, changes, succeeds=False)
                code, reason = GENERIC_REFUSALS[role]
                assert result["code"] == code and result["message"] == reason, result
                refusals[role] = {"original": original, "reason": reason}
        assert refusals.keys() == GENERIC_REFUSALS.keys()
        # Keep the frozen twelve-row profile. Test the newly admitted iterator
        # in its own workspace so the historical publication remains reproducible.
        from check_linux_iterators import provider
        sig, body, predicate = provider("position_iter")
        assert verify(client, workspace)["report"]["report"]["status"] == "VERIFIED"
        pub = io.publish(client, workspace)
        assert pub["version_hash"] == GENERIC_VERSION and pub["imports"] == {}
        recipe.export_catalog(work, [pub])
        size.save(work / "refusals.json", refusals)
        probe = client.call("open_workspace", {"package_name": "stdlib"})
        rule = dict(io.PLAIN, rules=[dict(kind="ensures", predicate=predicate)])
        ops = io.public_function("stdlib", "position_iter", sig, body)
        wrong = dict(ops[0], canonical_body=body.replace("Some(index)", "None"))
        rejected = io.apply(client, probe, "wrong-index", [rule, wrong, *ops[1:]], succeeds=False)
        assert rejected["message"] == "changed borrowed iterator source or progress rule"
        trial = io.apply(client, probe, "index", [rule, *ops])
        assert trial["identities"]["position_iter"] == "98ffd638e86aa16a997b72dc63bf399ef37583eea80b355a2ca8236f040070f4"
        assert verify(client, trial)["report"]["report"]["status"] == "VERIFIED"


def controls(binary, base, work):
    import unified_libm_families_e2e as families
    import unified_size_roster_e2e as darwin
    io = size.io
    work.mkdir()
    with recipe.session(binary, work / "libm") as client:
        families.refusals(client)
    darwin.check(binary, work)
    # The ordinary provider needs a qualified call and an exact loop proof.
    name = "0009-syscall-hello-world"
    root = size.DRAFT / "examples" / name
    row, = size.read(root / "functions.json")
    proto, = size.read(root / "function_signatures.json")
    assert row["functionSignatureHash"] == proto["functionSignatureHash"]
    sig = size.read(io.REVIEW)["transfers"]["write"]["unified_candidate"]["signature"]
    imports = []
    with recipe.session(binary, work / "hello") as client:
        for n in providers[:2]:
            path = base / "catalog/packages" / n / "@unified"
            assert semantics(path) == BASE_FILES[n]
            item = client.call("import_package", {"path": str(path)})
            assert item["version_hash"] == size.read(index)["active"][n]["version_hash"]
            imports.append({"op": "put_import", "library": n, "type": "native_package",
                            "version": item["version_hash"]})
        first = io.apply(client, io.create(client, name), "providers", [
            io.PLAIN, *imports, {"op": "put_interface", "id": "write", "name": "syscalls.write",
                                 "signature": sig, "public_contract": io.local("plain")}])
        assert first["identities"]["plain"] == row["providedContractHash"]
        assert first["identities"]["write"] == "37a1a3eebb3bb09d9075bae07484c3137ca7465344564a952ba8d664cb8911b5"
        body = row["canonicalBody"].replace("as Usize", "as USize")
        assert body.count("unsafe { write(") == body.count("as USize") == 1
        result = io.apply(client, first, "original", [
            {"op": "put_function", "id": "main", "signature": proto["functionSignatureContent"],
             "canonical_body": body, "provided_contract": row["providedContractHash"], **io.TARGET}
        ], succeeds=False)
        assert result["code"] == "ValidationFailed" and result["message"] == (
            "invalid literal write loop binding, suffix, retry or progress"), result
    import check_linux_raw_write as raw
    with recipe.session(binary, work / "qualified") as client:
        raw.providers(client, base / "catalog")
        # Checks the exact implementation, conditional provider proof and
        # refusal of mutated length, progress, retry, spelling and target.
        raw.author(client)


GROUPS = ("generics", "arithmetic", "dispatch", "launcher", "floats")
STORES = ("file", "sqlite")


def identity(parts):
    return "sha256:" + sha256(json.dumps(parts, separators=(",", ":"), sort_keys=True,
                                        ensure_ascii=False).encode()).hexdigest()


def runtime_digest():
    """Digest exactly the ordered runtime sources used in primitive resolution."""
    names = ("native", "native_runtime", "native_runtime_std", "native_small_float", "native_f80",
             "native_simd", "builtin", "native_atomic_runtime", "native_host_thread", "native_pthread",
             "native_local_tasks", "c_abi", "native_errno", "native_errno_provider", "native_errno_start",
             "native_start")
    root = size.DRAFT / "src/server"
    return identity(["llmlang-primitive-runtime/v3", *((root / (name + ".rs")).read_text() for name in names)])


def runtime_premises(packet, inputs, stored):
    """Recompute the ordered runtime preimage and all target-bound hardware assumptions."""
    runtime = runtime_digest()
    schemas = {"register_asm": "llmlang-register-asm-boundary/v1", "cpu_supports": "llmlang-cpu-supports-boundary/v1"}
    original = size.read(size.DRAFT / "reports/implementation-073-075-libm-lane-3e3f6860.json")
    facts = {(b["implementation_hash"], b["primitive"]): b["primitive_contract"] for b in original["boundaries"]}
    assert len(facts) == len(packet["boundaries"]) == 21
    assert inputs["language_version"] == packet["language_version"]
    for row in packet["boundaries"]:
        pin, primitive = row["implementation_hash"], row["primitive"]
        assert row["target"] == {"arch": "x86_64", "os": "linux"} and row["status"] == "ASSUMED"
        assert row["contract_hash"] == stored[pin][2] and row["primitive_runtime_digest"] == runtime
        assert facts.pop((pin, primitive)) == row["primitive_contract"]
        assert row["primitive_contract_hash"] == identity([
            schemas[primitive], row["target"], pin, runtime, inputs["language_version"],
            inputs["language_component_registry_digest"], row["primitive_contract"]])
    assert not facts
    return runtime


def summary(previous, root):
    prior = checked_baseline(previous)
    baseline = {name: set(pkg["current"]["rows"]) for name, pkg in prior.items() if pkg["current"]}
    assert len(baseline) == 9 and sum(map(len, baseline.values())) == 78
    linked = baseline.copy()
    variants = {}
    result = {"schema": "llmlang-size-expansion/v2", "baseline": size.digest(index),
              "target": "linux-x86_64", "optimization": "O0", "artifacts": "unchecked",
              "historical_counts": {n: len(p["historical_rows"]) for n, p in prior.items()},
              "profiles": {}}
    for group in GROUPS:
        evidence = []
        for origin, store in zip(STORES, reversed(STORES)):
            work = root / (group + origin)
            graph, names, receipt = selected(root / origin, work, group)
            replay = size.read(work / ("cold-" + store) / "replay.json")
            assert set(names) == replay.keys()
            for name, row in replay.items():
                assert row["semantic_files_sha256"] == semantics(graph[name]["package_path"])
                assert row["imports"] == graph[name]["imports"] and row["version_hash"] == graph[name]["version_hash"]
                assert row["verification_status"] == "unchecked"
                archived = linux.roster.archived_function_rows(graph[name]["package_path"])
                assert sorted(archived) == row["implementations"]
                inputs = row["build_inputs"]
                assert inputs["package_name"] == name and inputs["version_hash"] == row["version_hash"]
                assert inputs["imports"] == row["imports"] and inputs["optimize"] is False
                assert inputs["target"] == "linux-x86_64"
                assert row["selected"] == sorted({r["impl_hash"] for r in inputs["bindings"]
                                                   if r["package_name"] == name})
            evidence.append(replay)
        assert evidence[0] == evidence[1]
        result["profiles"][group] = {}
        for name, row in replay.items():
            pins = set(row["implementations"])
            assert len(pins) == len(row["implementations"])
            if group == "floats":
                # Raw instructions belong to builtin. This isolated version
                # cannot replace the four providers pinned by the Linux graph.
                assert name == "builtin" and len(pins) == 131
                assert row["version_hash"] != size.read(index)["active"]["builtin"]["version_hash"]
                variants[group] = pins
            elif name == "stdlib":
                variants[group] = pins
            else:
                linked[name] = pins
            result["profiles"][group][name] = {
                "version": row["version_hash"], "imports": row["imports"], "implementations": len(pins),
                "selected": len(row["selected"]), "exports": len(row["exports"]),
                "archive": row["semantic_files_sha256"], "replay_sha256": fingerprint(row)}
        if group == "launcher":
            stages = {"validator": recipe.OPEN_VALIDATOR, "renderer": recipe.OPEN_RENDERER,
                      "frame": recipe.OPEN_FRAME, "projectors": recipe.OPEN_PROJECTORS, "helper": recipe.OPEN_HELPER}
            subjects = []
            for store in STORES:
                base = root / store
                main = size.read(root / (group + store) / "receipt.json")
                subject = {"main": main["evidence"]}
                assert subject["main"]["status"] == "CHECKED_LINKED_RUST"
                assert semantics(base / "leaves/archive/checkout" / compiler) == (
                    "95e3d61f4b4a0c3074f6ebc6c611390eca4c998b99b8d2824e586993413a53d9")
                assert size.read(base / "leaves/receipt.json")["publication"]["version_hash"] == recipe.OPEN_COMPONENT
                for name, version in stages.items():
                    record = size.read(root / (group + store) / (name + "-receipt.json"))
                    assert record["publication"]["version_hash"] == version
                # Earlier stages pin archives. Only the proofs on the
                # final launcher graph describe the current native build.
                subject.update(replay[compiler]["linked_receipts"])
                for child in ("frame", "helper"):
                    assert subject["main"]["subject"][child + "_receipt"] == subject[child]["digest"]
                subjects.append(subject)
            assert subjects[0] == subjects[1]
            result["compiler_evidence_sha256"] = fingerprint(subjects[0])
            result["compiler_stages"] = {"leaves": recipe.OPEN_COMPONENT, **stages}
        elif group == "generics":
            assert receipt == size.read(root / "genericsfile/refusals.json")
            result["generic_refusals"] = receipt
        elif group == "dispatch":
            other = size.read(root / "dispatchfile/frame.json")
            for key in ("active_pins", "active_bodies", "active_providers"):
                assert receipt["report"][key] == other["report"][key], key
            result["framing_scope"] = "helpers-only"
        elif group == "floats":
            assert receipt == size.read(root / "floatsfile/libm.json")
            assert set(receipt["implementations"]) <= prior["libm"]["historical_rows"].keys()
            result["unpublished_libm"] = sorted(prior["libm"]["historical_rows"].keys() - receipt["implementations"].keys())
            result["assumed_primitives"] = sorted(row["primitive_contract_hash"] for row in receipt["boundaries"])
            assert len(result["assumed_primitives"]) == 21 and len(result["unpublished_libm"]) == 3
            result["float_evidence_sha256"] = fingerprint(receipt)
            result["primitive_runtime"] = runtime_premises(
                receipt, replay["builtin"]["build_inputs"], linux.roster.archived_function_rows(graph["builtin"]["package_path"]))
    assert baseline["stdlib"] < variants["arithmetic"] and baseline[compiler] <= linked[compiler]
    assert baseline["libm"] == linked["libm"]
    assert baseline[linux.roster.FRAMING] - linked[linux.roster.FRAMING] == {
        "e49ff811de323276d9ac539a1c7c016a83a1ed545b39e2853d744836a512fea6"}
    for n, pins in linked.items():
        pub = next((profiles[n] for profiles in result["profiles"].values() if n in profiles and n != "stdlib"), None)
        if pub:
            for dep, pin in pub["imports"].items():
                assert size.read(index)["active"][dep.removesuffix(":native_package")]["version_hash"] == pin
    union = {name: pins | linked[name] for name, pins in baseline.items()} | {
        name: pins for name, pins in linked.items() if name not in baseline}
    union["builtin"].update(variants.pop("floats"))
    union["stdlib"].update(*variants.values())
    result["linux_counts"] = {name: {"base": len(baseline.get(name, ())), "compatible": len(linked[name]),
                                     "across_profiles": len(pins)} for name, pins in union.items()}
    result["linux_compatible"] = sum(map(len, linked.values()))
    result["linux_across_profiles"] = sum(map(len, union.values()))
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("previous", type=Path, help="output of regenerate_size_roster.py")
    parser.add_argument("output", type=Path)
    commands = parser.add_subparsers(dest="phase", required=True)
    commands.add_parser("prepare")
    commands.add_parser("controls")
    publish = commands.add_parser("publish")
    publish.add_argument("group", choices=GROUPS)
    publish.add_argument("store", choices=STORES)
    publish.add_argument("--guarded", type=Path)
    publish.add_argument("--framing-pins", type=Path, help="batch framing callers and require every exact supplied pin")
    cold = commands.add_parser("recover")
    cold.add_argument("group", choices=GROUPS)
    cold.add_argument("--stage0", type=Path)
    commands.add_parser("summarize")
    args = parser.parse_args()
    if not __debug__:
        parser.error("replay requires assertions")
    binary = args.server.resolve(strict=True)
    root = args.output.resolve()
    previous = args.previous.resolve(strict=True)
    if args.phase == "prepare":
        root.mkdir()
        for store in STORES:
            prepare(previous, root / store)
    elif args.phase == "controls":
        controls(binary, root / "file", root / "controls")
    elif args.phase == "publish":
        group, store = args.group, args.store
        work, base = root / (group + store), root / store
        if group == "launcher":
            if not args.guarded:
                parser.error("launcher requires --guarded")
            assert not work.exists()
            leaves(binary, base, store)
            launcher(binary, base, work, args.guarded, store)
        elif group == "dispatch":
            pins = None
            if args.framing_pins:
                pins = size.read(args.framing_pins)["report"]["active_pins"]
                assert len(pins) == 53
            dispatch(binary, base, work, store, pins)
        elif group == "arithmetic":
            arithmetic(binary, base, work, store)
        elif group == "generics":
            generics(binary, work, store)
        else:
            floats(binary, work, store)
    elif args.phase == "recover":
        if args.group == "dispatch" and not args.stage0:
            parser.error("dispatch requires --stage0 for the historical comparison")
        expected = None
        for origin, store in zip(STORES, reversed(STORES)):
            expected = recover(binary, root / origin, root / (args.group + origin), args.group,
                               store, args.stage0, expected)
    else:
        result = summary(previous, root)
        (root / "summary.json").write_text(json.dumps(result, indent=2, sort_keys=True) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
