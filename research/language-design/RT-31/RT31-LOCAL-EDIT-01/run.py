"""Freeze one complete phase without releasing evaluations to the editor."""
import hashlib
import json
import platform
import random
import resource
import subprocess
import sys
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
BASE = "1233bb1dc2c38873df7735e62ec8f39e9300a982"
ROOT = HERE.parents[3]
OLD = HERE.parent / "RT31-NATIVE-UNMASKED-01"
sys.path.insert(0, str(OLD))
import backend as b


def digest(data):
    return hashlib.sha256(data).hexdigest()


def encode(obj):
    return json.dumps(obj, separators=(",", ":")).encode()


def render(engine, p, row):
    return engine["render"](p, b.node(engine, row)) if row else "UNSUPPORTED"


def training(engine):
    rows = []
    for i in range(1, 5):
        for mode in ("op", "pin"):
            a = [mode, i, -i, False]
            edits = [
                (f"Set right offset to {10+i}", [mode, 10+i, -i, False]),
                (f"Set fallback offset to {-10-i}", [mode, i, -10-i, False]),
                ("Pin primary", ["pin", i, -i, False]) if mode == "op" else
                ("Use named provider", ["op", i, -i, False]),
                ("Await stream input", None),
            ]
            for req, target in edits:
                for p in b.PROFILES:
                    rows.append([[req, render(engine, p, a)], render(engine, p, target)])
    return rows


def plan(engine, phase):
    rng = random.Random(3125)
    rows = training(engine)
    cases = json.loads((HERE / "cases.json").read_bytes())[phase]
    for i, (family, req, initial, target) in enumerate(cases):
        case = dict(initial=initial, target=target)
        checks = b.controls(engine, case)
        for p in rng.sample(b.PROFILES, 3):
            prompt = [req, render(engine, p, initial)]
            gold = render(engine, p, target)
            t = time.monotonic_ns()
            assert len(encode(prompt)) <= 2048 and len(gold.encode()) + 1 <= 512
            assert b.parse_and_grade(engine, p, case, gold.encode())["status"] == (
                "accepted" if target else "unsupported")
            stale = b.parse_and_grade(engine, p, case, prompt[1].encode())
            assert stale["status"] == ("value-error" if target else "unsupported-mishandled")
            assert time.monotonic_ns() - t < 10**10
            data = encode([rows, prompt])
            slot = dict(phase=phase, index=i, family=family, profile=p, prompt=prompt,
                        request_sha256=digest(data), known_bytes=len(gold.encode()) + 1,
                        control=checks[p])
            yield slot, data, case


def model_bytes():
    return (HERE / "model.py").read_bytes()


def execute(data):
    with tempfile.TemporaryDirectory() as tmp:
        Path(tmp, "model.py").write_bytes(model_bytes())
        cpu = resource.getrusage(resource.RUSAGE_CHILDREN)
        t = time.monotonic_ns()
        try:
            proc = subprocess.run([sys.executable, "-ISB", "model.py"], cwd=tmp, env={},
                                  input=data, capture_output=True, timeout=10)
            output = proc.stdout
            status = "crash" if proc.returncode else "cap" if len(output)+1 > 512 else "ok"
        except subprocess.TimeoutExpired as exc:
            output, status = exc.stdout or b"", "timeout"
        wall = time.monotonic_ns() - t
        end = resource.getrusage(resource.RUSAGE_CHILDREN)
        if wall > 10**10:
            status = "timeout"
        return dict(output=output.decode(), status=status, wall_ns=wall,
                    cpu_us=round(1e6*(end.ru_utime+end.ru_stime-cpu.ru_utime-cpu.ru_stime)))


def setup():
    assert __debug__ and platform.python_version() == "3.12.14"
    for name in ("backend.py", "protocol.json"):
        path = OLD / name
        assert path.read_bytes() == subprocess.check_output(
            ["git", "show", BASE + ":" + str(path.relative_to(ROOT))], cwd=ROOT)
    return b.engine(HERE, json.loads((OLD / "protocol.json").read_bytes()))


def collect():
    phase, output = sys.argv[1:]
    assert phase in ("development", "heldout")
    if phase == "heldout":
        lock = json.loads((HERE / "selection.json").read_bytes())
        assert lock["qualified"] and lock["raw"] == digest((HERE / "development.json").read_bytes())
    with setup() as engine:
        roster = list(plan(engine, phase))
        with open(output, "x") as f:
            for slot, data, _ in roster:
                print(encode(dict(slot, **execute(data))).decode(), file=f, flush=True)


if __name__ == "__main__":
    collect()
