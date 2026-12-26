"""Replay multiple caller-owned copies into the same native aggregate callback."""
from copy import deepcopy
from pathlib import Path
import shutil
import sys
from tempfile import TemporaryDirectory

from unified_callback_repin_e2e import inputs
from native_candidate_e2e import digest
from unified_record_callback_repin_e2e import setup_record, opened, pin
from unified_native_lifecycle_e2e import (
    LINUX, ABI, REQUEST, apply, bind, fn, local, provider, publish, run, scope, session,
)

BUILD = dict(REQUEST, package_name="client")


def author(c, policy):
    app, record, operand, thunk, plain, first, body, original = setup_record(c, policy)
    ops = []
    for mode in ("shared", "exclusive", "owned"):
        param = operand if mode == "owned" else '{"borrow":"' + mode + '","type":' + operand + '}'
        sig = f"unsafe (n: {param}) -> {operand}"
        value = "n" if mode == "owned" else "*n"
        text = "{ return unsafe { vendor::adapt(" + thunk + ", " + value + ") }; }"
        api = mode + "api"
        ops.extend([
            fn(mode, sig, text, plain, **LINUX),
            dict(op="put_interface", id=api, name="client." + mode, signature=sig, public_contract=plain),
            bind("", api, mode, LINUX),
            dict(op="put_export", interface=local(api),
                 declaration=dict(abi=ABI, symbol="llmlang_c_" + mode)),
        ])
    w = apply(c, app, "entries", *ops)
    return w, record, first["identities"], body, original


def checked(c, w, entries, record, path, form, opt):
    result = c.call("verify_workspace", dict(scope(w), native_candidate=dict(REQUEST, optimize=opt)))
    assert result["report"]["ok"]
    candidate = result["native_candidate"]
    assert candidate["foreign_assumptions"] == "ASSUMED"
    data = candidate["build_inputs"]
    (native,) = data["native_resolutions"]
    assert native["identity"] == digest(path) and native["type"] == form + "_library_only"
    assert len(data["refinement_contexts"]) == 4
    pub = result["publication_projection"]
    view = pub["build_closures"]["targets"]["x86_64-linux"]
    assert view["capability_graph"]["digest"] == data["capability_graph_digest"]
    assert "lang.indirect_call" in view["lifecycle_feature_requirements"]
    assert set(native["record_callbacks"]) == set(entries.values())
    assert set(native["record_reads"]) == {entries["shared"], entries["exclusive"]}
    layout = native["layouts"][record]
    assert layout["target_abi_profile"] == dict(abi=ABI, version=1)
    geometry = layout["layout_descriptor"]
    assert geometry["field_offsets"] == [0, 4] and geometry["size"] == 8
    (slot,) = native["contract"]["callbacks"]
    ty = f'Structure<{record}:{layout["layout_hash"]}>'
    assert slot["spelling"] == f"CFunction<{ty},{ty}>"
    abi = slot["contract"]
    assert abi["calling_convention"] == "C" and abi["target_abi"] == ABI
    assert abi["parameters"][0]["layout"]["geometry"] == abi["result"]["layout"]["geometry"] == geometry
    assert abi["parameters"][0]["placement"] == {"registers": ["rdi"]}
    assert abi["result"]["placement"] == {"registers": ["rax"]}
    checks = result["dependency_upgrade"]["checks"]
    assert all(row["status"] == "VERIFIED" for row in checks)
    (callback,) = [r for r in checks if r["qualified_interface"] == "vendor.compute"]
    retained = callback["retained_callback"]["inputs"]
    assert retained["registry"] == data["language_component_registry_digest"]
    assert retained["kind"] == "owned_record" and retained["layout"]
    assert retained["requirement"]["function_signature_hash"] == callback["function_signature_hash"]
    assert retained["requirement"]["required_contract_hash"] == callback["required_contract_hash"]
    edges = {r["caller_impl_hash"]: r for r in checks if r["qualified_interface"] == "vendor.adapt"}
    # The private signature carrier is checked in the workspace only.
    assert len(edges) == 4 and len(pub["projection"]["implementations"]) == 5
    for mode, caller in entries.items():
        proof = edges[caller]["implementation_proof"]
        assert proof["checked_callback"]["abi"] == slot
        selected = proof["native_resolution"]
        assert selected["record_callbacks"] == {caller: native["record_callbacks"][caller]}
        assert selected["record_callbacks"][caller]["0"]["impl_hash"] == retained["caller"]
        if mode == "owned":
            assert "record_reads" not in selected
            continue
        (plan,) = native["record_reads"][caller]
        assert selected["record_reads"] == {caller: [plan]}
        assert plan == dict(parameter=0, mode=mode, record=record, layout=layout["layout_hash"],
                            size=8, alignment=4, lifetime="copy_before_foreign_call",
                            alias="disjoint" if mode == "exclusive" else "shared_reads")
    return data, callback


