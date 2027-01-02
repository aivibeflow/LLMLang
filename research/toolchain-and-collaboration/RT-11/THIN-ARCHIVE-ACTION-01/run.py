"""Compare regular and thin archive input closure on real local build boundaries."""

import argparse
from hashlib import sha256
from importlib.util import module_from_spec, spec_from_file_location
import json
import os
from pathlib import Path
import platform
import re
from shutil import copyfile, which
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
PROTOCOL = json.loads((HERE / "protocol.json").read_text())
PIN = PROTOCOL["baseline"]
RT11 = "research/toolchain-and-collaboration/RT-11"
TESTS = "draft/build/server/tests"
ARCHIVE = "libarchive_choice.a"
SELECTED = "members/selected.o"
SPARE = "members/spare.o"
MEMBERS = (SELECTED, SPARE)
CMD = ("ld", "-r", "--build-id=none", "-t", "-t", "entry.o", ARCHIVE, "-o", "linked.o")
STATIC_SOURCES = ("entry.c", "member.c", "spare.c", "probe.c")
INPUTS = ("draft/src/server", "draft/src/library", "draft/build/server/Cargo.lock",
          f"{TESTS}/c_import_target.py", f"{TESTS}/mcp_e2e.py", f"{TESTS}/mcp_test_daemon.py",
          "draft/build/server/mcp_client.py")


def digest(raw):
    return sha256(raw).hexdigest()


def identity(path):
    data = path.read_bytes()
    return {"sha256": digest(data), "size": len(data)}


