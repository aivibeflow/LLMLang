"""Reconstruct passive AP startup outcomes and timing from raw simulator logs."""

import argparse
from collections import Counter
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import re

HERE = Path(__file__).resolve().parent
RT = HERE.parent
PROTO = json.loads((HERE / "protocol.json").read_bytes())
RECORD_FIELDS = {"subject", "quantum", "ips", "repetition", "iso_sha256", "cpu_line", "cpu_flags",
                 "terminal", "serial", "startup_log"}


def classify(run):
    """Only credit kernel trampoline acceptance inside the observed receiver episode."""
    assert set(run) == RECORD_FIELDS and run["cpu_flags"] == ["-q", "-f"]
    settings = PROTO["subjects"][run["subject"]]
    assert run["iso_sha256"] == settings["iso_sha256"]
    assert run["quantum"] in settings["quantums"] and run["ips"] in settings["ips"]
    assert run["terminal"] in ("post-sipi-window", "wall-timeout", "emulator-exit")
    requested = f"count=2, ips={run['ips']}, quantum={run['quantum']},"
    assert requested in run["cpu_line"] and f"model={PROTO['bounds']['cpu']}," in run["cpu_line"]
    assert sum(f"SMP support: yes, quantum={run['quantum']}" in line for line in run["startup_log"]) == 1
    log = []
    for line in run["startup_log"]:
        hit = re.fullmatch(r"(\d{11})i\[(APIC1 |CPU1  )\] (.*)", line)
        if hit:
            log.append((int(hit[1]), hit[3]))
    assert log == sorted(log, key=lambda event: event[0])
    firmware = [i for i, (_, message) in enumerate(log) if "CPU 1 started up at 9F00:00000000" in message]
    result = {"outcome": "no-kernel-episode", "terminal": run["terminal"], "kernel_init_tick": None,
              "kernel_reset_tick": None, "kernel_sipi_tick": None, "sipi_minus_init_ticks": None,
              "kernel_serial_drop_message": any("Booting all finished, dropped to user space" in line
                                                for line in run["serial"])}
    if len(firmware) != 1:
        return result
    init = [i for i, (_, message) in enumerate(log) if i > firmware[0] and message == "Deliver INIT IPI"]
    if not init:
        return result
    assert any("Jumping to kernel" in line for line in run["serial"])
    episode = log[init[0]:]
    result["outcome"] = "incomplete-kernel-episode"
    result["kernel_init_tick"] = episode[0][0]
    if len(init) != 1:
        result["outcome"] = "multiple-kernel-episodes"
        return result
    sipi = [i for i, (_, msg) in enumerate(episode) if msg == "Deliver Start Up IPI"]
    reset = [i for i, (_, msg) in enumerate(episode) if msg == "cpu software reset"]
    wait = [i for i, (_, msg) in enumerate(episode) if "Halting until SIPI" in msg]
    accepted = [i for i, (_, msg) in enumerate(episode) if "CPU 1 started up at 0100:00000000 by APIC" in msg]
    premature = [i for i, (_, msg) in enumerate(episode) if "but was not halted at that time" in msg]
    if len(reset) == 1:
        result["kernel_reset_tick"] = episode[reset[0]][0]
    if len(sipi) == 1:
        result["kernel_sipi_tick"] = episode[sipi[0]][0]
        result["sipi_minus_init_ticks"] = result["kernel_sipi_tick"] - result["kernel_init_tick"]
        if len(reset) == len(wait) == len(accepted) == 1 and not premature:
            if 0 < reset[0] < wait[0] < sipi[0] < accepted[0]:
                result["outcome"] = "accepted-kernel-vector"
        elif len(reset) == len(wait) == len(premature) == 1 and not accepted:
            if 0 < sipi[0] <= premature[0] < reset[0] < wait[0]:
                result["outcome"] = "sipi-before-reset-and-wait"
    return result


def negative(positive):
    """Reject a false acceptance, wrong image, wrong setting or user claim."""
    cases = {}
    modified = deepcopy(positive)
    modified["startup_log"] = [line.replace(" at 0100:", " at 9F00:") for line in modified["startup_log"]]
    assert classify(modified)["outcome"] != "accepted-kernel-vector"
    cases["firmware-vector-in-place-of-kernel"] = "refused"
    modified = deepcopy(positive)
    log = modified["startup_log"]
    index, = [i for i, line in enumerate(log) if "cpu software reset" in line]
    line = log.pop(index)
    sipi = max(i for i, item in enumerate(log) if "Deliver Start Up IPI" in item)
    log.insert(sipi + 1, log[sipi][:11] + line[11:])
    assert classify(modified)["outcome"] != "accepted-kernel-vector"
    cases["reset-out-of-order"] = "refused"
    for label, update in (("other-iso", {"iso_sha256": "0" * 64}),
                          ("wrong-effective-quantum", {"startup_log": [
                              re.sub(r"quantum=\d+", "quantum=99", row) for row in positive["startup_log"]]}),
                          ("unobserved-user-endpoint", {"user_marker": 0x4c4c4d4c50433939})):
        try:
            classify(positive | update)
        except AssertionError:
            cases[label] = "refused"
        else:
            raise AssertionError(f"accepted {label}")
    return cases


def summary(raw):
    """Group exact repetitions by subject, quantum and configured IPS."""
    body = (HERE / "protocol.json").read_bytes()
    assert raw["protocol_sha256"] == sha256(body).hexdigest() and raw["verified_subjects"] == PROTO["subjects"]
    repeat = PROTO["bounds"]["repetitions_per_cell"]
    expected = {(name, q, rate, i) for name, spec in PROTO["subjects"].items()
                for q in spec["quantums"] for rate in spec["ips"] for i in range(repeat)}
    seen = set()
    cells = {}
    positive = None
    for run in raw["runs"]:
        key = (run["subject"], run["quantum"], run["ips"], run["repetition"])
        assert key in expected and key not in seen
        seen.add(key)
        result = classify(run)
        if result["outcome"] == "accepted-kernel-vector" and positive is None:
            positive = run
        cells.setdefault(key[:3], []).append(result)
    assert seen == expected and positive is not None
    old = json.loads((RT / "PC99-APIC-OBSERVER-01/evidence.json").read_bytes())["runs"]["combined/passive"]
    base = cells[("combined", 16, 80000000)]
    comparable = [{key: item[key] for key in ("kernel_init_tick", "kernel_sipi_tick", "sipi_minus_init_ticks")}
                  for item in base]
    archived = [{"kernel_init_tick": item["init_tick"], "kernel_sipi_tick": item["sipi_tick"],
                 "sipi_minus_init_ticks": item["sipi_minus_init_ticks"]} for item in old]
    return {"cells": [{"subject": name, "quantum": q, "ips": rate,
                       "outcomes": dict(Counter(row["outcome"] for row in runs)),
                       "event_records_equal": all(row == runs[0] for row in runs),
                       "trials": runs} for (name, q, rate), runs in sorted(cells.items())],
            "combined_baseline_archived_ticks_match": sorted(comparable, key=str) == sorted(archived, key=str),
            "offline_refusals": negative(positive)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("raw", type=Path, nargs="?", default=HERE / "raw-observation.json")
    args = parser.parse_args()
    print(json.dumps(summary(json.loads(args.raw.read_bytes())), indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
