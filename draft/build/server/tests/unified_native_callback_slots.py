"""Replay both linkage policies for one callback symbol across clean MCP stores."""

from copy import deepcopy
from pathlib import Path
import shutil
import sys
from tempfile import TemporaryDirectory

from unified_callback_repin_e2e import MAC, inputs, opened
from unified_native_inventory_e2e import VERSION, report
from unified_native_lifecycle_e2e import (
    ABI, LINUX, PLAIN, REQUEST, apply, bind, create, digest, fn, local, publish, run, scope, session,
)

SIG = "unsafe (cb: CFunction<I32,I32>, n: I32) -> I32"
BUILD = dict(REQUEST, package_name="routes")


def install(directory, form, delta):
    source = directory / "dispatch.c"
    source.write_text(f"int dispatch(int (*cb)(int), int n){{return cb(n)+{delta};}}")
    if form == "static":
        path = directory / "libinventory_fixture.a"
        obj = directory / "dispatch.o"
        run("cc", "-fPIC", "-c", source, "-o", obj)
        run("ar", "rcs", path, obj)
        return path, report(path, "static_archive")
    path = directory / "libinventory_fixture.so"
    run("cc", "-shared", "-fPIC", source, "-o", path)
    return path, report(path, "shared_library")


def author(c, preference="only", prefix=""):
    ops = [PLAIN]
    for form in ("static", "shared"):
        slot = dict(library="inventory_fixture", type=form + "_library_" + preference)
        api = form + "api"
        ops.extend([
            dict(op="put_import", **slot, version=VERSION),
            fn(form, SIG, dict(foreign=dict(slot, symbol="dispatch", callingConvention="C")),
               local("plain"), **LINUX),
            dict(op="put_interface", id=api, name="routes." + prefix + form, signature=SIG,
                 public_contract=local("plain")),
            bind("", api, form, LINUX),
            dict(op="put_export", interface=local(api),
                 declaration=dict(abi=ABI, symbol="llmlang_c_" + form)),
        ])
    apple = dict(library="apple_dispatch", type="shared_library_only")
    ops.extend([
        dict(op="put_import", **apple),
        fn("apple", SIG, dict(foreign=dict(apple, symbol="dispatch", callingConvention="C")),
           local("plain"), **MAC),
        bind("", "staticapi", "apple", MAC),
    ])
    return apply(c, create(c, "routes"), "mixed", *ops)


def prove(c, w, optimized, paths):
    result = c.call("verify_workspace", dict(scope(w), native_candidate=dict(REQUEST, optimize=optimized)))
    candidate = result["native_candidate"]
    assert result["report"]["ok"] and candidate["foreign_assumptions"] == "ASSUMED"
    data = candidate["build_inputs"]
    assert len(data["native_resolutions"]) == 2
    receipts = {r["linkage"]: r for r in data["native_resolutions"]}
    for form, (artifact, metadata) in paths.items():
        r = receipts[form]
        assert r["symbol"] == "dispatch" and r["type"] == form + "_library_only"
        assert r["version"] == VERSION and r["metadata_sha256"] == digest(metadata)
        assert r["identity"] == digest(artifact) and r["abi"] == ABI
        (cb,) = r["contract"]["callbacks"]
        assert cb["contract"]["calling_convention"] == "C" and cb["contract"]["target_abi"] == ABI
    return result["publication_projection"], data


def execute(c, directory, data, opt, expected):
    built = c.call("build_package", dict(BUILD, optimize=opt, expected_build_inputs=data))
    assert built["build_inputs"] == data
    source = directory / "caller.c"
    source.write_text("static int twice(int x){return 2*x;} int main(void){"
                      f"return llmlang_c_static(twice,10)!=23 || llmlang_c_shared(twice,10)!={expected};}}")
    run("cc", "-Werror", "-O3" if opt else "-O0", "-include", built["header"], source,
        built["artifact"], "-o", directory / "caller")
    run(directory / "caller")
    return built


