"""Independently recompute scoped invalidation and clean-build equivalence."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import re


def normalize(raw, headers):
    """Project results while keeping fresh publication IDs in the original ledger."""
    rows = raw["rows"]
    roster = ("original", "repeat_original", "changed_provided_contract", "changed_generated_abi")
    expected = {
        "original": (4, 1), "repeat_original": (4, 0),
        "changed_provided_contract": (4, 0), "changed_generated_abi": (8, 1),
    }
    assert set(rows) == set(roster) | {"fresh_reimport"}
    result = {}
    for name, (width, compile_actions) in expected.items():
        selection = rows[name]
        generated = (headers / (name + ".h")).read_bytes()
        build = selection["Toolchain"]
        assert build["header"] == {"sha256": sha256(generated).hexdigest(), "bytes": len(generated)}
        declared_width, input_width = re.search(
            rb"int(32|64)_t llmlang_c_header_choice\(int(32|64)_t arg_0\);", generated).groups()
        assert int(declared_width) // 8 == int(input_width) // 8 == width
        assert len(build["rustc_calls"]) == 1 and build["build_verification_status"] == "unchecked"
        warm, fresh = (selection[field] for field in ("warm_C", "fresh_C"))
        assert len(warm["gcc_compile_actions"]) == compile_actions and len(fresh["gcc_compile_actions"]) == 1
        assert warm["object"] == fresh["object"] and warm["native_output"] == fresh["native_output"]
        assert fresh["native_output"] == [width, 0, 3, 10]
        assert selection["authoring"]["ordinary_verification"] == "VERIFIED"
        result[name] = {field: value for field, value in selection.items() if field != "snapshot"}
    a, a_repeat, b, c = [result[name] for name in roster]
    assert a["authoring"]["contract"] != b["authoring"]["contract"]
    assert b["authoring"]["contract"] == c["authoring"]["contract"]
    assert len({row["authoring"]["body"] for row in result.values()}) == 1
    assert a["Toolchain"]["ELF"] == a_repeat["Toolchain"]["ELF"] == b["Toolchain"]["ELF"] != c["Toolchain"]["ELF"]
    assert a["Toolchain"]["header"] == a_repeat["Toolchain"]["header"] == b["Toolchain"]["header"] != c["Toolchain"]["header"]
    assert all(row["inode_replaced"] and row["bytes_unchanged"]
               for row in a_repeat["Toolchain"]["incumbent_replacement"].values())
    assert len(a_repeat["Toolchain"]["incumbent_replacement"]) == 2
    assert a["warm_C"]["object"] == b["warm_C"]["object"] != c["warm_C"]["object"]
    retouched = c["identical_header_rewrite"]
    assert retouched["object"] == c["warm_C"]["object"]
    assert retouched["header_rewritten"] and not retouched["header_bytes_changed"]
    assert len(retouched["gcc_compile_actions"]) == 1
    clean_import = rows["fresh_reimport"]
    assert clean_import["snapshot"] == rows["changed_generated_abi"]["snapshot"]
    assert clean_import["Toolchain"] == c["Toolchain"] and clean_import["fresh_C"] == c["fresh_C"]
    return {"baseline": raw["baseline"], "rows": result,
            "fresh_reimport": {key: value for key, value in clean_import.items() if key != "snapshot"},
            "rustc_calls_per_replay": sum(len(row["Toolchain"]["rustc_calls"]) for row in rows.values()),
            "real_warm_C_actions_per_replay": sum(len(result[name]["warm_C"]["gcc_compile_actions"]) for name in roster),
            "real_fresh_C_actions_per_replay": sum(len(row["fresh_C"]["gcc_compile_actions"]) for row in rows.values()),
            "extra_C_action_on_identical_header_rewrite": len(retouched["gcc_compile_actions"])}


def main():
    """Compare both raw replays against the archived exact emitted headers."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("first", type=Path)
    parser.add_argument("second", type=Path)
    parser.add_argument("headers", type=Path)
    args = parser.parse_args()
    first, second = (normalize(json.loads(path.read_text()), args.headers) for path in (args.first, args.second))
    assert first == second
    print(json.dumps(first, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
