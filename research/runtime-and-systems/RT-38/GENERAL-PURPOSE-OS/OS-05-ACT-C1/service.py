"""One disposable host process serving the synthetic /net/socket binding."""
import os
import sys

generation = int(sys.argv[1])
if input() == "fail":
    sys.exit(23)
print("READY", os.getpid(), generation, flush=True)
for request in sys.stdin:
    client, path = request.split()
    if path != "/net/socket":
        sys.exit(24)
    print(client, "N", os.getpid(), generation, flush=True)
