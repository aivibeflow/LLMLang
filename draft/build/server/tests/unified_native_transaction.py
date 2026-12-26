"""A rejected commit must not forget a verified native selection on restart."""

from copy import deepcopy
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from unified_aggregate_receipt import (
    ABI, BUILD, REQUEST, apply, author, digest, execute, inputs, opened, provider,
    publish, run, scope, session,
)


def graph(c):
    return c.call("inspect_spg", dict(package_name="client", mode="raw"))["tables"]


def draft(c, work):
    return c.call("inspect_spg", dict(workspace_id=work["workspace_id"], mode="raw"))["tables"]


def proofs(result):
    rows = result["dependency_upgrade"]["checks"]
    assert all(row["status"] == "VERIFIED" for row in rows)
    (callback,) = (r for r in rows if r["qualified_interface"] == "vendor.compute")
    native = {r["caller_impl_hash"]: r["implementation_proof"] for r in rows
              if r["qualified_interface"] == "vendor.adapt"}
    return callback, native


def check(binary, state, store, form):
    state.mkdir(mode=0o700)
    directory = state / "native-libraries/linux-x86_64"
    directory.mkdir(parents=True)
    provider(directory, "static" if form == "shared" else "shared", 90)
    selected = provider(directory, form, 0)
    with session(binary, state, store) as c:
        w, record, _, _, _ = author(c, form + "_library_only")
        ids = w["identities"]
        published = publish(c, w)
        baseline = graph(c)
        assert baseline["verification_obligations"]
        work = opened(c, "client")
        request = scope(work)
        # Deliberately omit native_candidate. The dependency gate has
        # already selected the provider and the caller-specific plans.
        verified = c.call("verify_workspace", request)
        assert verified["report"]["ok"] and "native_candidate" not in verified
        old, edges = proofs(verified)
        assert all(p["native_resolution"]["identity"] == digest(selected) for p in edges.values())
        checkpoint = draft(c, work)
        selected.unlink()
        error = c.call("commit_workspace", request, succeeds=False)
        assert error["code"] == "VerificationFailed" and "native provider dependency" in error["message"], error
        assert error["verification"]["dependency_upgrade"]["failures"]
        assert graph(c) == baseline and draft(c, work) == checkpoint
        print(store, form, "failed commit preserved publication")

    provider(directory, form, 4)
    with session(binary, state, store) as c:
        error = c.call("commit_workspace", request, succeeds=False)
        assert error["code"] == "VerificationFailed" and "native provider selection changed" in error["message"], error
        assert graph(c) == baseline and draft(c, work) == checkpoint
        assert c.call("inspect_workspace", {"workspace_id": work["workspace_id"]}) == work
        first = c.call("verify_workspace", dict(request, native_candidate=REQUEST))
        fresh, changed = proofs(first)
        assert old["retained_callback"] == fresh["retained_callback"]
        assert old["refinement_proof"] == fresh["refinement_proof"]
        assert old["implementation_proof"] == fresh["implementation_proof"]
        assert edges.keys() == changed.keys()
        for caller, proof in edges.items():
            assert proof["query_hash"] != changed[caller]["query_hash"]
            assert proof["obligation_hash"] == changed[caller]["obligation_hash"]
        checkpoint = draft(c, work)
        previous = first["native_candidate"]["build_inputs"]
        assert "metadata_sha256" not in previous["native_resolutions"][0]
        meta = Path(str(selected) + ".native.json")
        meta.write_text(json.dumps(dict(
            library="pair", abi=ABI, identity=digest(selected), provenance="staged",
            form="static_archive" if form == "static" else "shared_library", version="v1")))
        error = c.call("commit_workspace", request, succeeds=False)
        assert error["code"] == "VerificationFailed" and "native candidate inputs changed" in error["message"], error
        assert graph(c) == baseline and draft(c, work) == checkpoint
        print(store, form, "stale metadata refused")

    with session(binary, state, store) as c:
        darwin = dict(REQUEST, target="macos-aarch64")
        denied = c.call("verify_workspace", dict(request, native_candidate=darwin), succeeds=False)
        assert denied["code"] == "UnsupportedProfile", denied
        denied = c.call("commit_workspace", request, succeeds=False)
        assert denied["code"] == "VerificationFailed" and "native candidate inputs changed" in denied["message"]
        assert graph(c) == baseline and draft(c, work) == checkpoint
        # An explicit recheck admits the new bytes and their precise version report.
        result = c.call("verify_workspace", dict(request, native_candidate=REQUEST))
        current = result["native_candidate"]["build_inputs"]
        (receipt,) = current["native_resolutions"]
        assert receipt["metadata_sha256"] == digest(meta)
        assert receipt["identity"] == previous["native_resolutions"][0]["identity"]
        assert current["refinement_contexts"] != previous["refinement_contexts"]
        assert inputs(publish(c, work)) == inputs(published)
        built = execute(c, directory, current, record, 21)
        saved = digest(built["artifact"])
        stale = c.call("build_package", dict(BUILD, expected_build_inputs=previous), succeeds=False)
        assert stale["code"] == "MissingDependency" and digest(built["artifact"]) == saved

        # Change only the C export selection. The workspace still verifies
        # the private body, but a build must drop its read and callback plans.
        baseline = graph(c)
        edit = opened(c, "client")
        prepared = c.call("verify_workspace", dict(scope(edit), native_candidate=REQUEST))
        assert prepared["native_candidate"]["build_inputs"] == current
        revised = apply(c, edit, "drop_shared_export", dict(op="remove_export", interface=ids["sharedapi"]))
        assert c.call("commit_workspace", scope(edit), succeeds=False)["code"] == "StaleRevision"
        assert graph(c) == baseline
        verify = dict(scope(revised), native_candidate=dict(REQUEST, optimize=True))
        # A changed draft must still authenticate the stored base. Deliberately
        # damage only this fixture's index, then restore its exact bytes.
        index = Path(published["package_path"]) / "function_features.pb"
        saved_index = index.read_bytes()
        try:
            index.write_bytes(saved_index + b"\x00")
            invalid = c.call("verify_workspace", verify, succeeds=False)
            assert invalid["code"] == "ValidationFailed" and "function feature index" in invalid["message"]
        finally:
            index.write_bytes(saved_index)
        assert graph(c) == baseline
        updated = c.call("verify_workspace", verify)
        new = updated["native_candidate"]["build_inputs"]
        (actual,) = new["native_resolutions"]
        for field in ("record_reads", "record_callbacks"):
            assert ids["shared"] in receipt[field]
            assert actual[field] == {k: v for k, v in receipt[field].items() if k != ids["shared"]}
        publish(c, revised)
        for field in ("record_reads", "record_callbacks"):
            bad = deepcopy(new)
            bad["native_resolutions"][0][field] = receipt[field]
            error = c.call("build_package", dict(BUILD, optimize=True, expected_build_inputs=bad), succeeds=False)
            assert error["code"] == "MissingDependency" and digest(built["artifact"]) == saved
        optimized = c.call("build_package", dict(BUILD, optimize=True, expected_build_inputs=new))
        assert "llmlang_c_shared" not in Path(optimized["header"]).read_text()
        source = directory / "reduced.c"
        source.write_text(f"""
typedef struct llmlang_record_{record} Pair;
static int wrong(Pair p) {{ return p.llmlang_field_x!=30 || p.llmlang_field_y!=21; }}
int main(void) {{
    Pair input={{17,30}};
    return wrong(llmlang_c_owned(input)) || wrong(llmlang_c_exclusive(&input)) ||
           input.llmlang_field_x!=17 || input.llmlang_field_y!=30;
}}
""")
        run("cc", "-O3", "-Werror", "-include", optimized["header"], source,
            optimized["artifact"], "-o", directory / "reduced")
        run(directory / "reduced")
        print(store, form, "committed", new["version_hash"])


if __name__ == "__main__":
    for backend, linkage in (("file", "static"), ("sqlite", "shared")):
        with TemporaryDirectory() as tmp:
            check(Path(sys.argv[1]).resolve(), Path(tmp) / "state", backend, linkage)
