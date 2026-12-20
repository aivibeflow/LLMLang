"""Attach scoped Linux per-thread CPU measurements to the retained native fixture."""
from contextlib import redirect_stdout
from io import StringIO
import json
from pathlib import Path
import re
import runpy
import subprocess

HERE = Path(__file__).resolve().parent
SOURCE = HERE.parent / "MANAGED-MOVABLE-QUOTA-CANCEL-01"
LEGACY = runpy.run_path(str(SOURCE / "check.py"))
wrapper = LEGACY["wrapper"]


def replace_exact(text, before, after, count=1):
    assert text.count(before) == count, before
    return text.replace(before, after)


def source_with_clocks(exports):
    text = wrapper(exports)
    edits = (
        ('let path: &[u8] = if invocation == 0', 'let bracket = cpu_start();\n        let path: &[u8] = if invocation == 0', 1),
        ('assert!(close(file).is_ok());\n        outcome', 'assert!(close(file).is_ok());\n        cpu_stop(arm, if invocation == 0 { "A_NATIVE" } else { "B_NATIVE" }, bracket);\n        outcome', 1),
        ('assert_eq!(*actual, Err(PartialReadError', 'let bracket = cpu_start();\n            assert_eq!(*actual, Err(PartialReadError', 1),
        ('row(ARM, "A_DELIVERY"', 'cpu_stop(ARM, "A_CHECK", bracket);\n            row(ARM, "A_DELIVERY"', 1),
        ('assert_eq!(*profile.read(&binding, 2, 3).await.unwrap(), Ok(b"BCD".to_vec()));',
         'let result = profile.read(&binding, 2, 3).await.unwrap(); let bracket = cpu_start();\n            assert_eq!(*result, Ok(b"BCD".to_vec())); cpu_stop(ARM, "B_CHECK", bracket);', 1),
        ('assert_eq!(*profile.read(&binding, 3, 3).await.unwrap(), Ok(b"BCD".to_vec()));',
         'let result = profile.read(&binding, 3, 3).await.unwrap(); let bracket = cpu_start();\n            assert_eq!(*result, Ok(b"BCD".to_vec())); cpu_stop(ARM, "B_CHECK", bracket);', 1),
        ('assert!(task_cancel(&owner));', 'let bracket = cpu_start(); assert!(task_cancel(&owner)); cpu_stop(ARM, "ACK_CHECK", bracket);', 1),
        ('assert_eq!(profile.read(&binding, 1, 3).await, Err(Error::OffloadUnavailable));',
         'let bracket = cpu_start(); assert_eq!(profile.read(&binding, 1, 3).await, Err(Error::OffloadUnavailable)); cpu_stop(ARM, "REFUSAL", bracket);', 1),
    )
    for before, after, count in edits:
        text = replace_exact(text, before, after, count)
    return text + "\n" + (HERE / "timing.rs").read_text()


def compile_run(compiler, artifact, exports, directory, opt_level):
    harness = directory / "harness.rs"
    harness.write_text(source_with_clocks(exports))
    binary = directory / "harness"
    subprocess.run([str(compiler), "--edition=2021", "--test", "--cfg", "llmlang_managed_read_fixture",
                    "-C", f"opt-level={opt_level}", "--extern", f"llmlang_native={artifact}", str(harness),
                    "-o", str(binary)], check=True, timeout=90)
    (directory / "owner_input").write_bytes(b"AZ")
    (directory / "peer_input").write_bytes(b"BCD")
    result = subprocess.run([binary, "--skip", "managed_executor::", "--test-threads=1", "--nocapture"],
                            cwd=directory, check=True, text=True, capture_output=True, timeout=35)
    assert result.stderr == "" and "3 passed; 0 failed" in result.stdout, result
    rows = [line[found.start():].strip() for line in result.stdout.splitlines()
            if (found := re.search(r"(?:RT26|WORKER|CPU),", line))]
    return {"trace": [row for row in rows if not row.startswith("CPU,")],
            "clock_brackets": [row for row in rows if row.startswith("CPU,")],
            "fixture_binary_sha256": LEGACY["digest"](binary), "fixture_exit": result.returncode,
            "stdlib_artifact_sha256": LEGACY["digest"](artifact)}


if __name__ == "__main__":
    runner = LEGACY["main"]
    runner.__globals__["compile_run"] = compile_run
    capture = StringIO()
    with redirect_stdout(capture):
        runner()
    result = json.loads(capture.getvalue())
    result["instrumentation_baseline"] = (HERE / "baseline").read_text().strip()
    result["instrumentation_sha256"] = {name: LEGACY["digest"](HERE / name) for name in ("check.py", "timing.rs")}
    print(json.dumps(result, indent=2, sort_keys=True))
