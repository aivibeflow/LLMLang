"""One source implementation for all cells. V2 keeps a typed state object."""
import json
import os
import sys


def emit(text):
    print(text, flush=True)


def source(subject, policy, output, store, checkpoint):
    value = 0
    paused = False
    for line in sys.stdin:
        args = line.split()
        if args[0] == "OP" and not paused:
            _, key, payload = args
            if subject == "counter":
                amount = int(payload)
                before = int.from_bytes(os.pread(output, 8, 0), "little")
                if os.pwrite(output, (before+amount).to_bytes(8, "little"), 0) != 8:
                    raise RuntimeError("counter")
            else:
                data = (payload + "\n").encode("ascii")
                amount = os.write(output, data)
                if amount != len(data):
                    raise RuntimeError("short tty write")
            value += amount
            if policy == "checkpoint" and key == checkpoint:
                os.write(store, f"v1:{value}".encode())
            if policy == "journal":
                os.write(store, f"{key}+{amount}\n".encode())
            if policy == "replica":
                emit(f"DELTA {key} {amount}")
            emit(f"ACK {key} {value}")
        elif args == ["CRASH"]:
            os._exit(41)
        elif args == ["QUIESCE"] and not paused:
            paused = True
            emit(f"v1:{value}")
        elif args == ["RESUME"] and paused:
            paused = False
            emit(f"ACTIVE {value}")
        elif args == ["RETIRE"] and paused:
            emit("RETIRED")
            return
        else:
            raise ValueError(args)


def receiver(subject, policy, store):
    state = {"unit": subject, "value": 0}
    if policy in ("rebuild", "checkpoint", "journal"):
        raw = os.pread(store, 4096, 0)
        if policy == "rebuild":
            state["value"] = int.from_bytes(raw, "little") if subject == "counter" else len(raw)
        elif policy == "checkpoint":
            state["value"] = int(raw.decode().removeprefix("v1:"))
        else:
            for record in raw.decode().splitlines():
                state["value"] += int(record.split("+")[1])
    for line in sys.stdin:
        args = line.split()
        if args[0] == "DELTA":
            state["value"] += int(args[2])
            emit("STORED " + args[1])
        elif args[0] == "IMPORT":
            try:
                state = json.loads(args[1])
            except json.JSONDecodeError:
                emit("INCOMPATIBLE")
                sys.exit(65)
            if set(state) != {"unit", "value"} or state["unit"] != subject:
                sys.exit(66)
            emit("STAGED")
        elif args == ["PUBLISH"]:
            emit("ACTIVE " + json.dumps(state, separators=(",", ":"), sort_keys=True))
        elif args[0] == "QUOTE":
            emit("NEXT " + str(state["value"] + int(args[1])))
        elif args == ["END"]:
            return
        else:
            raise ValueError(args)


role, unit, kind, output, store, checkpoint = sys.argv[1:]
if role == "source":
    source(unit, kind, int(output), int(store), checkpoint)
else:
    receiver(unit, kind, int(store))
