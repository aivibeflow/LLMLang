"""Rebuild ADR-076 projections in separate stores per maintained selection."""
import argparse
import json
from pathlib import Path
import shutil
import sys
from tempfile import TemporaryDirectory

DRAFT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(DRAFT.parent / "tools/bootstrap"))
from rebuild_function_features import INDEX, hashes, rebuild, require, session, snapshot


def replay(binary, output, selections):
    report = json.loads((output / "report.json").read_bytes())
    for store in ("file", "sqlite"):
        with TemporaryDirectory() as tmp:
            work = Path(tmp)
            state = work / "state"
            with session(binary, state, store) as client:
                for source, version in selections:
                    name = source.name
                    staged = work / name
                    shutil.copytree(source, staged)
                    data = (output / name / INDEX).read_bytes()
                    old = staged / INDEX
                    # Corrupt wire and a well-formed sidecar for a different
                    # selection must both fail before publishing any rows.
                    other = next(key for key in report if key != name)
                    bad = [data[:-1], (output / other / INDEX).read_bytes()]
                    if old.exists() and old.read_bytes() != data:
                        bad.append(old.read_bytes())
                    for forged in bad:
                        old.write_bytes(forged)
                        error = client.call("import_package", dict(path=str(staged)), succeeds=False)
                        require("function feature index" in error["message"], error)
                    old.write_bytes(data)
                    pub = client.call("import_package", dict(path=str(staged)))
                    actual = snapshot(client, state, pub, version, hashes(source))
                    require(actual == (data, report[name]), f"cold replay differs for {name}")
                    print(store, name, len(bad), "refusals and exact restore", flush=True)


def check_publications(binary, inputs):
    # Check the shipped bytes as well as recovery. A syntactically valid
    # index for the wrong version must fail even before resolving imports.
    with TemporaryDirectory() as tmp:
        work = Path(tmp)
        for store in ("file", "sqlite"):
            with session(binary, work / store, store) as client:
                for i, (source, (version, generated)) in enumerate(inputs.items()):
                    staged = work / (store + str(i))
                    shutil.copytree(source, staged)
                    index = staged / INDEX
                    data = index.read_bytes()
                    require(data == generated.read_bytes(), f"reissue {source / INDEX}")
                    require(data.count(version.encode()) == 1, f"expected single version in {index}")
                    index.write_bytes(data.replace(version.encode(), b"0" * 64))
                    error = client.call("import_package", dict(path=str(staged)), succeeds=False)
                    require("function feature index" in error["message"], error)
                    require(client.call("inspect_spg", {})["packages"] == [], "failed import wrote state")
                print(store, len(inputs), "wrong versions refused", flush=True)


def main():
    manifest = json.loads(Path(__file__).with_name("fixtures").joinpath("maintained_feature_profiles.json").read_bytes())
    profiles, pins = manifest["profiles"], manifest["pins"]
    roots = {str(item.parent.relative_to(DRAFT)) for base in ("examples", "packages")
             for item in (DRAFT / base).rglob("package.pb") if (item.parent / "functions.dump").is_file()}
    require(set(pins) == set().union(*profiles.values()) == roots, "maintained publication inventory changed")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--profile", choices=profiles, action="append")
    parser.add_argument("--check", action="store_true",
                        help="compare shipped sidecars with an existing rebuild and test stale versions")
    args = parser.parse_args()
    checked = {}
    for profile in args.profile or profiles:
        selections = [(DRAFT / path, pins[path]) for path in profiles[profile]]
        directory = args.output / profile
        if args.check:
            for source, version in selections:
                generated = directory / source.name / INDEX
                if source in checked:
                    require(checked[source][1].read_bytes() == generated.read_bytes(),
                            f"inconsistent shared index for {source}")
                checked[source] = version, generated
        else:
            rebuild(args.server.resolve(), selections, directory)
            replay(args.server.resolve(), directory, selections)
    if args.check:
        check_publications(args.server.resolve(), checked)


if __name__ == "__main__":
    main()