def execute(c, directory, data, record, expected):
    opt = data["optimize"]
    built = c.call("build_package", dict(BUILD, optimize=opt, expected_build_inputs=data))
    assert built["build_inputs"] == data
    source = directory / "consumer.c"
    source.write_text(f"""
typedef struct llmlang_record_{record} Pair;
static int wrong(Pair x) {{ return x.llmlang_field_x!=30 || x.llmlang_field_y!={expected}; }}
int main(void) {{
    Pair x={{17,30}};
    return wrong(llmlang_c_shared(&x)) || wrong(llmlang_c_exclusive(&x)) ||
           wrong(llmlang_c_owned(x)) || x.llmlang_field_x!=17 || x.llmlang_field_y!=30;
}}
""")
    run("cc", "-O3" if opt else "-O0", "-Werror", "-include", built["header"], source,
        built["artifact"], "-o", directory / "consumer")
    run(directory / "consumer")
    return built


def exercise(binary, root, store, form):
    state = root / "author"
    state.mkdir(mode=0o700)
    directory = state / "native-libraries/linux-x86_64"
    directory.mkdir(parents=True)
    provider(directory, "static" if form == "shared" else "shared", 90)
    path = provider(directory, form, 0)
    with session(binary, state, store) as c:
        w, record, ids, body, original = author(c, form + "_library_only")
        entries = {mode: w["identities"][mode] for mode in ("shared", "exclusive", "owned")}
        old, before = checked(c, w, entries, record, path, form, False)
        client = publish(c, w)
        execute(c, directory, old, record, 17)
        updated = apply(c, opened(c, "vendor"), "replacement", body("y"),
                        dict(op="bind", interface=ids["compute"], implementation=local("transform"),
                             expected_implementation=ids["transform"]))
        vendor = publish(c, updated)
        assert original["version_hash"] != vendor["version_hash"]
        candidate = apply(c, opened(c, "client"), "repin", pin(vendor))
        new, after = checked(c, candidate, entries, record, path, form, False)
        latest = publish(c, candidate)
        assert latest["version_hash"] == client["version_hash"] and latest["imports"] != client["imports"]
        assert before["retained_callback"] == after["retained_callback"]
        assert before["refinement_proof"] == after["refinement_proof"]
        assert before["implementation_proof"] != after["implementation_proof"]
        assert before["impl_hash"] != after["impl_hash"]
        assert old["refinement_contexts"] != new["refinement_contexts"]
        assert old["native_resolutions"][0]["contract"] == new["native_resolutions"][0]["contract"]
        built = execute(c, directory, new, record, 30)
        saved = digest(built["artifact"])

        def reject(**options):
            error = c.call("build_package", dict(BUILD, **options), succeeds=False)
            assert error["code"] in ("MissingDependency", "BuildFailed", "ValidationFailed"), error
            assert digest(built["artifact"]) == saved

        reject(expected_build_inputs=dict(new, refinement_contexts=old["refinement_contexts"]))
        reject(expected_native_resolutions=[])
        reject(expected_native_resolutions=old["native_resolutions"])
        for field in ("record_reads", "record_callbacks"):
            bad = deepcopy(new["native_resolutions"])
            plans = bad[0][field]
            plans["ab" * 32] = plans.pop(entries["shared"])
            reject(expected_native_resolutions=bad)
        wrong = deepcopy(new)
        wrong["native_resolutions"][0]["contract"]["callbacks"][0]["contract"]["calling_convention"] = "stdcall"
        reject(expected_build_inputs=wrong)
        wrong = deepcopy(new["native_resolutions"])
        wrong[0]["layouts"][record]["layout_descriptor"]["field_offsets"].reverse()
        reject(expected_native_resolutions=wrong)
        wrong = deepcopy(new["native_resolutions"])
        wrong[0]["contract"]["callbacks"][0]["contract"]["parameters"][0]["placement"] = {"registers": ["rsi"]}
        reject(expected_native_resolutions=wrong)
        reject(expected_build_inputs=dict(new, capability_graph_digest="00" * 32))
        original_bytes = path.read_bytes()
        path.unlink()
        reject()
        provider(directory, form, 4)
        reject(expected_build_inputs=new)
        changed, proof = checked(c, opened(c, "client"), entries, record, path, form, True)
        assert proof["retained_callback"] == after["retained_callback"]
        assert changed["refinement_contexts"] != new["refinement_contexts"]
        assert changed["native_resolutions"][0]["identity"] != new["native_resolutions"][0]["identity"]
        execute(c, directory, changed, record, 34)
        print(store, form, "repinned", latest["version_hash"], flush=True)

    for backend in ("file", "sqlite"):
        cold = root / backend
        cold.mkdir(mode=0o700)
        dest = cold / "native-libraries/linux-x86_64"
        dest.mkdir(parents=True)
        (dest / path.name).write_bytes(original_bytes)
        with session(binary, cold, backend) as fresh:
            for pub in (vendor, latest):
                restored = fresh.call("import_package", dict(path=pub["package_path"]))
                assert inputs(restored) == inputs(pub)
            execute(fresh, dest, new, record, 30)
            shutil.copyfile(path, dest / path.name)
            execute(fresh, dest, changed, record, 34)
            print(backend, form, "recovered", flush=True)


if __name__ == "__main__":
    for backend, linkage in (("file", "static"), ("sqlite", "shared")):
        with TemporaryDirectory() as d:
            exercise(Path(sys.argv[1]).resolve(), Path(d), backend, linkage)
