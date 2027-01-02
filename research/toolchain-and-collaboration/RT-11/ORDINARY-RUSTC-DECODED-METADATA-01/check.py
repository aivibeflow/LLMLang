"""Compare exact retained archives through the same rustc version's metadata inspector."""

import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_bytes())
RT11 = Path("research/toolchain-and-collaboration/RT-11")
CONSUMER = RT11 / "ORDINARY-RUSTC-METADATA-CONSUMER-01"
RAW = RT11 / "ORDINARY-RUSTC-INCREMENTAL-01/replay-37.json"
VIEWS = ("root", "items", "features", "lang_items", "all")


def pin(args):
    """Validate the actual source captures against exact baseline blobs."""
    paths = [CONSUMER / name for name in ("check.py", "header.py", "replay.json", "summary.json")] + [RAW]
    result = {}
    for path in paths:
        raw = subprocess.check_output(["git", "-C", args.checkout, "show", f"{PROTOCOL['baseline']}:{path}"])
        assert raw == (args.checkout / path).read_bytes()
        result[str(path)] = sha256(raw).hexdigest()
    return result


def inspect(args, artifact):
    """Activate only the stock diagnostic subprocess, after the normal build is complete."""
    before = sha256(artifact.read_bytes()).hexdigest()
    results = {}
    for view in VIEWS:
        result = subprocess.run([args.rustc, f"-Zls={view}", artifact], capture_output=True,
                                env=os.environ | {"RUSTC_BOOTSTRAP": "1", "LC_ALL": "C"}, timeout=15)
        assert result.returncode == 0 and not result.stderr, result
        stdout = result.stdout.decode("utf-8")
        results[view] = {"sha256": sha256(result.stdout).hexdigest(), "lines": len(stdout.splitlines()),
                         "stdout": stdout}
    assert sha256(artifact.read_bytes()).hexdigest() == before
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, required=True)
    parser.add_argument("--author-checkout", type=Path, required=True)
    parser.add_argument("--server", type=Path, required=True)
    parser.add_argument("--rustc", type=Path, required=True)
    parser.add_argument("--ar", type=Path, default=Path("/usr/bin/ar"))
    parser.add_argument("--nm", type=Path, default=Path("/usr/bin/nm"))
    args = parser.parse_args()
    for name in vars(args):
        setattr(args, name, getattr(args, name).resolve())
    pins = pin(args)
    assert subprocess.check_output(["git", "-C", args.author_checkout, "rev-parse", "HEAD"], text=True).strip() == "489f4f227125481d5ae194185a82c8ef04a6b109"
    archive_args = argparse.Namespace(**(vars(args) | {"checkout": args.author_checkout}))
    sys.path.insert(0, str(args.checkout / CONSUMER))
    prior = runpy.run_path(str(args.checkout / CONSUMER / "check.py"))
    module, archived = prior["load"]()
    previous = json.loads((args.checkout / CONSUMER / "replay.json").read_bytes())
    tool = sha256(args.rustc.read_bytes()).hexdigest()
    assert tool == previous["compiler"]["sha256"]
    with TemporaryDirectory(prefix="rt11-decoded-metadata-") as temp:
        work = Path(temp)
        kept, exports, identity, _ = prior["capture"](archive_args, module, archived, work)
        assert all(identity(path) == previous["routes"][route] for route, path in kept.items())
        assert exports == previous["exports"]
        decoded = {route: inspect(args, path) for route, path in kept.items()}
        headers = {route: prior["extract"](args.ar, path) for route, path in kept.items()}
    assert headers == previous["headers"]
    cases = {}
    for view in VIEWS:
        base, warm, fresh = (decoded[route][view] for route in ("warm_base", "warm_edited", "fresh_edited"))
        cases[view] = {"warm_fresh_exact_stdout_equal": warm["stdout"] == fresh["stdout"],
                       "base_edited_exact_stdout_equal": base["stdout"] == warm["stdout"]}
    assert not cases["root"]["base_edited_exact_stdout_equal"], "v1 root must distinguish the revision"
    assert not cases["items"]["base_edited_exact_stdout_equal"], "v1 exports must distinguish the revision"
    print(json.dumps({"baseline": PROTOCOL["baseline"], "source_pins": pins, "rustc_sha256": tool,
                      "archives": previous["routes"], "headers": headers, "decoded": decoded,
                      "comparison": cases}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
