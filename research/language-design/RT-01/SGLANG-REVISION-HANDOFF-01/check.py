"""Check SGLang's exact schema handoff and workspace-revision representations offline."""

import argparse
from copy import deepcopy
from hashlib import sha256
from importlib.metadata import version
import json
from pathlib import Path
import platform
import subprocess
from unittest.mock import patch

import jsonschema
import sglang as sgl
from sglang.lang.backend import runtime_endpoint

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "e0e1dfb32d147ccb9d9ada361a08d8c8d3f6783c"
BASE = "research/language-design/RT-01/"
GRAMMAR = BASE + "XGRAMMAR-SCALAR-REPLAY-01/"
SGLANG = BASE + "SGLANG-FRONTEND-REPLAY-01/evidence.json"
SCHEMA = GRAMMAR + "edit.schema.json"
ARCHIVE = GRAMMAR + "server.json"
NATIVE_GATE = GRAMMAR + "verify_scalar.py"
TRANSPORT = "in-process-fixture:"
PROMPT = "Keep the fixed contract result 42. Current revision is {revision}."


def sha(data):
    """Identify the exact bytes used by the fixture."""
    return sha256(data).hexdigest()


def require(ok, message):
    """Refuse an unintended or detached test path explicitly."""
    if not ok:
        raise ValueError(message)


def pinned(path):
    """Read one tracked input after verifying exact checkout bytes."""
    data = subprocess.check_output(["git", "show", f"{PIN}:{path}"], cwd=ROOT)
    require(data == (ROOT / path).read_bytes(), f"changed source: {path}")
    return data


@sgl.function
def propose(s, current_revision, schema):
    """Pass one fixed-revision response schema through the real frontend."""
    s += PROMPT.format(revision=current_revision)
    s += sgl.gen("reply", max_tokens=128, temperature=0.0, json_schema=schema)


class Response:
    """Provide only the two return operations this in-process wire hook needs."""

    status_code = 200

    def __init__(self, body):
        self.body = body

    def json(self):
        """Return the fixture response without any request or decoding side effect."""
        return deepcopy(self.body)


def handoff(revision, schema):
    """Capture RuntimeEndpoint's actual outgoing payload at its HTTP call boundary."""
    captured = []

    def intercept(url, *, json=None, api_key=None, verify=None):
        """Record a fixed in-process fixture request and refuse an unexpected route."""
        require(api_key is None and verify is None, "unexpected credentials or verification argument")
        if url == TRANSPORT + "/get_model_info":
            require(json is None, "unexpected model metadata request")
            return Response({"model_path": "local-fixture"})
        require(url == TRANSPORT + "/generate" and json is not None, "unsupported transport call")
        captured.append(deepcopy(json))
        return Response({"text": '{"type":"transport-ack"}', "meta_info": {}})

    with patch.object(runtime_endpoint, "http_request", side_effect=intercept):
        backend = sgl.RuntimeEndpoint(TRANSPORT, admin_api_key="fixture-local-placeholder")
        result = propose.run(current_revision=revision, schema=schema, backend=backend)
        require(result["reply"] == '{"type":"transport-ack"}', "unexpected in-process acknowledgement")
    request, = captured
    require(request["text"] == PROMPT.format(revision=revision), "changed prompt")
    params = request["sampling_params"]
    require(params["json_schema"] == schema and params["max_new_tokens"] == 128 and
            params["temperature"] == 0.0, "changed frontend schema or settings")
    return request


def unique_pairs(items):
    """Reject duplicate field names before checking a numeric revision spelling."""
    result = {}
    for key, value in items:
        require(key not in result, "duplicate field")
        result[key] = value
    return result


def strict_fields(text, allowed):
    """Check the fixed parser shape and exact integer type independently of JSON Schema."""
    try:
        fields = json.loads(text, object_pairs_hook=unique_pairs)
    except ValueError:
        return False
    return (type(fields) is dict and set(fields) == {"op", "expected_revision", "body"}
            and fields["op"] == "replace_body" and type(fields["expected_revision"]) is int
            and fields["expected_revision"] in allowed and type(fields["body"]) is str)


def numeric_schema(base, allowed):
    """Derive the exact integer revision alternatives from the captured scope."""
    schema = deepcopy(base)
    schema["properties"]["expected_revision"] = {"type": "integer", "enum": allowed}
    jsonschema.Draft202012Validator.check_schema(schema)
    return json.dumps(schema, separators=(",", ":"))


