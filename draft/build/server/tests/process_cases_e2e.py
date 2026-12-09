"""Run the optional end-to-end checks for ADR-041 process cases."""

import argparse
import json
from pathlib import Path
import tempfile

from mcp_e2e import DRAFT, check_program_contracts, server, shutdown_suite_daemons
from native_build_e2e import check_native_edits, check_native_process_commit, read_package
import run_timing
from task_process_cases_target import check_task_process_cases


def check_program_process_cases(client, state):
    check_program_contracts(client, state, execute_process_cases=True)


def check_native_publication(executable, root):
    with server(executable, root / "publication") as client:
        for name in ("builtin", "syscalls", "darwin_io", "stdlib/0.9.42"):
            client.call("import_package", {"path": str(DRAFT / "packages" / name)})
        hello = DRAFT / "examples" / "0001-hello-world"
        package = read_package(hello)
        imported = client.call("import_package", {"path": str(hello)})
        main, = json.loads(package["functions.json"])
        callees = {
            row["calleeImplHash"]
            for row in json.loads(package["verification_obligations.json"])
            if row["kind"] == "call_compatibility" and row["callerImplHash"] == main["implHash"]
        }
        revised = check_native_edits(client, imported["snapshot_id"], main, package, callees)
        check_native_process_commit(client, revised, main)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    executable = parser.parse_args().executable.resolve()
    with run_timing.run("process-cases-e2e"), tempfile.TemporaryDirectory() as directory:
        try:
            root = Path(directory)
            state = root / "program-contracts"
            with server(executable, state) as client:
                run_timing.scenario(check_program_process_cases, client, state)
            run_timing.scenario(check_native_publication, executable, root)
            run_timing.scenario(check_task_process_cases, executable, root)
        finally:
            shutdown_suite_daemons()


if __name__ == "__main__":
    main()