def exercise(binary, root, store):
    state = root / "author"
    state.mkdir(mode=0o700)
    directory = state / "native-libraries/linux-x86_64"
    directory.mkdir(parents=True)
    paths = dict(static=install(directory, "static", 3), shared=install(directory, "shared", 7))
    with session(binary, state, store) as c:
        w = author(c)
        projection, old = prove(c, w, False, paths)
        targets = projection["build_closures"]["targets"]
        ids = w["identities"]
        assert len(projection["projection"]["bindings"]) == 3
        for key, names in (("x86_64-linux", ["static", "shared"]), ("aarch64-macos", ["apple"])):
            view = targets[key]["semantic_rows"]["routes[candidate]"]
            assert view["functions"] == sorted(ids[n] for n in names)
            assert view["imports"] == sorted(
                "apple_dispatch:shared_library_only" if n == "apple" else "inventory_fixture:" + n + "_library_only"
                for n in names)
        published = publish(c, w)
        built = execute(c, directory, old, False, 27)
        before = digest(built["artifact"])

        def reject(**args):
            error = c.call("build_package", dict(BUILD, **args), succeeds=False)
            assert error["code"] in ("BuildFailed", "MissingDependency", "ValidationFailed"), error
            assert digest(built["artifact"]) == before

        receipts = old["native_resolutions"]
        for i in range(2):
            reject(expected_native_resolutions=receipts[i:i + 1])
            for field in ("abi", "identity", "type", "metadata_sha256"):
                bad = deepcopy(receipts)
                bad[i][field] = "stale"
                reject(expected_native_resolutions=bad)
            wrong = deepcopy(old)
            wrong["native_resolutions"][i]["contract"]["callbacks"][0]["contract"]["calling_convention"] = "stdcall"
            reject(expected_build_inputs=wrong)
        reject(optimize=True, expected_build_inputs=old)
        for pair in paths.values():
            # Even a semantically identical version assertion has exact bytes.
            metadata = pair[1]
            raw = metadata.read_bytes()
            metadata.write_bytes(raw + b"\n")
            reject(expected_native_resolutions=receipts)
            reject(expected_build_inputs=old)
            metadata.write_bytes(raw)
            for path in pair:
                saved = path.read_bytes()
                path.unlink()
                reject()
                path.write_bytes(saved)
        paths["shared"] = install(directory, "shared", 11)
        reject(expected_build_inputs=old)
        reject(expected_native_resolutions=receipts)
        latest = {}
        for opt in (False, True):
            projection2, data = prove(c, opened(c, "routes"), opt, paths)
            assert projection2 == projection
            assert data["native_resolutions"] != receipts and data["version_hash"] == old["version_hash"]
            original = {r["linkage"]: r for r in receipts}
            current = {r["linkage"]: r for r in data["native_resolutions"]}
            assert original["static"] == current["static"]
            assert original["shared"]["identity"] != current["shared"]["identity"]
            assert original["shared"]["contract"] == current["shared"]["contract"]
            latest[opt] = data
            execute(c, directory, data, opt, 31)

    cold = root / "cold"
    cold.mkdir(mode=0o700)
    dest = cold / "native-libraries/linux-x86_64"
    dest.mkdir(parents=True)
    with session(binary, cold, store) as c:
        imported = c.call("import_package", dict(path=published["package_path"]))
        assert inputs(imported) == inputs(published)
        c.call("build_package", dict(BUILD, expected_build_inputs=latest[False]), succeeds=False)
        cold_paths = {}
        for form, pair in paths.items():
            cold_paths[form] = [dest / p.name for p in pair]
            for path in pair:
                shutil.copyfile(path, dest / path.name)
        for opt, data in latest.items():
            restored, checked = prove(c, opened(c, "routes"), opt, cold_paths)
            assert restored == projection and checked == data
            execute(c, dest, data, opt, 31)
        print(store, published["version_hash"], [r["identity"] for r in data["native_resolutions"]])


if __name__ == "__main__":
    for backend in ("file", "sqlite"):
        with TemporaryDirectory() as tmp:
            exercise(Path(sys.argv[1]).resolve(), Path(tmp), backend)
