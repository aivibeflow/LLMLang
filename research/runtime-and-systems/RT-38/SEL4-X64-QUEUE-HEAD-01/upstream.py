"""Recheck exact prior upstream source identities and extract the queue-head view."""

import argparse
from hashlib import sha256
import json
from pathlib import Path
from urllib.request import urlopen

HERE = Path(__file__).resolve().parent
PRIOR = HERE.parent / "SEL4-X64-READY-PRIORITY-01/upstream.json"
SCOPES = {
    "Schedule_A.thy": ((23, 37), (40, 47), (71, 81)),
    "Thread.lhs": ((106, 114), (409, 424)),
    "thread.h": ((39, 53), (151, 161)),
    "thread.c": ((435, 460), (462, 491)),
}
MARKERS = {
    "Schedule_A.thy": ("get_tcb t state", "runnable ts", "hd (max_non_empty_queue queues)", "gets idle_thread"),
    "Thread.lhs": ("Running -> True", "Restart -> True", "ready_qs_runnable", "tcbQueueHead queue"),
    "thread.h": ("case ThreadState_Running:", "case ThreadState_Restart:", "#ifdef CONFIG_VTX",
                 "#define isSchedulable isRunnable"),
    "thread.c": ("ready_queues_index(dom, prio)].head", "assert(isSchedulable(thread));",
                 "Arch_switchToThread(thread);", "tcbSchedDequeue(thread);", "Arch_switchToIdleThread();"),
}


def main():
    """Validate pinned bytes, then keep only relevant numbered lines."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--upstream-dir", type=Path)
    options = parser.parse_args()
    prior = json.loads(PRIOR.read_text())
    rows = {}
    for row in prior["sources"]:
        name = row["url"].rsplit("/", 1)[1]
        if name not in SCOPES:
            continue
        if options.upstream_dir:
            data = (options.upstream_dir / name).read_bytes()
        else:
            with urlopen(row["url"], timeout=15) as response:
                data = response.read()
        assert len(data) == row["bytes"] and sha256(data).hexdigest() == row["sha256"]
        lines = data.decode().splitlines()
        selected = [[i, lines[i - 1]] for begin, end in SCOPES[name] for i in range(begin, end + 1)]
        assert all(any(marker in line for _, line in selected) for marker in MARKERS[name]), name
        rows[name] = {"source": row["url"], "sha256": row["sha256"], "lines": selected}
    assert rows.keys() == SCOPES.keys()
    print(json.dumps(rows, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
