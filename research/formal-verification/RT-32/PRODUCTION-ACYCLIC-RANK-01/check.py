"""Generate the exact finite acyclic call profile and check its Lean obligations."""
import argparse
from hashlib import file_digest
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
BASELINE = "2c4fecc94ca989f2fc2994f4e8e3df7f38f589f0"
BASE = "research/formal-verification/RT-33/VCG-TWO-CALL-SITES-01"
TABLES = ("functions", "function_signatures", "contracts", "contract_rules", "interfaces", "bindings", "exports")


def need(condition, message):
    if not condition:
        raise ValueError(message)


def digest(path):
    with path.open("rb") as source:
        return file_digest(source, "sha256").hexdigest()


def source_projection(spg):
    """Keep the exact selected raw production rows apart from mutable proof history."""
    return {"manifest": spg["manifest"], "name": spg["name"], "version": spg["version"],
            "tables": {table: spg["tables"][table] for table in TABLES}, "call_graph": spg["call_graph"]}


def inspect_export(path, spg):
    """Compare selected graph rows to the actual committed package documents."""
    def order(rows):
        return sorted(rows, key=lambda row: json.dumps(row, sort_keys=True))

    for table, rows in spg["tables"].items():
        exported = json.loads((path / f"{table}.json").read_bytes())
        need(order(exported) == order(rows.values()), f"published {table} differs from selected MCP table")
    obligations = json.loads((path / "verification_obligations.json").read_bytes())
    return {key: digest(path / f"{key}.json") for key in (*TABLES, "verification_obligations")}, obligations


def toolchain(base, args, scratch, original):
    """Author exact reference and mutant through MCP, then cold-import the published package."""
    from mcp_e2e import server, shutdown_suite_daemons

    bodies = {path.name.split(".")[0]: json.loads(path.read_bytes())["canonicalBody"]
              for path in base.HERE.glob("*.body.json")}
    cases = json.loads((base.HERE / "preregister.json").read_bytes())["cases"]
    expected = original["cases"]
    receipts = {}
    tools = {
        "BOOGIE": str(args.checkout / base.CAPTURE),
        "LLMLANG_REAL_BOOGIE": os.environ["BOOGIE"],
        "LLMLANG_BPL_CAPTURE": str(scratch),
        "TMPDIR": str(scratch),
    }
    with patch.dict(os.environ, tools):
        try:
            with server(args.server, scratch / "control") as client:
                real_call = client.call
                publications = {}

                def record_call(method, arguments, **options):
                    result = real_call(method, arguments, **options)
                    if method == "commit_workspace" and options.get("succeeds", True):
                        publications["published"] = result
                    return result

                with patch.object(client, "call", side_effect=record_call):
                    for name in ("reference", "changed_provider"):
                        checked, body = base.author(client, name, cases[name], bodies)
                        ids = checked["identities"]
                        workspace = client.call("inspect_spg", {"workspace_id": checked["workspace_id"]})
                        projected = base.decode(workspace, ids["caller"], ids["api"], body)
                        need(projected == expected[name]["vir"], f"ordinary source authority drift in {name}")
                        report = base.legacy(client, checked, projected, name, scratch, None)
                        need(report["status"] == expected[name]["legacy"]["status"] and
                             report["wire_sha256"] == expected[name]["legacy"]["wire_sha256"],
                             f"ordinary verification differs from exact archived case {name}")
                        receipts[name] = {"vir": projected, "status": report["status"], "wire": report["wire_sha256"],
                                          "accepted": report["accepted"]}
                        if name == "reference":
                            receipts[name]["native"] = report["native"]
                            need(report["native"]["values"] == expected[name]["legacy"]["native"]["values"],
                                 "ordinary native values disagree with the independently archived observation")
                        else:
                            receipts[name]["source_counterexamples"] = report["failures"]
                admitted = real_call("inspect_spg", {})["packages"]
                need(not any(row["name"] == "two_calls_changed_provider" for row in admitted),
                     "refused changed provider entered the ordinary package catalog")
                publication = publications["published"]
                package_path = Path(publication["package_path"])
                snapshot = publication["snapshot_id"]
                published = source_projection(real_call("inspect_spg", {"snapshot_id": snapshot}))
                package_hashes, obligation_rows = inspect_export(package_path, published)
                reference = receipts["reference"]["vir"]
                exposed, = published["tables"]["exports"].values()
                need(exposed["interfaceHash"] == reference["interface"] and
                     exposed["declaration"]["abi"] == "linux-x86_64-sysv" and
                     exposed["declaration"]["symbol"] == "llmlang_c_two_sites",
                     f"published native export is not attached to the exact proved interface: {exposed}")
                for site in reference["sites"]:
                    need(any(row["kind"] == "call_compatibility" and
                             row["callerImplHash"] == reference["implementation"] and
                             row["calleeImplHash"] == site["provider"] and
                             row["callerRequiredContractHash"] == site["required"]["hash"]
                             for row in obligation_rows),
                         "export omitted an exact selected call compatibility")
                need(base.decode(published, reference["implementation"], reference["interface"], reference["source"]) ==
                     reference, "published graph differs from the exact verified graph")
        finally:
            shutdown_suite_daemons()
        try:
            with server(args.server, scratch / "cold") as client:
                imported = client.call("import_package", {"path": str(package_path)})
                need(imported["snapshot_id"] == snapshot and imported["verification_status"] == "unchecked",
                     "cold import changed snapshot or inherited verification authority")
                cold = source_projection(client.call("inspect_spg", {"snapshot_id": snapshot}))
                need(cold == published, "cold import did not preserve exact published selected rows")
        finally:
            shutdown_suite_daemons()
    return {"cases": receipts, "snapshot": snapshot, "reimport_status": imported["verification_status"],
            "published_spg_sha256": base.identity(published), "exported_table_sha256": package_hashes,
            "published_spg": published}


