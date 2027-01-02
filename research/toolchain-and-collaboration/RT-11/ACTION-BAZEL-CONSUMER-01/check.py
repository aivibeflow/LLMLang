"""Compare an ordinary Bazel remote-cache route against independently rebuilt native outputs."""

import argparse
from hashlib import sha256
import importlib.util
import json
from pathlib import Path
import re
import secrets
from shutil import copyfile
import subprocess
from tempfile import TemporaryDirectory

from google.protobuf.json_format import MessageToDict

from worker import COMPONENTS, identity

HERE = Path(__file__).resolve().parent
REGISTRY = "draft/src/library/language_version.rs"
PRIOR = "research/toolchain-and-collaboration/RT-11/AUTHORIZED-ACTION-TRANSPORT-01/run.py"
STAGE = "research/research-management/registry/stage-3.json"
ORACLE = json.loads((HERE / "inputs.json").read_bytes())
INPUTS = ("action.c", "choice.h", "registry.txt", "tool.json", "worker.py")
OUTPUTS = ("choice.o", "worker-receipt.json")


def canonical(value):
    """Encode the independently named key comparison in a fixed JSON order."""
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def source_pins(checkout):
    """Bind prior reports, actual registry implementation and maintained cache fixture to Git."""
    def archive(path):
        spec = f"{ORACLE['baseline']}:{path}"
        return subprocess.check_output(["git", "-C", checkout, "show", spec])

    register = json.loads(archive(STAGE))
    study, = [item for item in register["studies"] if item["id"] == "build-action-authority"]
    pins = {key: sha256(archive(path)).hexdigest() for key, path in study["reports"].items()}
    pins[REGISTRY] = sha256(archive(REGISTRY)).hexdigest()
    pins[PRIOR] = sha256(archive(PRIOR)).hexdigest()
    assert identity(checkout / PRIOR)["sha256"] == pins[PRIOR]
    assert tuple(re.findall(r'"([^"]+)"', archive(REGISTRY).decode().split("const COMPONENTS:", 1)[1].split("];", 1)[0])) == COMPONENTS
    spec = importlib.util.spec_from_file_location("r3_transport", checkout / PRIOR)
    transport = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(transport)
    return transport, pins


def compiler(path):
    """Record selected executable identity and external assembler/front-end where applicable."""
    version = subprocess.check_output([path, "--version"], text=True).splitlines()[0]
    tool = {"path": str(path), "identity": identity(path), "version": version}
    return tool


def workspace(root, case, tool):
    """Place exact and explicitly varied action inputs in a disposable Bazel workspace."""
    root.mkdir()
    for name in ("BUILD.bazel", "action.c", "worker.py"):
        copyfile(HERE / name, root / name)
    (root / "MODULE.bazel").write_text('module(name = "action_fixture")\n')
    order = list(COMPONENTS)
    if case == "registry":
        order[0], order[1] = order[1], order[0]
    expected = ORACLE["oracle"][case]
    (root / "registry.txt").write_text("\n".join(order) + "\n")
    (root / "choice.h").write_text(f'#define CHOICE_BIAS {expected["header_bias"]}\n')
    (root / "tool.json").write_bytes(canonical(tool) + b"\n")


def observe_native(gcc, scratch, object_bytes, case):
    """Independently link a delivered object and check the pinned finite arithmetic oracle."""
    scratch.mkdir()
    path = scratch / "choice.o"
    path.write_bytes(object_bytes)
    executable = scratch / "probe"
    subprocess.run([gcc, "-std=c17", "-O2", HERE / "probe.c", path, "-o", executable], check=True, timeout=30)
    values = [int(x) for x in subprocess.check_output([executable], text=True, timeout=20).splitlines()]
    expected = ORACLE["oracle"][case]
    assert values == [value + expected["header_bias"] + expected["order_weight"] for value in ORACLE["oracle"]["input_values"]]
    return values


def trace_inventory(trace, root):
    """Locate actual compiler project reads and bounded observed host resources."""
    local = set()
    host = {}
    for line in trace.read_text().splitlines():
        opened = re.search(r'openat\(.*?, "([^"]+)".*?\)\s+=\s+(\d+)', line)
        executed = re.search(r'execve\("([^"]+)".*?\)\s+=\s+0$', line)
        if executed:
            name = executed[1]
        elif opened:
            name = opened[1]
        else:
            continue
        path = Path(name)
        if path.name in ("action.c", "choice.h") and (not path.is_absolute() or path.parent.name.startswith("rt11-worker-")):
            local.add(path.name)
        elif path.is_absolute() and path.is_file() and not name.startswith("/tmp/"):
            host[name] = identity(path)
    assert local == {"action.c", "choice.h"}, (local, root)
    assert host
    return {"project_reads": sorted(local), "observed_host_files": host}


