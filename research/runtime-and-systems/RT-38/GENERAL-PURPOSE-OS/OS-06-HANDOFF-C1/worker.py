"""Private source, standby and successor roles. Device access is append only in this code."""
import json
import os
import sys


def send(*fields):
    print(json.dumps(fields), flush=True)


def record(fd, text):
    data = (text + "\n").encode("ascii")
    if os.write(fd, data) != len(data):
        raise OSError("short write")


def source(policy, device, journal, task):
    settled = []

    def boundary(point, code):
        if len(settled) < 2 or point != task["cut"]:
            return
        if policy == "migration":
            send("transfer", settled)
            if input() != "staged":
                raise RuntimeError("handoff refused")
            sys.exit(0)
        os._exit(code)

    for index, op in enumerate(task["requests"]):
        if policy == "standby" and index:
            send("replicate", settled[-1])
            if input() != "staged":
                raise RuntimeError("replication refused")
        if policy == "journal":
            record(journal, "P " + op)
        if index == 2:
            boundary("before", 41)
        record(device, op)
        settled.append(op)
        if index == 2:
            boundary("after", 42)
        if policy == "journal":
            record(journal, "C " + op)
        send("ack", op, len(settled))
        if index == 2:
            boundary("replied", 43)
    raise RuntimeError("unknown cut")


def successor(policy, device, journal):
    known = []
    uncertain = policy == "standby"
    if policy == "journal":
        outstanding = set()
        for line in os.pread(journal, 4096, 0).decode().splitlines():
            kind, op = line.split()
            if kind == "P":
                outstanding.add(op)
            elif kind == "C":
                outstanding.remove(op)
                known.append(op)
            else:
                raise ValueError(kind)
        uncertain = bool(outstanding)
    send("ready", os.getpid())
    for line in sys.stdin:
        action, data = json.loads(line)
        if action == "replicate":
            known.append(data)
        elif action == "transfer":
            known = data
        elif action == "promote":
            send("restored", len(known), uncertain)
            for op in data:
                if op in known:
                    result = "RETAINED"
                elif any(r[:2] == op[:2] for r in known):
                    result = "CONFLICT"
                elif uncertain:
                    result = "AMBIGUOUS"
                else:
                    record(device, op)
                    known.append(op)
                    result = "APPLIED"
                send("result", op, result, len(known))
            return
        else:
            raise ValueError(action)
        send("staged", known)
    raise RuntimeError("promotion missing")


if __name__ == "__main__":
    role, policy, device, journal = sys.argv[1:]
    if role == "source":
        source(policy, int(device), int(journal), json.loads(input()))
    else:
        successor(policy, int(device), int(journal))