def graph(vir):
    """Compute the finite rank from the exact selected call occurrence bodies."""
    entry = vir["implementation"]
    occurrences = [{"index": index, "caller": entry, "callee": site["provider"], "range": site["source_bytes"],
                    "required": site["required"]["hash"]} for index, site in enumerate(vir["sites"])]
    leaves = list(dict.fromkeys(edge["callee"] for edge in occurrences))
    need(entry not in leaves and len(occurrences) == 2 and len(leaves) <= 2,
         "expected exact two-site call graph with arithmetic leaf bodies")
    names = {entry: "entry", **{leaf: f"leaf{index}" for index, leaf in enumerate(leaves)}}
    # The exact source grammar has no call inside an arithmetic leaf.
    ranks = {leaf: 0 for leaf in leaves}
    ranks[entry] = 1 + max(ranks[edge["callee"]] for edge in occurrences)
    return {"ranks": ranks, "occurrences": occurrences, "vertex_names": names}


def constant(contract):
    bump, = contract["bumps"]
    return f"⟨{contract['lo']}, {contract['hi']}, {bump}⟩"


def lean_definitions(name, vir, derived, authority):
    """Bind the detached Lean vocabulary to the exact decoded rows and call occurrence order."""
    sites = vir["sites"]
    chunks = [f"def {name}Authority : String := {json.dumps(authority)}"]
    for index, site in enumerate(sites):
        chunks.extend([f"def {name}Provided{index} : Contract := {constant(site['provided'])}",
                       f"def {name}Required{index} : Contract := {constant(site['required'])}",
                       f"def {name}Delta{index} : Int := {site['delta']}"])
    chunks.extend([f"def {name}Caller : Contract := {constant(vir['caller'])}",
                   f"def {name}Public : Contract := {constant(vir['public'])}"])
    names = derived["vertex_names"]
    edges = ", ".join(f"⟨{edge['index']}, .{names[edge['caller']]}, .{names[edge['callee']]}⟩"
                      for edge in derived["occurrences"])
    ranks = {names[identity]: value for identity, value in derived["ranks"].items()}
    branches = " ".join(f"| .{vertex} => {ranks.get(vertex, 0)}" for vertex in ("entry", "leaf0", "leaf1"))
    chunks.extend([f"def {name}Sites : List CallSite := [{edges}]",
                   f"def {name}Rank : Vertex → Nat {branches}"])
    return "\n".join(chunks)


