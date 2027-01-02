"""Check the registered seL4 security-proof route and source premises for X64."""

import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha1, sha256
from importlib.metadata import version
import json
import os
from pathlib import Path
import platform
import re
import runpy
import subprocess
import sys
from tempfile import TemporaryDirectory
from urllib.request import urlopen

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
RT = HERE.parent.relative_to(ROOT)
ARM_TARGETS = ("ARM", "AARCH64", "RISCV64")
ARCHES = (*ARM_TARGETS, "X64", "ARM_HYP")
TESTS = ("Access", "InfoFlow", "InfoFlowCBase", "InfoFlowC")
REGRESSION = ("run_tests", *(f"misc/regression/{name}" for name in
                            ("run_tests.py", "testspec.py", "cpuusage.py", "memusage.py", "regression.dtd")))
TOPLEVEL = ("proof/access-control/ADT_AC.thy", "proof/access-control/Syscall_AC.thy",
            "proof/infoflow/InfoFlow_Image_Toplevel.thy", "proof/infoflow/refine/InfoFlowC_Image_Toplevel.thy",
            "proof/infoflow/refine/base/Include_IF_C.thy", "proof/infoflow/Noninterference_Base_Refinement.thy",
            "proof/infoflow/refine/Noninterference_Refinement.thy", "proof/infoflow/refine/ADT_IF_Refine_C.thy")
SLOTS = ("proof/access-control/{arch}/ArchADT_AC.thy", "proof/access-control/{arch}/ExampleSystem.thy",
         "proof/infoflow/{arch}/ArchNoninterference.thy", "proof/infoflow/{arch}/Example_Valid_State.thy",
         "proof/infoflow/{arch}/ArchADT_IF.thy", "proof/infoflow/refine/{arch}/ArchADT_IF_Refine_C.thy",
         "proof/infoflow/refine/{arch}/ArchADT_IF_Refine.thy", "proof/infoflow/refine/{arch}/Example_Valid_StateH.thy")


def sha(data):
    """Identify exact input or output bytes for the receipt."""
    return sha256(data).hexdigest()


def git_blob(data):
    """Compute the upstream Git blob identity from downloaded bytes."""
    return sha1(f"blob {len(data)}\0".encode() + data).hexdigest()


def pinned(pin, path):
    """Read one immutable LLMLang document or earlier experiment input."""
    return subprocess.check_output(["git", "show", f"{pin}:{path}"], cwd=ROOT)


def acquire(work, tree_path, revision):
    """Bind the selector and proof inputs to independently obtained untruncated Git metadata."""
    tree = json.loads(tree_path.read_text())
    assert tree["sha"] == revision and tree["truncated"] is False
    blobs = {row["path"]: row for row in tree["tree"] if row["type"] == "blob"}
    selected = {name for name in blobs if Path(name).name in ("tests.xml", "extra_tests")}
    selected.update(("proof/ROOT", *REGRESSION, *TOPLEVEL))
    selected.update(name.format(arch="ARM") for name in SLOTS)
    assert all(name in blobs for name in selected), sorted(selected - blobs.keys())

    def download(name):
        """Fetch an immutable path and verify length and Git bytes before writing."""
        with urlopen(f"https://raw.githubusercontent.com/seL4/l4v/{revision}/{name}", timeout=20) as stream:
            data = stream.read()
        row = blobs[name]
        assert (len(data), git_blob(data)) == (row["size"], row["sha"]), name
        out = work / name
        out.parent.mkdir(parents=True, exist_ok=True)
        out.write_bytes(data)
        out.chmod(int(row["mode"], 8) & 0o777)
        return name, {"git_blob": row["sha"], "sha256": sha(data), "bytes": len(data)}

    with ThreadPoolExecutor(max_workers=8) as pool:
        inputs = dict(pool.map(download, sorted(selected)))
    return blobs, inputs


