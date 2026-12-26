"""Compare two existing Linux File O0 compiler seals with a new verified publication."""

import argparse
import json
from pathlib import Path
import shutil

from bootstrap_callable_body_e2e import INTERNAL
from bootstrap_checked_unified_seed_e2e import PROFILE
from bootstrap_current_unified_boundary_e2e import (
    archived_function_rows,
    check_source_identities,
    stored_value,
)
from bootstrap_stock_launcher_process_e2e import COMPILER
from current_compiler_selfbuild import FIXTURE, digest, run
from current_compiler_widths_e2e import PACKAGE, RECEIPT, publish_inputs, compose, native


def publish(server, work, base, extended, expected):
    held, path, proof = publish_inputs(server, work)
    assert proof == expected["independent"]
    language = json.loads((base.parent / "build.json").read_bytes())["build_inputs"]
    rows = archived_function_rows(path)
    check_source_identities(held, language, rows)
    original = archived_function_rows(base / "bundle" / COMPILER)
    combined = archived_function_rows(extended / "bundle" / COMPILER)
    assert len(original) == 35 and not rows.keys() & original.keys()
    assert combined == original | rows
    standalone = work / "standalone"
    shutil.copytree(path, standalone / PACKAGE)
    index = dict(
        profile=PROFILE,
        package=dict(path=PACKAGE, package_name=PACKAGE, version_hash=proof["version"], imports={}),
        dependencies=[],
    )
    (standalone / "stage0-bundle.pb").write_bytes(stored_value(index))
    # A fresh valid commit can preserve every semantic pin while changing
    # the persisted verification run records included in the physical seal.
    paths, _, _, result = compose(server, work, held)
    assert result == expected["combined"]
    fresh = shutil.copytree(extended / "bundle", work / "republished")
    previous = fresh / COMPILER

    def inventory(path):
        return {p.name: digest(p.read_bytes()) for p in path.iterdir() if p.is_file()}

    before, after = inventory(previous), inventory(paths[COMPILER])
    assert before.keys() == after.keys()
    changed = {k for k in before if before[k] != after[k]}
    assert changed == {"verification_runs.dump", "verification_runs.index.pb"}, changed
    for key in changed:
        shutil.copyfile(paths[COMPILER] / key, previous / key)
    assert inventory(previous) == after
    print("Republished with new run history", sorted(changed), flush=True)
    return standalone, fresh


def check_receipts(base, extended, expected):
    from current_compiler_catalog_e2e import FIXTURE as PUBLICATION

    baseline = json.loads(FIXTURE.read_bytes())
    assert json.loads((base / "selfbuild.json").read_bytes()) == baseline
    publication = json.loads(PUBLICATION.read_bytes())
    assert publication["version"] == baseline["version"]
    entry = json.loads((extended.parent / "entry.json").read_bytes())
    receipt = json.loads((extended / "receipt.json").read_bytes())
    seed = receipt.pop("seed")
    assert seed == entry["rust_sha256"] == digest((extended.parent / "stage1.rs").read_bytes())
    assert receipt.pop("handoff") == digest((extended / "runtime.json").read_bytes())
    assert receipt == expected
    assert entry["bundle"]["package"]["version_hash"] == expected["combined"]["version"]
    for role, record in expected["members"].items():
        assert entry["members"][COMPILER + "." + role] == record
    for root, owned in ((base, baseline["owned"]), (extended, expected["owned"])):
        assert digest((root / "owned.rs").read_bytes()) == owned
        assert "stage2: runtime.rs owned.rs" in (root / "inputs.d").read_text().splitlines()
    return baseline, publication["rows"]["capacity"]["implementation"]


