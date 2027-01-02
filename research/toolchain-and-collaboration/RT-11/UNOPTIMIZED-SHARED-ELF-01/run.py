"""Observe ordinary C shared builds and isolate explicit compiler path inputs."""
from argparse import ArgumentParser
from importlib.util import module_from_spec, spec_from_file_location
from pathlib import Path
from tempfile import TemporaryDirectory
from unittest.mock import patch
import json
import os
import shlex
from shutil import copytree
import subprocess
import sys

from elf import compare, digest, inspect, literal_source_locations

HERE = Path(__file__).resolve().parent
RT11 = Path("research/toolchain-and-collaboration/RT-11")
DELIVERY = RT11 / "NORMAL-DELIVERY-BOUNDARY-01"
BASE = "ad8b3581c1f4bf499921d878af320ab6bb0d26ca"
DELIVERY_COMMIT = "8b162e7541b5c85ab3c05909d80cb536e8c660c5"
ELF_TOOLS = {
    "cc": "a23ecab8ff08f09ad8c80602c2c5df7f49e09c25905cb8975902e101bf72635f",
    "ld": "d2766988b6a1b1d1518cdc09242e726d1f24e151e16410ada3092b11ffd9081b",
    "readelf": "4a387d80a70e6e97ef940a666fab59d5c38e7cf19ff907192fa983cb8505a7de",
}


def pinned(checkout, relative, commit):
    data = subprocess.check_output(["git", "-C", checkout, "show", f"{commit}:{relative}"])
    assert data == (checkout / relative).read_bytes()
    return digest(data)


def read_inputs(args):
    paths = [DELIVERY / n for n in ("run.py", "replay-37.json", "replay-91.json")]
    pins = {str(p): pinned(args.checkout, p, DELIVERY_COMMIT) for p in paths}
    spec = spec_from_file_location("prior_delivery", args.checkout / paths[0])
    prior = module_from_spec(spec)
    spec.loader.exec_module(prior)
    old, prior_pins = prior.load(args.checkout)
    pins.update(prior_pins)
    for path in ("draft/src/server/native.rs", "draft/src/server/lib.rs"):
        assert pinned(args.checkout, path, BASE) == pins[path]
    tools = {k: digest(getattr(args, k).read_bytes()) for k in ("server", "boogie", "z3", "rustc", "readelf", "ld", "cc")}
    expected = json.loads((args.checkout / paths[1]).read_bytes())
    assert tools == expected["tool_sha256"] | ELF_TOOLS
    return old, pins, tools, expected


def manifest(root):
    return {str(p.relative_to(root)): digest(p.read_bytes()) for p in sorted(root.rglob("*")) if p.is_file()}


def packages(args, fixture, scratch):
    record_path = args.subject / "subjects.json"
    if args.freeze:
        args.subject.mkdir()
        env = {"BOOGIE": str(args.boogie), "Z3": str(args.z3), "RUSTC": str(args.rustc)}
        with patch.dict(os.environ, env):
            try:
                providers, snapshots, _ = fixture.author(args, scratch)
            finally:
                fixture.shutdown_suite_daemons()
        metadata = {}
        for name, package in (("provider", providers["2"][0]), ("consumer", snapshots[1])):
            dest = args.subject / name
            copytree(package["package_path"], dest)
            metadata[name] = {"snapshot_id": package["snapshot_id"], "files": manifest(dest)}
        record_path.write_text(json.dumps(metadata, indent=2, sort_keys=True) + "\n")
    rows = json.loads(record_path.read_bytes())
    for name, row in rows.items():
        path = args.subject / name
        assert manifest(path) == row["files"]
        row["package_path"] = str(path)
    return rows, digest(record_path.read_bytes())


def ordinary(args, old, scratch, source_digest):
    capture = scratch / "capture"
    capture.mkdir()
    wrapper = scratch / "rustc"
    wrapper.write_text("#!/bin/sh\nexec " + shlex.join([sys.executable, "-B", str(HERE / "capture.py")]) + ' "$@"\n')
    wrapper.chmod(0o700)
    env = {
        "RUSTC": str(wrapper), "BOOGIE": str(args.boogie), "Z3": str(args.z3),
        "LLMLANG_ELF_CAPTURE": str(capture), "LLMLANG_ELF_REAL_RUSTC": str(args.rustc),
    }
    checks = {}
    fixture = old.load_fixture()
    subjects, subject_digest = packages(args, fixture, scratch)
    snapshot = subjects["consumer"]
    try:
        with patch.dict(os.environ, env):
            for tag in ("first", "second"):
                with fixture.server(args.server, scratch / tag) as client:
                    fixture.import_exact(client, subjects["provider"])
                    fixture.import_exact(client, snapshot)
                    for profile, optimized in (("unoptimized", False), ("optimized", True)):
                        idx = len(list(capture.glob("*.json")))
                        result = client.call("build_package", {
                            "snapshot_id": snapshot["snapshot_id"], "target": "linux-x86_64",
                            "artifact_kind": "c_shared", "runtime_profile": "auto", "optimize": optimized,
                        })
                        assert result["verification_status"] == "unchecked" and result["snapshot_id"] == snapshot["snapshot_id"]
                        artifact, header = (Path(result[k]) for k in ("artifact", "header"))
                        obs = json.loads((capture / f"{idx}.json").read_bytes())
                        src = (capture / f"{idx}.rs").read_bytes()
                        assert digest(src) == source_digest
                        assert idx + 1 == len(list(capture.glob("*.json")))
                        checked = old.returned_value(artifact)
                        binary = inspect(artifact, args.readelf)
                        checks[f"{profile}/{tag}"] = (
                            binary, obs | {
                                "literal_source_locations": literal_source_locations(binary, obs["source"]),
                                "source_sha256": digest(src), "native": checked,
                                "header_sha256": digest(header.read_bytes()),
                            }, src,
                        )
            return snapshot["snapshot_id"], subject_digest, checks
    finally:
        fixture.shutdown_suite_daemons()


