"""Run the C export and synchronous callback header checks through MCP."""

import argparse
from pathlib import Path
from tempfile import TemporaryDirectory

from c_callback_target import check_c_callbacks
from mcp_e2e import check_c_exports, server, shutdown_suite_daemons
import run_timing


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("executable", type=Path)
    executable = parser.parse_args().executable.resolve()
    with run_timing.run("c-header-e2e"), TemporaryDirectory(prefix="llmlang-c-header-") as directory:
        root = Path(directory)
        try:
            with server(executable, root) as client:
                run_timing.scenario(check_c_exports, client, executable, root)
            run_timing.scenario(check_c_callbacks, executable, root)
        finally:
            shutdown_suite_daemons()
    print("MCP C header checks passed")


if __name__ == "__main__":
    main()
