"""Prefix every stdin line with an epoch timestamp (iteration-2 harness tee)."""
import sys
import time

for line in sys.stdin:
    sys.stdout.write(f"{time.time():.6f} {line}")
    sys.stdout.flush()
