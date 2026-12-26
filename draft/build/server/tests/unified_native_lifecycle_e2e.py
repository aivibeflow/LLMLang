"""Exact staged native providers across MCP verification, replacement and restart."""

from copy import deepcopy
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

from mcp_e2e import local, scope
from native_candidate_e2e import digest
from unified_callback_repin_e2e import LINUX, PLAIN, bind, fn
from unified_cycle_e2e import apply, publish
from unified_duplicates_e2e import create, session
from unified_record_callback_repin_e2e import record_case

REQUEST = dict(target="linux-x86_64", artifact_kind="c_shared", optimize=False)
ABI = "linux-x86_64-sysv"


def run(*args):
    subprocess.run(args, check=True, timeout=20)


def provider(directory, form, delta, symbol="adapt"):
    source = directory / "adapter.c"
    source.write_text(
        "typedef struct { int x,y; } Pair;"
        f" Pair {symbol}(Pair (*cb)(Pair), Pair p) {{ Pair q=cb(p); q.y+={delta}; return q; }}"
        f" int scale(int n) {{ return n*3+{delta}; }}"
    )
    if form == "static":
        path = directory / "libpair.a"
        path.unlink(missing_ok=True)
        obj = directory / "adapter.o"
        run("cc", "-fPIC", "-c", source, "-o", obj)
        run("ar", "rcs", path, obj)
    else:
        path = directory / "libpair.so"
        run("cc", "-shared", "-fPIC", source, "-o", path)
    return path


def scalar(c, policy):
    slot = dict(library="pair", type=policy)
    signature = "(value: I32) -> I32"
    w = apply(
        c,
        create(c, "scalar"),
        "scalar",
        PLAIN,
        dict(op="put_import", **slot),
        fn(
            "foreign",
            signature,
            dict(foreign=dict(slot, symbol="scale", callingConvention="C")),
            local("plain"),
            **LINUX,
        ),
        dict(
            op="put_interface",
            id="api",
            name="scalar.scale",
            signature=signature,
            public_contract=local("plain"),
        ),
        bind("", "api", "foreign", LINUX),
        dict(op="put_export", interface=local("api"), declaration=dict(abi=ABI, symbol="llmlang_c_scale")),
    )
    inputs = c.call("verify_workspace", dict(scope(w), native_candidate=REQUEST))["native_candidate"][
        "build_inputs"
    ]
    publish(c, w)
    return inputs


def witness(directory, built, expected):
    source = directory / "scalar.c"
    source.write_text(f"int main(void){{return llmlang_c_scale(7)!={expected};}}")
    binary = directory / "scalar"
    run("cc", "-Werror", "-include", built["header"], source, built["artifact"], "-o", binary)
    run(binary)