def clean(args, scratch, case, tool):
    """Invoke the selected host compiler outside Bazel with independent read/exec observation."""
    root = scratch / "workspace"
    scratch.mkdir()
    workspace(root, case, tool)
    raw_trace = scratch / "compiler.trace"
    subprocess.run(["/usr/bin/python3", "worker.py", *INPUTS[:-1], *OUTPUTS, "--trace", raw_trace],
                   cwd=root, check=True, timeout=40)
    outputs = {name: (root / name).read_bytes() for name in OUTPUTS}
    receipt = json.loads(outputs["worker-receipt.json"])
    assert receipt["order_weight"] == ORACLE["oracle"][case]["order_weight"]
    return outputs, {"receipt": receipt, "source_discovery": trace_inventory(raw_trace, root),
                     "probe": observe_native(args.gcc, scratch / "probe", outputs["choice.o"], case)}


def helper(root, port, authorization):
    """Use the documented credential helper protocol for synthetic loopback-only accounts."""
    path = root / "credentials"
    script = ("#!/usr/bin/python3\n"
              "import json, sys\n"
              "from urllib.parse import urlparse\n"
              "uri = urlparse(json.load(sys.stdin)['uri'])\n"
              f"assert uri.hostname == '127.0.0.1' and uri.port == {port}\n"
              f"print(json.dumps({{'headers': {{'Authorization': [{authorization!r}]}}}}))\n")
    path.write_text(script)
    path.chmod(0o700)
    return path


def read_log(path):
    """Read the single ordinary native Genrule spawn recorded by Bazel."""
    if not path.exists():
        return None
    text = path.read_text()
    records = []
    decoder = json.JSONDecoder()
    while text.strip():
        row, used = decoder.raw_decode(text.lstrip())
        text = text.lstrip()[used:]
        if row.get("targetLabel") == "//:native":
            records.append(row)
    if not records:
        return None
    row, = records
    return {key: row[key] for key in ("runner", "cacheHit", "exitCode", "inputs", "actualOutputs", "commandArgs")}


def build(args, scratch, case, tool, port, authorization, logger, expected):
    """Run a completely separate Bazel client output base and capture the real cache disposition."""
    scratch.mkdir()
    root = scratch / "workspace"
    workspace(root, case, tool)
    execution = scratch / "execution.json"
    credential = helper(scratch, port, authorization)
    log_offset = logger.stat().st_size
    startup = ["--batch", "--nosystem_rc", "--nohome_rc", "--noworkspace_rc",
               f"--host_jvm_args=-Djavax.net.ssl.trustStore={args.truststore}",
               f"--output_user_root={args.scratch_user}",
               f"--install_base={args.install_base}", f"--output_base={scratch / 'output'}"]
    options = ["--spawn_strategy=local", "--lockfile_mode=off", f"--repository_cache={args.repository_cache}",
               "--remote_retries=0", f"--remote_cache=http://127.0.0.1:{port}",
               f"--credential_helper=127.0.0.1={credential}", f"--execution_log_json_file={execution}"]
    run = subprocess.run([args.bazel, *startup, "build", *options, "//:native"],
                         cwd=root, timeout=120, capture_output=True, text=True)
    observed = read_log(execution)
    response_lines = logger.read_text()[log_offset:].splitlines()
    pattern = r"\b(GET|PUT|HEAD)\s+(\d+)\s+\S+\s+/(ac|cas)/([a-f0-9]{64})(?:\s|$)"
    requests = [{"method": match[1], "status": int(match[2]), "kind": match[3], "key": match[4]}
                for line in response_lines if (match := re.search(pattern, line))]
    outputs = {}
    if run.returncode == 0:
        assert observed, run.stderr
        outputs = {name: (root / "bazel-bin" / name).read_bytes() for name in OUTPUTS}
        assert outputs == expected
        expected_inputs = {name for name in INPUTS}
        observed_inputs = {row["path"]: row for row in observed["inputs"]}
        assert expected_inputs <= observed_inputs.keys()
        for name in INPUTS:
            assert observed_inputs[name]["digest"]["hash"] == identity(root / name)["sha256"]
        assert {Path(row["path"]).name: row["digest"]["hash"] for row in observed["actualOutputs"]} == {
            name: sha256(blob).hexdigest() for name, blob in outputs.items()}
    return {"exit": run.returncode, "spawn": observed, "cache_requests": requests,
            "http_statuses": sorted({int(match[1]) for line in response_lines
                                     if (match := re.search(r"(?:^|\s)([245][0-9]{2})(?:\s|$)", line))}),
            "client_tail": [line.replace(str(scratch), "$TASK").replace(f"127.0.0.1:{port}", "$CACHE")
                            for line in run.stderr.splitlines()
                            if ("Unauthorized" in line or "401" in line or "remote cache hit" in line)]}


