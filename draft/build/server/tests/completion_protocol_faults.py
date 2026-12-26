"""Two negative controls on temporary copies of the native local-task runtime."""

import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory


def exercise(work):
    tests = Path(__file__).resolve().parent
    runtime = (tests.parents[2] / "src/server/native_local_tasks.rs").read_text()
    # Change only the ready arm of the driver and the guarded poll. The
    # cleanup test does not use deadlines and the deadline test dispatches
    # manually, so the two regressions can be isolated in one test binary.
    release = "queue.settle(interval, cpu_ns);"
    cleanup = "drop(task.take());"
    assert runtime.count(release) == runtime.count(cleanup) == 1
    sample = "let cpu_ns = if cpu_started { queue.sample_cpu() } else { None };"
    start = runtime.index(cleanup)
    changed = runtime[:start] + runtime[start:].replace(sample, "", 1).replace(release, "").replace(
        cleanup, sample + " " + release + " " + cleanup)
    ready = changed.index("            if state.slots[task].execution == Execution::Terminal {",
                          changed.index("impl CompletionWait<'_>"))
    deadline = changed.index("            if self\n", ready)
    end = changed.index("            let registration =", deadline)
    changed = changed[:ready] + changed[deadline:end] + changed[ready:deadline] + changed[end:]
    fixture = tests / "fixtures/scoped_movable_child_join.rs"
    source = work / "completion_faults.rs"
    source.write_text(changed + f'\ninclude!("{fixture}");\n')
    for level in (0, 3):
        exe = work / f"test-faults-{level}"
        subprocess.run([os.environ.get("RUSTC", "rustc"), "--edition=2021", "--test", source,
                        "-C", f"opt-level={level}", "-o", exe], timeout=90, check=True)
        for case, reason in [
            ("typed_task_locals_are_destroyed_before_cancelled_completion",
             "assertion failed: !task_completion_is_ready(&self.completion)"),
            ("completion_deadline_rechecks_a_ready_target_before_expiration", "left: Ready(false)"),
        ]:
            run = subprocess.run([exe, case], capture_output=True, text=True, timeout=15)
            assert run.returncode == 101 and "1 failed" in run.stdout and reason in run.stdout, run
            print(f"O{level} detected injected fault in {case}")


if __name__ == "__main__":
    with TemporaryDirectory() as directory:
        exercise(Path(directory))