def canonical(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def call(cmd, directory=None, *, check=True):
    return subprocess.run(cmd, cwd=directory, env={**os.environ, "LC_ALL": "C"},
                          capture_output=True, check=check, timeout=30)


def git(checkout, *args):
    return call(["git", "-C", checkout, *args]).stdout


def prior_module(checkout, name, path):
    raw = git(checkout, "show", f"{PIN}:{path}")
    assert raw == (checkout / path).read_bytes()
    spec = spec_from_file_location(name, checkout / path)
    module = module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def info():
    result = {}
    for tool in ("gcc", "ld", "ar", "strace"):
        path = Path(which(tool)).resolve(strict=True)
        result[tool] = {**identity(path), "version": call([path, "--version"]).stdout.decode().splitlines()[0]}
    return result


def compile_member(root, source, output, *options):
    call(["gcc", "-std=c17", "-O2", "-Wall", "-Wextra", "-Werror", "-g0", "-ffreestanding", "-fPIC",
          *options, "-c", source, "-o", output], root)


def prepared(root, selected=11, unused=101):
    """Build an independent complete root with a fresh metadata-only archive."""
    (root / "members").mkdir(parents=True)
    for source in STATIC_SOURCES:
        copyfile(HERE / source, root / source)
    compile_member(root, "entry.c", "entry.o")
    compile_member(root, "member.c", SELECTED, f"-DPOSITIVE_RESULT={selected}")
    compile_member(root, "spare.c", SPARE, f"-DSPARE_VALUE={unused}")
    call(["ar", "crsDT", ARCHIVE, *MEMBERS], root)
    assert (root / ARCHIVE).read_bytes().startswith(b"!<thin>\n")
    assert call(["ar", "t", ARCHIVE], root).stdout.decode().splitlines() == list(MEMBERS)


def real_link(root, *, kind="thin"):
    """Record successful and failed normal linker accesses to the scoped archive."""
    if kind == "regular":
        call(["ar", "crsD", "regular.a", *MEMBERS], root)
        cmd = tuple("regular.a" if part == ARCHIVE else part for part in CMD)
    else:
        cmd = CMD
    output = root / "linked.o"
    output.unlink(missing_ok=True)
    completed = call(["strace", "-f", "-qq", "-e", "trace=openat", "-o", "link.trace", *cmd], root, check=False)
    trace = (root / "link.trace").read_text()
    opened = []
    for path, status in re.findall(r'openat\(AT_FDCWD, "([^"]+)", .*?\) = (-?\d+)', trace):
        if path in (ARCHIVE, "regular.a", *MEMBERS):
            opened.append({"path": path, "opened": int(status) >= 0})
    metadata = {"exit": completed.returncode, "opened": opened, "ld_trace": completed.stdout.decode().splitlines()}
    if completed.returncode:
        assert not output.exists()
        # GNU ld repeats the same open error with different tool path prefixes.
        metadata["stderr"] = completed.stderr.decode().splitlines()
        return metadata
    assert output.exists()
    call(["gcc", "-std=c17", "-O2", "-Wall", "-Wextra", "-Werror", "probe.c", "linked.o", "-o", "probe"], root)
    metadata.update(output=identity(output), values=[int(row) for row in call(["./probe"], root).stdout.splitlines()])
    return metadata


def encoding(classes, available, profile):
    """Build an official candidate REAPI Action from only the chosen declared files."""
    command = classes["Command"](arguments=list(CMD), output_paths=["linked.o"])
    files = {**available, "action-tool-profile.json": canonical(profile)}
    contents = {}
    directories = {}

    def directory(prefix, paths):
        message = classes["Directory"]()
        for name in sorted(path for path in paths if "/" not in path):
            data = paths[name]
            field = message.files.add(name=name)
            field.digest.hash = digest(data)
            field.digest.size_bytes = len(data)
            contents[f"{prefix}{name}"] = {"sha256": digest(data), "size": len(data)}
        for dirname in sorted({path.split("/")[0] for path in paths if "/" in path}):
            nested = {key.removeprefix(f"{dirname}/"): value for key, value in paths.items()
                      if key.startswith(f"{dirname}/")}
            encoded = directory(f"{prefix}{dirname}/", nested)
            child = message.directories.add(name=dirname)
            child.digest.hash = digest(encoded)
            child.digest.size_bytes = len(encoded)
        result = message.SerializeToString(deterministic=True)
        directories[prefix] = result.hex()
        return result

    root_raw = directory("", files)
    command_raw = command.SerializeToString(deterministic=True)
    action = classes["Action"](
        command_digest=classes["Digest"](hash=digest(command_raw), size_bytes=len(command_raw)),
        input_root_digest=classes["Digest"](hash=digest(root_raw), size_bytes=len(root_raw))
    )
    raw = action.SerializeToString(deterministic=True)
    parsed = classes["Action"].FromString(raw)
    assert parsed.input_root_digest.hash == digest(root_raw) and parsed.command_digest.hash == digest(command_raw)
    return {"action_sha256": digest(raw), "action_wire_hex": raw.hex(), "command_sha256": digest(command_raw),
            "command_wire_hex": command_raw.hex(), "directories": directories, "files": contents}


def rows(classes, scratch, profile):
    """Observe a preserved input container and corresponding independent clean states."""
    warm = scratch / "warm"
    prepared(warm)
    baseline_archive = identity(warm / ARCHIVE)
    baseline_files = {name: (warm / name).read_bytes() for name in MEMBERS}
    outcomes = {}
    for scenario in PROTOCOL["cases"]:
        for name, raw in baseline_files.items():
            (warm / name).write_bytes(raw)
        if scenario == "selected-change":
            compile_member(warm, "member.c", SELECTED, "-DPOSITIVE_RESULT=29")
        elif scenario == "unused-change":
            compile_member(warm, "spare.c", SPARE, "-DSPARE_VALUE=104")
        elif scenario == "missing-selected":
            (warm / SELECTED).unlink()
        elif scenario == "missing-unused":
            (warm / SPARE).unlink()

        fresh = scratch / f"clean-{scenario}"
        prepared(fresh, 29 if scenario == "selected-change" else 11, 104 if scenario == "unused-change" else 101)
        for name in MEMBERS:
            if not (warm / name).exists():
                (fresh / name).unlink()
        assert identity(warm / ARCHIVE) == identity(fresh / ARCHIVE) == baseline_archive
        incumbent, clean = real_link(warm), real_link(fresh)
        assert incumbent == clean, (scenario, incumbent, clean)
        encoded = {}
        declared = {name: (warm / name).read_bytes() for name in ("entry.o", ARCHIVE)}
        if all((warm / name).is_file() for name in MEMBERS):
            encoded["full"] = encoding(classes, declared | {name: (warm / name).read_bytes() for name in MEMBERS},
                                        profile)
        if (warm / SELECTED).is_file():
            encoded["selected_only"] = encoding(classes, declared | {SELECTED: (warm / SELECTED).read_bytes()}, profile)
        encoded["container_only"] = encoding(classes, declared, profile)
        regular = None
        if encoded.get("full"):
            regular = real_link(fresh, kind="regular")
            assert regular["exit"] == 0 and regular["values"] == clean["values"]
        outcomes[scenario] = {"preserved_thin": incumbent, "clean_thin": clean,
                              "embedded_regular": regular, "wire": encoded}
    return {"archive": baseline_archive, "ar_roster": list(MEMBERS), "cases": outcomes}


def ordinary(checkout, scratch, executable, module):
    """Check that the ordinary Toolchain requires a regular embedded archive."""
    sys.path.insert(0, str(checkout / "draft/build/server"))
    sys.path.insert(0, str(checkout / TESTS))
    from mcp_e2e import server, shutdown_suite_daemons

    catalog = scratch / "server"
    ready = scratch / "clean-baseline"
    effective = catalog / "native-libraries" / "linux-x86_64"
    try:
        with server(executable, catalog) as client:
            foreign, proof = module.author(client, ready / ARCHIVE)
            actual = module.import_exact(client, foreign)
            client.install_archives(ready / ARCHIVE)
            (effective / "members").mkdir()
            for name in MEMBERS:
                copyfile(ready / name, effective / name)
            assert all((effective / name).is_file() for name in MEMBERS)
            result = client.call("build_package", actual, succeeds=False)
            assert result["code"] == "BuildFailed" and "regular static archive" in result["message"], result
            measurements = {}
            for scenario, expected in (("baseline", 11), ("selected-change", 29)):
                group = scratch / f"clean-{scenario}"
                regular = group / "ready" / ARCHIVE
                regular.parent.mkdir()
                copyfile(group / "regular.a", regular)
                client.install_archives(regular)
                built = client.call("build_package", actual)
                artifact = Path(built["artifact"])
                assert built["snapshot_id"] == actual["snapshot_id"] and built["verification_status"] == "unchecked"
                observed = module.independent_values(artifact)
                assert observed == [17, expected, expected]
                imported, = built["native_imports"].values()
                assert imported["symbol"] == "classify"
                measurements[scenario] = {"artifact": identity(artifact), "installed": identity(regular),
                                          "native": observed,
                                          "build_verification": built["verification_status"]}
            return {"thin_refusal": result, "regular_builds": measurements, "preview": proof["status"],
                    "compatible_member_files_present_during_thin_refusal": True}, [x["snapshot_id"] for x in foreign]
    finally:
        shutdown_suite_daemons()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("checkout", "server", "archives", "identities"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    args = parser.parse_args()
    checkout = args.checkout.resolve(strict=True)
    executable = args.server.resolve(strict=True)
    assert identity(executable)["sha256"] == PROTOCOL["server_sha256"]
    assert not git(checkout, "diff", "--name-only", PROTOCOL["server_source"], PIN, "--", *INPUTS)
    assert not git(checkout, "diff", "--name-only", PIN, "--", *INPUTS)
    reapi = prior_module(checkout, "existing_reapi", f"{RT11}/AUTHORIZED-ACTION-TRANSPORT-01/run.py")
    archive = prior_module(checkout, "existing_archive", f"{RT11}/ARCHIVE-ACTION-IDENTITY-01/check.py")
    classes, schema, upstream = reapi.descriptor(args.archives.resolve(strict=True))
    tools = info()
    with TemporaryDirectory(prefix="llmlang-thin-archive-") as temporary:
        scratch = Path(temporary)
        os.environ["TMPDIR"] = str(scratch)
        results = rows(classes, scratch, {"tool": tools["ld"], "machine": platform.machine(), "format": "GNU ELF relocatable"})
        supported, snapshots = ordinary(checkout, scratch, executable, archive)
    args.identities.write_text(json.dumps(snapshots, indent=2, sort_keys=True) + "\n")
    print(json.dumps({
        "baseline": PIN, "results": results, "ordinary": supported, "tools": tools,
        "reapi": {"schema_sha256": schema, "upstream_revision": upstream},
        "fixture_inputs": {name: identity(HERE / name) for name in ("protocol.json", "run.py", *STATIC_SOURCES)},
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
