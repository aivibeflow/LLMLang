"""Exercise the Toolchain's independent acceptance of replies admitted by both Outlines routes."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
import runpy
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
SOURCE = HERE.parent / "XGRAMMAR-SCALAR-REPLAY-01/verify_scalar.py"
REPLAY = runpy.run_path(str(SOURCE))


def main():
    """Submit canonical, contradictory and stale proposals through ordinary MCP calls."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=lambda arg: Path(arg).resolve(strict=True))
    parser.add_argument("ledger", type=Path)
    args = parser.parse_args()
    rows = json.loads(args.ledger.read_text())["records"]
    controls = [("valid", 42, False), ("wrong", 41, False), ("stale", 42, True)]
    observations = {}
    with TemporaryDirectory(prefix="llmlang-outlines-gate-") as scratch:
        try:
            with REPLAY["server"](args.server, Path(scratch) / "state") as client:
                for name, value, stale in controls:
                    expected = {"op": "replace_body", "expected_revision": "r0" if stale else "r1",
                                "body": f"{{ return {value}; }}"}
                    row = next(row for row in rows if row["model"] and row["handwritten"]
                               and json.loads(row["payload"]) == expected)
                    result = REPLAY["validate"](client, f"outlines_{name}", expected["body"], stale)
                    observations[name] = {"payload": row["payload"], **result}
        finally:
            REPLAY["shutdown_suite_daemons"]()
    print(json.dumps({
        "baseline": "75dbc5799c6b82d2e81448c49f9605ce4f098fde",
        "source_sha256": {name: sha256(source.read_bytes()).hexdigest() for name, source in (
            ("shared_replay", SOURCE), ("input_ledger", args.ledger), ("runner", Path(__file__)),
            ("server", args.server),
        )},
        "observations": observations,
    }, indent=2))


if __name__ == "__main__":
    main()
