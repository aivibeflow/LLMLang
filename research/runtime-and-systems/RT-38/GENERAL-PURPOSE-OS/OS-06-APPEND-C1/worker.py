"""One generation of a serial counter backed by a synthetic append device."""
import json
import os
import sys

device, checkpoint = map(int, sys.argv[1:])
spec = json.load(sys.stdin)


def append(record):
    data = (record + "\n").encode()
    os.lseek(device, 0, os.SEEK_END)
    if os.write(device, data) != len(data):
        raise OSError("short append")


def emit(**fields):
    print(json.dumps(fields, sort_keys=True), flush=True)


if spec["generation"] == 1:
    count = 0
    for record in spec["requests"]:
        if count == 2 and spec["cut"] == "before":
            os._exit(41)
        append(record)
        count += 1
        if count == 1:
            if os.write(checkpoint, b"1") != 1:
                raise OSError("short checkpoint")
        if count == 3 and spec["cut"] == "after":
            os._exit(42)
        emit(ack=record, counter=count)
    os._exit(43)

policy = spec["policy"]
if policy == "reconstruct":
    lines = os.pread(device, 4096, 0).decode().splitlines()
    count = len(lines)
    committed = dict(line.split(":") for line in lines)
elif policy == "checkpoint":
    count = int(os.pread(checkpoint, 16, 0))
else:
    count = 0
emit(restored=count)
for request in spec["queries"]:
    key, value = request.split(":")
    if policy != "reconstruct":
        result = "AMBIGUOUS"
    elif key in committed:
        result = "RETAINED" if committed[key] == value else "CONFLICT"
    else:
        append(request)
        committed[key] = value
        count += 1
        result = "APPLIED"
    emit(request=request, verdict=result, counter=count)
