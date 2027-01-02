"""Bind the Boogie 3.5.5 NuGet package to the installed named-obligation route."""

import argparse
from base64 import b64encode
from hashlib import file_digest, sha256, sha512
import json
import os
from pathlib import Path
import platform
import re
import subprocess
from tempfile import TemporaryDirectory
from xml.etree import ElementTree
from zipfile import ZipFile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "d2b334e129dc8646e2e41bbe5727c3366ee2e4cd"
PAIRED = HERE.parent / "NATIVE-VCG-PAIRED-01"
WHY3 = HERE.parent / "VCG-WHY3-DIFFERENTIAL-01/evidence.json"
PACKAGE_SHA256 = "f3efd91c962f680a771285860ca7550d6304bf543c31d4eccc353dc45a4a0469"
REPOSITORY_CERT = "1F4B311D9ACC115C8DC8018B5A49E00FCE6DA8E2855F9F014CA6F34570BC482D"
URL = "https://api.nuget.org/v3-flatcontainer/boogie/3.5.5/boogie.3.5.5.nupkg"
TOOL_PATH = "tools/net8.0/any"
MANIFEST = "Boogie.nuspec"
MISSING = "llmlang_archival_missing_procedure"
GET_CONTENT_HASH = """using System;
using System.IO;
using System.Threading;
using NuGet.Packaging;

using var stream = File.OpenRead(args[0]);
using var package = new PackageArchiveReader(stream);
Console.WriteLine(package.GetContentHash(CancellationToken.None));
"""


def digest(data):
    """Preserve exact byte identity for a checked package member or captured input."""
    return sha256(data).hexdigest()


def file_hash(path):
    """Hash an executable without storing it in memory."""
    with path.open("rb") as stream:
        return file_digest(stream, "sha256").hexdigest()


def pinned(path):
    """Read an immutable repository input and compare it with the working tree."""
    data = subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    assert data == path.read_bytes(), path
    return data


def command(arguments, root, env, *, wire=None):
    """Run one isolated CLI invocation with the pinned dependency paths."""
    return subprocess.run(arguments, cwd=root, env=env, input=wire, capture_output=True,
                          text=True, timeout=45)


def package_identity(package, headers, store):
    """Require the NuGet archive and all extracted tool bytes to agree with the local store."""
    downloaded = package.read_bytes()
    assert digest(downloaded) == PACKAGE_SHA256
    for name in ("Boogie.nupkg", "boogie.3.5.5.nupkg"):
        assert (store / name).read_bytes() == downloaded, name
    sha512_b64 = b64encode(sha512(downloaded).digest()).decode()
    header_text = headers.read_text()
    served_hash, = re.findall(r"^x-ms-meta-sha512:\s*(\S+)$", header_text, re.MULTILINE | re.IGNORECASE)
    assert served_hash == sha512_b64
    with ZipFile(package) as archive:
        assert archive.testzip() is None
        names = archive.namelist()
        assert len(names) == len(set(names))
        manifest = archive.read(MANIFEST)
        assert manifest == (store / MANIFEST).read_bytes()
        metadata = ElementTree.fromstring(manifest).find("{*}metadata")
        identity = metadata.findtext("{*}id"), metadata.findtext("{*}version")
        assert identity == ("Boogie", "3.5.5")
        package_type = metadata.find("{*}packageTypes/{*}packageType").attrib
        assert package_type == {"name": "DotnetTool"}
        repository = metadata.find("{*}repository").attrib
        assert repository == {"type": "git", "url": "https://github.com/boogie-org/boogie",
                              "commit": "d90c6c9ef7e0e244cef55ddd0557e28a1a1301d8"}
        local_members = {
            file.relative_to(store).as_posix()
            for file in (store / "tools").rglob("*") if file.is_file()
        }
        assert local_members == {name for name in names if name.startswith("tools/")}
        payloads = {}
        for name in sorted(local_members):
            original = archive.read(name)
            assert (store / name).read_bytes() == original, name
            payloads[name] = {"bytes": len(original), "sha256": digest(original)}
        setting = ElementTree.fromstring(archive.read(f"{TOOL_PATH}/DotnetToolSettings.xml"))
        tool = setting.find("Commands/Command").attrib
        assert tool == {"Name": "boogie", "EntryPoint": "BoogieDriver.dll", "Runner": "dotnet"}
        runtime = json.loads(archive.read(f"{TOOL_PATH}/BoogieDriver.runtimeconfig.json"))["runtimeOptions"]
        assert runtime["framework"] == {"name": "Microsoft.NETCore.App", "version": "8.0.0"}
        signature_sha = digest(archive.read(".signature.p7s"))
    return store / TOOL_PATH / tool["EntryPoint"], {
        "url": URL, "sha256": PACKAGE_SHA256, "size_bytes": len(downloaded), "raw_sha512_base64": sha512_b64,
        "nuget_http_x_ms_meta_sha512": served_hash,
        "embedded_signature_sha256": signature_sha, "archive_member_count": len(names),
        "matching_local_archive_copies": 2, "matching_local_tool_members": payloads,
        "nuspec_sha256": digest(manifest), "id": identity[0], "version": identity[1],
        "package_type": package_type["name"], "nuspec_repository": repository,
        "declared_tool_command": tool, "requested_runtime": runtime["framework"],
    }


