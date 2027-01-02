"""Tiny single-process undo-journal fixture for deliberate process-exit cuts."""

import argparse
import json
import os
from pathlib import Path


STATE = "state.json"
UNDO = "undo.json"
CUT_CODES = {"before_prepare": 70, "after_prepare": 71, "after_tentative": 72,
             "after_commit": 73, "after_recovery_write": 74}


def sync_directory(root):
    """Sync the directory after replacing or removing a record."""
    descriptor = os.open(root, os.O_RDONLY | os.O_DIRECTORY)
    try:
        os.fsync(descriptor)
    finally:
        os.close(descriptor)


def replace_record(root, name, record):
    """Write, sync and replace one deterministic JSON record in the same directory."""
    temporary = root / (name + ".tmp")
    with temporary.open("xb") as handle:
        handle.write((json.dumps(record, sort_keys=True, separators=(",", ":")) + "\n").encode())
        handle.flush()
        os.fsync(handle.fileno())
    temporary.replace(root / name)
    sync_directory(root)


def current_value(root):
    """Read the current candidate state file."""
    return json.loads((root / STATE).read_bytes())["value"]


def terminate_at(stage, chosen):
    """Simulate an abrupt user-process exit immediately after the named boundary."""
    if chosen == stage:
        os._exit(CUT_CODES[stage])


def clear_undo(root):
    """Remove the journal and sync its directory entry."""
    (root / UNDO).unlink()
    sync_directory(root)


def recover(root, chosen):
    """Restore the prior record when an exact prepared journal remains."""
    journal = root / UNDO
    if journal.exists():
        saved = json.loads(journal.read_bytes())
        old, tentative = saved["prior"], saved["tentative"]
        assert tentative == old + 1 and current_value(root) in (old, tentative)
        replace_record(root, STATE, {"value": old})
        terminate_at("after_recovery_write", chosen)
        clear_undo(root)
    return current_value(root)


def update(root, chosen):
    """Update the file through the exact journal and named fixture variations."""
    old = current_value(root)
    assert not (root / UNDO).exists()
    if chosen == "missing_journal_admission":
        return 3, {"status": "journal-unavailable", "returned_value": old}
    terminate_at("before_prepare", chosen)
    incremented = old + 1
    replace_record(root, UNDO, {"prior": old, "tentative": incremented})
    terminate_at("after_prepare", chosen)
    replace_record(root, STATE, {"value": incremented})
    terminate_at("after_tentative", chosen)
    if chosen == "ordinary_failure":
        return 2, {"status": "failed", "returned_value": recover(root, "none")}
    if chosen == "return_only_control":
        return 2, {"status": "failed", "returned_value": old}
    if chosen == "ignore_undo_control":
        clear_undo(root)
        return 2, {"status": "failed", "returned_value": incremented}
    clear_undo(root)
    terminate_at("after_commit", chosen)
    return 0, {"status": "committed", "returned_value": incremented}


def main():
    """Run one isolated fixture operation and return an observable result."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("operation", choices=("init", "update", "recover"))
    parser.add_argument("directory", type=Path)
    parser.add_argument("parameter")
    options = parser.parse_args()
    if options.operation == "init":
        replace_record(options.directory, STATE, {"value": int(options.parameter)})
        return 0
    if options.operation == "update":
        code, message = update(options.directory, options.parameter)
    else:
        code, message = 0, {"status": "recovered", "returned_value": recover(options.directory, options.parameter)}
    print(json.dumps(message, sort_keys=True))
    return code


if __name__ == "__main__":
    raise SystemExit(main())