def session_paths(work, blobs, scrub):
    """Bind registered theory roots, import names and architecture-dependent source slots."""
    root = scrub((work / "proof/ROOT").read_text())
    declarations = {}
    for target in TESTS:
        match = re.search(rf'(?m)^session {target} in "([^"]+)" = (\w+) \+\n([\s\S]*?)(?=^session|\Z)', root)
        assert match
        folder, parent, body = match.groups()
        imports = re.search(r"^  sessions\s*\n((?:^    [^\n]+\n)+)", body, re.MULTILINE)
        dependencies = [line.strip().strip('"') for line in imports[1].splitlines()] if imports else []
        declarations[target] = {"parent": parent, "base_folder": folder, "has_arch_directory": '"$L4V_ARCH"' in body,
                                "session_imports": dependencies,
                                "theories": re.findall(r'(?m)^    "(\w+)"$', body),
                                "explicit_skip_proofs_option_in_source": "skip_proofs" in body}
    assert declarations["Access"]["parent"] == "AInvs"
    assert declarations["InfoFlow"]["parent"] == "Access"
    assert declarations["InfoFlowCBase"]["parent"] == "CRefine"
    assert all(name in declarations["InfoFlowCBase"]["session_imports"] for name in ("Refine", "Access", "InfoFlow"))
    assert declarations["InfoFlowC"]["parent"] == "InfoFlowCBase"
    assert declarations["InfoFlowCBase"]["explicit_skip_proofs_option_in_source"]

    expected_imports = {
        "proof/infoflow/InfoFlow_Image_Toplevel.thy": ("ArchNoninterference", "Example_Valid_State"),
        "proof/infoflow/refine/InfoFlowC_Image_Toplevel.thy": ("Noninterference_Refinement", "Example_Valid_StateH"),
        "proof/infoflow/refine/Noninterference_Refinement.thy": ("InfoFlow.ArchNoninterference", "ArchADT_IF_Refine_C"),
        "proof/infoflow/refine/ADT_IF_Refine_C.thy": ("ArchADT_IF_Refine", "CRefine.Refine_C"),
        "proof/infoflow/refine/base/Include_IF_C.thy": ("InfoFlow.ArchNoninterference", "InfoFlow.Example_Valid_State"),
    }
    verified_imports = {}
    for path, expected in expected_imports.items():
        text = scrub((work / path).read_text())
        block = re.search(r"(?ms)^imports\s+(.*?)^begin\b", text)[1]
        names = re.findall(r'"([^"]+)"|([A-Za-z_]\w*)', block)
        imported = [quoted or bare for quoted, bare in names]
        assert set(expected) <= set(imported), (path, imported)
        verified_imports[path] = imported

    slots = {arch: {template.format(arch=arch): (
        blobs[template.format(arch=arch)]["sha"] if template.format(arch=arch) in blobs else None)
                    for template in SLOTS} for arch in ARCHES}
    assert all(all(row.values()) for arch, row in slots.items() if arch in ARM_TARGETS)
    assert all(not any(slots[arch].values()) for arch in ("X64", "ARM_HYP"))
    return {"registered_sessions": declarations, "architecture_slots": slots, "verified_imports": verified_imports}


def select(work, paths, helper):
    """Cross-check exact upstream policy-test dry runs with independent inherited XML dependencies."""
    edges, commands = helper["xml_edges"](work, paths)
    expanded = helper["closure"](TESTS, edges)
    for target in TESTS[1:]:
        assert "Access" in helper["closure"]((target,), edges)
    env = {"LC_ALL": "C", "PATH": os.environ["PATH"], "PYTHONDONTWRITEBYTECODE": "1",
           "PYTHONHASHSEED": os.environ.get("PYTHONHASHSEED", "1")}
    selector = [sys.executable, "run_tests"]

    def request(arch, flags):
        """Capture the unmodified regression selector without executing a test."""
        result = subprocess.run(selector + ["--l4v-arch", arch, *flags], cwd=work, env=env,
                                text=True, capture_output=True, timeout=25)
        return {"exit": result.returncode, "stdout": result.stdout.strip().splitlines(),
                "stderr": result.stderr.strip().splitlines()}

    observed = {arch: request(arch, ("-L", *TESTS)) for arch in ARCHES}
    for arch in ARM_TARGETS:
        row = observed[arch]
        line, *targets = row["stdout"]
        if arch == "ARM":
            assert targets.pop(0) == "Setting L4V_ARCH_IS_ARM"
        assert f"L4V_ARCH='{arch}'" in line and row["exit"] == 0 and set(targets) == expanded, (arch, row)
    for arch in ("X64", "ARM_HYP"):
        row = observed[arch]
        errors = "\n".join(row["stderr"])
        required = "Cannot run these tests because they depend on removed tests: Access, InfoFlow, InfoFlowC, InfoFlowCBase"
        assert row["exit"] == 2 and required in errors and "The removed tests are: Access," in errors
    listing = request("X64", ("-l",))
    assert listing["exit"] == 0 and set(TESTS) <= set(listing["stdout"])
    default_x64 = request("X64", ("-L",))
    assert default_x64["exit"] == 0 and set(TESTS).isdisjoint(default_x64["stdout"])
    return {"requested": list(TESTS), "observed": observed, "x64_list_control": listing,
            "x64_default_control": default_x64, "xml_closure": sorted(expanded),
            "xml_policy_commands": {name: {"command": commands[name], "depends": edges[name]} for name in TESTS},
            "policy_targets_in_default_x64": sorted(set(TESTS) & set(default_x64["stdout"]))}


