"""Private frontend and solver worker for the Rust scalar backend."""

import json
import os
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


def scalar_report(request, cache, reply):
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
            z3=os.environ.get("Z3"), timeout=30, cache=cache,
        )
        reply["contract_ir"] = {
            impl: {pin: value.to_ir() for pin, value in contracts.items()}
            for impl, contracts in instances.items()
        }


def handle(request):
    with run_timing.step("backend-detail", "initialize proof cache"):
        cache = local_cache(request)
    state_jobs = request["state"]
    if state_jobs is not None:
        try:
            from draft.build.server.scalar_verification import state
        except ImportError as error:
            return {"ok": False, "code": "ToolError",
                    "message": f"state verification requires the z3-solver Python package: {error}"}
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
        scalar_report(request, cache, reply)
    if floats and action == "verify":
        reply["floating_checks"] = floating.run(floats, action, cache=cache)
        reply["floating_solver"] = {"name": "Z3", "version": floating.z3.get_version_string()}
    if state_jobs is not None:
        structures = state_jobs["structures"]
        toolchain = proof_cache.z3_toolchain(state.z3) if cache is not None else None
        proofs = proof_cache.VerifiedRows(cache, toolchain)
        jobs = state_jobs["compatibility"]
        reply["state_compatibility_checks"] = state.run(jobs, structures, proofs) if jobs else []
        composition = state_jobs["composition"]
        reply["state_composition_checks"] = state.compositions(composition, structures, proofs) if composition else []
        reply["state_construction_checks"] = state.constructions(state_jobs["construction"], structures, proofs)
        jobs = state_jobs["mutation"]
        reply["state_mutation_checks"] = state.mutations(jobs, structures, proofs) if jobs else []
        reply["reused_state_checks"] = proofs.reused
        reply["state_solver"] = {"name": "Z3", "version": state.z3.get_version_string()}
    return reply


def main():
    try:
        result = handle(json.load(sys.stdin))
    except (TypeError, ValueError, KeyError, RecursionError) as error:
        result = {"ok": False, "code": "ValidationFailed", "message": str(error)}
    print(json.dumps(result, allow_nan=False, separators=(",", ":")))


if __name__ == "__main__":
    main()