def proof_text():
    """Specify the generated semantic goals without relying on legacy prover verdicts."""
    lines = []
    for index in range(2):
        provided = f"referenceProvided{index}"
        required = f"referenceRequired{index}"
        delta = f"referenceDelta{index}"
        lines.extend([
            f"""theorem provider_{index} (n : Int) (h : inDomain {provided} n) :
                checkedAdd n {delta} = some (n + {provided}.delta) := by
                apply checkedAdd_exact
                dsimp [inDomain, {provided}, {delta}] at h ⊢
                omega""",
            f"""theorem refinement_{index} (n : Int) (h : inDomain {required} n) :
                inDomain {provided} n ∧ n + {provided}.delta = n + {required}.delta := by
                dsimp [inDomain, {provided}, {required}] at h ⊢
                omega""",
        ])
    lines.extend(['''theorem exact_contract (n : Int) (h : inDomain referencePublic n) :
        inDomain referenceCaller n ∧
        inDomain referenceRequired0 n ∧
        inDomain referenceRequired1 (n + referenceDelta0) ∧
        referenceCaller.delta = referencePublic.delta ∧
        sequence n referenceDelta0 referenceDelta1 = some (n + referencePublic.delta) := by
      have hbounds : 0 ≤ n ∧ n ≤ 2 := h
      have hFirst : inI64 (n + referenceDelta0) := by
        dsimp [referenceDelta0]
        omega
      have hSecond : inI64 (n + referenceDelta0 + referenceDelta1) := by
        dsimp [referenceDelta0, referenceDelta1]
        omega
      refine ⟨hbounds, hbounds, ?_, rfl, ?_⟩
      · change 1 ≤ n + 1 ∧ n + 1 ≤ 3
        omega
      · have finished := sequence_exact n 1 1 hFirst hSecond
        have arithmetic : n + 1 + 1 = n + 2 := by omega
        rw [arithmetic] at finished
        exact finished''',
        '''theorem exact_ranks : ranked referenceSites referenceRank := by
      intro edge membership
      simp [referenceSites] at membership
      rcases membership with equal | equal <;> subst edge <;> decide''',
        '''theorem exact_wellFounded : WellFounded (callStep referenceSites) :=
      ranked_wellFounded _ _ exact_ranks''',
        '''theorem reference_total (n : Int) (h : inDomain referencePublic n) :
        ∃ result, sequence n referenceDelta0 referenceDelta1 = some result :=
      ⟨_, (exact_contract n h).2.2.2.2⟩''',
        '''theorem provider_counterexample :
        inDomain changedPublic 0 ∧
        sequence 0 changedDelta0 changedDelta1 = some 3 ∧
        (0 : Int) + changedPublic.delta = 2 := by decide''',
        '''theorem changed_public_failure :
        sequence 0 changedDelta0 changedDelta1 ≠ some ((0 : Int) + changedPublic.delta) := by decide''',
        "def equalRank : Vertex → Nat := fun _ => 0",
        '''theorem rank_failure : ¬ ranked referenceSites equalRank := by
      intro h
      have invalid := h ⟨0, .entry, .leaf0⟩ (by simp [referenceSites])
      exact (Nat.lt_irrefl 0) invalid''',
    ])
    return "\n\n".join(lines)


