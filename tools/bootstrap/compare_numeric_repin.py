"""Compare fresh check_numeric_repin runs without treating receipts as proof authority."""
import argparse
from hashlib import sha256
import json
from pathlib import Path

from check_numeric_repin import ROLES, app


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def compare(binary, work):
    role_file = app.DRAFT / "src/server/numeric_roles.json"
    reviewed = json.loads(role_file.read_bytes())
    interfaces = {}
    routes = {}
    for route in ("core", "helpers", "search"):
        roots = [work / f"{route}-{store}" for store in ("file", "sqlite")]
        left, right = [root / "proofs.json" for root in roots]
        assert left.read_bytes() == right.read_bytes()
        proofs = json.loads(left.read_bytes())
        assert proofs.keys() == ROLES.keys()
        callers = {}
        routes[route] = dict(paired_sha256=digest(left), callers=callers)
        reached = set()
        for pkg, proof in proofs.items():
            assert proof["status"] == "CHECKED_CONDITIONAL"
            helper = proof["numeric"]["helper"]
            providers = proof["numeric"]["providers"]
            sample = pkg + "." + ROLES[pkg]
            for row in [proof["stdout"], proof["write_all"], *providers.values()]:
                binding = row["binding"]
                api = binding["interface"]
                name = api["name"]
                reached.add(name)
                owner = proof["stdlib"] if name.startswith("stdlib.") else helper
                assert api["version_hash"] == owner["version_hash"]
                expected = app.search.active.catalog.identity(
                    ["llmlang-dependent-provider-inputs/v1", owner["version_hash"], owner["imports"]]
                ).removeprefix("sha256:")
                assert binding["provider_inputs_hash"] == expected
                assert (binding["target_arch"], binding["target_os"]) == ("x86_64", "linux")
                identity = (api["interface_hash"], api["required_contract_hash"],
                            binding["binding_arch"], binding["binding_os"])
                assert interfaces.setdefault(name, identity) == identity
                if route == "helpers" and name == sample:
                    assert row["implementation"] != reviewed[name]
                    assert row["provided_contract_hash"] != api["required_contract_hash"]
                    assert row["scalar_refinement"]["implementation_proof"]["backend"] == "Boogie"
                else:
                    assert row["implementation"] == reviewed[name]
            entry = app.numeric.ENTRIES[pkg][0]
            filename = f"{entry}-{app.VERSIONS[entry]}-linux-x86_64"
            callers[pkg] = dict(
                source=proof["query_hash"], native=proof["native"]["query_hash"],
                rust_source_sha256=sha256(proof["native"]["rust_source"].encode()).hexdigest(),
                stdlib=proof["stdlib"], helper=helper, example_helper=providers[sample],
                stdlib_inputs=proof["stdout"]["binding"]["provider_inputs_hash"], file=proof["file"],
                artifacts={store: digest(root / "state/artifacts" / filename)
                           for root, store in zip(roots, ("file", "sqlite"))},
            )
        assert reached == reviewed.keys()
    for pkg in ROLES:
        assert (routes["core"]["callers"][pkg]["rust_source_sha256"]
                == routes["search"]["callers"][pkg]["rust_source_sha256"])
        for key in ("source", "native", "stdlib_inputs"):
            assert len({route["callers"][pkg][key] for route in routes.values()}) == len(routes)
    return dict(server=digest(binary), roles=digest(role_file), routes=routes)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    parser.add_argument("work", type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    print(json.dumps(compare(args.binary, args.work), sort_keys=True, indent=2))
