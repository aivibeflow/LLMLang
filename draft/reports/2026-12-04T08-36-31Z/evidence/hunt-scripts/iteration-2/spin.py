"""Busy CPU loop for controlled load; exits after <seconds>."""
import sys
import time

end = time.monotonic() + float(sys.argv[1])
while time.monotonic() < end:
    pass