def verify_signature(package, dotnet, root, env):
    """Record the stock NuGet repository-signature verification and revocation disposition."""
    reply = command([dotnet, "nuget", "verify", package, "--all"], root, env)
    output = reply.stdout + reply.stderr
    assert reply.returncode == 0 and "error " not in output.lower(), output
    assert "Verifying Boogie.3.5.5" in output and "Signature type: Repository" in output, output
    assert f"SHA256 hash: {REPOSITORY_CERT}" in output, output
    warnings = sorted({line.strip() for line in output.splitlines() if "warn :" in line})
    assert all(re.search(r"NU30(?:18|28):.*revocation", warning, re.IGNORECASE)
               for warning in warnings), warnings
    return {
        "command": "dotnet nuget verify <package> --all", "exit": reply.returncode,
        "type": "Repository", "signer_certificate_sha256": REPOSITORY_CERT, "warnings": warnings,
        "revocation_disposition": "unconfirmed" if warnings else "no warnings reported by NuGet",
    }


def resolved_tool(shim, dotnet, entry, root, env):
    """Confirm the archived shim dispatches to the byte-matched installed assembly."""
    trace = root / "version-host.log"
    seen = command([shim, "/version"], root, env | {"COREHOST_TRACE": "1", "COREHOST_TRACEFILE": str(trace)})
    direct = command([dotnet, entry, "/version"], root, env)
    version = command([dotnet, "--version"], root, env)
    assert seen.returncode == direct.returncode == version.returncode == 0
    assert not (seen.stderr or direct.stderr or version.stderr)
    assert seen.stdout == direct.stdout and "version 3.5.5.0" in seen.stdout
    trace_text = trace.read_text()
    runtime_folder, = re.findall(r"^Chose FX version \[([^\]]+)\]", trace_text, re.MULTILINE)
    runtime = Path(runtime_folder)
    assert runtime.parent.name == "Microsoft.NETCore.App" and runtime.name == "8.0.25"
    assert f"App path: [{entry}]" in trace_text
    assert version.stdout.strip() == "8.0.419"
    return {
        "boogie_version": seen.stdout.strip(), "sdk_version": version.stdout.strip(),
        "runtime_family": runtime.parent.name, "runtime_version": runtime.name,
        "runtime_coreclr_sha256": file_hash(runtime / "libcoreclr.so"),
        "shim_dispatch_matches_packaged_entrypoint": True,
    }