def check(binary, state, store, form):
    directory = state / "native-libraries/linux-x86_64"
    state.mkdir(mode=0o700)
    directory.mkdir(parents=True)
    policy = form + "_library_only"
    provider(directory, "shared" if form == "static" else "static", 90)
    selected = provider(directory, form, 0)
    original = selected.read_bytes()
    args = dict(REQUEST, package_name="client")
    with session(binary, state, store) as c:

        def retry(w):
            selected.unlink()
            failed = c.call("verify_workspace", scope(w), succeeds=False)
            assert (
                failed["code"] == "VerificationFailed" and "native provider dependency" in failed["message"]
            ), failed
            provider(directory, form, 1)
            err = c.call("commit_workspace", scope(w), succeeds=False)
            assert (
                err["code"] == "VerificationFailed" and "native provider selection changed" in err["message"]
            ), err
            selected.write_bytes(original)

        built, exercise = record_case(c, state, policy, retry)
        inputs = built["build_inputs"]
        scalar_inputs = scalar(c, policy)
        for data in [inputs, scalar_inputs]:
            (receipt,) = data["native_resolutions"]
            assert receipt["identity"] == digest(selected) and receipt["type"] == policy
            assert receipt["linkage"] == form and receipt["provenance"] == "staged"
            assert receipt["abi"] == receipt["contract"]["target_abi"] == ABI
            assert receipt["contract"]["calling_convention"] == "C"
        assert receipt["contract"]["parameters"][0]["placement"] == {"registers": ["rdi"]}
        (record,) = inputs["native_resolutions"]
        assert record["layouts"] and record["record_callbacks"] and list(record["owners"]) == ["vendor"]
        (callback,) = record["contract"]["callbacks"]
        assert callback["slot"] == {"parameter": 0} and callback["contract"]["result"]["byte_size"] == 8
        assert len(inputs["refinement_contexts"]) == 2
    with session(binary, state, store) as c:
        scalar_args = dict(REQUEST, package_name="scalar")
        scaled = c.call("build_package", dict(scalar_args, expected_build_inputs=scalar_inputs))
        witness(directory, scaled, 21)
        fresh = c.call(
            "build_package", dict(args, expected_build_inputs=inputs, expected_native_resolutions=[record])
        )
        assert (
            fresh["build_inputs"] == inputs
            and fresh["verification_context"]["foreign_assumptions"] == "ASSUMED"
        )
        exercise(fresh, 30)
        if form == "shared":
            (companion,) = fresh["native_providers"]
            assert digest(companion["artifact"]) == record["identity"]
        else:
            assert not fresh.get("native_providers")
        outputs = [fresh["artifact"], fresh["header"], scaled["artifact"], scaled["header"]]
        outputs.extend(p["artifact"] for p in fresh.get("native_providers", []))
        previous = [digest(path) for path in outputs]

        def reject(arguments, code="MissingDependency"):
            err = c.call("build_package", arguments, succeeds=False)
            assert err["code"] == code, err
            assert [digest(path) for path in outputs] == previous

        for field, value in [
            ("owners", {}),
            ("type", "shared_library_first"),
            ("abi", "macos-aarch64-c"),
            ("layouts", {}),
            ("record_callbacks", {}),
            ("provenance", "system"),
            ("assumed_contract_hash", "0" * 64),
        ]:
            reject(dict(args, expected_native_resolutions=[dict(record, **{field: value})]))
        wrong = deepcopy(record)
        wrong["contract"]["callbacks"][0]["contract"]["calling_convention"] = "stdcall"
        reject(dict(args, expected_native_resolutions=[wrong]))
        reject(dict(args, target="macos-aarch64"), "UnsupportedProfile")
        selected.unlink()
        reject(args, "BuildFailed")
        provider(directory, form, 0, "other")
        reject(args, "BuildFailed")
        wrong_machine = bytearray(original)
        header = wrong_machine.index(b"\x7fELF")
        wrong_machine[header + 18 : header + 20] = (183).to_bytes(2, "little")  # EM_AARCH64
        selected.write_bytes(wrong_machine)
        reject(args, "BuildFailed")
        selected.write_bytes(b"invalid")
        reject(args, "BuildFailed")
        provider(directory, form, 1)
        reject(dict(args, expected_native_resolutions=[record]))
        reject(dict(args, expected_build_inputs=inputs))
        reject(dict(scalar_args, expected_build_inputs=scalar_inputs))
        exercise(fresh, 30)
        witness(directory, scaled, 21)
        changed = c.call("build_package", args)
        assert changed["build_inputs"]["refinement_contexts"] != inputs["refinement_contexts"]
        assert changed["native_resolutions"] == [dict(record, identity=digest(selected))]
        exercise(changed, 31)
        witness(directory, c.call("build_package", scalar_args), 22)
        selected.write_bytes(original)
        exercise(c.call("build_package", dict(args, expected_build_inputs=inputs)), 30)
    print(store, form, "passed")


if __name__ == "__main__":
    with TemporaryDirectory() as work:
        for store in ["file", "sqlite"]:
            for form in ["static", "shared"]:
                check(Path(sys.argv[1]).resolve(), Path(work) / (store + form), store, form)