def exercise(work, base, extended, expected, standalone, fresh):
    baseline, capacity = check_receipts(base, extended, expected)
    old = baseline["version"]
    new = expected["combined"]["version"]
    external = expected["independent"]["version"]
    assert len({old, new, external}) == 3
    members = expected["members"]
    caller = members["step_reverse"]
    pin = caller["implementation"]
    stored = archived_function_rows(standalone / PACKAGE)[pin][-1]
    assert digest(stored.encode()) == caller["named_sha256"]

    # A directory can contain extra unselected files. Even exact published
    # records and the checked comparison receipt cannot extend its roster.
    sidecar = shutil.copytree(base / "bundle", work / "sidecar")
    shutil.copytree(standalone / PACKAGE, sidecar / PACKAGE)
    receipt = sidecar / "receipt.json"
    shutil.copyfile(extended / "receipt.json", receipt)
    forged = work / "forged-receipt.json"
    changed = json.loads(receipt.read_bytes())
    changed["combined"]["version"] = old
    changed["members"]["step_reverse"]["calls"][0]["required_contract_hash"] = "0" * 64
    forged.write_text(json.dumps(changed))

    transplanted = shutil.copytree(extended / "bundle", work / "wrong-proof-context")
    for file in ("verification_runs.dump", "verification_runs.index.pb"):
        shutil.copyfile(standalone / PACKAGE / file, transplanted / COMPILER / file)
    assert len(set(expected["combined"]["obligations"]) & set(expected["independent"]["obligations"])) == 1

    def emit(path, version, name, impl):
        return ["--emit-package-callable", path, version, name, impl, "portable"]

    cap = COMPILER + ".capacity"
    reverse = COMPILER + ".step_reverse"
    held = PACKAGE + ".step_reverse"
    for stage in ("stage1", "stage2"):
        for root, own, other, version, wrong in (
            (base, base / "bundle", extended / "bundle", old, new),
            (extended, extended / "bundle", base / "bundle", new, old),
        ):
            binary = root / stage
            assert run([binary, "--check-package", own, version], work) == b""
            positive = emit(own, version, cap, capacity)
            data = run([binary, *positive], work)
            assert digest(data) == baseline["members"][cap]
            # Keep the selected name, implementation and ABI identical across
            # versions. Isolate directory checks from the version comparison.
            denied = {
                "other-archive": [other],
                "other-version": emit(own, wrong, cap, capacity),
                "other-files": emit(other, version, cap, capacity),
                "independent-archive": [standalone],
                "independent-index": ["--check-package", standalone, external],
                "independent-call": emit(standalone, external, held, pin),
                "relabeled-call": emit(standalone, version, reverse, pin),
                "unselected-name": emit(own, version, held, pin),
                "extra-receipt": [*positive, receipt],
                "forged-receipt": [*positive, forged],
                "private-route": [INTERNAL, pin, caller["signature_text"], stored, "1"],
            }
            if root == base:
                assert run([binary, *emit(sidecar, old, cap, capacity)], work) == data
                denied["sidecar-member"] = emit(sidecar, old, reverse, pin)
                denied["sidecar-package"] = emit(sidecar, old, held, pin)
            else:
                denied["history-index"] = ["--check-package", fresh, new]
                denied["history-member"] = emit(fresh, new, reverse, pin)
                denied["history-bundle"] = [fresh]
                denied["wrong-proof-context"] = emit(transplanted, new, reverse, pin)
                parts = {}
                for role, row in members.items():
                    args = emit(own, new, COMPILER + "." + role, row["implementation"])
                    part = run([binary, *args], work)
                    assert digest(part) == expected["rust"][role]
                    parts[role] = part
                native(work, stage, parts, members)
            for label, args in denied.items():
                try:
                    run([binary, *args], work, 1)
                except AssertionError as error:
                    raise AssertionError((stage, version, label)) from error
            print(stage, version, len(denied), "refusals", flush=True)
    assert (work / "oracle-stage1.rs").read_bytes() == (work / "oracle-stage2.rs").read_bytes()


def main():
    if not __debug__:
        raise RuntimeError("enable Python assertions")
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("server", "base", "extended", "output"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    base = args.base.resolve(strict=True)
    extended = args.extended.resolve(strict=True)
    work = args.output.resolve()
    work.mkdir(parents=True)
    expected = json.loads(RECEIPT.read_bytes())
    standalone, fresh = publish(args.server.resolve(strict=True), work, base, extended, expected)
    exercise(work, base, extended, expected, standalone, fresh)


if __name__ == "__main__":
    main()