def cases(validators):
    """Exercise canonical integers, alternate JSON numbers, and wrong business behavior."""
    def reply(revision, value=42):
        """Create one publicly fixed candidate with a prescribed token spelling."""
        return ('{"op":"replace_body","expected_revision":' + revision +
                ',"body":"{ return ' + str(value) + '; }"}')

    offered = {
        "already_stale_integer": reply("0"),
        "current_integer": reply("1"),
        "current_integer_decimal": reply("1.0"),
        "current_integer_exponent": reply("1e0"),
        "current_wrong_body": reply("1", 41),
        "current_string": reply('"1"'),
        "current_bool": reply("true"),
        "next_integer": reply("2"),
    }
    qualified = {}
    for name, payload in offered.items():
        document = json.loads(payload)
        qualified[name] = {"payload": payload, "by_schema": {
            mode: {"json_schema": validator.is_valid(document),
                   "strict_integer_reader": strict_fields(payload,
                                                          validator.schema["properties"]["expected_revision"]["enum"])}
            for mode, validator in validators.items()}}
    expected = {
        "already_stale_integer": ((True, True), (False, False), (False, False)),
        "current_integer": ((True, True), (True, True), (False, False)),
        "current_integer_decimal": ((True, False), (True, False), (False, False)),
        "current_integer_exponent": ((True, False), (True, False), (False, False)),
        "current_wrong_body": ((True, True), (True, True), (False, False)),
        "current_string": ((False, False), (False, False), (False, False)),
        "current_bool": ((False, False), (False, False), (False, False)),
        "next_integer": ((False, False), (False, False), (True, True)),
    }
    for name, row in qualified.items():
        observed = tuple((result["json_schema"], result["strict_integer_reader"])
                         for result in row["by_schema"].values())
        require(observed == expected[name], f"unexpected canonical revision boundary: {name}")
    return qualified


def archived_controls(blob, frontend, executable):
    """Resolve the previously observed native controls without starting the server."""
    ledger = json.loads(blob)
    actual = sha(executable.read_bytes())
    require(actual == ledger["server_sha256"] == frontend["server_sha256"], "different server byte identity")
    expected = {
        "current_correct": ("r1", "{ return 42; }", "accepted", "published"),
        "current_wrong": ("r1", "{ return 41; }", "accepted", "VerificationFailed"),
        "stale_correct": ("r0", "{ return 42; }", "StaleRevision", None),
    }
    for label, result in ledger["observations"].items():
        received = (result["reply"]["expected_revision"], result["reply"]["body"],
                    result["edit"], result["commit"])
        require(received == expected[label] and result["reply"]["op"] == "replace_body",
                "wrong archived control")
    require(ledger["observations"].keys() == expected.keys(), "missing archived control")
    return ledger


def main():
    """Run the exact offline handoff, shape checks and source reconciliation."""
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("server", type=lambda value: Path(value).resolve(strict=True))
    args = cli.parse_args()
    inputs = {path: pinned(path) for path in (SCHEMA, ARCHIVE, SGLANG, NATIVE_GATE)}
    frontend = json.loads(inputs[SGLANG])
    require(sha(inputs[NATIVE_GATE]) == frontend["fixtures_sha256"]["verify_scalar.py"],
            "different archived verifier helper")
    package = Path(sgl.__file__).resolve().parent
    native_sources = {name: sha((package / name).read_bytes()) for name in frontend["source_sha256"]}
    require(native_sources == frontend["source_sha256"], "different SGLang frontend bytes")
    schemas = {name: numeric_schema(json.loads(inputs[SCHEMA]), allowed)
               for name, allowed in (("numeric_two_revisions", [0, 1]), ("issued_revision_1", [1]),
                                     ("refreshed_revision_2", [2]))}
    requests = {name: handoff(2 if name == "refreshed_revision_2" else 1, schema)
                for name, schema in schemas.items()}
    validators = {name: jsonschema.Draft202012Validator(json.loads(payload["sampling_params"]["json_schema"]))
                  for name, payload in requests.items()}
    routes = cases(validators)
    previous = archived_controls(inputs[ARCHIVE], frontend, args.server)
    delayed = routes["current_integer"]["by_schema"]
    require(delayed["issued_revision_1"]["strict_integer_reader"] and
            not delayed["refreshed_revision_2"]["strict_integer_reader"], "expected delayed scope mismatch")
    output = {
        "repository_pin": PIN, "sglang_pin": frontend["pin"], "sglang_source_sha256": native_sources,
        "jsonschema_release": version("jsonschema"),
        "jsonschema_validator_sha256": sha(Path(jsonschema.validators.__file__).read_bytes()),
        "python": platform.python_version(),
        "checker_sha256": sha(Path(__file__).read_bytes()),
        "source_sha256": {path: sha(data) for path, data in inputs.items()},
        "actual_frontend_payloads_before_http": requests,
        "fixed_payload_checks": routes,
        "archived_toolchain_controls": previous,
        "late_revision_change_fixture": {"issued_revision": 1, "next_workspace_revision": 2,
                                         "accepted_by_issued_shape": True,
                                         "matches_fresh_revision": False,
                                         "server_not_rerun": True},
        "network_requests": 0, "models_called": 0, "toolchain_calls": 0, "native_matcher_calls": 0,
    }
    print(json.dumps(output, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
