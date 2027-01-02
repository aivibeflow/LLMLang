"""Compare named Why3 and Boogie obligations with the frozen direct scalar suite."""

import argparse
from configparser import ConfigParser
from hashlib import sha256
import json
from os import environ
from pathlib import Path
import platform
import re
import subprocess
from tempfile import TemporaryDirectory
from time import perf_counter_ns

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
PIN = "dad3d6c90d8970cf5a1d31472eddd05ff473095d"
PAIRED = HERE.parent / "NATIVE-VCG-PAIRED-01"
WHY3_LAUNCHER = HERE.parent / "WHY3-BOOGIE-ADAPTER-01/why3-debian"
LOW, HIGH = -(2**63), 2**63 - 1
ROUTES = ("boogie", "why3", "z3", "cvc5")
ROUNDS = 3
GOAL = "verify'vc"


def exact(path):
    """Read the selected public artifact from immutable history."""
    data = subprocess.check_output(["git", "show", f"{PIN}:{path.relative_to(ROOT)}"], cwd=ROOT)
    assert data == path.read_bytes()
    return data


def digest(data):
    """Retain exact byte identity for the fixtures, inputs and executables."""
    return sha256(data).hexdigest()


def whyml(family, legacy):
    """Render one bounded source shape and its independently stated postcondition."""
    body = legacy["exact_source"]
    arithmetic = re.fullmatch(r"\{ return n \+ ([12]); \}", body)
    guard = re.fullmatch(r"\{ if n (<|==) (-?[0-9]+) \{ return n; \} return n \+ 1; \}", body)
    if guard:
        comparison, limit = guard.groups()
        condition = f"if n {'=' if comparison == '==' else '<'} {limit} then (0, n) else "
        amount = "1"
    else:
        assert arithmetic
        condition, amount = "", arithmetic[1]
    post = {
        "guarded": "if n < 0 then n else n + 1",
        "increment": "n + 1",
        "saturating": f"if n = {HIGH} then n else n + 1",
    }[family]
    assert legacy["result_postcondition"] == {
        "guarded": "(n < 0 and result == n) or (n >= 0 and result == n + 1)",
        "increment": "result == n + 1",
        "saturating": f"(n == {HIGH} and result == n) or (n < {HIGH} and result == n + 1)",
    }[family]
    lower, upper = legacy["provided_domain"]
    return (f"module Fixture\n  use int.Int\n  let verify (n: int) : (int, int)\n"
            f"    requires {{ {lower} <= n /\\ n <= {upper} }}\n"
            f"    ensures {{ result = (0, {post}) }}\n"
            f"  = {condition}let sum = n + {amount} in\n"
            f"    if {LOW} <= sum && sum <= {HIGH} then (0, sum) else (1, 0)\nend\n")


def invocation(command, root, env, *, wire=None):
    """Run one complete CLI invocation and sample its monotonic elapsed time."""
    start = perf_counter_ns()
    result = subprocess.run(command, cwd=root, env=env, input=wire, text=True,
                            capture_output=True, timeout=30)
    return result, perf_counter_ns() - start


def disposition(route, reply, expected):
    """Require the selected obligation and distinguish differing result vocabularies."""
    assert not reply.stderr, (route, reply.stderr)
    if route == "boogie":
        summary = re.search(r"finished with (\d+) verified, (\d+) errors?", reply.stdout)
        counts = list(map(int, summary.groups())) if summary else None
        assert reply.returncode == 0 and counts == ([1, 0] if expected == "unsat" else [0, 1]), reply.stdout
        if expected == "sat":
            assert "A postcondition might not hold" in reply.stdout or "a postcondition could not be proved" in reply.stdout
        return {"exit": reply.returncode, "verified_and_error_counts": counts,
                "diagnostic": "failed-postcondition" if expected == "sat" else "verified"}
    if route == "why3":
        data = json.loads(reply.stdout)
        assert data["term"]["goal_name"] == GOAL
        answer = data["prover-result"]["answer"]
        assert (reply.returncode, answer) == ((0, "Valid") if expected == "unsat" else (2, "Unknown\n(sat)")), reply.stdout
        return {"exit": reply.returncode, "goal": GOAL, "diagnostic": answer}
    assert reply.returncode == 0 and reply.stdout.splitlines()[0] == expected
    return {"exit": reply.returncode, "diagnostic": expected, "stdout": reply.stdout.strip()}


def replay_witness(label, legacy, command, root, env, wire):
    """Request and independently evaluate a fresh disagreement witness outside the timings."""
    reply, _ = invocation(command, root, env, wire="(set-option :produce-models true)\n" + wire + "(get-value (n))\n")
    number = re.fullmatch(r"sat\s+\(\(n\s+(\d+|\(- \d+\))\)\)\s*", reply.stdout)
    assert reply.returncode == 0 and not reply.stderr and number, reply.stdout
    token = number[1]
    value = -int(token[3:-1]) if token.startswith("(- ") else int(token)
    low, high = legacy["provided_domain"]
    assert low <= value <= high
    source_value = {
        "guarded_fault": value if value < 1 else value + 1,
        "increment_fault": value + 2,
        "saturating_fault": value + 1,
    }[label]
    required = {
        "guarded_fault": value if value < 0 else value + 1,
        "increment_fault": value + 1,
        "saturating_fault": value if value == HIGH else value + 1,
    }[label]
    observed = source_value if LOW <= source_value <= HIGH else "ArithmeticOverflow"
    assert observed != required
    return {"n": value, "source_outcome": observed, "specified_value": required}


