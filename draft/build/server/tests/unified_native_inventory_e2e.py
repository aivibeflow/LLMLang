"""Exercise pinned NativeArtifact reports and private DT_NEEDED closure over HTTP."""

from copy import deepcopy
import json
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

from mcp_e2e import local, scope
from native_candidate_e2e import digest
from unified_callback_repin_e2e import LINUX, PLAIN, bind, fn
from unified_cycle_e2e import apply, publish
from unified_duplicates_e2e import create, session
from unified_lifecycle_repin_e2e import opened
from unified_native_lifecycle_e2e import ABI, REQUEST, run

VERSION = "release-07"
BUILD = dict(REQUEST, package_name="inventory")


def report(path, form):
    metadata = Path(str(path) + ".native.json")
    metadata.write_text(
        json.dumps(
            dict(
                library="inventory_fixture",
                form=form,
                abi=ABI,
                provenance="staged",
                version=VERSION,
                identity=digest(path),
            )
        )
    )
    return metadata


def chain(directory, delta, broken=False, bare=False, data=False, leaf_osabi=None):
    origin = directory / "$ORIGIN"
    origin.mkdir(exist_ok=True)

    def shared(body, dep=None, root=False):
        src = directory / "fixture.c"
        src.write_text(body)
        path = directory / ("libinventory_fixture.so" if root else "part.so")
        cmd = ["cc", "-fPIC", "-shared", src, "-o", path]
        if dep:
            cmd += ["-Wl,--no-as-needed", dep.name if bare else "$ORIGIN/" + dep.name]
        subprocess.run(cmd, cwd=directory, check=True, timeout=20)
        if dep is None and leaf_osabi:
            run("elfedit", "--output-osabi", leaf_osabi, path)
        if root:
            return path
        file = directory / ("libllmlang_native_" + digest(path) + ".so")
        path.replace(file)
        shutil.copy(file, origin / file.name)
        return file

    leaf = shared(
        "int inventory_leaf=7;"
        if data
        else "int " + ("unrelated" if broken else "inventory_leaf") + f"(int n){{return n+{delta};}}"
    )
    middle = shared(
        "extern int inventory_leaf(int); int inventory_mid(int n){return 2*inventory_leaf(n);}", leaf
    )
    root = shared(
        "extern int inventory_mid(int); int inventory_call(int n){return inventory_mid(n)+5;}", middle, True
    )
    return root, middle, leaf, report(root, "shared_library")


def author(c):
    ops = [PLAIN]
    for name, policy in [("fixed", "static_library_only"), ("loaded", "shared_library_only")]:
        slot = dict(library="inventory_fixture", type=policy)
        signature = "(value: I32) -> I32"
        ops.extend(
            [
                dict(op="put_import", **slot, version=VERSION),
                fn(
                    name,
                    signature,
                    dict(foreign=dict(slot, symbol="inventory_call", callingConvention="C")),
                    local("plain"),
                    **LINUX,
                ),
                dict(
                    op="put_interface",
                    id=name + "api",
                    name="inventory." + name,
                    signature=signature,
                    public_contract=local("plain"),
                ),
                bind("", name + "api", name, LINUX),
                dict(
                    op="put_export",
                    interface=local(name + "api"),
                    declaration=dict(abi=ABI, symbol="llmlang_c_" + name),
                ),
            ]
        )
    return apply(c, create(c, "inventory"), "providers", *ops)


def run_c(directory, built, expected):
    source = directory / "consumer.c"
    source.write_text(f"int main(void){{return llmlang_c_fixed(7)!=21 || llmlang_c_loaded(7)!={expected};}}")
    run("cc", "-Werror", "-include", built["header"], source, built["artifact"], "-o", directory / "run")
    run(directory / "run")


