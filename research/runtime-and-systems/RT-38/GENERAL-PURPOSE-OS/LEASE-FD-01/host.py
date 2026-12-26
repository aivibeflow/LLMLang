"""Charge private Linux objects and retain one alias across owner cancellation."""

import hashlib
import json
import os

from pin import pinned


def inspect_fd(fd, size):
    info = os.fstat(fd)
    data = os.pread(fd, size, 0)
    return [fd, info.st_dev, info.st_ino, info.st_size, hashlib.sha256(data).hexdigest()]


def close_probe(fd):
    os.close(fd)
    try:
        os.fstat(fd)
    except OSError as error:
        return [fd, error.errno]
    raise ValueError("descriptor still live after close")


class Pool:
    def __init__(self, limits, size, fault):
        self.free = limits.copy()
        self.size = size
        self.fault = fault
        self.charged = set()
        self.handles = {}

    def account(self, key, delta):
        self.free["root"] += delta
        if key[0] in self.free:
            self.free[key[0]] += delta
        if delta < 0:
            self.charged.add(key)
        else:
            self.charged.remove(key)

    def allocate(self, key, partial, evidence):
        if not self.free["root"] or not self.free.get(key[0], 1):
            return "quota"
        self.account(key, -1)
        fd = os.memfd_create("lease-" + key, os.MFD_CLOEXEC)
        self.handles[key] = fd
        evidence["opened"] = inspect_fd(fd, self.size)
        if partial:
            try:
                os.ftruncate(fd, -1)
            except OSError as error:
                evidence["errno"] = error.errno
                if self.fault != "rollback-leak":
                    evidence["closed"] = close_probe(self.handles.pop(key))
                self.account(key, 1)
                return "failed"
            raise ValueError("negative size accepted")
        os.ftruncate(fd, self.size)
        evidence["fresh"] = inspect_fd(fd, self.size)
        marker = key.encode() * (self.size // 2)
        evidence["written"] = os.pwrite(fd, marker, 0)
        return "created"

    def step(self, action, key, evidence):
        if action in ("partial", "create"):
            return self.allocate(key, action == "partial", evidence)
        if action == "borrow":
            self.handles[key + "/lease"] = os.dup(self.handles[key])
            return "borrowed"
        if action == "cancel":
            evidence["closed"] = close_probe(self.handles.pop(key))
            if self.fault == "early-credit":
                self.account(key, 1)
            return "cancelled"
        if action == "settle":
            if self.fault != "alias-leak":
                evidence["closed"] = close_probe(self.handles.pop(key + "/lease"))
            self.account(key, 1)
            return "settled"
        if action == "close":
            if key not in self.handles:
                return "absent"
            evidence["closed"] = close_probe(self.handles.pop(key))
            self.account(key, 1)
            return "closed"
        raise ValueError(action)

    def snapshot(self):
        return dict(free=self.free.copy(), charged=sorted(self.charged),
                    live={k: inspect_fd(fd, self.size) for k, fd in self.handles.items()})


def attempt(cases, source, policy, fault=None, stop=None):
    pool = Pool(cases["policies"][policy], cases["bytes"], fault)
    record = dict(source=source, policy=policy, fault=fault, steps=[], cleanup={})
    try:
        for action, key in cases["trace"]:
            evidence = {}
            result = pool.step(action, key, evidence)
            record["steps"].append([action, key, result, evidence, pool.snapshot()])
            if action == stop:
                break
    finally:
        for name, fd in pool.handles.items():
            record["cleanup"][name] = close_probe(fd)
        print(json.dumps(record), flush=True)


if __name__ == "__main__":
    fixture, provenance = pinned()
    for name in fixture["policies"]:
        attempt(fixture, provenance, name)
    for mutation, boundary in fixture["controls"]:
        for name in fixture["policies"]:
            attempt(fixture, provenance, name, mutation, boundary)
