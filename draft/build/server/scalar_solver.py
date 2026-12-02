"""Private frontend and solver worker for the Rust scalar backend."""

import json
import os
import subprocess
from pathlib import Path
import sys

if not __package__:
    sys.path.insert(0, str(Path(__file__).resolve().parents[3]))

from draft.build.server import run_timing
from draft.build.server.scalar_verification import contract, frontend, proof_cache, verify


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
        typed = instances[implementation] = {}
        for pin, clauses in contracts.items():
            try:
                typed[pin] = contract.parse_contract({**clauses, "parameters": dict(clauses["parameters"])})
            except ValueError as error:
                raise ValueError(f"contract {pin} on implementation {implementation}: {error}") from error

    definitions = {}
    provided_hashes = {}
    for alias, identity in request["identities"].items():
        typed = instances[identity["implementation_hash"]]
        provided = typed[identity["provided_contract_hash"]]
        definitions[alias] = {"provided": provided, "public": typed[identity["required_or_public_contract_hash"]]}
        provided_hashes[alias] = contract.contract_hash(provided)
    program = frontend.parse(request["source"], provided_contract_hashes=provided_hashes)
    if request["action"] == "verify":
        reply["scalar_report"] = verify.verify(
            program, definitions, boogie=os.environ.get("BOOGIE", "boogie"),
            z3=os.environ.get("Z3"), timeout=30, cache=cache, tools_runner=tools_runner,
        )
        reply["contract_ir"] = {
            impl: {pin: value.to_ir() for pin, value in contracts.items()}
            for impl, contracts in instances.items()
        }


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
    if request["source"]:
        scalar_report(request, cache, reply, tools_runner)
    if floats and action == "verify":
        profile = tools_runner("smt-profile") if tools_runner is not None else None
        reply["floating_checks"] = floating.run(
            floats, action, cache=cache, tools_runner=tools_runner, solver_profile=profile,
        )
        version = profile["version"] if profile is not None else floating.z3.get_version_string()
        reply["floating_solver"] = {"name": "Z3", "version": version}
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
