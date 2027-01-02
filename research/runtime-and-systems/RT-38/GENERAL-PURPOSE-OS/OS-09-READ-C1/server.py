"""Only local descriptor reads and leased one-byte output slots."""
import json
import os
import sys

generation = int(sys.argv[1])
slots = json.loads(sys.argv[2])
pending = {}
for line in sys.stdin:
    op, *args = json.loads(line)
    if op == "stop":
        break
    if op == "crash":
        os._exit(41)
    if op == "submit":
        req, oid, version, rights, offset, size = args
        if rights != "R" or version != 1 or req in pending:
            raise ValueError(args)
        pending[req] = args
        result = ["queued", generation, req]
    elif op == "finish":
        req, = args
        item = pending.pop(req)
        handle, frame = slots[req]
        data = os.pread(handle, item[-1], item[-2])
        if os.pwrite(frame, data, 0) != 1:
            raise RuntimeError("frame")
        result = ["reply", generation, *item, data.hex()]
    else:
        raise ValueError(op)
    print(json.dumps(result), flush=True)
