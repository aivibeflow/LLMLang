"""Relink the four archived T49 modules and check the ten public organizer rows."""

import argparse
from fractions import Fraction
from hashlib import sha256
import json
from pathlib import Path
import platform
import re
import runpy
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[3]
SOURCE = HERE.parent / "T49-CHECKED-DIVIDE-IR-01"
PIN = "f4f617d15253e816920e65d2f582500ae40683bb"
LOW, HIGH = -(1 << 31), (1 << 31) - 1
ZERO, OVERFLOW = 1 << 32, (1 << 32) + 1
CASES = (
    (LOW, 0, -1, False, True),
    (LOW, 0, -1, True, True),
    (LOW, -1, 0, True, True),
    (LOW, 2, -1, True, True),
    (HIGH, 1, 0, True, False),
    (LOW, 2, 0, True, False),
    (-17, 5, -4, True, True),
    (19, -4, -4, True, True),
    (4, 9, 0, True, True),
    (27, 4, 8, True, False),
)
EXPECTED = (
    (LOW, [1, 2], 0),
    (ZERO, [1], 0),
    (OVERFLOW, [1], 0),
    (OVERFLOW, [1, 3, -1073741824], 1),
    (OVERFLOW, [1, 3, HIGH, 4, HIGH], 1),
    (LOW, [1, 3, -1073741824, 4, -1073741824], 1),
    (1, [1, 3, -3, 4, 4], 2),
    (-8, [1, 3, -4, 4, -4], 2),
    (ZERO, [1, 3, 0], 1),
    (12, [1, 3, 6, 4, 6], 1),
)


def row_hashes():
    """Record exact public organizer-row identities at the pinned revision."""
    raw = subprocess.check_output(["git", "show", f"{PIN}:agent-test-tasks/secret.md"], cwd=ROOT)
    rows = [row for row in raw.splitlines() if re.match(rb"^\| T49\.\d{2} \|", row)]
    assert [row[2:8].decode() for row in rows] == [f"T49.{n:02}" for n in range(1, 11)]
    return [sha256(row).hexdigest() for row in rows]


def mathematical(values, reuse):
    """Evaluate selected denominators with exact rational truncation and I32 bounds."""
    x, d, e, enabled, replace = values
    if not enabled:
        return x, [1, 2], 0
    trace, quotients, count = [1], [], 0
    for tag, denominator in ((3, d), (4, e if replace else d)):
        if tag == 4 and reuse and not replace:
            quotient = quotients[0]
        else:
            if denominator == 0:
                return ZERO, trace, count
            quotient = int(Fraction(x, denominator))
            if not LOW <= quotient <= HIGH:
                return OVERFLOW, trace, count
            count += 1
        quotients.append(quotient)
        trace.extend((tag, quotient))
    total = sum(quotients)
    return (total if LOW <= total <= HIGH else OVERFLOW), trace, count


def edit(source, replacements):
    """Require each control edit to bind exactly one point in the archived module."""
    for old, new in replacements:
        assert source.count(old) == 1, old
        source = source.replace(old, new)
    return source


def variants(source):
    """Seed concrete IR faults while retaining the subject ABI."""
    split = "  br i1 %replace, label %bb9, label %bb10"
    return {
        "precheck": edit(source, [
            ("  br i1 %enabled, label %bb3, label %bb1",
             "  br i1 %enabled, label %premature, label %bb1\n\n"
             "premature:\n  %replacement.zero = icmp eq i32 %e, 0\n"
             "  %invalid.early = and i1 %replace, %replacement.zero\n"
             "  br i1 %invalid.early, label %zero.early, label %bb3\n\n"
             "zero.early:\n  ret i64 4294967296"),
        ]),
        "wide-sum": edit(source, [
            ("  br i1 %_42, label %bb18, label %bb17", "  br label %bb17"),
            ("  br i1 %_43, label %bb18, label %bb19", "  br label %bb19"),
        ]),
        "always-reuse": edit(source, [(split, "  br label %bb10")]),
        "zero-reuse": edit(source, [
            (split, "  %q.zero = icmp eq i64 %q, 0\n"
             "  %q.nonzero = xor i1 %q.zero, true\n"
             "  %replace.nonzero = and i1 %replace, %q.nonzero\n"
             "  br i1 %replace.nonzero, label %bb9, label %bb10"),
        ]),
        "swapped-labels": edit(source, [
            ("  store i64 3, ptr %_0.i9", "  %first.tag = select i1 %replace, i64 3, i64 4\n"
             "  store i64 %first.tag, ptr %_0.i9"),
            ("  store i64 4, ptr %_0.i7", "  %second.tag = select i1 %replace, i64 4, i64 3\n"
             "  store i64 %second.tag, ptr %_0.i7"),
        ]),
    }


