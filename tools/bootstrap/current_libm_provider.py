"""Check the independent Linux libm publication or author it through ordinary MCP."""

import argparse
from collections import Counter
from pathlib import Path

import active_size_closure as active
from current_core_providers import CORE, catalog, io, package_tables, read, save

VERSION = "a8d5a70d86c5d6d0570a61fd490a5e162ecbf9cfc1adb94796917dffa4313a27"
REPORT = io.ROOT / "draft/build/server/tests/fixtures/libm_publication.json"
REVIEW = io.ROOT / "draft/reports/implementation-080-composed.json"


def check_publication(pub):
    assert pub["package_name"] == "libm" and pub["version_hash"] == VERSION
    assert pub["imports"] == {}


def inspect(client, path, identity):
    tables = package_tables(client, "libm")
    archived = catalog.linux.roster.archived_function_rows(path)
    catalog.linux.roster.check_source_identities(tables, identity, archived)
    evidence = read(REVIEW)["numerical"]
    pins = evidence["pins"]
    assert len(pins) == len(archived) == 121 and set(pins.values()) == archived.keys()
    assert not tables["imports"]
    version, = tables["versions"].values()
    assert version["versionHash"] == VERSION
    bindings = tables["bindings"].values()
    assert len(bindings) == 143 and all(b["versionHash"] == VERSION for b in bindings)
    selected = {b["implHash"] for b in bindings}
    assert len(selected) == 113 and selected <= archived.keys()
    ops, ids, _, keep, *_ = active.numerical_plan()
    assert keep == pins.keys()
    names = {o["id"]: o["name"] for o in ops if o["op"] == "put_interface"}
    expected = Counter((names[b["interface"]["local"]], pins[ids[b["implementation"]["local"]]],
                        b["arch"], b["os"]) for b in ops if b["op"] == "bind")
    assert expected == Counter((tables["interfaces"][b["interfaceHash"]]["name"], b["implHash"],
                                b["arch"], b["os"]) for b in bindings)
    obligations = tables["verification_obligations"]
    runs = tables["verification_runs"].values()
    latest = {r["obligationHash"]: r["status"] for r in sorted(runs, key=lambda r: int(r["checkedAt"]))}
    assert latest.keys() == obligations.keys() and set(latest.values()) == {"VERIFIED"}
    assert all(r["status"] in ("UNKNOWN", "VERIFIED") for r in runs)
    # The composed measurement precedes the checked-integer classifier.
    # Bind the live feature projection independently and reproduce the
    # measured archive fingerprint with only its original sidecar digest.
    files = io.archive_files(path)
    assert files["function_features.pb"] == read(REPORT)["files"]["function_features.pb"]
    historical = {k: v for k, v in files.items() if k not in io.HISTORY_FILES}
    historical["function_features.pb"] = "55c9d00a424485666fc6393092dffb595c8a68db783070f185358cd5e18dc47f"
    assert catalog.fingerprint(historical) == read(REVIEW)["combined"]["packages"]["libm"]["semantic_files"]
    assert all(o["callerImplHash"] in archived and ("calleeImplHash" not in o or o["calleeImplHash"] in archived)
               for o in obligations.values())
    return dict(version=VERSION, imports={}, identity=identity,
                files=io.archive_files(path), semantic=catalog.semantics(path),
                tables={k: catalog.fingerprint(v) for k, v in tables.items() if k != "verification_runs"},
                obligations=Counter(o["kind"] for o in obligations.values()),
                runs=Counter(r["status"] for r in runs), toolchains=sorted({r["toolchainDigest"] for r in runs}))


def author(server, work, action):
    with active.frames.graph_session(server, work / "state", "sqlite") as client:
        if action == "numbers":
            active.numbers(client, work)
        elif action == "resume":
            active.verify_numbers(client, work)
        result = read(work / "libm.json")
        pub = result.pop("publication")
        check_publication(pub)
        assert result == read(REVIEW)["numerical"]
        print("Checking Linux build", flush=True)
        built = io.build(client, pub, False)
        path = Path(pub["package_path"])
        row = catalog.check_rows(client, dict(pub, package_path=path), built)
        inputs = row["build_inputs"]
        assert len(row["selected"]) == 113 and not inputs["resolved_dependencies"]
        assert built["verification_status"] == "unchecked"
        folder = work / "native"
        folder.mkdir(exist_ok=True)
        active.f80.oracle(built, folder)
        active.families.small_oracle(built, folder, owner="libm")
        identity = {k: inputs[k] for k in ("language_version", "language_component_registry_digest")}
        receipt = inspect(client, path, identity)
        receipt.update(build=catalog.fingerprint(inputs), generated=inputs["generated_source_sha256"])
        assert receipt["build"] == read(REVIEW)["combined"]["packages"]["libm"]["build_inputs"]
        save(work / "receipt.json", receipt)
        if REPORT.exists():
            expected = read(REPORT)
            for key in ("files", "runs"):
                expected.pop(key)
                receipt.pop(key)
            assert receipt == expected


def restore(server, work):
    expected = read(REPORT)
    for store in ("file", "sqlite"):
        path = io.clean_git_package(work / store, dict(package_name="libm", package_path=CORE / "libm"))
        with active.frames.graph_session(server, work / store / "state", store) as client:
            assert client.call("inspect_spg", {})["packages"] == []
            pub = client.call("import_package", dict(path=str(path)))
            check_publication(pub)
            receipt = inspect(client, path, expected["identity"])
            assert receipt == {k: v for k, v in expected.items() if k not in ("build", "generated")}
            print(store, VERSION, receipt["obligations"], receipt["runs"], flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("action", choices=("restore", "numbers", "resume", "build"), default="restore", nargs="?")
    args = parser.parse_args()
    if not __debug__:
        parser.error("requires Python assertions")
    server = args.server.resolve(strict=True)
    work = args.work.resolve()
    work.mkdir(exist_ok=args.action in ("resume", "build"))
    if args.action == "restore":
        restore(server, work)
    else:
        author(server, work, args.action)
