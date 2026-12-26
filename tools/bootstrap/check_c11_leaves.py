"""Check generated C ABI and control flow against the maintained parser oracle's cases."""
from concurrent.futures import ThreadPoolExecutor
import ctypes as c
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
PACKAGE = ROOT / "draft/packages/bootstrap_rust_compiller"
PUBLICATION = ROOT / "draft/build/server/tests/fixtures/compiler_publication.json"
WORD = c.c_uint64


class Span(c.Structure):
    _fields_ = [("data", c.c_char_p), ("length", WORD)]

    @classmethod
    def of(cls, data):
        return cls(data or None, len(data))


def exercise(lib, ids):
    scan, field = (getattr(lib, "ll_" + ids[k]) for k in ("scan", "field_end"))
    scan.argtypes = [Span, WORD, Span, c.POINTER(WORD)]
    field.argtypes = [Span, WORD, c.POINTER(WORD)]
    scan.restype = field.restype = c.c_bool
    result = WORD(42)
    assert not field(Span(None, 1), 0, c.byref(result)) and result.value == 42
    assert not scan(Span(None, 0), 0, Span(None, 0), None)

    def check(fn, want, *args):
        assert fn(*args, c.byref(result)) and result.value == want, (result.value, want)

    # Independent byte and window oracles from compiler_parser_oracle.rs.
    def word(a):
        return bytes([a]).isalnum() or a == 95

    for a in range(256):
        for b in range(256):
            blocked = word(a) and (word(b) or b >= 128)
            want = 3 if a in b" \t\n\r" or blocked else 1
            check(scan, want, Span.of(bytes([a, b])), 0, Span.of(bytes([a])))
    for data, start, token, want in (
        (b"", 0, b"", 0), (b" \r\t\n", 0, b"", 4),
        (b" ", 2**64 - 1, b"", 2), (b"abc", 1, b"bc", 3),
        (b"abc", 1, b"bd", 4), (b"abc", 1, b"bcd", 4),
    ):
        check(scan, want, Span.of(data), start, Span.of(token))
    for count in (0, 1, 2, 255, 256, 65536, 1 << 24, 2**32 - 1):
        data = bytes(2) + count.to_bytes(4, "little") + bytes(258)
        for length in range(len(data) + 1):
            for start in (0, 1, 2, 3, 264, 2**64 - 1):
                header = data[:length][start:start + 4]
                end = start + 4 + int.from_bytes(header, "little")
                want = end if len(header) == 4 and end <= length else length + 1
                check(field, want, Span.of(data[:length]), start)


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main(emitter, output):
    if not __debug__:
        raise RuntimeError("assertions required")
    output.mkdir()
    rows = json.loads(PUBLICATION.read_bytes())["rows"]
    ids = {k: rows[k]["implementation"] for k in ("scan", "field_end")}
    gcc = Path(shutil.which("gcc")).resolve()
    commands = []
    link_inputs = {}

    def run(*args):
        commands.append(list(map(str, args)))
        return subprocess.run(args, cwd=output, check=True, stdout=subprocess.PIPE, text=True).stdout

    def emit(pin):
        return subprocess.run([emitter, PACKAGE, pin], capture_output=True)

    pins = [*ids.values(), *ids.values(), "0" * 64, rows["quoted_pin"]["implementation"]]
    with ThreadPoolExecutor(max_workers=3) as pool:
        results = list(pool.map(emit, pins))
    for name, first, again in zip(ids, results[:2], results[2:4], strict=True):
        if first.returncode:
            raise RuntimeError(first.stderr.decode())
        assert again.returncode == 0 and again.stdout == first.stdout
        (output / (name + ".c")).write_bytes(first.stdout)
    assert b"missing implementation" in results[4].stderr
    assert b"unsupported leaf expression" in results[5].stderr, results[5].stderr
    for refused in results[4:]:
        assert refused.returncode == 1 and not refused.stdout
    for level in ("-O0", "-O3"):
        objects = []
        for name in ids:
            obj = name + level + ".o"
            run(gcc, "-std=c11", "-pedantic-errors", "-Wall", "-Wextra", "-Werror",
                "-fPIC", level, "-c", name + ".c", "-o", obj)
            objects.append(obj)
        image = "parser" + level + ".so"
        trace = run(gcc, "-shared", "-Wl,-z,defs,-t", *objects, "-o", image).splitlines()
        assert [p for p in trace if p.endswith(".o") and not Path(p).is_absolute()] == objects
        link_inputs[image] = [(p, digest(output / p)) for p in trace]
        exercise(c.CDLL(str(output / image)), ids)
    receipt = dict(
        compiler=digest(gcc), emitter=digest(emitter),
        publication=digest(PUBLICATION), implementations=ids,
        emitter_source=digest(ROOT / "draft/build/library/examples/bootstrap_c11_leaf.rs"),
        checker=digest(Path(__file__)), selectors=pins,
        refusals=[r.stderr.decode().strip() for r in results[4:]],
        package={p.name: digest(p) for p in sorted(PACKAGE.iterdir()) if p.is_file()},
        commands=commands, link_inputs=link_inputs, artifacts={p.name: digest(p) for p in sorted(output.iterdir())},
    )
    (output / "receipt.json").write_text(json.dumps(receipt, indent=2) + "\n")


if __name__ == "__main__":
    main(*(Path(arg).resolve() for arg in sys.argv[1:]))
