"""Check binding labels emitted by the current package publishers."""

from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import atomic_builtins
import decimal_package
import linux_net_package
import local_semaphore_package
import syscalls_package


def selected_version(operations):
    version, = (op["version"] for op in operations if op["op"] == "set_version")
    assert re.fullmatch(r"[0-9]+(?:\.[0-9]+)*", version), version
    return version


def check_publisher(publish):
    version = None

    def call(method, args):
        nonlocal version
        if method in {"create_package", "open_workspace"}:
            return {"workspace_id": "workspace", "revision": 0}
        if method == "apply_change_set":
            version = selected_version(args["operations"])
            return {"workspace_id": "workspace", "revision": 1}
        if method == "commit_workspace":
            return {"version": version}
        raise AssertionError(method)

    publish(call)
    assert version is not None, publish
    return version


def main():
    atomic = check_publisher(atomic_builtins.publish)
    threaded = check_publisher(lambda call: atomic_builtins.publish(
        call, host_threads=True, stackless_handoff=True, local_condition=True,
    ))
    assert atomic != threaded
    check_publisher(lambda call: local_semaphore_package.publish(call, threaded))
    check_publisher(lambda call: local_semaphore_package.publish(
        call, "legacy-builtin", version="2",
    ))
    try:
        check_publisher(lambda call: local_semaphore_package.publish(call, "legacy-builtin"))
    except ValueError as error:
        assert "historical builtin label" in str(error)
    else:
        raise AssertionError("A historical pin needs an explicit new binding version")
    check_publisher(linux_net_package.publish)
    selected_version(decimal_package.declarations())
    check_publisher(lambda call: syscalls_package.apply_clone_x86_64_binding(
        call, {"snapshot_id": "syscalls", "version": "39"},
    ))
    print("Current package publishers emit numeric binding versions.")


if __name__ == "__main__":
    main()
