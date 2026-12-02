"""Private frontend and solver worker for the Rust scalar backend."""

import json
import os
import subprocess
from pathlib import Path
import sys

if not __package__:
    sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from draft.build.server import run_timing
from draft.build.server.scalar_verification import contract, proof_cache, verify


def local_cache(request):
    settings = request["proof_cache"]
    if settings is None or request["action"] != "verify":
        return None
    scope = [
        settings["server_digest"], settings["target"],
        request["language_version"], request["language_component_registry_digest"],
    ]
    sources = [Path(__file__), *sorted(Path(verify.__file__).parent.glob("*.py"))]
    try:
        return proof_cache.ProofCache(settings["directory"], scope, sources)
    except OSError:
        return None


def scalar_report(request, cache, reply, tools_runner):
    instances = {}
    for implementation, contracts in request["contracts"].items():
        instances[implementation] = {
            pin: contract.Contract(
                parameters=tuple(tuple(parameter) for parameter in canonical["parameters"]),
                returns=canonical["returns"],
                _requires=tuple(canonical["requires"]),
                _ensures=tuple(canonical["ensures"]),
                _errors=tuple((name, tuple(guards)) for name, guards in canonical["errors"]),
            )
            for pin, canonical in contracts.items()
        }

    definitions = {}
    for alias, identity in request["identities"].items():
        typed = instances[identity["implementation_hash"]]
        definitions[alias] = {
            "provided": typed[identity["provided_contract_hash"]],
            "public": typed[identity["required_or_public_contract_hash"]],
        }
    reply["scalar_report"] = verify.verify(
        request["program"], definitions, boogie=os.environ.get("BOOGIE", "boogie"),
        z3=os.environ.get("Z3"), timeout=30, cache=cache, tools_runner=tools_runner, prepared=request["boogie_input"],
    )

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
    if action == "verify" and request["program"]["functions"]:
        scalar_report(request, cache, reply, tools_runner)
    if floats and action == "verify":
        reply["floating_checks"] = floating.run(floats, action, cache=cache)
        reply["floating_solver"] = {"name": "Z3", "version": floating.z3.get_version_string()}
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
    return response["returncode"], response["stdout"], response["stderr"]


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
