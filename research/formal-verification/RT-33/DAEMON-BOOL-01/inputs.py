"""Published inputs only. Use historical signed clauses, no old verdicts."""

from pathlib import Path
import hashlib
import runpy

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
SOURCE = HERE.parent / "TYPED-INTEGRATION-01/roster.py"
PROFILE = "bool-clause/v1"
EVIDENCE = "model-or-false-indices/v1"


def script(commands):
    lines = []
    for command in commands:
        if isinstance(command, str):
            lines.append(f"({command} 1)")
            continue
        (op, arg), = command.items()
        if op == "declare":
            lines.append(f"(declare-const b{arg} Bool)")
            continue
        args = " ".join(f"b{x}" if x > 0 else f"(not b{-x})" for x in arg)
        if op == "check":
            lines.append(f"(check-sat-assuming ({args}))" if arg else "(check-sat)")
        else:
            body = args if len(arg) == 1 else f"(or {args})"
            lines.append(f"(assert {body})")
    return "\n".join(lines)


def cases():
    if hashlib.sha256(SOURCE.read_bytes()).hexdigest() != (
            "04aa7ea8fcc34c5f0e76758ec22cd51549f262fff35cdabfd3e259899ee4ff40"):
        raise ValueError("unexpected source")
    source = runpy.run_path(str(SOURCE))["source"]
    def base(kind):
        item = source(kind)
        return ([{"declare": i} for i in range(1, 8)]
                + [{"assert": row} for row in item["body"] + item["dependency"]])
    full = base("base")
    nested = full + ["push", {"assert": [7]}, "push", {"assert": [-4]}, "pop"]
    for name, prefix, assumptions, rows in [
        ("exact", full, [-1], 128),
        ("edited", base("edit"), [-1], 128),
        ("inner", nested, [-4], 128),
        ("outer", nested+["pop"], [-4], 128),
        ("plain", full, [], 128),
        ("short", full, [-1], 127),
        ("cancel", full, [-1], 128),
        ("zero", full, [-1], 0),
        ("downgrade", full, [-1], 128),
        ("theory", full, [-1], 128),
        ("underflow", full+["pop"], [], 128),
        ("undeclared", full, [8], 128),
    ]:
        cmds = prefix + [{"check": assumptions}]
        for route in ("commands", "wire"):
            request = dict(action="start", profile=PROFILE, evidence=EVIDENCE, rows=rows)
            request[route] = cmds if route == "commands" else script(cmds)
            if name == "downgrade":
                request["evidence"] = "solver-only"
            if name == "theory":
                request["profile"] = "QF_LIA"
            yield name, route, cmds, request
