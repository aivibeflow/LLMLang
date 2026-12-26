"""Independent append traces for literal-gated rewrites in the retained v6 seed."""
import ast
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

import bootstrap_bytevec_decisions as decisions


def scan(data, pairs, quoted):
    # Work on disjoint retained intervals instead of jumping inside the loop.
    cursor = unchanged = 0
    while cursor < len(data):
        if quoted and data[cursor] in (34, 39):
            quote = data[cursor]
            cursor += 1
            while data[cursor] != quote:
                cursor += 2 if data[cursor] == 92 else 1
            cursor += 1
            continue
        for before, after in pairs:
            if data.startswith(before, cursor):
                assert before
                yield data[unchanged:cursor]
                yield after
                cursor += len(before)
                unchanged = cursor
                break
        else:
            cursor += 1
    yield data[unchanged:]


def cases(name, body):
    # Remove strings before inspecting guards. Embedded source contains
    # apparent additional comparisons and entire nested replacement tables.
    data = {}

    def literal(match):
        tag = f"B{len(data)}"
        data[tag] = ast.literal_eval(match[0])
        return tag

    code = re.sub(r'b"(?:[^"\\]|\\.)*"', literal, body)

    def get(pattern):
        return data[re.search(pattern, code)[1]]

    def table(prefix=""):
        def array(kind):
            raw = re.search("let " + prefix + kind + r" = \[(.*?)\] ;", code)[1]
            return [data[tag] for tag in re.findall(r"B\d+", raw)]
        return list(zip(array("operands"), array("lowered"), strict=True))

    pairs = table()
    if name == "authenticated_source":
        for links, header in re.findall(r"links == (B\d+) \{ & (B\d+)", code):
            value = b" ".join(before for before, _ in pairs) + b' "slice::len("'
            yield [value, data[links]], [data[header], *scan(value, pairs, True)]
        return
    if name.startswith("rewrite_"):
        value = get(r"input != (B\d+)")
        header = get(r"let mut output = stdlib :: to_vec \((B\d+)")
        yield [value], [header, *scan(value, pairs, name == "rewrite_renderer")]
        return
    if name == "command_leaf":
        extra, common = [data[k] for k in re.findall(r"extend_from_slice \(output , (B\d+)\)", code)[:2]]
        arms = re.findall(r"input == (B\d+) \{ \(& (B\d+) \[\.\.\] , (\w+) , (\w+) , (\w+) , (\d)_u8", code)
        for value, header, main, scanner, projector, kind in arms:
            value = data[value]
            output = ([extra] if kind == "2" else []) + ([common] if kind != "0" else []) + [data[header]]
            selected = pairs if "true" in (main, projector) else table("leaf_")
            if scanner == "true":
                selected = [(a, b"<[_]>::len(" if a == b"slice::len(" else b) for a, b in selected]
            spans = [value[:510], value[653:2003], value[2484:]] if main == "true" else [value]
            for span in spans:
                output.extend(scan(span, selected, True))
            yield [value], output
        return

    links = get(r"links != (B\d+)")
    arms = re.findall(r"(B\d+) => \{ if (.*?)signature != (B\d+) \|\| source_signature != (B\d+) "
                      r"\|\| input != (B\d+) \{ return stdlib :: to_vec \(B\d+\) ; \} \(& (B\d+)", code)
    extra, common = [data[k] for k in re.findall(r"extend_from_slice \(output , (B\d+)\)", code)[:2]]
    for impl, gate, sig, signature, value, header in arms:
        value = data[value]
        args = [value, data[signature], data[impl], data[sig], links]
        if name == "guard_rewrite":
            assert not gate and len(value) >= 2979
            yield args, [data[header], extra, *scan(value[2:1634], pairs, True),
                         *scan(value[2188:2979], pairs, True), common]
            continue
        assert name == "command_multi" and gate in ("false || ", "! full || ")
        guard, first, second = [data[k] for k in re.findall(r"implementation == (B\d+)", code)]
        output = ([extra] if data[impl] == first else []) + ([common] if data[impl] in (guard, second) else [])
        output.append(data[header])
        yield args+[True], [*output, *scan(value, pairs, True)]
        if gate == "false || ":
            assert data[impl] == guard
            legacy = [data[k] for k in re.findall(r"extend_from_slice \(output , (B\d+)\)", code)][2]
            yield args+[False], [*output, legacy, *scan(value[2:1634], pairs, True),
                                 *scan(value[2188:], pairs, True)]


