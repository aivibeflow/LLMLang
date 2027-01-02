"""Independently interpret the abstract 0012 views and action successors."""

from collections import deque
from typing import NamedTuple

TASKS = (1, 2)
WORKERS = (1, 2)


class Job(NamedTuple):
    phase: int = 0
    worker: int = 0
    epoch: int = 0
    used: int = 0
    registered: int = 0
    pending: int = 0
    cancel: int = 0
    decision: int = 0
    cleaned: int = 0
    wakes: int = 0


def discharged(job, decision):
    """Release ownership and leave one chosen cleanup result in the abstract view."""
    return job._replace(phase=3, worker=0, registered=0, pending=0, decision=decision)


def abstract_successors(jobs):
    """Build the 0012 action relation without using the concrete phase split."""
    busy = {job.worker for job in jobs if job.worker}
    for t, job in enumerate(jobs):
        branches = []
        if job.phase == 0:
            branches.extend(job._replace(phase=1, worker=w, epoch=job.epoch + 1)
                            for w in WORKERS if w not in busy and job.epoch < 3)
        elif job.phase == 1:
            if job.registered and not job.pending:
                branches.append(job._replace(pending=1, wakes=job.wakes + 1))
            if job.cancel:
                branches.append(discharged(job, 2))
            elif not job.registered:
                branches.append(job._replace(registered=job.used + 1) if job.used < 2 else discharged(job, 1))
            else:
                if not job.pending:
                    branches.append(job._replace(phase=2, worker=0))
                else:
                    branches.append(job._replace(phase=0, worker=0, registered=0, pending=0, used=job.used + 1))
        elif job.phase == 2:
            branches.append(job._replace(phase=0, used=job.used + 1, registered=0, wakes=job.wakes + 1))
        elif job.phase == 3:
            branches.append(job._replace(phase=4, cleaned=1))
        elif job.phase == 4:
            branches.append(job._replace(phase=5))
        if job.phase < 3 and not job.cancel:
            requested = job._replace(cancel=1)
            branches.append(requested if job.phase == 1 else discharged(requested, 2))
        for after in branches:
            yield (*jobs[:t], after, *jobs[t + 1:])


def project(job):
    """Hide the concrete armed phase while preserving registration, pending bit and epoch."""
    return job._replace(phase=job.phase - int(job.phase >= 2))


def concrete(jobs):
    """Recover the split phase from the retained private fields for graph comparison."""
    return tuple(job._replace(phase=job.phase + int(job.phase >= 2 or (job.phase == 1 and job.registered > 0)))
                 for job in jobs)


def enumerate_abstract():
    """Retain every abstract state and resulting concrete pair in the declared finite model."""
    first = (Job(), Job())
    known, pending = {first}, deque([first])
    edges = set()
    while pending:
        before = pending.popleft()
        for after in abstract_successors(before):
            edges.add((concrete(before), concrete(after)))
            if after not in known:
                known.add(after)
                pending.append(after)
    return {concrete(state) for state in known}, edges
