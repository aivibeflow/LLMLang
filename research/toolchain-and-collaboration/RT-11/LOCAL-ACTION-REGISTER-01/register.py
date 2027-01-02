"""Local reference only. Memory and current allowlists are trusted."""
from time import monotonic_ns
from hashlib import sha256


def inventory(files):
    return {k: sha256(v).hexdigest() for k,v in files.items()}


def exercise(rows, outputs, registry, writes):
    key = rows[0]["key"]
    good = outputs[0]
    pinned = inventory(good)
    cache = {}
    checks = []

    def publish(subject, files, writer):
        writes.append(dict(subject=subject, inventory=inventory(files), writer=writer, accepted=False))
        if writer != "local" or subject in cache or set(files) != {"artifact","header"}:
            return False
        cache[subject] = (subject, writer, 1, inventory(files), files.copy())
        writes[-1]["accepted"] = True
        return True

    assert publish(key, good, "local")

    def lookup(name, i=1, reader="local", writers=("local",), epoch=1,
               received=registry, subject=key, files=good):
        start = monotonic_ns()
        requested = rows[i]["key"]
        if received != registry or reader != "local":
            disposition = "deny"
        elif requested not in cache:
            disposition = "miss"
        else:
            bound, owner, generation, expected, stored = cache[requested]
            # Inject faults in a disposable view, preserving the incumbent.
            if files is good:
                files = stored
            if owner not in writers or epoch != generation:
                disposition = "deny"
            elif bound != subject or inventory(files) != expected:
                disposition = "reject"
            else:
                disposition = "hit"
        ns = monotonic_ns()-start
        checks.append(dict(name=name, index=i, requested=requested, subject=subject,
                           epoch=epoch, reader=reader, writers=list(writers), received=received,
                           offered=inventory(files), result=disposition, ns=ns,
                           returned=inventory(files) if disposition=="hit" else None,
                           exact=files==outputs[i] if disposition=="hit" else None,
                           weak_equal=good==outputs[i]))

    for i in range(1,10,2):
        lookup(rows[i]["case"], i)
    lookup("reverse", received=registry[::-1])
    lookup("generation", epoch=2)
    lookup("writer", writers=())
    lookup("reader", reader="revoked")
    assert not publish(rows[4]["key"], outputs[4], "revoked")
    assert not publish(key, outputs[4], "revoked")
    lookup("overwrite")
    lookup("missing", files={"artifact":good["artifact"]})
    lookup("foreign", files=good | {"artifact":outputs[4]["artifact"]})
    lookup("corrupt", files=good | {"header":good["header"]+b"!"})
    lookup("subject", subject=rows[2]["key"])
    lookup("after")
    assert inventory(cache[key][-1]) == pinned
    return checks
