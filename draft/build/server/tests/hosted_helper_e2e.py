"""Ordinary hosted Rust entry, exact build replay and clean Git recovery."""
from copy import deepcopy
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

from capability_eligibility import hosted_entry
from mcp_e2e import scope
from unified_framing_dispatch_e2e import graph_session
from unified_mcp_schema_e2e import SchemaClient
from unified_stdlib_byte_sequence_e2e import clean_git_package


def exercise(server, root, store):
    request = dict(package_name="executable", target="linux-x86_64")
    inputs = {}
    with graph_session(server, root / "author", store) as session:
        client = SchemaClient(session)
        entry = hosted_entry(client, restricted=False)
        verified = client.call("verify_workspace", scope(entry))
        assert verified["report"]["ok"], verified
        assert "feature_contexts" not in verified["dependency_upgrade"]
        package = client.call("commit_workspace", scope(entry))
        checkout = clean_git_package(root, package)
        for opt in (False, True):
            built = client.call("build_package", dict(request, optimize=opt))
            inputs[opt] = built["build_inputs"]
            assert len(inputs[opt]["hosted_link_sha256"]) == 64
        assert inputs[False]["hosted_link_sha256"] != inputs[True]["hosted_link_sha256"]
    with graph_session(server, root / "restore", store) as session:
        client = SchemaClient(session)
        client.call("import_package", dict(path=str(checkout)))
        for opt in (False, True):
            build = dict(request, optimize=opt, expected_build_inputs=inputs[opt])
            result = client.call("build_package", build)
            assert result["build_inputs"] == inputs[opt]
            assert subprocess.run([result["artifact"]], timeout=10).returncode == 7
            imports = subprocess.check_output(["readelf", "-W", "--dyn-syms", result["artifact"]], text=True)
            assert "memcpy@GLIBC_" in imports
            print(store, "optimized", opt, "versioned imports", imports.count("@"), flush=True)
        layout = deepcopy(inputs[True])
        geometry, = layout["static_startup"]["image"]["layouts"].values()
        assert geometry["layout_descriptor"]["size"] == geometry["layout_descriptor"]["alignment"] == 8
        geometry["layout_descriptor"]["size"] = 4
        wrong_abi = deepcopy(layout)
        abi, = wrong_abi["static_startup"]["image"]["layouts"].values()
        abi["target_abi_profile"]["abi"] = "i686"
        client.call("build_package", dict(build, expected_build_inputs=wrong_abi), succeeds=False, malformed=True)
        missing = inputs[True].copy()
        del missing["hosted_link_sha256"]
        for stale in [inputs[False], layout, missing, dict(inputs[True], hosted_link_sha256="0" * 64)]:
            error = client.call("build_package", dict(build, expected_build_inputs=stale), succeeds=False)
            assert error["code"] == "MissingDependency", error
        client.call("build_package", dict(request, target="linux-i686"), succeeds=False)
    with graph_session(server, root / "restricted", store) as session:
        client = SchemaClient(session)
        entry = hosted_entry(client)
        for tool in ("verify_workspace", "commit_workspace"):
            refused = client.call(tool, scope(entry), succeeds=False)
            assert refused["code"] == "UnsupportedProfile", refused
            assert "lacks checked helper effects" in refused["message"], refused


if __name__ == "__main__":
    for backend in ("file", "sqlite"):
        with TemporaryDirectory() as work:
            exercise(Path(sys.argv[1]).resolve(), Path(work), backend)
