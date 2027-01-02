"""One local service generation. The resource descriptor is never inherited."""
import sys

generation, mode = sys.argv[1:]
print("READY", generation, flush=True)
operation = input()
print("PROPOSE", generation, operation, flush=True)
if input() != "GO":
    sys.exit(31)
if mode == "exit":
    sys.exit(0)
if mode == "stall":
    for command in sys.stdin:
        if command.strip() == "PING":
            print("PONG", generation, 0, flush=True)
    sys.exit(32)
print("DONE", generation, operation, flush=True)
