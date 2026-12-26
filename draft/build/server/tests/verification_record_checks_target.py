"""Cold, damaged and missing local receipts on both persistent MCP stores."""
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from unittest.mock import patch

from byte_prefix_target import APPEND_BYTE_SIGNATURE, BODY, author
from package_certificates_target import body_check
from unified_duplicates_e2e import session


def check(binary, root, store):
    state = root / "state"
    journal = root / "events"
    rule = {"kind": "ensures", "predicate": "append_initialized_byte(dst, prefix, byte)"}

    def verify(client, expected):
        journal.write_text("")
        reply = client.call("verify_workspace", args)
        assert reply["report"]["ok"]
        assert body_check(reply)["solver_check"] == bool(expected)
        starts = sum(json.loads(line)["step"] == "Z3" for line in journal.read_text().splitlines())
        assert starts == reply["cache_stats"]["direct_z3_checks_started"] == expected, reply["cache_stats"]
        return reply["cache_stats"]["verification_runs"]["local_rows"]

    with patch.dict(os.environ, LLMLANG_TIMING_JOURNAL=str(journal)):
        with session(binary, state, store) as client:
            args = author(client, "probe", "1", APPEND_BYTE_SIGNATURE, BODY, [rule])
            assert verify(client, 1) == 0
        for damage in ("proof", "both", "missing"):
            for folder in ("proof-cache", "run-provenance"):
                if folder == "run-provenance" and damage == "proof":
                    continue
                files = list((state / folder).iterdir())
                assert files
                for path in files:
                    if damage == "missing":
                        path.unlink()
                    else:
                        path.write_bytes(b"damaged")
            # The VERIFIED run row remains present. Only an intact
            # provenance marker may justify avoiding the next solve.
            with session(binary, state, store) as client:
                if damage == "proof":
                    assert verify(client, 0) == 1
                else:
                    assert verify(client, 1) == 0
        print(store, "direct Z3 starts 1 0 1 1")


if __name__ == "__main__":
    for store in ("file", "sqlite"):
        with TemporaryDirectory() as work:
            check(Path(sys.argv[1]).resolve(), Path(work), store)
