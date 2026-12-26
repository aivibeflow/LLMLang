"""Ordinary builds must distinguish an absent provider from failed discovery."""

from pathlib import Path
import sys
from tempfile import TemporaryDirectory

from mcp_e2e import local
from native_candidate_e2e import digest
from unified_callback_repin_e2e import LINUX, PLAIN, bind, fn
from unified_cycle_e2e import apply, publish
from unified_duplicates_e2e import create, session
from unified_lifecycle_repin_e2e import pin
from unified_native_inventory_e2e import report
from unified_native_lifecycle_e2e import ABI, REQUEST, run
from unified_native_callback_slots import SIG, VERSION, author, install


def client(c, routes, form):
    name = "prefer_" + form
    required = dict(op="put_interface", id="required", name="routes." + name,
                    signature=SIG, public_contract=local("plain"))
    w = apply(c, create(c, "consumer"), "requirements", PLAIN, pin(routes), required)
    plain = local("plain")
    w = apply(
        c, w, "caller", PLAIN,
        fn("relay", SIG, f"{{ return unsafe {{ routes::{name}(cb, n) }}; }}", plain, **LINUX),
        dict(op="put_interface", id="api", name="consumer.forward", signature=SIG, public_contract=plain),
        bind("", "api", "relay", LINUX),
        dict(op="put_export", interface=local("api"),
             declaration=dict(abi=ABI, symbol="llmlang_c_forward")),
    )
    publish(c, w)


def witness(directory, built, expected):
    source = directory / "consumer.c"
    source.write_text("static int triple(int n){return n*3;} int main(void){"
                      f"return llmlang_c_forward(triple,7)!={expected};}}")
    run("cc", "-Werror", "-include", built["header"], source, built["artifact"], "-o", directory / "run")
    run(directory / "run")


def check(binary, state, store, form):
    state.mkdir(mode=0o700)
    directory = state / "native-libraries/linux-x86_64"
    directory.mkdir(parents=True)
    other = "static" if form == "shared" else "shared"
    alternate, other_meta = install(directory, other, 9)
    preferred, metadata = install(directory, form, 0)
    policy = form + "_library_first"
    args = dict(REQUEST, package_name="consumer")
    with session(binary, state, store) as c:
        routes = publish(c, author(c, "first", prefix="prefer_"))
        client(c, routes, form)
        first = c.call("build_package", args)
        witness(directory, first, 21)
        inputs = first["build_inputs"]
        receipt, = inputs["native_resolutions"]
        assert receipt["owners"] == {"routes": routes["version_hash"]}
        assert receipt["metadata_sha256"] == digest(metadata) and receipt["version"] == VERSION
        assert receipt["linkage"] == form and receipt["identity"] == digest(preferred)
        assert receipt["type"] == policy and receipt["contract"]["target_abi"] == ABI

    replay = dict(args, expected_build_inputs=inputs)
    with session(binary, state, store) as c:
        witness(directory, c.call("build_package", replay), 21)
        # Keep the alternate valid and the exact metadata current. A
        # target-incompatible selected file must never trigger fallback.
        original = preferred.read_bytes()
        kind = "static_archive" if form == "static" else "shared_library"
        outputs = [first["artifact"], first["header"]]
        outputs.extend(p["artifact"] for p in first.get("native_providers", []))
        previous = list(map(digest, outputs))
        run("elfedit", "--output-osabi", "FreeBSD", preferred)
        report(preferred, kind)
        error = c.call("build_package", args, succeeds=False)
        assert error["code"] == "BuildFailed" and "ABI" in error["message"], error
        assert previous == list(map(digest, outputs))
        run("elfedit", "--output-osabi", "GNU", preferred)
        report(preferred, kind)
        assert c.call("build_package", replay, succeeds=False)["code"] == "MissingDependency"
        gnu = c.call("build_package", args)
        assert gnu["build_inputs"]["bindings"] == inputs["bindings"]
        current, = gnu["native_resolutions"]
        assert current["identity"] == digest(preferred) and current["metadata_sha256"] == digest(metadata)
        assert current["linkage"] == form and current["contract"] == receipt["contract"]
        assert current["owners"] == receipt["owners"] and current["impl_hash"] == receipt["impl_hash"]
        witness(directory, c.call("build_package", dict(args, expected_build_inputs=gnu["build_inputs"])), 21)
        preferred.write_bytes(original)
        report(preferred, kind)
        witness(directory, c.call("build_package", replay), 21)
        saved = preferred.with_suffix(".saved")
        preferred.rename(saved)
        assert c.call("build_package", replay, succeeds=False)["code"] == "MissingDependency"
        fallback = c.call("build_package", args)
        witness(directory, fallback, 30)
        selected, = fallback["native_resolutions"]
        assert selected["type"] == policy and selected["abi"] == ABI
        assert selected["linkage"] == other and selected["identity"] == digest(alternate)
        assert selected["metadata_sha256"] == digest(other_meta) and selected["version"] == VERSION
        assert selected["owners"] == receipt["owners"] and selected["contract"] == receipt["contract"]
        fallback_replay = dict(args, expected_build_inputs=fallback["build_inputs"])
        witness(directory, c.call("build_package", fallback_replay), 30)
        files = [fallback["artifact"], fallback["header"]]
        files.extend(p["artifact"] for p in fallback.get("native_providers", []))
        before = [digest(p) for p in files]
        # A loop, dangling link or directory target differs from
        # removal, including under a privileged runner.
        for target in (preferred.name, "missing-provider", "."):
            preferred.symlink_to(target)
            for request in (args, fallback_replay):
                error = c.call("build_package", request, succeeds=False)
                assert error["code"] == "BuildFailed" and preferred.name in error["message"], error
                assert before == [digest(p) for p in files]
            preferred.unlink()
        preferred.symlink_to(saved.name)
        witness(directory, c.call("build_package", replay), 21)
        preferred.unlink()
        saved.rename(preferred)
        assert c.call("build_package", fallback_replay, succeeds=False)["code"] == "MissingDependency"
        witness(directory, c.call("build_package", replay), 21)
    print(store, policy, "passed")


if __name__ == "__main__":
    with TemporaryDirectory() as work:
        for store in ("file", "sqlite"):
            for form in ("shared", "static"):
                check(Path(sys.argv[1]).resolve(), Path(work) / (store + form), store, form)
