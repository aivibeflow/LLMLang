"""Check exact ordinary legacy and repeat-control identities from archived delivery outcomes."""

import argparse
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--first", type=Path, default=HERE / "replay-37.json")
    parser.add_argument("--second", type=Path, default=HERE / "replay-91.json")
    args = parser.parse_args()
    first, second = [json.loads(p.read_bytes()) for p in (args.first, args.second)]
    assert first["baseline"] == second["baseline"] and first["tool_sha256"] == second["tool_sha256"]
    a, b = first["result"], second["result"]
    assert all(value == b[key] for key, value in a.items() if key != "unoptimized")
    assert a["unoptimized"]["compiler"] == b["unoptimized"]["compiler"]
    assert a["unoptimized"]["native"] == b["unoptimized"]["native"] == 41
    assert a["unoptimized"]["identity"]["artifact"] != b["unoptimized"]["identity"]["artifact"]
    assert a["unoptimized"]["identity"]["header"] == b["unoptimized"]["identity"]["header"]
    assert "snapshot_id" in b["build_input_fields"] and "remote_action_result" not in b["build_input_fields"]
    assert all(r["code"] == "ValidationFailed" for r in b["registry"].values())
    assert len({b["manifest_current"], *(r["registry_digest"] for r in b["registry"].values())}) == 3
    assert b["optimized"] == b["normal_rebuilt"] == b["normal_repeated"]
    assert b["optimized"]["native"] == b["unoptimized"]["native"] == 41
    assert b["optimized"]["compiler"]["source_sha256"] == b["unoptimized"]["compiler"]["source_sha256"]
    opt, unopt = (b[key]["identity"] for key in ("optimized", "unoptimized"))
    assert opt["artifact"] != unopt["artifact"] and opt["header"] == unopt["header"]
    assert b["exact_incumbent_replaced"]
    assert b["auth_http_status"] == 401 and b["offer_code"] == "InvalidArguments"
    assert b["different_incumbent_code"] == b["exact_incumbent_code"] == "BuildFailed"
    assert b["deliberately_blocked_compiler_invocations"] == 2
    print("Two exact ordinary delivery comparisons agree, including refusal classes and optimized result identities.")


if __name__ == "__main__":
    main()
