"""Private floating-point and memory-model worker for the Rust scalar backend."""

import json
import subprocess
from pathlib import Path
import sys

if not __package__:
    sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from draft.build.server import run_timing
from draft.build.server.scalar_verification import proof_cache


def local_cache(request):
    settings = request["proof_cache"]
    if settings is None or request["action"] != "verify":
        return None
    scope = [
        settings["server_digest"], settings["target"],
        request["language_version"], request["language_component_registry_digest"],
    ]
    sources = [Path(__file__), *sorted(Path(proof_cache.__file__).parent.glob("*.py"))]
    try:
        return proof_cache.ProofCache(settings["directory"], scope, sources)
    except OSError:
        return None


def handle(request, tools_runner=None):
    with run_timing.step("backend-detail", "initialize proof cache"):
        cache = local_cache(request)
    floats = request["floating_jobs"]
    if floats:
        try:
            from draft.build.server.scalar_verification import floating
        except ImportError as error:
            return {"ok": False, "code": "ToolError",
                    "message": f"floating-point contracts require the z3-solver Python package: {error}"}

    action = request["action"]
    reply = {"ok": True}
    if floats and action == "validate":
        floating.run(floats, action)
    if floats and action == "verify":
        profile = tools_runner("smt-profile") if tools_runner is not None else None
        reply["floating_checks"] = floating.run(
            floats, action, cache=cache, tools_runner=tools_runner, solver_profile=profile,
        )
        version = profile["version"] if profile is not None else floating.z3.get_version_string()
        reply["floating_solver"] = {"name": "Z3", "version": version}
    if action == "verify" and request.get("concurrency_jobs"):
        from draft.build.server import concurrency_verification
        reply["concurrency_checks"], reply["reused_concurrency_checks"] = concurrency_verification.verify(
            request["concurrency_jobs"], cache,
        )
    return reply


def native_tool(action, **arguments):
    print(json.dumps({"frame": "tool", "action": action, **arguments}, separators=(",", ":")), flush=True)
    response = json.loads(sys.stdin.readline())
    if response["status"] == "timeout":
        raise subprocess.TimeoutExpired(action, 30)
    if response["status"] == "error":
        raise OSError(response["message"])
    if action in ("version", "prove"):
        return response["returncode"], response["stdout"], response["stderr"]
    return response


def main():
    rust_driver = sys.argv[1:] == ["--rust-driver"]
    try:
        if rust_driver:
            result = handle(json.loads(sys.stdin.readline()), tools_runner=native_tool)
        else:
            result = handle(json.load(sys.stdin))
    except (TypeError, ValueError, KeyError, RecursionError) as error:
        result = {"ok": False, "code": "ValidationFailed", "message": str(error)}
    if rust_driver:
        result = {"frame": "done", "result": result}
    print(json.dumps(result, allow_nan=False, separators=(",", ":")), flush=True)


if __name__ == "__main__":
    main()