def native(work, rows, temp):
    seed = json.loads((work / "first.json").read_bytes())
    members = seed["bootstrap_package_entry"]["members"]
    unit = (work / "first.rs").read_bytes()
    assert sha256(unit).hexdigest() == seed["build_inputs"]["generated_source_sha256"] == (
        "dc6902de7a1fce462d07ba67b311550f9342d3c9aee82478d81b0ae7fcf94b99")
    assert (work / "optimized.rs").read_bytes() == unit
    assert unit.count(b"fn main ()") == 1
    calls = []

    def include(value):
        if isinstance(value, bool):
            return str(value).lower()
        file = temp / sha256(value).hexdigest()
        file.write_bytes(value)
        return f'include_bytes!("{file.name}").as_slice()'

    counts = dict(command_leaf=20, command_multi=5, guard_rewrite=1, rewrite_renderer=1,
                  rewrite_launcher=1, authenticated_source=3)
    for name, (_, formula) in decisions.rewrite_bounds(rows).items():
        row = rows[name]
        selected = members[decisions.COMPILER + "." + name]
        assert row["implHash"] == selected["implementation"]
        assert sha256(row["canonicalBody"].encode()).hexdigest() == selected["named_sha256"]
        fixed, rate = map(int, re.findall(r"\d+", formula))
        traces = list(cases(name, row["canonicalBody"]))
        assert len(traces) == counts[name], name
        lengths = []
        for args, spans in traces:
            out = b"".join(spans)
            lengths.append(len(out))
            used = 0
            for span in spans:
                assert len(span) <= len(out)-used
                used += len(span)
            assert 0 < used == len(out) <= fixed + rate*len(args[0])
            for inputs, expected in [(args, out), ([args[0][:-1], *args[1:]], b"")]:
                params = ", ".join(map(include, inputs))
                calls.append(f'assert_eq!(llmlang_source_{row["implHash"]}({params}).unwrap().as_slice(), '
                             f'{include(expected)}, "{name} case {len(calls)}");')
        expected = dict(command_leaf=14059, command_multi=91374, guard_rewrite=2334,
                        rewrite_renderer=10698, rewrite_launcher=2343, authenticated_source=392)
        assert max(lengths) == expected[name]
        print(name, len(traces), max(lengths), flush=True)
    runner = temp / "scanner.rs"
    runner.write_text(unit.decode().replace("fn main ()", "fn prior_main ()") +
                      "\nfn main() {\n" + "\n".join(calls) + "\n}\n")
    for level in (0, 3):
        exe = temp / f"scanner{level}"
        subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "-Awarnings", "-C",
                        "overflow-checks=yes", "-C", f"opt-level={level}", runner, "-o", exe],
                       check=True, timeout=180)
        subprocess.run([exe], timeout=20, check=True)
        print(work.name, level, len(calls), "checks passed")


if __name__ == "__main__":
    if not __debug__ or len(sys.argv) != 3:
        raise SystemExit("use assertions and pass File and SQLite span directories")
    for path in sys.argv[1:]:
        work = Path(path).resolve()
        with TemporaryDirectory() as temp:
            table = json.loads((work / "rows.json").read_bytes())
            _, rows = decisions.selected({decisions.COMPILER: table}, decisions.COMPILER)
            native(work, rows, Path(temp))