def prepare(root, label, record, tools, env):
    """Bind actual input bytes to the exact translated or captured named condition."""
    legacy = record["legacy"]
    family, _ = label.split("_")
    mlw = whyml(family, legacy)
    bpl = exact(PAIRED / "generated" / f"{label}.bpl")
    assert digest(bpl) == legacy["boogie_sha256"]
    target, = re.findall(rb"^procedure (body_function_\w+)\(", bpl, re.MULTILINE)
    bpl_path = f"{label}.bpl"
    mlw_path = f"{label}.mlw"
    (root / bpl_path).write_bytes(bpl)
    (root / mlw_path).write_text(mlw)
    query = record["candidate"]["direct_checks"]["conformance"]
    wire = query["wire"]
    assert digest(wire.encode()) == query["wire_sha256"]
    why = [tools.why3, "prove", "-P", "Z3,4.13.3,", mlw_path, "-T", "Fixture", "-G", GOAL]
    out = root / label
    out.mkdir()
    result, _ = invocation([*why, "-o", label], root, env)
    assert result.returncode == 0 and not result.stderr, (result.stdout, result.stderr)
    exported, = list(out.glob("*.smt2"))
    smt = exported.read_text()
    expected = "unsat" if legacy["published"] else "sat"
    replay, _ = invocation([tools.z3, "-in", "-smt2"], root, env, wire=smt)
    assert replay.returncode == 0 and replay.stdout.splitlines()[0] == expected and not replay.stderr
    commands = {
        "boogie": [tools.boogie, f"/proc:{target.decode()}", "/proverOpt:SOLVER=z3",
                   f"/proverOpt:PROVER_PATH={tools.z3}", bpl_path],
        "why3": [*why, "--json"],
        "z3": [tools.z3, "-in", "-smt2"],
        "cvc5": [tools.cvc5, "--lang=smt2", "--produce-models"],
    }
    result = {"legacy_source": legacy["exact_source"], "legacy_bindings": legacy["identities"],
              "body_goal": target.decode(), "provided_domain": legacy["provided_domain"],
              "confirmed_source_witnesses": legacy["confirmed_source_witnesses"],
              "subject_envelope_sha256": record["candidate"]["envelope_sha256"],
              "expected_search": expected, "whyml": mlw, "exported_why3_smt2": smt,
              "why3_smt2_sha256": digest(smt.encode()), "exact_boogie_sha256": digest(bpl),
              "direct_wire_sha256": digest(wire.encode()),
              "input_bytes": {"boogie": len(bpl), "why3": len(mlw.encode()), "direct": len(wire.encode())}}
    return commands, wire, expected, result


def main():
    """Run the equal-cohort comparison and separate measured elapsed times from stable results."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("why3", "boogie", "z3", "cvc5"):
        parser.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    parser.add_argument("--timings", type=Path, required=True)
    tools = parser.parse_args()
    assert tools.why3 == WHY3_LAUNCHER.resolve()
    launcher = exact(WHY3_LAUNCHER)
    original = exact(PAIRED / "evidence.json")
    archived = json.loads(original)
    tool_hash = {name: digest(getattr(tools, name).read_bytes()) for name in ROUTES}
    assert all(tool_hash[name] == archived["tools_sha256"][name] for name in ("boogie", "z3", "cvc5"))
    bundle = Path(environ["WHY3_BUNDLE"])
    tool_hash["why3_executable"] = digest((bundle / "root/usr/bin/why3").read_bytes())
    tool_hash["proot_executable"] = digest((bundle / "proot/usr/bin/proot").read_bytes())
    assert tool_hash["why3"] == digest(launcher)
    config = ConfigParser(interpolation=None)
    assert config.read(environ["WHY3CONFIG"])
    prover = config["partial_prover"]
    assert prover["name"].strip('"') == "Z3" and prover["version"].strip('"') == "4.13.3"
    assert Path(prover["path"].strip('"')).samefile(tools.z3)
    env = environ | {"LC_ALL": "C"}
    times, observations = [], {}
    with TemporaryDirectory(prefix="llmlang-vcg-why3-") as scratch:
        root = Path(scratch)
        for label, record in archived["subjects"].items():
            if label == "division_reference":
                assert record["legacy"]["published"] and record["candidate"]["status"] == "UNSUPPORTED"
                observations[label] = {"legacy_published": True, "candidate": "UNSUPPORTED",
                                       "why3": "outside the matched profile"}
                continue
            commands, wire, expected, result = prepare(root, label, record, tools, env)
            stable = {}
            for index in range(ROUNDS):
                ordered = ROUTES[index:] + ROUTES[:index]
                for route in ordered:
                    reply, ns = invocation(commands[route], root, env, wire=wire if route in ("z3", "cvc5") else None)
                    report = disposition(route, reply, expected)
                    if route in stable:
                        assert report == stable[route]
                    stable[route] = report
                    times.append({"case": label, "route": route, "round": index + 1, "elapsed_ns": ns})
            witnesses = {}
            if expected == "sat":
                witnesses = {route: replay_witness(label, record["legacy"], commands[route], root, env, wire)
                             for route in ("z3", "cvc5")}
            observations[label] = result | {"routes": stable, "fresh_direct_witnesses": witnesses}
    metadata = {"pin": PIN, "tools_sha256": tool_hash, "python": platform.python_version(),
                "paired_receipt_sha256": digest(original), "rounds_per_subject_route": ROUNDS}
    tools.timings.write_text(json.dumps(metadata | {"host": platform.machine(), "kernel": platform.release(),
                                                   "samples": times}, indent=2, sort_keys=True) + "\n")
    print(json.dumps(metadata | {"cases": observations}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
