"""Run the pinned v24 unified phase after same-run frontend preparation."""

import argparse
import json
from pathlib import Path
import sys
from unittest.mock import patch

HERE = Path(__file__).resolve().parent
if __name__ == "__main__":
    sys.path.insert(0, str(HERE.parent))

from bootstrap_conformance import Run, digest, require  # noqa: E402
from clean_live_gate import ECHO_TOOLS, UNIFIED_TOOLS, git  # noqa: E402
from package_suite_receipt import artifact  # noqa: E402
from v24_unified_receipt import VERIFIER, check_unified  # noqa: E402


def source_checkout(run, checkout, label, revision):
    location = run.root / label
    run.command(f"clone-{label}", "/usr/bin/git", "clone", "--shared", "--no-checkout", checkout, location)
    run.command(f"pin-{label}", "/usr/bin/git", "-C", location, "checkout", "--detach", revision)
    require(git(location, "rev-parse", "HEAD") == revision and not git(location, "status", "--porcelain"),
            f"{label}: expected the exact clean source")
    return location


def publish_step():
    import bootstrap
    from bootstrap import unified_package_cycle
    from cold_package_suite import publish_modules

    parser = argparse.ArgumentParser()
    for name in ("checkout", "root", "echo", "server", "rustc", "z3"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    args = parser.parse_args()
    bootstrap.__path__.append(str(args.echo / "tools/bootstrap"))
    from bootstrap import echo_stage_cycle
    args.cycle_receipt = artifact(args.root, args.root / "live-cycle.json")
    publish_modules(args, args.root / "package-publications", unified_package_cycle, echo_stage_cycle)


def prove(args):
    root = args.run_root.resolve(strict=True)
    require(args.replay or artifact(root, args.server) == args.server, "fresh package publisher must come from this run")
    artifact(root, root / "v24-frontend-inputs/checked-frontend.json")
    live = artifact(root, root / "live-cycle.json")
    front = artifact(root, root / "v24-frontend/v24-front-end-regeneration.json")
    run = Run(root / "v24-unified-phase", root / "v24-unified-phase")
    publisher = source_checkout(run, args.checkout, "publisher", UNIFIED_TOOLS)
    echo = source_checkout(run, args.checkout, "echo", ECHO_TOOLS)
    consumer = source_checkout(run, args.checkout, "consumer", VERIFIER)
    overlay = HERE / "v24_package_data_abi.patch"
    run.command("verify-abi-overlay", "/usr/bin/git", "-C", consumer, "apply", "--check", overlay)
    run.command("apply-abi-overlay", "/usr/bin/git", "-C", consumer, "apply", overlay)
    require(set(git(consumer, "diff", "--name-only").splitlines())
            == {"tools/bootstrap/v24_examples.py", "tools/bootstrap/v24_link_row_policy.py"},
            "ABI overlay changed an undeclared source file")
    with patch.dict(run.environment, PYTHONPATH=f"{publisher}/tools:{HERE}"):
        run.command("publish-same-run-examples", "/usr/bin/python3", "-B", "-c",
                    "from v24_unified_phase import publish_step; publish_step()",
                    "--checkout", args.checkout, "--root", root, "--echo", echo, "--server", args.server,
                    "--rustc", args.rustc, "--z3", args.z3)
    manifest = artifact(root, root / "package-publications/fresh-publications.json")
    output = root / "v24-unified"
    with patch.dict(run.environment, PYTHONPATH=f"{consumer}/tools:{HERE}:{HERE.parent}"):
        run.command("unified-v24-data-abi", "/usr/bin/python3", "-B", "-m", "bootstrap.v24_link_row_policy",
                    "--checkout", consumer, "--bundle", root / "v24-input", "--frontend", front.parent,
                    "--frontend-sha256", digest(front), "--fresh-live", live, "--example-publications", manifest,
                    "--example-publications-sha256", digest(manifest), "--rustc", args.rustc, "--linker", args.linker,
                    "--output", output, *(("--abi-replay",) if args.replay else ()))
    return check_unified(args.checkout, root, output / "v24-complete-package.json", replay=args.replay)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "run-root", "rustc", "linker", "server", "z3"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    parser.add_argument("--replay", action="store_true")
    print(json.dumps(prove(parser.parse_args()), indent=2))


if __name__ == "__main__":
    main()
