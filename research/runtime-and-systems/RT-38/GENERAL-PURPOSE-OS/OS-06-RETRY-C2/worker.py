"""Client knows only the transport result. Service knows only delivered calls."""
import os
import sys

role, policy, argument = sys.argv[1:]
if role == "client":
    request = input()
    limit = int(argument)
    retries = 0
    while True:
        print(request, flush=True)
        response = input()
        if response == "ACK K7":
            outcome = "CONFIRMED"
            break
        if response != "UNKNOWN":
            raise ValueError(response)
        if policy == "refuse":
            outcome = "AMBIGUOUS NO_REPLAY"
            break
        if retries >= limit:
            outcome = "AMBIGUOUS EXHAUSTED"
            break
        retries += 1
    print("RESULT", outcome, retries, flush=True)
elif role == "service":
    fd = int(argument)
    seen = {}
    for line in sys.stdin:
        cmd, key, amount = line.split()
        if cmd != "ADD" or amount != "1":
            raise ValueError(line)
        if policy == "keyed" and key in seen:
            if seen[key] != amount:
                raise ValueError("key conflict")
            action = "CACHED"
        else:
            os.eventfd_write(fd, int(amount))
            seen[key] = amount
            action = "WROTE"
        print(action, "ACK", key, flush=True)
    os.close(fd)
else:
    raise ValueError(role)