def statements(work, scrub):
    """Capture source statements and inherited premises without treating them as checked theorem objects."""
    queries = {
        "proof/access-control/ADT_AC.thy": (("do_user_op_respects", ("invs", "pas_refined aag", "integrity aag")),),
        "proof/access-control/Syscall_AC.thy": (
            ("call_kernel_integrity", ("pas_refined aag", "domain_sep_inv", "guarded_pas_domain", "integrity aag")),
            ("call_kernel_pas_refined", ("pas_refined aag", "guarded_pas_domain", "pas_cur_domain")),
        ),
        "proof/infoflow/Noninterference_Base_Refinement.thy": (
            ("confidentiality_u_refinement_closed", ("abs.confidentiality_u", "conc.confidentiality_u")),
            ("integrity_u_refinement_closed", ("abs.integrity_u", "conc.integrity_u")),
        ),
        "proof/infoflow/refine/ADT_IF_Refine_C.thy": (
            ("infoflow_refinement_A", ("uop_nonempty", "ADT_C_if", "ADT_A_if")),
        ),
        "proof/infoflow/refine/Noninterference_Refinement.thy": (
            ("valid_initial_state_C", ("lift_fst_rel", "rf_sr", "full_invs_if", "data_type.Step")),
            ("xnonleakage_C", ("abstract_to_C.conc.xNonleakage_gen",)),
        ),
    }
    records = {}
    for path, entries in queries.items():
        text = scrub((work / path).read_text())
        for name, anchors in entries:
            match = re.search(rf'(?m)^(?:lemma|theorem|locale) {name}\b[^"]*"([^"]+)"', text)
            assert match and all(anchor in match[1] for anchor in anchors), (path, name)
            records[name] = {"source": path, "line": text.count("\n", 0, match.start()) + 1,
                             "statement": " ".join(match[1].split())}
    base_policy_path = "proof/infoflow/Noninterference_Base_Refinement.thy"
    base_policy = scrub((work / base_policy_path).read_text())
    locale = re.search(r'(?ms)^locale noninterference_refinement\b(.*?)^context ', base_policy)
    assert locale and 'assumes refines: "refines C A"' in locale[1]
    records["noninterference_refinement_assumption"] = {
        "source": base_policy_path, "line": base_policy.count("\n", 0, locale.start()) + 1,
        "statement": " ".join(locale[0].removesuffix("context ").split())}
    c_policy = scrub((work / "proof/infoflow/refine/Noninterference_Refinement.thy").read_text())
    assert 'assumes ADT_C_if_serial:' in c_policy
    assert '"policyFlows (pasPolicy initial_aag)"' in c_policy
    assert '"big_step_ADT_A_if utf"' in c_policy and '"big_step_ADT_C_if utf"' in c_policy
    return records