def detached(args, old, profile, ordinary_case, scratch):
    _, capture, source = ordinary_case
    a, b, moved, out = [scratch / part for part in ("root-a", "root-b", "cwd-other", "output")]
    for directory in (a, b, moved, out):
        directory.mkdir(parents=True)
    for location in (a, b):
        (location / "package.rs").write_bytes(source)
    rows = {}
    controls = (
        ("base", a, a, out / "product.so", None),
        ("repeat", a, a, out / "product.so", None),
        ("source", b, a, out / "product.so", None),
        ("cwd", a, moved, out / "product.so", None),
        ("output", a, a, moved / "product.so", None),
        ("both", b, b, out / "product.so", None),
        ("remap_a", a, a, out / "product.so", a),
        ("remap_b", b, b, out / "product.so", b),
    )
    for label, input_root, cwd, artifact, remap in controls:
        argv = capture["argv"].copy()
        argv[argv.index(capture["source"])] = str(input_root / "package.rs")
        argv[argv.index("-o") + 1] = str(artifact)
        if remap:
            argv += ["--remap-path-prefix", f"{remap}=/llmlang-fixture"]
        subprocess.run([args.rustc, *argv], cwd=cwd, check=True, capture_output=True, timeout=40)
        binary = inspect(artifact, args.readelf)
        literal_path = "/llmlang-fixture/package.rs" if remap else str(input_root / "package.rs")
        rows[f"{profile}/{label}"] = (binary, {
            "argv": argv, "cwd": str(cwd), "native": old.returned_value(artifact), "literal_path": literal_path,
            "literal_source_locations": literal_source_locations(binary, literal_path),
            "source_sha256": digest(source),
        }, source)
    return rows


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, required=True)
    parser.add_argument("--source-out", type=Path, required=True)
    parser.add_argument("--subject", type=Path, required=True)
    parser.add_argument("--freeze", action="store_true")
    for name in ("server", "boogie", "z3", "rustc", "readelf", "ld", "cc"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    args = parser.parse_args()
    saved = args.source_out
    for key, value in vars(args).items():
        if isinstance(value, Path):
            setattr(args, key, value.resolve())
    assert saved.name.endswith(".rs")
    old, pins, tools, expected = read_inputs(args)
    source_digest = expected["result"]["unoptimized"]["compiler"]["source_sha256"]
    with TemporaryDirectory(prefix="llmlang-o0-elf-") as scratch_root:
        scratch = Path(scratch_root).resolve()
        snapshot, subject_digest, ordinary_rows = ordinary(args, old, scratch, source_digest)
        for profile in ("optimized", "unoptimized"):
            a = ordinary_rows[f"{profile}/first"][1]
            b = ordinary_rows[f"{profile}/second"][1]
            normalize = lambda obs: [
                "$SOURCE" if arg == obs["source"] else "$OUTPUT" if i and obs["argv"][i - 1] == "-o" else arg
                for i, arg in enumerate(obs["argv"])
            ]
            assert normalize(a) == normalize(b) and a["header_sha256"] == b["header_sha256"]
        args.source_out.write_bytes(ordinary_rows["unoptimized/first"][2])
        rows = ordinary_rows.copy()
        for profile in ("optimized", "unoptimized"):
            rows.update(detached(args, old, profile, ordinary_rows[f"{profile}/first"], scratch / profile))
        comparisons = {}
        for profile in ("optimized", "unoptimized"):
            for x,y in (("first","second"), ("base","repeat"), ("base","source"), ("base","cwd"),
                        ("base","output"), ("base","both"), ("remap_a","remap_b")):
                comparisons[f"{profile}/{x}:{y}"] = compare(rows[f"{profile}/{x}"][0], rows[f"{profile}/{y}"][0])
        print(json.dumps({
            "baseline": BASE, "prior_delivery_revision": DELIVERY_COMMIT,
            "source_pins": pins, "tool_digests": tools, "tool_versions": {
                key: subprocess.check_output([getattr(args, key), "--version"], text=True).splitlines()[0]
                for key in ("rustc", "readelf", "ld", "cc")
            }, "snapshot": snapshot, "subject_manifest_sha256": subject_digest, "comparisons": comparisons,
            "artifacts": {key: info | {"elf": binary[1]} for key, (binary, info, _) in rows.items()},
        }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
