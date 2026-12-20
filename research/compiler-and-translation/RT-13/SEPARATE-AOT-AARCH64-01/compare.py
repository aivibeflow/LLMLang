"""Verify matched guest behavior and exact origin records on two build roots."""

import argparse
import json
from pathlib import Path

MODES = ("gnu_debug", "rust_release")


def check(rows):
    a = rows[0]
    assert all({k: v for k, v in row.items() if k != "profiles"}
               == {k: v for k, v in a.items() if k != "profiles"} for row in rows)
    output = {}
    for mode in MODES:
        cells = [r["profiles"][mode] for r in rows]
        common = {k: v for k, v in cells[0].items() if k not in ("binary_sha256", "warm_emulated_ns")}
        assert all({k: v for k, v in cell.items() if k not in ("binary_sha256", "warm_emulated_ns")}
                   == common for cell in cells)
        assert common["llmlang_origin_lines"] == [2, 7]
        assert common["warm_checksum"] == 82724185366951500 and common["timed_checksum"] == 165448370733903000
        assert a["controls"][mode]["reverse_mismatches"] == 3661
        output[mode] = {"distinct_binary_digests": len({cell["binary_sha256"] for cell in cells}),
                        "origins": common["origins"], "callback_pcs": common["callback_pcs"],
                        "debug_companion": common["debug_link"],
                        "elapsed_ns": [cell["warm_emulated_ns"] for cell in cells]}
    assert a["controls"]["rust_release"]["crossed_debuglink_refused"]
    assert a["controls"]["rust_release"]["undelivered_sidecar_origins_unavailable"]
    return output


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("input", type=Path, nargs=4)
    args = parser.parse_args()
    ledgers = [json.loads(p.read_text()) for p in args.input]
    assert all(row["target"] == "aarch64-unknown-linux-gnu" and row["cases"] == 4596
               and row["calls"] == 4596000 for row in ledgers)
    check(ledgers)
    print(json.dumps({"original": check(ledgers[:2]), "prefix_mapped": check(ledgers[2:]),
                      "native_in_guest_calls_per_group": 18384000,
                      "controls": ledgers[0]["controls"]}, sort_keys=True, indent=2))