def kernel(args, scratch, base, data):
    reference = data["cases"]["reference"]["vir"]
    changed = data["cases"]["changed_provider"]["vir"]
    ref_grade, changed_grade = graph(reference), graph(changed)
    need(reference["public"] == changed["public"] and reference["caller"] == changed["caller"] and
         reference["sites"][0] == changed["sites"][0] and
         reference["sites"][1]["required"] == changed["sites"][1]["required"] and
         reference["sites"][1]["provided"] == changed["sites"][1]["provided"] and
         reference["sites"][1]["provider"] != changed["sites"][1]["provider"] and
         changed["sites"][1]["delta"] == 2, "negative source did not isolate replacement provider")
    reference_scope = base.identity({"published": data["published_spg_sha256"],
                                     "selected": reference, "rank": ref_grade})
    changed_scope = base.identity({"selected": changed, "rank": changed_grade})
    chunks = [(HERE / "Acyclic.lean").read_text(), "open OrdinaryAcyclic",
              lean_definitions("reference", reference, ref_grade, reference_scope),
              lean_definitions("changed", changed, changed_grade, changed_scope), proof_text()]
    checked = "\n\n".join(chunks) + "\n"
    checks = ["provider_0", "provider_1", "refinement_0", "refinement_1", "exact_contract", "exact_ranks",
              "exact_wellFounded", "reference_total", "provider_counterexample", "changed_public_failure",
              "rank_failure"]
    positive = scratch / "Production.lean"
    native_oracle = json.loads((HERE / "execution-addendum.json").read_bytes())["finite_native_expectation"]
    evaluations = "#eval IO.println (Lean.toJson ([0, 1, 2].map (fun n => sequence n referenceDelta0 referenceDelta1))).compress"
    positive.write_text(checked + "\n".join(f"#print axioms {name}" for name in checks) + "\n" + evaluations + "\n")
    result = subprocess.run([args.lean, positive], text=True, capture_output=True, timeout=25, check=False)
    need(result.returncode == 0 and not result.stderr, f"Lean rejected generated profile: {result.stdout} {result.stderr}")
    *axioms, observations = result.stdout.splitlines()
    need(len(axioms) == len(checks) and all(check in line for check, line in zip(checks, axioms)) and
         all("sorryAx" not in line for line in axioms), f"unexpected proof audit: {axioms}")
    actual_table = [[n, value] for n, value in enumerate(json.loads(observations))]
    need(actual_table == native_oracle == data["cases"]["reference"]["native"]["values"],
         "Lean execution, ordinary built export and independent fixture table disagree")
    negative = {}
    for label, statement in {
        "wrong_provider": "example : sequence 0 changedDelta0 changedDelta1 = some ((0 : Int) + changedPublic.delta) := by decide",
        "equal_rank": "example : equalRank Vertex.leaf0 < equalRank Vertex.entry := by decide",
    }.items():
        module = scratch / f"{label}.lean"
        module.write_text(checked + "\n" + statement + "\n")
        attempt = subprocess.run([args.lean, module], text=True, capture_output=True, timeout=25, check=False)
        need(attempt.returncode != 0 and "is false" in attempt.stdout,
             f"{label}: expected refusal of an actual closed false proposition, got {attempt}")
        diagnostic = attempt.stdout.partition(": error: ")[2]
        need(bool(diagnostic), f"{label}: missing expected closed-refusal diagnostic")
        negative[label] = diagnostic.strip().splitlines()
    return {"reference_scope": reference_scope, "changed_scope": changed_scope, "reference_graph": ref_grade,
            "changed_graph": changed_grade, "theorem_source_sha256": digest(positive), "axiom_audit": axioms,
            "negative_kernel_runs": negative, "model_observations": actual_table}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for item in ("checkout", "server", "lean"):
        parser.add_argument(item, type=lambda value: Path(value).resolve(strict=True))
    args = parser.parse_args()
    root = args.checkout
    source = root / BASE
    inputs = [str(path.relative_to(root)) for path in sorted(source.glob("*.body.json"))]
    inputs += [f"{BASE}/{name}" for name in ("check.py", "preregister.json", "raw-37.json", "raw-91.json")]
    sys.path.insert(0, str(source))
    import check as base

    pins = tuple(inputs) + base.PINS
    need(not subprocess.check_output(["git", "-C", root, "diff", "--name-only", BASELINE, "--", *pins]),
         "stored Toolchain source or archived benchmark data differs from baseline")
    build = ("draft/src/server", "draft/src/library", "draft/build/server/Cargo.toml", "draft/build/server/Cargo.lock")
    need(digest(args.server) == base.SERVER_SHA256 and not subprocess.check_output(
        ["git", "-C", root, "diff", "--name-only", base.SERVER_SOURCE, BASELINE, "--", *build]),
        "archived prepared tool or verified source inputs differ")
    sys.path.insert(0, str(root / base.SUITE))
    archive = [json.loads((source / f"raw-{seed}.json").read_bytes()) for seed in (37, 91)]
    for name in ("reference", "changed_provider"):
        a, b = [entry["cases"][name] for entry in archive]
        need(a["vir"] == b["vir"] and a["legacy"]["wire_sha256"] == b["legacy"]["wire_sha256"],
             "two archived runs disagree on exact source and legacy wire")
    with TemporaryDirectory(prefix="llmlang-production-acyclic-") as folder:
        scratch = Path(folder)
        result = toolchain(base, args, scratch, archive[0])
        proof = kernel(args, scratch, base, result)
        sample = sum(path.stat().st_size for path in scratch.rglob("*") if path.is_file())
    print(json.dumps({"baseline": BASELINE, "hash_seed": os.environ.get("PYTHONHASHSEED"),
                      "sources": {pin: digest(root / pin) for pin in pins},
                      "tools": {"server": digest(args.server), "lean": digest(args.lean),
                                "boogie": digest(Path(os.environ["BOOGIE"])), "z3": digest(Path(os.environ["Z3"]))},
                      "sampled_scratch_bytes": sample, "proof": proof, **result}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
