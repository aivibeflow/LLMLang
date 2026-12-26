"""Measure one direct stock generation command in a new accounting process."""

import json
from pathlib import Path
import resource
import subprocess
import sys
from time import monotonic_ns

log, *command = sys.argv[1:]
started = monotonic_ns()
with Path(log).open("wb") as report:
    subprocess.run(command, stdout=report, stderr=subprocess.STDOUT, timeout=240, check=True)
elapsed = monotonic_ns() - started
usage = resource.getrusage(resource.RUSAGE_CHILDREN)
print(json.dumps({"elapsed_ns": elapsed, "cpu_seconds": usage.ru_utime + usage.ru_stime,
                  "maximum_child_rss_kib": usage.ru_maxrss}))