def content_hash(package, store, dotnet, runtime, root, env):
    """Ask the pinned NuGet SDK for its signed-package content hash and compare store metadata."""
    sdk = dotnet.parent / "sdk" / runtime["sdk_version"]
    refs = dotnet.parent / "packs/Microsoft.NETCore.App.Ref" / runtime["runtime_version"] / "ref/net8.0"
    nuget = sdk / "NuGet.Packaging.dll"
    source, program = root / "ReadHash.cs", root / "ReadHash.dll"
    source.write_text(GET_CONTENT_HASH)
    references = [refs / f"System.{name}.dll" for name in ("Runtime", "Console", "Threading", "IO.Compression")]
    build = command([dotnet, sdk / "Roslyn/bincore/csc.dll", "-nologo", "-nowarn:1701",
                     "-target:exe", f"-out:{program}",
                     *(f"-reference:{ref}" for ref in (*references, nuget, sdk / "NuGet.Frameworks.dll")),
                     source], root, env)
    assert build.returncode == 0 and not (build.stdout or build.stderr), build
    result = command([dotnet, "exec", "--runtimeconfig", sdk / "dotnet.runtimeconfig.json",
                      "--depsfile", sdk / "dotnet.deps.json", program, package], sdk, env)
    assert result.returncode == 0 and not result.stderr, result
    actual = result.stdout.strip()
    metadata = json.loads((store / ".nupkg.metadata").read_text())
    sidecar = (store / "boogie.3.5.5.nupkg.sha512").read_text().strip()
    assert re.fullmatch(r"[A-Za-z0-9+/]{86}==", actual) and actual == metadata["contentHash"]
    assert re.fullmatch(r"[A-Za-z0-9+/]{86}==", sidecar)
    return {
        "sdk_api": "NuGet.Packaging.PackageArchiveReader.GetContentHash",
        "nuget_packaging_assembly_sha256": file_hash(nuget),
        "sdk_content_hash_base64": actual, "matches_local_dot_nupkg_metadata": True,
        "local_sha512_sidecar_base64": sidecar,
        "sidecar_matches_sdk_content_hash": sidecar == actual,
    }


def selected_route(prefix, target, source, z3, root, env):
    """Run one explicit named goal and retain its first SMT request verbatim."""
    log_template = "log-@PROC@.smt2"
    reply = command([*prefix, f"/proc:{target}", "/vcsCores:1", "/timeLimit:5",
                     f"/proverOpt:PROVER_PATH={z3}", f"/proverLog:{log_template}", source], root, env)
    assert reply.returncode == 0 and not reply.stderr, reply
    counts = re.search(r"finished with (\d+) verified, (\d+) errors?", reply.stdout)
    assert counts, reply.stdout
    logs = list(root.glob("log-*.smt2"))
    if target == MISSING:
        assert not logs and counts.groups() == ("0", "0"), (reply.stdout, logs)
        return {"exit": 0, "counts": [0, 0], "diagnostic": "no selected obligation"}, None
    log, = logs
    assert log.name == f"log-{target}.smt2"
    raw = log.read_bytes()
    log.unlink()
    match = re.search(rb"^\(check-sat\)\r?$", raw, re.MULTILINE)
    assert match and f"(set-info :boogie-vc-id {target})".encode() in raw[:match.start()]
    query = raw[:match.end()] + b"\n"
    diagnosis = "failed-postcondition" if "postcondition could not be proved" in reply.stdout else "verified"
    return {"exit": 0, "counts": list(map(int, counts.groups())), "diagnostic": diagnosis}, query


def fault_oracle(label, n):
    """Evaluate the selected LLMLang body and contract over mathematical integers."""
    low, high = -(2**63), 2**63 - 1
    actual, expected = {
        "guarded_fault": (n if n < 1 else n + 1, n if n < 0 else n + 1),
        "increment_fault": (n + 2, n + 1),
        "saturating_fault": (n + 1, n if n == high else n + 1),
    }[label]
    observed = actual if low <= actual <= high else "ArithmeticOverflow"
    assert observed != expected, (label, n)
    return {"n": n, "source_outcome": observed, "specified_value": expected}


def replay_query(query, expected, label, domain, z3, root, env):
    """Replay the exact named query and evaluate the fault input outside Boogie."""
    wire = query.decode()
    if expected == "sat":
        wire += "(get-value (arg_0))\n"
    reply = command([z3, "-in", "-smt2"], root, env, wire=wire)
    assert reply.returncode == 0 and not reply.stderr and reply.stdout.splitlines()[0] == expected, reply
    witness = None
    if expected == "sat":
        value = re.fullmatch(r"sat\s+\(\(arg_0\s+(\d+|\(- \d+\))\)\)\s*", reply.stdout)
        assert value, reply.stdout
        token = value[1]
        n = -int(token[3:-1]) if token.startswith("(- ") else int(token)
        assert domain[0] <= n <= domain[1]
        witness = fault_oracle(label, n)
    return {"status": expected, "source_replay": witness}


