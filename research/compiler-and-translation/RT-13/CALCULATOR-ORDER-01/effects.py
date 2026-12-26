"""Check Calculator's single-record Linux stream projection from strace -xx."""
import re


def check(condition, reason):
    if not condition:
        raise ValueError(reason)


def decode(text):
    # Startup can read loader files before the first Calculator stream opens.
    # Attribute the runtime's owned duplicate, never a fixed descriptor number.
    owned = {}
    events = []
    for line in text.splitlines():
        dup = re.fullmatch(r'fcntl\(([012]), F_DUPFD_CLOEXEC, 3\)\s+= (\d+)', line)
        if dup:
            source, target = map(int, dup.groups())
            check(target >= 3 and target not in owned, "bad duplicate")
            owned[target] = source
            events.append(("open", source))
            continue
        close = re.fullmatch(r'close\((\d+)\)\s+= 0', line)
        if close:
            owned.pop(int(close[1]), None)
            continue
        if re.fullmatch(r'fcntl\(\d+, F_GETFL\)\s+= 0x[0-9a-f]+ .*', line):
            continue
        end = re.fullmatch(r'exit_group\((\d+)\)\s+= \?', line)
        if end:
            events.append(("exit", int(end[1])))
            continue
        io = re.fullmatch(r'(read|write)\((\d+), "((?:\\x[0-9a-f]{2})*)", (\d+)\)\s+= (\d+)', line)
        if not events and re.match(r'read\(([3-9]|[1-9]\d+), ', line):
            continue
        check(io is not None and int(io[2]) in owned, "unclassified syscall " + line[:96])
        data = bytes.fromhex(io[3].replace("\\x", ""))
        check(len(data) == int(io[5]) <= int(io[4]), "short write or truncated capture")
        events.append((io[1], owned[int(io[2])], data, int(io[4])))
    return events


def expected(case):
    check(case["stdoutSink"] == "capture", "unsupported sink")
    data = bytes.fromhex(case.get("stdin", ""))
    events = [("open", 0)]
    # The driver queues the complete record in a closed pipe before exec.
    for offset in range(0, len(data) + 1, 4096):
        chunk = data[offset:offset+4096]
        events.append(("read", 0, chunk, 4096))
        if b"\n" in chunk or not chunk:
            break
    else:
        events.append(("read", 0, b"", 4096))
    status = 0 if case["exit"] == {"code": 0} else 1
    check(not status or case["exit"] in ({"nonzero": True}, {"code": 1}), "unexpected exit rule")
    stream = "stderr" if status else "stdout"
    payload = bytes.fromhex(case[stream]["hexBytes"])
    check(payload.endswith(b"\n"), "missing stream payload")
    fd = status + 1
    return events + [("open", fd), ("write", fd, payload, len(payload)), ("exit", status)]


def verify(case, events, stdout, stderr, status):
    want = expected(case)
    check(events == want, "ordered effects")
    _, fd, data, _ = want[-2]
    check((stdout, stderr, status) == (data if fd == 1 else b"", data if fd == 2 else b"", want[-1][1]),
          "process result")
