"""Hold the full selected words workspace fixed across three daemon launches."""
import argparse
import os
from pathlib import Path

from check_selected_float_groups import GROUPS, closure, lib, session, verify
from compare_selected_float_groups import REPORTS, read


def exercise(binary, directory, store):
    expected = read(REPORTS / "implementation-080-selected-groups.json")["groups"]["words"]["closure"]
    os.environ["LLMLANG_FLOAT_PROOF_FOCUS"] = ",".join(sorted(expected))
    directory.mkdir(parents=True)
    for label, marker in (("cold", "a"), ("different", "b"), ("restored", "a")):
        os.environ["LLMLANG_RESTART_EXPERIMENT"] = marker
        with session(binary, directory / "state", store) as (c, _):
            if label == "cold":
                lib.check_publication(c.call("import_package", dict(path=str(lib.CORE / "libm"))))
                original = lib.package_tables(c, "libm")
                assert closure(original, GROUPS["words"]) == set(expected)
                ws = c.call("open_workspace", dict(package_name="libm"))
            result = verify(c, ws, directory, label, original)
            assert sum(r["status"] == "VERIFIED" for r in result["rows"]) == 69
            keys = {p.name for p in (directory / "state/proof-cache").iterdir()}
            if label == "cold":
                first = result
                initial = keys
            else:
                assert initial <= keys
                assert [{k: v for k, v in row.items() if k != "reused"} for row in result["rows"]] == first["rows"]
                if label == "different":
                    assert len(keys) > len(initial)
                    assert result["cache"]["verdicts"] == {"hits": 0, "misses": 80}
                else:
                    assert result["cache"]["direct_z3_checks_started"] == 0
                    assert result["cache"]["verdicts"] == {"hits": 80, "misses": 0}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("out", type=Path)
    parser.add_argument("store", choices=("file", "sqlite"))
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    exercise(args.binary.resolve(), args.out.resolve() / args.store / "words", args.store)
