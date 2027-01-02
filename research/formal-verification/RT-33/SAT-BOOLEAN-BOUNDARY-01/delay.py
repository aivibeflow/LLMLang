"""Delay one local Boolean check after forwarding actual solver startup."""

import os
from pathlib import Path
import subprocess
import sys
from time import sleep
from threading import Thread


def main():
    """Forward responses and record that the deadline starts before check forwarding."""
    child = subprocess.Popen([os.environ["LLMLANG_BOOLEAN_REAL_Z3"], *sys.argv[1:]],
                             stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL)

    def forward():
        for line in child.stdout:
            sys.stdout.buffer.write(line)
            sys.stdout.buffer.flush()

    worker = Thread(target=forward, daemon=True)
    worker.start()
    for line in sys.stdin.buffer:
        if line.strip() == b"(check-sat)":
            Path(os.environ["LLMLANG_BOOLEAN_DELAY_MARKER"]).write_text("check received\n")
            sleep(2)
        child.stdin.write(line)
        child.stdin.flush()
    child.stdin.close()
    child.wait()
    worker.join()


if __name__ == "__main__":
    main()