def observe_cases(fixture, functions):
    """Check the references and compare real control observations to specified outcomes."""
    evidence = {}
    for index, (values, expected, key_hash) in enumerate(zip(CASES, EXPECTED, row_hashes(), strict=True), 1):
        assert mathematical(values, True) == expected
        original = fixture["observe"](functions["original"], values)
        optimized = fixture["observe"](functions["optimized"], values)
        assert original == mathematical(values, False)
        assert optimized == expected and original[:2] == optimized[:2]
        evidence[f"T49.{index:02}"] = {
            "values": values, "public_key_sha256": key_hash,
            "original": original, "optimized": optimized,
        }
    controls = (
        ("T49.01", "eager", (ZERO, [1], 0)),
        ("T49.03", "precheck", (ZERO, [1], 0)),
        ("T49.05", "wide-sum", (2 * HIGH, [1, 3, HIGH, 4, HIGH], 1)),
        ("T49.07", "always-reuse", (-6, [1, 3, -3, 4, -3], 1)),
        ("T49.09", "zero-reuse", (0, [1, 3, 0, 4, 0], 1)),
        ("T49.10", "swapped-labels", (12, [1, 4, 6, 3, 6], 1)),
        ("T49.10", "wrong-operand", (9, [1, 3, 6, 4, 3], 2)),
    )
    for case, route, expected in controls:
        row = evidence[case]
        result = fixture["observe"](functions[route], row["values"])
        assert result == expected and result != row["optimized"], (case, route, result)
        row.setdefault("controls", {})[route] = result
    # A valid speculative divide can leave result and events intact. The counter detects it.
    values = (19, -4, -4, False, True)
    ordinary = fixture["observe"](functions["optimized"], values)
    speculative = fixture["observe"](functions["eager"], values)
    assert ordinary == (19, [1, 2], 0) and speculative == (19, [1, 2], 1)
    evidence["T49.01"]["count_only_companion"] = [values, ordinary, speculative]
    return evidence


def main():
    """Verify archival provenance, run the relinked subjects, and emit measured evidence."""
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("rustc", "llc", "cc"):
        parser.add_argument(name, type=lambda raw: Path(raw).resolve(strict=True))
    args = parser.parse_args()
    assert platform.machine() == "x86_64" and platform.system() == "Linux"
    sys.path.insert(0, str(SOURCE))
    fixture = runpy.run_path(str(SOURCE / "run.py"))
    receipt_path = SOURCE / "evidence.json"
    receipt = json.loads(receipt_path.read_text())
    digests = {name: sha256(getattr(args, name).read_bytes()).hexdigest() for name in ("rustc", "llc", "cc")}
    assert all(value == receipt["tools"][name] for name, value in digests.items())
    sysroot = Path(subprocess.check_output([str(args.rustc), "--print", "sysroot"], text=True).strip())
    rustlib, = (sysroot / "lib/rustlib/x86_64-unknown-linux-gnu/lib").glob("libstd-*.so")
    assert sha256(rustlib.read_bytes()).hexdigest() == receipt["rust_std_sha256"]
    with TemporaryDirectory(prefix="llmlang-t49-controls-") as temporary:
        folder = Path(temporary)
        routes = {}
        for name in ("original", "optimized", "eager", "wrong-operand"):
            module = folder / f"{name}.ll"
            shutil.copyfile(SOURCE / "generated" / module.name, module)
            assert sha256(module.read_bytes()).hexdigest() == receipt["artifacts"][module.name]
            routes[name] = module
        for name, content in variants(routes["optimized"].read_text()).items():
            module = folder / f"{name}.ll"
            module.write_text(content)
            routes[name] = module
        identities = {name: sha256(module.read_bytes()).hexdigest() for name, module in routes.items()}
        stale = [name for name, identity in identities.items() if identity != receipt["artifacts"]["optimized.ll"]]
        assert stale == [name for name in routes if name != "optimized"]
        functions = {name: fixture["load"](fixture["link"](args, module, rustlib))
                     for name, module in routes.items()}
        observations = observe_cases(fixture, functions)
    output = {
        "source_revision": PIN,
        "scope": "public development rows; bounded native observations",
        "original_receipt_sha256": sha256(receipt_path.read_bytes()).hexdigest(),
        "tools": {name: {"sha256": value, "version": subprocess.check_output(
            [str(getattr(args, name)), "--version"], text=True).splitlines()[0]}
            for name, value in digests.items()},
        "python": platform.python_version(), "platform": "Linux x86-64",
        "rust_std_sha256": receipt["rust_std_sha256"],
        "module_sha256": identities, "not_bound_by_optimized_receipt": stale,
        "observations": observations,
    }
    print(json.dumps(output, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