def main():
    """Check archive, execution binding and named obligations before writing the receipt."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("package", "http-headers", "shim", "dotnet", "z3", "output"):
        parser.add_argument(f"--{name}", required=True, type=lambda value: Path(value).resolve())
    args = parser.parse_args()
    original = pinned(PAIRED / "evidence.json")
    paired = json.loads(original)
    differential_bytes = pinned(WHY3)
    differential = json.loads(differential_bytes)
    tools = {name: file_hash(path) for name, path in (("boogie", args.shim), ("z3", args.z3))}
    assert all(tools[name] == paired["tools_sha256"][name] == differential["tools_sha256"][name] for name in tools)
    store = args.shim.parent / ".store/boogie/3.5.5/boogie/3.5.5"
    entry, package = package_identity(args.package, args.http_headers, store)
    tools["dotnet_host"] = file_hash(args.dotnet)
    results = {}
    with TemporaryDirectory(prefix="boogie355-") as path:
        root = Path(path)
        env = os.environ | {
            "DOTNET_ROOT": str(args.dotnet.parent), "DOTNET_CLI_HOME": path, "DOTNET_NOLOGO": "true",
            "DOTNET_CLI_TELEMETRY_OPTOUT": "true", "NUGET_CERT_REVOCATION_MODE": "online", "LC_ALL": "C",
        }
        signature = verify_signature(args.package, args.dotnet, root, env)
        runtime = resolved_tool(args.shim, args.dotnet, entry, root, env)
        nuget_hash = content_hash(args.package, store, args.dotnet, runtime, root, env)
        nuget_hash["sidecar_matches_raw_archive_sha512"] = (
            nuget_hash["local_sha512_sidecar_base64"] == package["raw_sha512_base64"]
        )
        cohorts = dict(differential["cases"])
        assert "routes" not in cohorts.pop("division_reference")
        assert len(cohorts) == 6
        for label, cohort in sorted(cohorts.items()):
            legacy = paired["subjects"][label]["legacy"]
            exact = pinned(PAIRED / f"generated/{label}.bpl")
            assert digest(exact) == legacy["boogie_sha256"] == cohort["exact_boogie_sha256"]
            target, = re.findall(rb"^procedure (body_function_\w+)\(", exact, re.MULTILINE)
            target = target.decode()
            assert target == cohort["body_goal"]
            source = f"{label}.bpl"
            (root / source).write_bytes(exact)
            shim, shim_query = selected_route([args.shim], target, source, args.z3, root, env)
            direct, direct_query = selected_route([args.dotnet, entry], target, source, args.z3, root, env)
            assert shim == direct and shim_query == direct_query
            archived = cohort["routes"]["boogie"]
            assert shim == {"counts": archived["verified_and_error_counts"], "diagnostic": archived["diagnostic"],
                            "exit": archived["exit"]}
            result = replay_query(shim_query, "unsat" if legacy["published"] else "sat",
                                  label, legacy["provided_domain"], args.z3, root, env)
            results[label] = {"input_sha256": digest(exact), "goal": target, "both_routes": shim,
                              "first_query_sha256": digest(shim_query), "first_query": shim_query.decode(),
                              "query_replay": result}
        missing = selected_route([args.shim], MISSING, "guarded_reference.bpl", args.z3, root, env)
        assert missing == selected_route([args.dotnet, entry], MISSING, "guarded_reference.bpl", args.z3, root, env)
        assert missing[1] is None
    ledger = {
        "source_revision": PIN, "python": platform.python_version(), "host_architecture": platform.machine(),
        "package": package, "signature_verification": signature, "nuget_content_hash": nuget_hash,
        "runtime": runtime, "tools_sha256": tools,
        "archived_receipts_sha256": {"paired": digest(original), "why3_differential": digest(differential_bytes)},
        "named_obligations": results, "absent_name_control": missing[0],
    }
    args.output.write_text(json.dumps(ledger, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    main()
