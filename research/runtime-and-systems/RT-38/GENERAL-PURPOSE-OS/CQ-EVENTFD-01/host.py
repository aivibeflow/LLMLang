"""Run a private process-shared completion ring under a waitpid barrier."""

import json
import mmap
import os
import select
import struct
import traceback

from pin import pinned

RECORD = struct.Struct("<HH16s")


def publish(ring, fd, capacity, leases, policy, fault):
    keys = list(reversed(leases))
    for index, key in enumerate(keys):
        if fault == "duplicate-record" and index == 1:
            key = keys[0]
        request, generation = key
        if fault == "stale-generation" and index == 0:
            generation -= 1
        tail = ring[0]
        offset = 1 + tail % capacity * RECORD.size
        RECORD.pack_into(ring, offset, request, generation, leases[key])
        ring[0] = (tail + 1) % 256
        if policy == "each":
            os.eventfd_write(fd, 1)
    if policy == "once" and fault != "omit-signal":
        os.eventfd_write(fd, 1)


def observe(fd):
    poller = select.poll()
    poller.register(fd, select.POLLIN)
    flags = [mask for _, mask in poller.poll(0)]
    try:
        value = os.eventfd_read(fd)
    except BlockingIOError as error:
        value = {"errno": error.errno}
    return [flags, value]


def attempt(profile, start, fault, source):
    capacity = profile["capacity"]
    head = start
    fd = os.eventfd(0, os.EFD_NONBLOCK | os.EFD_CLOEXEC)
    try:
        with mmap.mmap(-1, 1 + capacity * RECORD.size, flags=mmap.MAP_SHARED) as ring:
            ring[0] = start
            for generation in range(1, profile["rounds"] + 1):
                leases = {}
                refused = []
                for request in range(1, profile["offered"] + 1):
                    key = (request, generation)
                    if len(leases) >= capacity:
                        refused.append(key)
                    else:
                        leases[key] = bytes(key) * 8
                row = dict(source=source, profile=profile["name"], fault=fault,
                           generation=generation, head=head, accepted=list(leases),
                           refused=refused, before=ring[:].hex(), initial=observe(fd))
                child = os.fork()
                if child == 0:
                    try:
                        publish(ring, fd, capacity, leases, profile["policy"], fault)
                    except BaseException:
                        traceback.print_exc()
                        os._exit(70)
                    os._exit(0)
                _, status = os.waitpid(child, 0)
                row["child_exit"] = os.waitstatus_to_exitcode(status)
                row["published"] = ring[:].hex()
                row["notification"] = observe(fd)
                row["reset"] = observe(fd)
                count = row["notification"][1]
                completed = []
                verdict = "ok"
                if row["child_exit"]:
                    verdict = "child failure"
                elif not isinstance(count, int):
                    verdict = "silent"
                else:
                    depth = (ring[0] - head) % 256
                    if depth > capacity:
                        raise ValueError("invalid producer cursor")
                    limit = count if fault == "count-as-depth" else depth
                    for _ in range(limit):
                        offset = 1 + head % capacity * RECORD.size
                        request, epoch, payload = RECORD.unpack_from(ring, offset)
                        key = (request, epoch)
                        if epoch != generation:
                            verdict = "stale"
                            break
                        if key not in leases:
                            verdict = "duplicate"
                            break
                        if payload != leases[key]:
                            verdict = "payload"
                            break
                        del leases[key]
                        completed.append(key)
                        ring[offset:offset + RECORD.size] = bytes(RECORD.size)
                        head = (head + 1) % 256
                    if leases and verdict == "ok":
                        verdict = "stranded"
                row.update(completed=completed, retained=list(leases), next_head=head,
                           after=ring[:].hex(), verdict=verdict)
                print(json.dumps(row), flush=True)
                if verdict != "ok":
                    break
    finally:
        os.close(fd)


if __name__ == "__main__":
    cases, provenance = pinned()
    profiles = {p["name"]: p for p in cases["profiles"]}
    for entry in cases["profiles"]:
        attempt(entry, cases["start"], None, provenance)
    for name, mutation, _ in cases["faults"]:
        attempt(profiles[name], cases["start"], mutation, provenance)