def release_scope(pin):
    """Cross-check the published verified-property list and prior archived official CI metadata."""
    paths = {name: RT / f"{fixture}-01/{file}" for name, fixture, file in (
        ("source", "SEL4-X64-UPSTREAM-BASELINE", "evidence.json"),
        ("ci", "SEL4-X64-UPSTREAM-CI", "evidence.json"),
        ("ci_metadata", "SEL4-X64-UPSTREAM-CI", "metadata.json"),
        ("proof_input", "SEL4-X64-PROOF-INPUT-READY", "evidence.json"),
        ("composition", "X64-PROFILE-COMPOSITION-AUDIT", "evidence.json"),
    )}
    raw = {name: pinned(pin, path) for name, path in paths.items()}
    inputs = {str(paths[name]): sha(value) for name, value in raw.items()}
    source, ci, ci_meta, proof_input, composition = (json.loads(raw[name]) for name in
                                                     ("source", "ci", "ci_metadata", "proof_input", "composition"))
    doc = source["sources"]["verified_configurations"]
    with urlopen(doc["url"], timeout=20) as stream:
        published = stream.read()
    assert sha(published) == doc["sha256"] and git_blob(published) == doc["git_blob"]
    sections = re.split(r"(?m)^### ", published.decode())
    properties = {}
    for arch in ARCHES:
        (section,) = (body for body in sections if re.search(rf"\{{#{arch}\}}", body.splitlines()[0]))
        match = re.search(r"(?m)^The following properties are verified:\n\n((?:^- .*\n)+)", section)
        properties[arch] = [line[2:] for line in match[1].splitlines()]
    assert properties["X64"] == ["C-level functional correctness, no fast path"]
    assert all({"integrity and availability (access control)", "confidentiality (information flow)"}
               <= set(properties[arch]) for arch in ARM_TARGETS)
    assert ci["l4v_revision"] == proof_input["l4v"] == source["release_manifest_projects"]["l4v"]
    assert ci["local_sessions_replayed"] == proof_input["isabelle_sessions_executed"] == 0
    assert ci["official_x64_success_jobs"] == 6
    assert "workflow_source" in ci_meta and sha(ci_meta["workflow_source"].encode()) == ci["workflow_sha256"]
    assert composition["upstream_and_proof"]["combined_hardware_policy"] == "unresolved"
    return {"documentation": doc, "published_properties": properties, "prior_receipt_digests": inputs,
            "archived_x64_job_successes": ci["official_x64_success_jobs"], "local_isabelle_sessions": 0,
            "published_release": source["release"], "l4v": ci["l4v_revision"],
            "missing_combined_policy_relation": True, "binary_policy_proofs_executed": 0}


def main():
    """Replay the scope protocol and produce a compact exact source/evidence receipt."""
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("tree_json", type=Path)
    cli.add_argument("scratch", type=lambda path: Path(path).resolve(strict=True))
    args = cli.parse_args()
    raw_protocol = (HERE / "protocol.json").read_bytes()
    protocol = json.loads(raw_protocol)
    pin, l4v = (protocol[key] for key in ("baseline", "upstream_l4v"))
    source_check = RT / "SEL4-X64-UPSTREAM-BASELINE-01/check.py"
    selector_check = RT / "SEL4-X64-PROOF-INPUT-READY-01/check.py"
    for path in (source_check, selector_check):
        assert (ROOT / path).read_bytes() == pinned(pin, path)
    scrub = runpy.run_path(str(ROOT / source_check))["hide_comments"]
    helper = runpy.run_path(str(ROOT / selector_check))
    with TemporaryDirectory(prefix="x64-security-scope-", dir=args.scratch) as temporary:
        work = Path(temporary)
        blobs, inputs = acquire(work, args.tree_json, l4v)
        route = session_paths(work, blobs, scrub)
        selection = select(work, inputs, helper)
        claims = statements(work, scrub)
    result = {"study": protocol["id"], "protocol_sha256": sha(raw_protocol), "llmlang_base": pin,
              "l4v": l4v, "criterion_results": {"C1": "met", "C2": "met", "C3": "met for source-scope audit"},
              "route": route, "selection": selection, "source_statements": claims, "inputs": inputs,
              "release_evidence": release_scope(pin), "python": platform.python_version(),
              "tools": {"psutil": version("psutil"), "lxml": version("lxml"),
                        "source_helper_sha256": sha(pinned(pin, source_check)),
                        "xml_oracle_sha256": sha(pinned(pin, selector_check))},
              "x64_m4": "open"}
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
