"""Read a pinned Git tree and emit a PR 1069 preflight. Never grants adoption."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys

import check_plans as plan
import unified_ci_capture as actions
import unified_roster_receipt as receipt
from check_required_ci import REQUIRED_SUITES, WORKFLOW, validate
from check_unified_coverage import account
from check_unified_vectors import vectors

ROOT = Path(__file__).resolve().parents[1]
PROFILE = "draft/adr/implementation-073-075-unified-profile.md"
SNAPSHOT = "draft/build/server/tests/fixtures/package_equivalence_snapshot.json"
VECTORS = "draft/build/library/tests/support/unified_vectors.json"
COMPARISON = "draft/reports/implementation-073-075-linux-catalog-candidate.json"
DOCS = ["draft/RFC.md", "draft/build/library/proto/spg.proto", "draft/ARCHITECTURE-DECISIONS.md",
        "draft/GLOSSARY.md", "draft/docs/server.md"]
SERVER = "draft/src/server/"
TESTS = "draft/build/server/tests/"
ROUTES = ["call", "start_workspace", "apply", "verify_revision", "commit",
          "import_snapshot_expected", "build", "recover"]
GATES = [
    ([], "Check the recorded O-6 decision against T-5, selected pairs and proof applicability."),
    ([18], "Check unchanged programs across frontends and account separately for pre-release replacements."),
    (range(5, 18), "Confirm every admitted AST family and rejection in the edition matrix."),
    ([19, 20], "Recompute target membership, exact imports, bindings and VersionHash on publication and import."),
    ([24, 25, 31], "Check V15–17 and unknown codecs. Establish release applicability before replay."),
    (range(26, 40), "Replay the graph, named objects, indexes, caches, stale premises and recovery on both stores."),
    ([17], "Confirm the Rust cross-check against the independent Python vectors."),
    ([], "Obtain a written resolution or residual acceptance for every boundary."),
    ([], "Review the five documents against the actual enabling change."),
]
REVIEWS = [
    "Reconcile current package executions, targets, solver and rollback evidence with full CI.",
    "Verify complete required results and source provenance on this revision.",
    "Obtain an independent normative requirement to production code, test and result mapping.",
    "Recheck identity, immutability, authorization, duplicates, native selection, concurrency and proof admission.",
    "Link every finding to a correction and a candidate-specific regression result.",
    "Inspect unfinished code, bypasses and unwired mandatory paths beyond the marker scan.",
    "Refresh live main and PR refs and verify the exact tested merge and ancestry.",
    "Reconcile formal, performance, migration and audit results with the plan, report and PR text.",
    "Keep draft until all plan, adoption, hardware, independent review and release obligations are resolved.",
]


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT, env={**os.environ, "GIT_NO_REPLACE_OBJECTS": "1"})


def pin(sha):
    plan.require(re.fullmatch("[0-9a-f]{40}", sha), "expected a full commit ID")
    plan.require(git("rev-parse", "--verify", sha + "^{commit}").decode().strip() == sha, "wrong object type")


def current(sha):
    plan.require(git("rev-parse", "HEAD").decode().strip() == sha, "candidate differs from HEAD")
    plan.require(not git("status", "--porcelain", "--untracked-files=no"), "tracked changes in checkout")


def unique(items):
    obj = dict(items)
    plan.require(len(items) == len(obj), "duplicate JSON key")
    return obj


def ci_capture(raw, digest, pins, parents, contains_main, read=None):
    plan.require(hashlib.sha256(raw).hexdigest() == digest, "CI capture checksum mismatch")
    plan.require(contains_main and parents == [pins["main"], pins["pr_head"]], "wrong merge ancestry")
    data = json.loads(raw, object_pairs_hook=unique)
    normalized = data.get("schema") == actions.SCHEMA
    if normalized:
        data = actions.normalize(data, pins, actions.required_jobs(read))
    expected = dict(pins, repository="aivibeflow/LLMLang", pr=1069, event="pull_request",
                    workflow=str(WORKFLOW), mode="full", conclusion="success",
                    needs={name: "success" for name in REQUIRED_SUITES | {"scope"}})
    run = {}
    for field in ("run_id", "run_attempt"):
        value = data.pop(field, None)
        plan.require(type(value) is int and value > 0, "invalid " + field)
        run[field] = value
    plan.require(data == expected,
                 "CI capture differs from pinned full successful run")
    return dict(expected, **run, sha256=digest, actions_checked=normalized, provenance="requires independent verification")


def inventory(files, read):
    roots = sorted({path.rsplit("/", 1)[0] for path in files
                    if re.fullmatch(r"draft/(packages|examples)/[^/]+/(manifest|package|functions)\.json", path)})
    # Keep the historical ledger and current binary package disjoint.
    labels = {}
    for owner in ("bootstrap_spg_framing", "bootstrap_scalar_stdio", "bootstrap_rust_compiller"):
        archived = "draft/build/server/tests/fixtures/" + owner
        current = "draft/packages/" + owner
        if archived + "/package.json" in files:
            plan.require(current not in roots and current + "/manifest.pb" in files,
                         "missing or ambiguous active publication " + owner)
            roots.append(archived)
            labels[archived] = current
    packages, functions = {}, []
    for root in roots:
        metadata = json.loads(read(root + "/package.json"))
        manifest = json.loads(read(root + "/manifest.json"))
        name = metadata["name"]
        plan.require(name == root.split("/")[-1] and name not in packages, "ambiguous package " + root)
        version = metadata["selection"]["version"]
        selected, = [v for v in json.loads(read(root + "/versions.json")) if v["version"] == version]
        packages[name] = dict(path=root, version=version, version_hash=selected["versionHash"],
                              snapshot=metadata["snapshot_id"], **manifest)
        label = labels.get(root, root)
        functions.extend((label[6:], fn) for fn in json.loads(read(root + "/functions.json")))
    for name, pkg in packages.items():
        for key in ("snapshot", "version_hash", "language_component_registry_digest"):
            plan.require(re.fullmatch("[0-9a-f]{64}", pkg[key]), f"{name}: invalid {key}")
        for dep, version in pkg["dependencies"].items():
            plan.require(packages.get(dep, {}).get("version") == version, f"{name}: unresolved selection {dep}")
    plan.graph((name, list(pkg["dependencies"])) for name, pkg in packages.items())
    counts, gaps = account(functions, json.loads(read(SNAPSHOT))["rows"])
    linux = json.loads(read(COMPARISON))
    plan.require(linux["admission"] is False, "comparison classification changed, review required")
    return dict(historical=packages, rows=counts, gaps=gaps,
                comparison={k: linux[k] for k in ("admission", "packet_digest", "catalog_digest",
                            "comparison_rules", "comparison_edges", "ordinary_active", "refused")},
                manifest_pb=sorted(p for p in files if p.startswith(("draft/examples/", "draft/packages/"))
                                   and p.endswith("/manifest.pb")),
                current_execution="requires separate pinned publication and execution receipts")


def checklist(text, profile):
    edges = plan.graph(plan.audit(text))
    header = next(line for line in text.splitlines() if line.startswith("| No. | Agent task"))
    rows = {"U" + key: dict(task=task, criterion=criterion, recorded=status, evidence=evidence, scope=scope)
            for key, task, criterion, status, evidence, _, scope in plan.rows(text, header, 7)}
    plan.require(len(rows) >= 150 and set(edges["U147"]) >= {"U146", "U150"}, "incomplete readiness dependencies")

    def pending(keys):
        stack, seen = list(keys), set()
        while stack:
            key = stack.pop()
            if key not in seen:
                seen.add(key)
                stack.extend(edges[key])
        return sorted(key for key in seen if rows[key]["recorded"] != "DONE")

    result = {}
    for i, review in enumerate(REVIEWS, 139):
        key = f"U{i}"
        result[key] = dict(rows[key], dependencies=edges[key], outstanding=pending(edges[key]), review=review)
    # Additional tasks may be mandatory even when the recorded graph
    # does not lead from U147 to them. Preserve the plan as written.
    result["U147"]["open_outside_graph"] = sorted(
        set(pending(rows)) - set(result["U147"]["outstanding"]) - {"U147"})
    gates = re.findall(r"^\| (AG-\d+) \| (.+?) \| (.+) \|$", profile, re.M)
    plan.require([g[0] for g in gates] == [f"AG-{i}" for i in range(1, 10)], "unexpected adoption gates")
    for (key, criterion, evidence), (numbers, review) in zip(gates, GATES):
        deps = [f"U{n:03}" for n in numbers]
        result[key] = dict(criterion=criterion, evidence=evidence, dependencies=deps,
                           outstanding=pending(deps), review=review)
    boundaries = re.findall(r"^\| (O-\d+) \| (.+) \|$", profile, re.M)
    plan.require([key for key, _ in boundaries] == [f"O-{i}" for i in (1, 2, 3, 4, 6, 8, 9, 10, 11, 12)],
                 "review changed open boundaries")
    result["AG-8"]["boundaries"] = dict(boundaries)
    for item in result.values():
        item["status"] = "blocked" if item["outstanding"] or item.get("recorded", "DONE") != "DONE" else "review"
    return result


def roster_summary(data, source, attach):
    """Check source correspondence and active graph independently of any v2 observation."""
    plan.require(data["schema"] in ("llmlang-current-linux-publication-roster/v1", receipt.SCHEMA) and
                 data["target"] == {"arch": "x86_64", "os": "linux"}, "wrong roster profile")
    active = {name: pkg["current"] for name, pkg in data["packages"].items() if pkg["current"] is not None}
    attach(source, active)
    plan.require(source == data["packages"] and active, "roster source or correspondence drift")
    summary, edges = {}, {}
    for name, pkg in active.items():
        edges[name] = []
        for slot, pin in pkg["imports"].items():
            provider, kind = slot.rsplit(":", 1)
            plan.require(kind == "native_package" and active[provider]["version_hash"] == pin,
                         "wrong roster import " + slot)
            edges[name].append(provider)
        rows = pkg["rows"]
        pins = [pkg["version_hash"], *rows]
        for row in rows.values():
            pins.extend([row["signature"], row["contract"], row["body_hash"], *row["caller_obligations"]])
            plan.require(row["selected_as_binding"] in ([], ["O0"], ["O3"], ["O0", "O3"]) and
                         type(row["versioned_named_text"]) is bool, "invalid selection evidence")
        plan.require(all(re.fullmatch("[0-9a-f]{64}", p) for p in pins), "invalid roster identity")
        summary[name] = dict(version=pkg["version_hash"], imports=pkg["imports"], rows=len(rows),
                             named=sum(r["versioned_named_text"] for r in rows.values()),
                             selected_both=sum(r["selected_as_binding"] == ["O0", "O3"] for r in rows.values()))
    plan.graph(edges.items())
    return dict(reported=summary, missing=sorted(source.keys() - active.keys()),
                provenance="unbound v1 roster, no candidate or per-body execution credit")


def source_checks(source):
    checks = {}
    for route in ROUTES:
        start = source.index("\n    " + ("pub " if route == "call" else "") + "fn " + route + "(") + 1
        body = re.split(r"\n    (?:pub )?fn ", source[start:], 1)[0]
        if route == "call":
            wrapper = """pub fn call(&mut self, tool: &str, args: Value) -> Result<Value> {
                run_timing::record_checks(|| self.call_inner(tool, args))
            }"""
            plan.require(body.split() == wrapper.split(), "review call delegation")
            start = source.index("\n    fn call_inner(") + 1
            body = re.split(r"\n    (?:pub )?fn ", source[start:], 1)[0]
            plan.require("require_profile(args.unified, &args.language_version)?;" in body,
                         "missing profile check in call_inner")
        if route == "build":
            # Committed and candidate builds share the guarded lowering path.
            wrapper = """fn build(&self, args: Build) -> Result<Value> {
                let key = self.selection_key(args.package_name.as_deref(), args.snapshot_id.as_deref())?;
                let program = self.state.snapshots.get(&key)
                    .filter(|program| program.unified || program.selection.binding_version.is_some())
                    .ok_or_else(|| missing("unknown committed package"))?;
                #[cfg(feature = "issuer-admission")]
                let _issuer_lock = self.issuer_build(&key, program)?;
                self.build_selected(args, key, program, false)
            }"""
            plan.require(body.split() == wrapper.split()
                         and source.count("self.build_selected(build, catalog_key(program)?, program, true)?") == 1,
                         "review build delegation")
            start = source.index("\n    fn build_selected(") + 1
            body = re.split(r"\n    (?:pub )?fn ", source[start:], 1)[0]
            plan.require("require_profile(program.unified, &program.manifest.language_version)?;" in body,
                         "missing profile check in build_selected")
        plan.require("require_profile(" in body, "missing profile check in " + route)
        checks[route] = source.count("\n", 0, start + body.index("require_profile(")) + 1
        if route == "recover":
            sequence = ["require_profile(", "current.check_retained_functions(program)?",
                        "self.revalidate_catalog(&pending.state)?", "self.store(pending.state)?"]
            offsets = [body.find(step) for step in sequence]
            plan.require(-1 not in offsets and offsets == sorted(offsets), "review recovery admission order")
        if route in ("build", "import_snapshot_expected"):
            plan.require('"verification_status": "unchecked"' in body, "review changed artifact status")
    gate = source.split("fn require_profile(", 1)[1].split("\n}", 1)[0]
    plan.require('if !cfg!(any(test, feature = "unified-conformance"))' in gate
                 and "CALLABLE_EFFECTS_LANGUAGE_VERSION" in gate and "AG-3" in gate,
                 "review changed production gate")
    return checks


def check_pins(pins):
    for value in pins.values():
        pin(value)
    current(pins["candidate"])
    header = git("cat-file", "commit", pins["candidate"]).split(b"\n\n", 1)[0]
    parents = [line[7:].decode() for line in header.splitlines() if line.startswith(b"parent ")]
    plan.require(pins["candidate"] == pins["pr_head"] or parents == [pins["main"], pins["pr_head"]],
                 "candidate is neither the PR head nor its pinned test merge")
    return parents


def report(args):
    pins = {k: getattr(args, k) for k in ("candidate", "main", "pr_head")}
    parents = check_pins(pins)
    contains_main = args.main in git("merge-base", "--all", args.main, args.pr_head).decode().split()
    files = set(git("ls-tree", "-r", "--name-only", "-z", args.candidate).decode().split("\0"))
    digests = {}

    def read(path):
        raw = git("cat-file", "blob", args.candidate + ":" + path)
        digests[path] = hashlib.sha256(raw).hexdigest()
        return raw

    workflow = str(WORKFLOW)
    ledger = "draft/reports/implementation-073-075-readiness.md"
    followup = "review/2026-12-15-unified-trace-follow-up.md"
    release = "draft/adr/079-release-only-package-migration.md"
    projection = [SERVER + f + ".rs" for f in (
        "publication", "publication_storage", "live_publication", "dependency_upgrade", "transaction_tests",
        "proof_receipts", "proof_platform", "proof_certificates", "verification_runs", "unified_native")]
    controls = [TESTS + f for f in ("unified_adoption_e2e.py", "unified_readiness.rs", "unified_transitive_e2e.py",
                                    "unified_duplicates_e2e.py", "verification_reuse_target.py")]
    codec = "draft/build/library/tests/unified_profile.rs"
    live_named = ["draft/reports/implementation-073-075-live-named." + ext for ext in ("md", "json")]
    live_named += ["tools/bootstrap/check_live_named_catalog.py", TESTS + "fixtures/framing_readiness.json",
                   SERVER + "inspection.rs", TESTS + "unified_named_writers_e2e.py"]
    if TESTS + "fixtures/bootstrap_spg_framing/package.json" in files:
        live_named += [TESTS + "current_framing_catalog_e2e.py", TESTS + "framing_contract_pins.py"]
        live_named += sorted(path for path in files if path.startswith((
            "draft/packages/bootstrap_spg_framing/", "draft/packages/profiles/linux-framing/")))
    if TESTS + "fixtures/darwin_publication.json" in files:
        live_named += ["tools/bootstrap/current_darwin_providers.py", TESTS + "fixtures/darwin_publication.json",
                       "tools/bootstrap/darwin_io_0_3_0_evidence.json", "tools/bootstrap/darwin_file_local.py"]
        live_named += sorted(path for path in files if path.startswith("draft/packages/profiles/darwin/"))
    if TESTS + "fixtures/libm_publication.json" in files:
        live_named += ["tools/bootstrap/current_libm_provider.py", TESTS + "fixtures/libm_publication.json"]
    if TESTS + "fixtures/core_publication.json" in files:
        live_named += ["tools/bootstrap/current_core_providers.py", TESTS + "fixtures/core_publication.json"]
        live_named += sorted(path for path in files if path.startswith("draft/packages/profiles/linux-core/"))
    if TESTS + "fixtures/bootstrap_rust_compiller/package.json" in files:
        live_named += [TESTS + "current_compiler_catalog_e2e.py", TESTS + "fixtures/compiler_publication.json"]
        live_named += sorted(path for path in files if path.startswith("draft/packages/bootstrap_rust_compiller/"))
    if TESTS + "fixtures/bootstrap_scalar_stdio/package.json" in files:
        live_named += [TESTS + "current_stdio_catalog_e2e.py", TESTS + "fixtures/stdio_proofs.json"]
        live_named += sorted(path for path in files if path.startswith("draft/packages/bootstrap_scalar_stdio/"))
    sums = ["draft/reports/implementation-073-075-parametric-sums.md",
            "draft/reports/implementation-073-075-sum-calls.md",
            "draft/reports/implementation-073-075-sum-calls.json",
            "tools/bootstrap/check_sum_calls.py", "draft/src/library/named_function_text/sum_call.rs",
            SERVER + "sum_call.rs", SERVER + "obligations.rs",
            "draft/reports/implementation-073-075-ast-vocabulary.json",
            "tools/bootstrap/check_ast_vocabulary.py", "tools/bootstrap/check_parametric_sums.py",
            "draft/src/library/named_function_text/parametric_sum.rs", SERVER + "structural_result.rs",
            SERVER + "callable_source.rs", SERVER + "changes.rs"]
    references = {
        "AG-1": [PROFILE, "plan-adr.md"],
        "AG-2": [SNAPSHOT, "tools/check_unified_coverage.py", SERVER + "named_catalog.rs", *live_named, *sums],
        "AG-3": [SERVER + "lib.rs", "draft/adr/implementation-073-075-ast.md", *controls[:2], *live_named, *sums],
        "AG-4": projection + controls,
        "AG-5": [codec, release, TESTS + "mcp_upgrade_e2e.py"],
        "AG-6": [DOCS[1], "draft/build/library/proto/storage.proto", *projection, *controls, *live_named],
        "AG-7": [VECTORS, "tools/check_unified_vectors.py", "draft/build/library/tests/support/unified_vectors.rs"],
        "AG-8": [PROFILE, COMPARISON],
        "AG-9": DOCS,
        "U139": [workflow, release, ledger, "tools/unified_roster_receipt.py",
                 TESTS + "current_linux_publication_roster.py", TESTS + "unified_candidate_receipt_e2e.py"],
        "U140": [workflow, "tools/check_required_ci.py", "tools/unified_ci_capture.py"],
        "U141": ["review/2026-12-15-adr-073-075-semantic-audit.md", followup],
        "U142": ["review/2026-12-15-adr-073-075-security-audit.md", followup, *projection, *controls],
        "U143": [followup, *controls],
        "U144": [PROFILE, ledger, *live_named],
        "U145": [workflow],
        "U146": [ledger, "plan-adr.md"],
        "U147": [PROFILE, "plan-adr.md", "tools/check_plans.py", "tools/check_unified_acceptance.py"],
    }
    criteria = checklist(read("plan-adr.md").decode(), read(PROFILE).decode())
    for key, item in criteria.items():
        item["review_inputs"] = references[key]
        for path in references[key]:
            if path not in digests:
                read(path)
    import yaml
    try:
        errors = validate(yaml.load(read(str(WORKFLOW)), Loader=yaml.BaseLoader))
        jobs = actions.required_jobs(read)
    except yaml.YAMLError as exc:
        raise ValueError("invalid CI workflow") from exc
    plan.require(not errors, str(errors))
    plan.require(read(VECTORS) == (json.dumps(vectors(), indent=2, sort_keys=True) + "\n").encode(),
                 "fixed Python vectors differ")
    output = dict(schema="llmlang-unified-preflight/v1", pins=pins, parents=parents,
                  pr_contains_main=contains_main, ci=None, roster=None, sha256=digests,
                  criteria=criteria,
                  packages=inventory(files, read), profile_check_lines=source_checks(read(SERVER + "lib.rs").decode()),
                  docs_changed=git("diff", "--name-only", args.main, args.pr_head, "--", *DOCS).decode().splitlines(),
                  python_vectors_match=True, required_ci_policy_matches=True, expected_actions_jobs=jobs,
                  decision="draft", final_matrix_run=False, adoption_authorized=False)
    markers = subprocess.run(["git", "grep", "-nEI", r'TODO|FIXME|todo!|unimplemented!|\bstub\b', args.candidate,
                              "--", "draft/src/server", "draft/src/library"], cwd=ROOT, capture_output=True,
                             env={**os.environ, "GIT_NO_REPLACE_OBJECTS": "1"})
    plan.require(markers.returncode in (0, 1), "marker scan failed")
    output["marker_locations"] = [line.split(":", 1)[1].split(":", 2)[:2]
                                  for line in markers.stdout.decode().splitlines()]
    witness_args = (args.roster_witness, args.roster_witness_sha256, args.server_sha256)
    if any(x is not None for x in witness_args):
        plan.require(args.roster and all(witness_args), "pair roster, witness and conformance binary pins")
    for key in ("ci", "roster"):
        path, digest = getattr(args, key), getattr(args, key + "_sha256")
        plan.require((path is None) == (digest is None), "pair input and checksum for " + key)
        if path is None:
            continue
        raw = path.read_bytes()
        if key == "ci":
            output[key] = ci_capture(raw, digest, pins, parents, contains_main, read)
        else:
            plan.require(hashlib.sha256(raw).hexdigest() == digest and __debug__, "invalid roster digest or -O")
            sys.path.insert(0, str(ROOT / TESTS))
            from current_linux_publication_roster import attach_candidates, source_roster
            data = json.loads(raw, object_pairs_hook=unique)
            output[key] = roster_summary(data, source_roster(), attach_candidates)
            if data["schema"] == receipt.SCHEMA:
                plan.require(all(witness_args), "candidate roster needs pinned cold observations")
                observed = args.roster_witness.read_bytes()
                plan.require(receipt.sha(observed) == args.roster_witness_sha256, "wrong cold witness digest")
                tree = git("rev-parse", args.candidate + "^{tree}").decode().strip()
                summary = receipt.verify(data, json.loads(observed, object_pairs_hook=unique), pins, parents,
                                         tree, receipt.sha(read(receipt.LOCK)), args.server_sha256)
                output[key].update(summary, witness_sha256=args.roster_witness_sha256)
            else:
                plan.require(not any(witness_args), "a v1 comparison cannot bind candidate evidence")
            output[key]["sha256"] = digest
    current(args.candidate)
    return output


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("candidate", "pr-head", "main"):
        parser.add_argument("--" + key, required=True)
    for key in ("ci", "roster"):
        parser.add_argument("--" + key, type=Path)
        parser.add_argument("--" + key + "-sha256")
    parser.add_argument("--roster-witness", type=Path)
    parser.add_argument("--roster-witness-sha256")
    parser.add_argument("--server-sha256")
    args = parser.parse_args()
    try:
        print(json.dumps(report(args), sort_keys=True, indent=2))
    except (OSError, ValueError, KeyError, TypeError, IndexError, AttributeError, AssertionError,
            ImportError, subprocess.CalledProcessError) as error:
        parser.error(str(error))
    return 1  # Every structural preflight still requires independent evidence.


if __name__ == "__main__":
    raise SystemExit(main())
