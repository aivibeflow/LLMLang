"""Only the write end of the effect ledger enters a generation."""
import os
import sys

fd = int(sys.argv[1])
role = sys.argv[2]
cache = {}


def apply(key, generation):
    data = f"{key}@{generation}\n".encode()
    if os.write(fd, data) != len(data):
        raise RuntimeError("short record")


def answer(text):
    print(text, flush=True)


if role == "replacement":
    answer("READY 2")
    for request in sys.stdin:
        verb, gen, key = request.split()
        if gen != "2":
            answer("STALE " + key)
        elif key in cache:
            answer(cache[key])
        elif verb == "RESOLVE":
            answer("AMBIGUOUS " + key)
        elif verb == "ADD":
            apply(key, gen)
            cache[key] = "ACK " + key
            answer(cache[key])
        else:
            raise ValueError(verb)
    os.close(fd)
else:
    request = input()
    verb, gen, key = request.split()
    answer(request)
    if input() != "GO":
        raise RuntimeError("barrier")
    if role == "before":
        os._exit(41)
    apply(key, gen)
    if role == "gap":
        os._exit(41)
    if role == "blocked":
        answer("BUSY")
        input()
        os._exit(42)
    cache[key] = "ACK " + key
    if role == "published":
        answer(cache[key])
    os._exit(41)
