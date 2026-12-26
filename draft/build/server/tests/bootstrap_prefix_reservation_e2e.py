"""Check just the hosted rewrite_prefix path on a retained ordinary MCP build."""
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

from bootstrap_output_spans_e2e import COMPILER, digest
from bootstrap_spg_framing_e2e import field_bytes


def probe(work, observer):
    table = json.loads((work / "rows.json").read_bytes())
    seed = json.loads((work / "first.json").read_bytes())
    members = seed["bootstrap_package_entry"]["members"]
    layout = members[f"{COMPILER}.layout"]
    signature = layout["signature"]
    body = table["functions"][layout["implementation"]]["canonicalBody"]
    assert digest(body.encode()) == layout["named_sha256"]
    fields = [layout["implementation"], body, layout["contract"], signature, *layout["scope"],
              signature, layout["signature_text"]]
    frame = field_bytes([text.encode() for text in fields])
    links = [members[f"{COMPILER}.{leaf}"][key] for leaf in ("stride", "signed_read")
             for key in ("implementation", "contract")]
    args = ["project-span-helper", layout["implementation"], layout["contract"], signature, *links]
    header = f"fn pinned_{layout['implementation']}_{layout['contract']}(".encode()
    products = []
    for build in ("first", "optimized"):
        receipt = json.loads((work / (build + ".json")).read_bytes())
        source = (work / (build + ".rs")).read_bytes()
        inputs = receipt["build_inputs"]
        assert inputs == {**seed["build_inputs"], "optimize": build == "optimized"}
        assert inputs["generated_source_sha256"] == digest(source) == (
            "dc6902de7a1fce462d07ba67b311550f9342d3c9aee82478d81b0ae7fcf94b99")
        assert receipt["bootstrap_package_entry"]["members"] == members
        artifact = work / "first.bin" if build == "first" else Path(receipt["artifact"])
        def run(data, **settings):
            result = subprocess.run([artifact, *args], input=data, capture_output=True, timeout=20,
                                    env={**os.environ, "LD_PRELOAD": str(observer), **settings})
            return result.returncode, result.stdout, result.stderr

        status, output, err = run(frame)
        assert status == 0 and not err and output.startswith(header) and len(output) == 1075
        products.append(output)
        size = str(len(output))
        assert run(frame[:-1], LLMLANG_TEST_WATCH_BYTES=size) == (1, b"", b"")
        assert run(frame, LLMLANG_TEST_DENY_BYTES=size) == (2, b"", b"launcher reservation denied\n")
        assert run(frame, LLMLANG_TEST_WATCH_BYTES=size) == (0, output, b"reserved\nreleased\n")
    assert products[0] == products[1]
    return digest(products[0])


if __name__ == "__main__":
    with TemporaryDirectory() as temp:
        observer = Path(temp) / "observe.so"
        hook = Path(__file__).with_name("fixtures") / "bootstrap_launcher_reservation_fault.rs"
        subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "--crate-type=cdylib",
                        "--cfg", "trace_echo", hook, "-o", observer], check=True, timeout=60)
        first, second = [probe(Path(path).resolve(), observer) for path in sys.argv[1:]]
        assert first == second == "27a46362f4a5a79ac3b693119504acff3b6f7b2e19ae06a2b10fc0861cec58e4"
        print("File and SQLite hosted prefix O0/O3", first)
