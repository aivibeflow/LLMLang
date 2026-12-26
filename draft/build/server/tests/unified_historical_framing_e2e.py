"""Replay the unchanged historical attempts and the separate admitted byte programs."""

import argparse
import json
from pathlib import Path
from tempfile import TemporaryDirectory

import unified_byte_builder_e2e as builder
import unified_byte_program_e2e as transform
from unified_archived_body_boundaries_e2e import FRAMES, providers, refuse
from unified_framing_vector_e2e import (
    BUILD, FRAMING, SHA, apply, clean_git_package, create, raw, session, source,
)


def historical(binary, work):
    # This catalog supplies the three reviewed vector interfaces. It is
    # deliberately not a substitute for the full historical File catalog.
    command = "4ed2e20c22700e7f68553dc7c4360d8fc218a4fb8ff84046a30732d891db97bc"
    expected = {**FRAMES, command: "unified scalar signatures require USize",
                SHA: "unsupported checked byte program syntax",
                builder.IDENTITY: "vector concatenation requires Linux x86-64 scope"}
    assert len(expected) == 8
    with session(binary, work / "original") as client:
        _, _, requirements, _ = providers(client)
        project = apply(client, create(client, FRAMING), "providers", requirements)
        for pin, diagnostic in expected.items():
            row, signature, body = source(FRAMING, pin)
            assert row["providedContractHash"] == "64c403697f350a26eb0975dfcc435f150dc1d4912fc338804b7edb936caa2509"
            refuse(client, project, FRAMING, pin, signature, body, row, "original", diagnostic)


def active(binary, work, module):
    with session(binary, work / "author") as client:
        result = module.author(client)
        packages, records = ([result[0]], result[1]) if module is transform else result[:2]
        target = {**BUILD, "package_name": FRAMING, "optimize": False}
        inputs = client.call("build_package", target)["build_inputs"]
    paths = [clean_git_package(work / p["package_name"], p) for p in packages]
    with session(binary, work / "cold") as client:
        for path, package in zip(paths, packages, strict=True):
            restored = client.call("import_package", {"path": str(path)})
            assert restored["version_hash"] == package["version_hash"] and restored["imports"] == package["imports"]
        assert raw(client, FRAMING) == records
        rebuilt = client.call("build_package", {**target, "expected_build_inputs": inputs})
        assert rebuilt["build_inputs"] == inputs
        module.witness(work, rebuilt, 0)
        return {"records": records, "inputs": inputs}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--evidence", type=Path)
    args = parser.parse_args()
    server = args.binary.resolve(strict=True)
    with TemporaryDirectory() as directory:
        root = Path(directory)
        historical(server, root)
        report = {name: active(server, root / name, module)
                  for name, module in (("digest", transform), ("builder", builder))}
        # Compare modern BodyHashes with the two exact archived projections.
        # The builder moved to a new scope and calls a new implementation.
        snapshot = Path(__file__).with_name("fixtures") / "package_equivalence_snapshot.json"
        rows = {r["impl_hash"]: r for r in json.loads(snapshot.read_bytes())["rows"]}
        shared = report["digest"]["records"].keys() & report["builder"]["records"].keys()
        digest, = shared
        assert digest != SHA
        assert report["digest"]["records"][digest]["bodyHash"] == rows[SHA]["body_hash"]
        assert report["builder"]["records"][digest] == report["digest"]["records"][digest]
        identity, = report["builder"]["records"].keys() - shared
        caller = report["builder"]["records"][identity]
        assert digest in caller["canonicalBody"] and SHA not in caller["canonicalBody"]
        assert caller["bodyHash"] != rows[builder.IDENTITY]["body_hash"]
        if args.evidence:
            args.evidence.write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
        print("Cold Linux O0 byte transform and builder witnesses passed.")