def read_action(transport, classes, port, auth, writer, reader):
    """Resolve the actual maintained AC key and any Action body published in CAS."""
    keys = [row["key"] for row in writer["cache_requests"]
            if (row["method"], row["kind"], row["status"]) == ("GET", "ac", 404)]
    key, = keys
    assert any(row == {"method": "PUT", "kind": "ac", "key": key, "status": 200}
               for row in writer["cache_requests"])
    assert any(row == {"method": "GET", "kind": "ac", "key": key, "status": 200}
               for row in reader["cache_requests"])
    status, body = transport.request(port, "GET", f"/cas/{key}", authorization=auth)
    assert status == 200 and sha256(body).hexdigest() == key
    action = classes["Action"].FromString(body)
    available = {}
    for name, ref in (("Command", action.command_digest), ("Directory", action.input_root_digest)):
        status, data = transport.request(port, "GET", f"/cas/{ref.hash}", authorization=auth)
        assert status in (200, 404)
        available[name] = {"status": status, "digest": ref.hash, "bytes": ref.size_bytes}
        if status == 200:
            assert sha256(data).hexdigest() == ref.hash and len(data) == ref.size_bytes
            available[name]["decoded"] = MessageToDict(classes[name].FromString(data))
    return {"key": key, "action_hex": body.hex(), "encoding": MessageToDict(action), "dependencies": available}


def compare(args, transport, classes, scratch, tools, fd):
    """Exercise ordinary misses, authenticated hits and revoked authority across distinct client roots."""
    service = scratch / "service"
    service.mkdir()
    args.scratch_user = scratch / "bazel-user"
    suite = {}
    accounts = {name: secrets.token_urlsafe(22) for name in ("writer", "reader")}
    with transport.remote(service, fd, accounts) as (port, auth):
        for case in ("baseline", "header", "registry", "tool"):
            config = ORACLE["oracle"][case]
            tool = tools[config["compiler"]]
            expected, record = clean(args, scratch / f"clean-{case}", case, tool)
            runner = service / "cache.log"
            writer = build(args, scratch / f"writer-{case}", case, tool, port, auth["writer"], runner, expected)
            assert writer["exit"] == 0 and writer["spawn"]["cacheHit"] is False, writer
            reader = build(args, scratch / f"reader-{case}", case, tool, port, auth["reader"], runner, expected)
            assert reader["exit"] == 0 and reader["spawn"]["cacheHit"] is True, reader
            retrieved_object = scratch / f"reader-{case}/workspace/bazel-bin/choice.o"
            reader["probe"] = observe_native(args.gcc, scratch / f"reader-probe-{case}", retrieved_object.read_bytes(), case)
            action = read_action(transport, classes, port, auth["reader"], writer, reader)
            named = {row["path"]: row["digest"] for row in writer["spawn"]["inputs"]}
            key = sha256(canonical({"inputs": named, "commands": writer["spawn"]["commandArgs"]})).hexdigest()
            suite[case] = {"clean": record, "writer": writer, "reader": reader, "actual_action": action,
                           "named_candidate_key": key}
            if case == "baseline":
                baseline = expected
    with transport.remote(service, fd, {"reader": accounts["reader"]}) as (port, auth):
        ac = f"/ac/{suite['baseline']['actual_action']['key']}"
        revoked_auth = transport.credentials(accounts)["writer"]
        removed_status, _ = transport.request(port, "GET", ac, authorization=revoked_auth)
        retained_status, _ = transport.request(port, "GET", ac, authorization=auth["reader"])
        assert (removed_status, retained_status) == (401, 200)
        revoked = build(args, scratch / "revoked", "baseline", tools["gcc"], port, transport.credentials(accounts)["writer"],
                        service / "cache.log", baseline)
        assert revoked["exit"] or revoked["spawn"]["cacheHit"] is False, revoked
        retained = build(args, scratch / "retained", "baseline", tools["gcc"], port, auth["reader"],
                         service / "cache.log", baseline)
        assert retained["exit"] == 0 and retained["spawn"]["cacheHit"] is True, retained
    return suite, {"revoked": revoked, "retained_reader": retained,
                   "direct_ac_status": {"revoked": removed_status, "retained_reader": retained_status}}


def main():
    """Run the named comparison without contacting any shared cache or deployment."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checkout", type=Path, default=Path.cwd())
    for name in ("bazel", "install-base", "repository-cache", "gcc", "clang"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    parser.add_argument("--truststore", type=Path, default=Path("/etc/ssl/certs/java/cacerts"))
    parser.add_argument("--cache-binary", type=Path)
    parser.add_argument("--archives", type=Path, required=True)
    args = parser.parse_args()
    for name, value in vars(args).items():
        if value is not None:
            setattr(args, name, value.resolve())
    transport, pins = source_pins(args.checkout)
    classes, descriptor_sha, descriptor_revision = transport.descriptor(args.archives)
    tools = {name: compiler(getattr(args, name)) for name in ("gcc", "clang")}
    with TemporaryDirectory(prefix="rt11-bazel-action-") as path:
        with transport.verified_binary(args.cache_binary) as fd:
            rows, authority = compare(args, transport, classes, Path(path), tools, fd)
    print(json.dumps({"experiment": "ACTION-BAZEL-CONSUMER-01", "baseline": ORACLE["baseline"],
                      "pins": pins, "descriptor": {"sha256": descriptor_sha, "revision": descriptor_revision},
                      "bazel": identity(args.bazel), "tools": tools,
                      "cache": {"release": "2.6.4", "sha256": transport.RELEASE_SHA,
                                "upstream": transport.RELEASE_COMMIT},
                      "cases": rows, "authority": authority}, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