def check(binary, root, store):
    state = root / store
    state.mkdir(mode=0o700)
    directory = state / "native-libraries/linux-x86_64"
    directory.mkdir(parents=True)
    archive = directory / "libinventory_fixture.a"
    source = directory / "fixed.c"
    helper = directory / "helper.c"
    helper.write_text("int inventory_triple(int n){return n*3;}")
    run("cc", "-fPIC", "-c", helper, "-o", directory / "helper.o")
    source.write_text(
        "extern int inventory_triple(int); int inventory_call(int n){return inventory_triple(n);}"
    )
    run("cc", "-fPIC", "-c", source, "-o", directory / "fixed.o")
    run("ar", "rcs", archive, directory / "fixed.o", directory / "helper.o")
    fixed = report(archive, "static_archive")
    main, mid, leaf, metadata = chain(directory, 3)
    with session(binary, state, store) as c:
        w = author(c)
        request = dict(scope(w), native_candidate=REQUEST)
        for path, kind in [(archive, "static_archive"), (main, "shared_library")]:
            original = path.read_bytes()
            run("elfedit", "--output-osabi", "FreeBSD", path)
            report(path, kind)
            rejected = c.call("verify_workspace", request, succeeds=False)
            assert rejected["code"] == "BuildFailed" and "ABI" in rejected["message"], rejected
            path.write_bytes(original)
            report(path, kind)
        prepared = c.call("verify_workspace", request)
        assert prepared["report"]["ok"]
        inputs = prepared["native_candidate"]["build_inputs"]
        selected = {r["linkage"]: r for r in inputs["native_resolutions"]}
        for form, file, meta in [("static", archive, fixed), ("shared", main, metadata)]:
            receipt = selected[form]
            assert receipt["version"] == VERSION and receipt["identity"] == digest(file)
            assert receipt["metadata_sha256"] == digest(meta)
            assert receipt["type"] == form + "_library_only" and receipt["abi"] == ABI
        graph = selected["shared"]["shared_inventory"]
        first, last = ["$ORIGIN/" + p.name for p in [mid, leaf]]
        assert graph["root"]["needed"] == [first, "libc.so.6"] and graph["root"]["required"] == {
            "inventory_mid": "FUNC"
        }
        deps = graph["dependencies"]
        assert set(deps) == {first, last, "libc.so.6", "ld-linux-x86-64.so.2"}
        assert deps["libc.so.6"]["requirements"]["needed"] == ["ld-linux-x86-64.so.2"]
        for name in ["libc.so.6", "ld-linux-x86-64.so.2"]:
            runtime = subprocess.check_output(["cc", "-print-file-name=" + name], text=True).strip()
            assert deps[name]["identity"] == digest(runtime) and deps[name]["provenance"] == "gnu_runtime"
        assert deps[first]["identity"] == digest(mid) and deps[last]["identity"] == digest(leaf)
        assert deps[first]["requirements"]["needed"] == [last, "libc.so.6"]
        assert deps[first]["requirements"]["required"] == {"inventory_leaf": "FUNC"}
    with session(binary, state, store) as c:
        data = leaf.read_bytes()
        leaf.unlink()
        assert c.call("commit_workspace", scope(w), succeeds=False)["code"] == "BuildFailed"
        leaf.write_bytes(data)
        original = metadata.read_bytes()
        metadata.write_bytes(original + b" ")
        assert c.call("commit_workspace", scope(w), succeeds=False)["code"] == "VerificationFailed"
        metadata.write_bytes(original)
        published = publish(c, w)
        assert published["version_hash"] == inputs["version_hash"]
    with session(binary, state, store) as c:
        replay = dict(BUILD, expected_build_inputs=inputs)
        built = c.call("build_package", replay)
        assert built["verification_status"] == "unchecked"
        assert built["verification_context"]["foreign_assumptions"] == "ASSUMED"
        assert {digest(p["artifact"]) for p in built["native_providers"]} == {
            digest(x) for x in [main, mid, leaf]
        }
        paths = [built["artifact"], built["header"]] + [p["artifact"] for p in built["native_providers"]]
        previous = list(map(digest, paths))
        run_c(directory, built, 25)

        def refuse(args=BUILD, code="BuildFailed", reason=""):
            error = c.call("build_package", args, succeeds=False)
            assert error["code"] == code and reason in error["message"], error
            assert previous == list(map(digest, paths))

        for meta in [fixed, metadata]:
            saved = meta.read_bytes()
            meta.unlink()
            refuse()
            for key, value in [
                ("version", "07"),
                ("library", "other"),
                ("provenance", "system"),
                ("form", "other"),
                ("abi", "macos-aarch64-c"),
                ("identity", "0" * 64),
            ]:
                meta.write_text(json.dumps(dict(json.loads(saved), **{key: value})))
                refuse()
            meta.write_bytes(saved)
        for file in [mid, leaf]:
            data = file.read_bytes()
            file.unlink()
            refuse()
            file.write_bytes(data + b"x")
            refuse()
            file.write_bytes(data[:18] + b"\xb7\x00" + data[20:])
            refuse()
            file.write_bytes(data)
        for key in ["identity", "requirements"]:
            stale = deepcopy(selected)
            del stale["shared"]["shared_inventory"]["dependencies"][last][key]
            refuse(dict(BUILD, expected_native_resolutions=list(stale.values())), "MissingDependency")
        saved_archive = archive.read_bytes()
        # The exported member is unchanged. Only its second, required
        # member carries a contradictory OS ABI.
        run("elfedit", "--output-osabi", "FreeBSD", directory / "helper.o")
        run("ar", "rcs", archive, directory / "helper.o")
        report(archive, "static_archive")
        refuse(reason="ELF OS ABI")
        archive.write_bytes(saved_archive)
        report(archive, "static_archive")
        # Rebuild all parents so each content-addressed edge is current.
        chain(directory, 3, leaf_osabi="FreeBSD")
        refuse(reason="Linux-compatible OS ABI")
        chain(directory, 3)
        source.write_text("extern int absent(int); int inventory_call(int n){return absent(n);}")
        run("cc", "-fPIC", "-c", source, "-o", directory / "fixed.o")
        run("ar", "rcs", archive, directory / "fixed.o")
        report(archive, "static_archive")
        refuse(reason="unresolved versioned archive requirements")
        archive.write_bytes(saved_archive)
        report(archive, "static_archive")
        chain(directory, 3, data=True)
        refuse(reason="incompatible or ambiguous requirement")
        chain(directory, 3, broken=True)
        refuse(reason="missing requirement")
        chain(directory, 3, bare=True)
        refuse(reason="unresolved native loader selection")
        main, mid, leaf, metadata = chain(directory, 9)
        refuse(replay, "MissingDependency")
        run_c(directory, built, 25)
        current = opened(c, "inventory")
        checked = c.call("verify_workspace", dict(scope(current), native_candidate=REQUEST))
        replacement = checked["native_candidate"]["build_inputs"]
        assert checked["report"]["ok"] and replacement != inputs
        assert publish(c, current)["version_hash"] == published["version_hash"]
        new = c.call("build_package", dict(BUILD, expected_build_inputs=replacement))
        assert new["version_hash"] == built["version_hash"]
        assert new["verification_context"] != built["verification_context"]
        assert new["build_inputs"]["bindings"] == inputs["bindings"]
        assert {r["impl_hash"] for r in new["native_resolutions"]} == {
            r["impl_hash"] for r in selected.values()
        }
        run_c(directory, new, 37)
        print(
            store,
            "passed",
            published["version_hash"],
            built["verification_context"]["native_resolutions_digest"],
            new["verification_context"]["native_resolutions_digest"],
        )


if __name__ == "__main__":
    with TemporaryDirectory() as work:
        for store in ["file", "sqlite"]:
            check(Path(sys.argv[1]).resolve(), Path(work), store)
