"""Consume a trusted, completed v24 example build. Never run untrusted receipts."""
import argparse
import fcntl
import json
import os
import runpy
from pathlib import Path
import subprocess
import sys
import tempfile

from effects import check, decode, verify

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "tools"))
from bootstrap import calculator_fields as calc, v24_own_package as prior
from bootstrap.hello_world_fields import SOURCE, archive
from bootstrap.package_suite_receipt import checked_cases, read_contracts
from bootstrap.v24_examples import REFERENCE
from bootstrap_conformance import Run, TARGET, digest, native_artifact

public = runpy.run_path(ROOT / "research/language-design/RT-01/CONTRACT-ONLY-PUBLIC-ORACLES-01/calculator.py")["public"]


def execute(program, case, output):
    output.mkdir()
    trace = output / "trace"
    data = bytes.fromhex(case.get("stdin", ""))
    r, w = os.pipe()
    with os.fdopen(r, "rb") as reader, tempfile.TemporaryDirectory(dir=output) as cwd:
        with os.fdopen(w, "wb", buffering=0) as writer:
            check(len(data) <= fcntl.fcntl(w, fcntl.F_GETPIPE_SZ), "pipe too small")
            check(writer.write(data) == len(data), "short input")
        result = subprocess.run([
            "/usr/bin/strace", "-qq", "-xx", "-s", "8192", "-e", "signal=none",
            "-e", "trace=fcntl,read,write,readv,writev,close,exit_group,clone,clone3,fork,vfork",
            "-o", trace, program, *map(bytes.fromhex, case.get("args", [])),
        ], stdin=reader, capture_output=True, env={}, cwd=cwd, timeout=5)
    (output / "stdout").write_bytes(result.stdout)
    (output / "stderr").write_bytes(result.stderr)
    (output / "status").write_text(str(result.returncode))
    events = decode(trace.read_text())
    streams = result.stdout, result.stderr, result.returncode
    verify(case, events, *streams)
    code, out, err = public(data)
    check(streams == (out.encode(), err.encode(), code), "public arithmetic oracle")
    # Mutate captured evidence only, leaving terminal bytes and status intact.
    for altered in (events[:1] + events[2:], events[:2] + events[1:],
                    events[:-4] + [events[-3], events[-4]] + events[-2:]):
        try:
            verify(case, altered, *streams)
        except ValueError as error:
            check(str(error) == "ordered effects", "wrong rejection")
        else:
            raise ValueError("accepted changed read order or multiplicity")
    return {"trace": digest(trace), "stdout": result.stdout.hex(), "stderr": result.stderr.hex(),
            "exit": result.returncode, "rejected": ["omit-read", "duplicate-read", "open-before-last-read"]}


def main(args):
    root = args.build.resolve(strict=True)
    receipt = root / "v24-complete-package.json"
    check(digest(receipt) == args.receipt_sha256, "wrong enclosing receipt")
    proof = json.loads(receipt.read_bytes())
    check(proof["scope"] == "adr016-v24-complete-package-with-measured-support"
          and proof["example_inputs"]["comparison_sha256"] == REFERENCE, "wrong producer")
    check(digest(args.reference) == REFERENCE, "wrong unified reference")
    pin = json.loads(args.reference.read_bytes())["stages"]["O0"][0]["packages"]["calculator"]["rust_sha256"]
    run = Run(args.output.resolve(), args.output.resolve() / "cargo")
    source = run.root / "source"
    archive(ROOT, SOURCE, ["draft/examples", *["draft/packages/" + n for n in calc.seed_suite.DEPENDENCIES]], source)
    inventory, _ = calc.archive_inventory(source)
    rows = calc.package_rows(source / calc.EXAMPLE)
    cases = read_contracts(source / "draft/examples")[calc.NAME]
    package = root / "examples-source" / calc.EXAMPLE
    for name, size, sha in inventory:
        path = package / name[1:] if "/" not in name[1:] else root / "examples-source/draft/packages" / name[1:]
        check(path.stat().st_size == size and digest(path) == sha, "changed SPG input")
    commands = proof["host_invocations"]

    def command(label):
        item, = [row for row in commands if row["name"] == label]
        check(item["exit"] == 0, label)
        return item

    report = {"revision": SOURCE, "inventory": inventory, "rows": rows, "rust": pin,
              "receipt": digest(receipt), "strace": digest(Path("/usr/bin/strace")), "programs": {}}
    for level in ("O0", "O3"):
        first, second = proof["levels"][level]["passes"]
        for generation, stage in enumerate((first, second), 1):
            label = f"example-calculator-{generation}-{level}"
            example = stage["examples"]["calculator"]
            compiler = native_artifact(root / f"measured-{generation}-{level}")
            check(compiler == stage["compiler"] == example["compiler"], "compiler mismatch")
            checked_cases(example["cases"], cases, label)
            emit = command(f"emit-example-calculator-{level}-{generation}")
            rust = root / (label + ".rs")
            check(emit["argv"] == [compiler["path"], str(package)]
                  and digest(root / (emit["name"] + ".stdout")) == emit["stdout_sha256"]
                  == digest(rust) == example["rust_sha256"] == pin, "emission mismatch")
            argv = command("link-" + label)["argv"]
            check(argv[5].startswith("linker=") and digest(Path(argv[0])) == prior.PINS["rustc"]
                  and digest(Path(argv[5][7:])) == prior.PINS["linker"], "tool mismatch")
            program = root / label
            check(argv == [argv[0], "--edition=2021", "--target", TARGET, "-C", argv[5],
                           "-C", "opt-level=" + level[1:], "-C", "overflow-checks=yes",
                           str(rust), "-o", str(program)], "link mismatch")
            rebuilt = run.root / label
            run.command("relink-" + label, *argv[:-1], rebuilt)
            artifact = native_artifact(program)
            check(artifact["sha256"] == digest(rebuilt), "nonidentical relink")
            entry = {"compiler": compiler, "artifact": artifact, "argv": argv, "cases": {}}
            report["programs"][label] = entry
            folder = run.root / (label + "-cases")
            folder.mkdir()
            for index, name in enumerate(sorted(cases)):
                entry["cases"][name] = execute(program, cases[name], folder / str(index))
            check(native_artifact(program) == artifact, "program changed")
    (run.root / "result.json").write_text(json.dumps(report, indent=2, sort_keys=True) + "\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("build", type=Path)
    parser.add_argument("receipt_sha256")
    parser.add_argument("reference", type=Path)
    parser.add_argument("output", type=Path)
    main(parser.parse_args())
