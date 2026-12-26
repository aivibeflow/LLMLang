"""Interleave two native workspace publications and recover the exact winning selection."""

import json
from pathlib import Path
import shutil
import sys
from tempfile import TemporaryDirectory

from unified_aggregate_receipt import (
    ABI, BUILD, REQUEST, apply, author, checked, digest, execute, inputs, opened,
    provider, publish, scope, session,
)
from unified_native_transaction import draft, graph


def files(pub, state=None):
    path = (state / "packages" / pub["package_name"] / "@unified"
            if state is not None else Path(pub["package_path"]))
    return {file.name: digest(file) for file in path.iterdir() if file.is_file()}


def stale(c, rival, saved, live, pub, hashes):
    for method in ("verify_workspace", "commit_workspace"):
        error = c.call(method, scope(rival), succeeds=False)
        assert error["code"] == "Conflict" and "superseded" in error["message"], error
        assert draft(c, rival) == saved
        assert graph(c) == live and files(pub) == hashes


def exercise(binary, root, store, form):
    state = root / "author"
    state.mkdir(mode=0o700)
    directory = state / "native-libraries/linux-x86_64"
    directory.mkdir(parents=True)
    provider(directory, "shared" if form == "static" else "static", 90)
    path = provider(directory, form, 0)
    with session(binary, state, store) as c:
        w, record, _, _, vendor = author(c, form + "_library_only")
        ids = w["identities"]
        entries = {mode: ids[mode] for mode in ("shared", "exclusive", "owned")}
        original = publish(c, w)
        first = graph(c)
        original_files = files(original)
        assert "function_features.pb" in original_files
        assert first["verification_obligations"]
        rival = opened(c, "client")
        writer = opened(c, "client")
        assert rival["workspace_id"] != writer["workspace_id"]
        assert draft(c, rival) == draft(c, writer)
        old, proof = checked(c, rival, entries, record, path, form, False)
        saved = draft(c, rival)
        execute(c, directory, old, record, 17)
        edit = apply(c, writer, "narrow", dict(op="remove_export", interface=ids["sharedapi"]))
        request = dict(scope(edit), native_candidate=REQUEST)
        prior = c.call("verify_workspace", request)["native_candidate"]["build_inputs"]
        (plan,) = prior["native_resolutions"]
        assert set(plan["record_reads"]) == {ids["exclusive"]}
        assert set(plan["record_callbacks"]) == {ids["exclusive"], ids["owned"]}
        provider(directory, form, 4)
        meta = Path(str(path) + ".native.json")
        meta.write_text(json.dumps(dict(
            library="pair", abi=ABI, identity=digest(path), provenance="staged", version="v2",
            form="static_archive" if form == "static" else "shared_library")))
        denied = c.call("commit_workspace", scope(edit), succeeds=False)
        assert denied["code"] == "VerificationFailed" and "native candidate inputs changed" in denied["message"]
        assert graph(c) == first and files(original) == original_files and draft(c, rival) == saved
        print(store, form, "rollback")

    with session(binary, state, store) as c:
        # Neither verified workspace can silently select the new provider.
        for candidate in (rival, edit):
            error = c.call("commit_workspace", scope(candidate), succeeds=False)
            assert error["code"] == "VerificationFailed" and "native candidate inputs changed" in error["message"]
            assert graph(c) == first and files(original) == original_files
        winner = c.call("verify_workspace", request)["native_candidate"]["build_inputs"]
        (resolution,) = winner["native_resolutions"]
        assert resolution["identity"] == digest(path) != plan["identity"]
        assert resolution["metadata_sha256"] == digest(meta)
        for key in ("record_callbacks", "record_reads", "contract", "layouts"):
            assert plan[key] == resolution[key]
        assert winner["refinement_contexts"] != prior["refinement_contexts"]
        narrowed = publish(c, edit)
        assert narrowed["version_hash"] != original["version_hash"]
        live, hashes = graph(c), files(narrowed)
        assert hashes["function_features.pb"] != original_files["function_features.pb"]
        stale(c, rival, saved, live, narrowed, hashes)
        print(store, form, "winner", narrowed["version_hash"])

    with session(binary, state, store) as c:
        stale(c, rival, saved, live, narrowed, hashes)
        built = c.call("build_package", dict(BUILD, expected_build_inputs=winner))
        assert built["build_inputs"] == winner and "llmlang_c_shared" not in Path(built["header"]).read_text()
        # Reopen at the active base and reapply the rival's intended export.
        rebased = apply(c, opened(c, "client"), "restore", dict(
            op="put_export", interface=ids["sharedapi"],
            declaration=dict(abi=ABI, symbol="llmlang_c_shared")))
        current, fresh = checked(c, rebased, entries, record, path, form, True)
        for key in ("retained_callback", "refinement_proof", "implementation_proof"):
            assert fresh[key] == proof[key]
        (final,) = current["native_resolutions"]
        for key in ("record_callbacks", "record_reads", "contract", "layouts"):
            assert final[key] == old["native_resolutions"][0][key]
        latest = publish(c, rebased)
        assert inputs(latest) == inputs(original)
        restored, restored_files = graph(c), files(latest)
        assert restored["verification_obligations"] == first["verification_obligations"]
        assert restored_files["function_features.pb"] == original_files["function_features.pb"]
        execute(c, directory, current, record, 21)

    with session(binary, state, store) as c:
        # Returning to the same VersionHash must not resurrect the old workspace.
        stale(c, rival, saved, restored, latest, restored_files)
        error = c.call("build_package", dict(BUILD, expected_build_inputs=old), succeeds=False)
        assert error["code"] == "MissingDependency"

    cold = root / "cold"
    cold.mkdir(mode=0o700)
    dest = cold / "native-libraries/linux-x86_64"
    dest.mkdir(parents=True)
    for file in (path, meta):
        shutil.copyfile(file, dest / file.name)
    other = "sqlite" if store == "file" else "file"
    with session(binary, cold, other) as c:
        for pub in (vendor, latest):
            imported = c.call("import_package", dict(path=pub["package_path"]))
            assert inputs(imported) == inputs(pub)
            assert files(imported, cold) == files(pub)
        assert graph(c) == restored
        execute(c, dest, current, record, 21)
        print(other, form, "recovered", latest["version_hash"])


if __name__ == "__main__":
    for backend, linkage in (("file", "static"), ("sqlite", "shared")):
        with TemporaryDirectory() as tmp:
            exercise(Path(sys.argv[1]).resolve(), Path(tmp), backend, linkage)
