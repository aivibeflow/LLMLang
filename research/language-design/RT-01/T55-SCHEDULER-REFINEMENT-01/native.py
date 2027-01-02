"""Exercise exact scheduler guards and a physical split-protocol host with real claim races."""

from concurrent.futures import ThreadPoolExecutor
import ctypes as c
from itertools import product
from threading import Barrier, Event, Lock

from model import Job, WORKERS

SPECS = {
    "right": ("(owner: I64, generation: I64, worker: I64, epoch: I64) -> I64",
              "0 <= owner <= 2 and 0 <= generation <= 3 and 1 <= worker <= 2 and 1 <= epoch <= 3",
              "owner == worker and generation == epoch", "owner != worker or generation != epoch",
              "{ if owner != worker { return 0; } if generation != epoch { return 0; } return 1; }"),
    "wake": ("(registered: I64, given: I64) -> I64", "0 <= registered <= 2 and 1 <= given <= 2",
             "registered == given", "registered != given",
             "{ if registered == given { return 1; } return 0; }"),
    "publish": ("(life: I64, complete: I64) -> I64", "0 <= life <= 6 and 0 <= complete <= 1",
                "life == 5 and complete == 1", "life != 5 or complete != 1",
                "{ if life != 5 { return 0; } return complete; }"),
}


def publish(client, price, translate, source):
    """Check scalar SPG bodies and project their exact Contract IR acceptance conditions."""
    tools, bindings, tla = {"O0": {}, "O3": {}}, {}, []
    for name, (signature, input_range, yes, no, body) in SPECS.items():
        package = "t55_" + name
        previous = client.call("create_package", {"name": package, "language_version": price["VERSION"]})
        changed = price["change"](client, previous, name, [price["edition"]("1"), *price["declaration"](
            package, name, signature, body, input_range, (f"({yes}) or result == 0", f"({no}) or result == 1"))])
        checked = client.call("verify_workspace", price["scope"](changed))["report"]["report"]
        assert checked["status"] == "VERIFIED"
        ir, = [record for contracts in checked["contract_ir"].values() for record in contracts.values()]
        bindings[name] = {"identities": changed["identities"], "status": checked["status"], "contract_ir": ir}
        projection = [(terms["args"], i) for terms in ir["ensures"] if terms["op"] == "or"
                      for i, term in enumerate(terms["args"]) if term["op"] == "==" and
                      any(value.get("name") == "result" for value in term["args"]) and
                      any(value.get("value") in (0, "0") for value in term["args"])]
        (terms, skip), = projection
        signature_string = ", ".join(row["name"] for row in ir["parameters"])
        tla.append(f"{name.title()}Guard({signature_string}) == " + r" \/ ".join(
            translate(term) for i, term in enumerate(terms) if i != skip))
        created = client.call("commit_workspace", price["scope"](changed))
        for name_opt, library in tools.items():
            result = client.call("build_package", {"snapshot_id": created["snapshot_id"], "target": "linux-x86_64",
                                                   "artifact_kind": "c_shared", "optimize": name_opt == "O3"})
            invoke = getattr(c.CDLL(result["artifact"]), f"llmlang_c_{package}_{name}")
            invoke.argtypes = [c.c_int64] * len(ir["parameters"])
            invoke.restype = c.c_int64
            library[name] = invoke
    return source.replace("@GENERATED_GUARDS@", "\n".join(tla)), bindings, tools


class Executor:
    """Expose atomic physical transitions with a separate ready set and exact owned rights."""

    def __init__(self, guards):
        self.guards = guards
        self.jobs = [Job(), Job()]
        self.ready = {1, 2}
        self.lock = Lock()

    def disposition(self, job, name):
        """Resolve a current right, coalescing a latched signal at wait commit."""
        if job.cancel:
            return job._replace(phase=4, worker=0, registered=0, pending=0, decision=2)
        if name == "register":
            return job._replace(phase=2, registered=job.used + 1)
        if name == "commit":
            if job.pending:
                return job._replace(phase=0, worker=0, registered=0, pending=0, used=job.used + 1)
            return job._replace(phase=3, worker=0)
        return job._replace(phase=4, worker=0, decision=1)

    def atomic(self, name, task, worker=0, epoch=0):
        """Apply one guarded operation or expose an observation-preserving refusal."""
        with self.lock:
            before = tuple(self.jobs)
            job = before[task - 1]
            result = "NoChange"
            modified = job
            if name == "claim":
                if task in self.ready and job.epoch < 3 and worker not in {item.worker for item in self.jobs}:
                    modified = job._replace(phase=1, worker=worker, epoch=job.epoch + 1)
                    result = "Claimed"
            elif name in ("register", "commit", "return"):
                if self.guards["right"](job.worker, job.epoch, worker, epoch):
                    eligible = ((name == "register" and job.phase == 1 and (job.used < 2 or job.cancel)) or
                                (name == "commit" and job.phase == 2) or
                                (name == "return" and job.phase in (1, 2) and
                                 (job.cancel or (job.phase == 1 and job.used == 2))))
                    if eligible:
                        modified = self.disposition(job, name)
                        result = "Disposed"
            elif name == "wake":
                if self.guards["wake"](job.registered, epoch):
                    if job.phase == 2 and not job.pending:
                        modified = job._replace(pending=1, wakes=job.wakes + 1)
                        result = "Latched"
                    elif job.phase == 3:
                        modified = job._replace(phase=0, registered=0, used=job.used + 1, wakes=job.wakes + 1)
                        result = "Resumed"
            elif name == "cancel" and not job.cancel and job.phase <= 3:
                if job.phase in (1, 2):
                    modified = job._replace(cancel=1)
                else:
                    modified = job._replace(phase=4, registered=0, cancel=1, decision=2)
                result = "Accepted"
            elif name == "finish" and job.phase == 4:
                modified = job._replace(phase=5, cleaned=1)
                result = "Finished"
            elif name == "publish" and self.guards["publish"](job.phase, job.cleaned):
                modified = job._replace(phase=6)
                result = "Published"
            elif name == "poll":
                result = ("Completed" if job.decision == 1 else "Cancelled") if job.phase == 6 else "Pending"
            self.jobs[task - 1] = modified
            if modified.phase == 0:
                self.ready.add(task)
            else:
                self.ready.discard(task)
            return {"action": name, "task": task, "worker": worker, "epoch": epoch, "result": result,
                    "before": before, "after": tuple(self.jobs), "ready": sorted(self.ready)}


def native(guards, allowed):
    """Validate the native projections, hidden commit branches and actual busy-worker contention."""
    right_cases = list(product(range(3), range(4), WORKERS, range(1, 4)))
    for owner, generation, worker, epoch in right_cases:
        assert guards["right"](owner, generation, worker, epoch) == int(owner == worker and generation == epoch)
    for registered, given in product(range(3), range(1, 3)):
        assert guards["wake"](registered, given) == int(registered == given)
    for phase, clean in product(range(7), range(2)):
        assert guards["publish"](phase, clean) == int(phase == 5 and clean == 1)

    def validate(row, expected):
        """Refuse invisible mutations and check every successful concrete edge against the abstract graph."""
        assert row["result"] == expected, row
        a, b = row["before"], row["after"]
        if expected in ("NoChange", "Pending", "Completed", "Cancelled"):
            assert a == b
        else:
            assert (a, b) in allowed, row
        assert row["ready"] == [i for i, job in enumerate(b, 1) if job.phase == 0]
        return row

    def step(executor, name, status, task, worker=0, epoch=0):
        """Record one exact directed observation."""
        return validate(executor.atomic(name, task, worker, epoch), status)

    histories = {}
    for first in WORKERS:
        physical = Executor(guards)
        together, committed = Barrier(2), Event()

        def attempt(worker):
            """Let both claim requests overlap while exercising a specified winning worker."""
            together.wait(timeout=4)
            if worker != first:
                assert committed.wait(timeout=4)
            got = physical.atomic("claim", 1, worker)
            if worker == first:
                committed.set()
            return got

        with ThreadPoolExecutor(max_workers=2) as workers:
            contenders = dict(zip(WORKERS, workers.map(attempt, WORKERS, timeout=10), strict=True))
        records = [validate(contenders[first], "Claimed"), validate(contenders[3 - first], "NoChange")]
        records.extend([
            step(physical, "claim", "NoChange", 2, first),
            step(physical, "register", "Disposed", 1, first, 1),
            step(physical, "wake", "Latched", 1, epoch=1),
            step(physical, "wake", "NoChange", 1, epoch=1),
            step(physical, "commit", "Disposed", 1, first, 1),
            step(physical, "claim", "Claimed", 1, first),
            step(physical, "register", "NoChange", 1, first, 1),
            step(physical, "register", "Disposed", 1, first, 2),
            step(physical, "commit", "Disposed", 1, first, 2),
            step(physical, "wake", "NoChange", 1, epoch=1),
            step(physical, "cancel", "Accepted", 1),
            step(physical, "poll", "Pending", 1),
            step(physical, "finish", "Finished", 1),
            step(physical, "poll", "Pending", 1),
            step(physical, "publish", "Published", 1),
            step(physical, "poll", "Cancelled", 1),
            step(physical, "publish", "NoChange", 1),
        ])
        histories[f"claim_{first}"] = records
    finish = Executor(guards)
    completed = []
    for epoch in (1, 2):
        completed.append(step(finish, "claim", "Claimed", 2, 2))
        completed.append(step(finish, "register", "Disposed", 2, 2, epoch))
        completed.append(step(finish, "wake", "Latched", 2, epoch=epoch))
        completed.append(step(finish, "commit", "Disposed", 2, 2, epoch))
    completed.extend([step(finish, "claim", "Claimed", 2, 2),
                      step(finish, "return", "Disposed", 2, 2, 3),
                      step(finish, "finish", "Finished", 2),
                      step(finish, "poll", "Pending", 2),
                      step(finish, "publish", "Published", 2),
                      step(finish, "poll", "Completed", 2)])
    held = Executor(guards)
    cancelled = [step(held, "claim", "Claimed", 1, 1), step(held, "register", "Disposed", 1, 1, 1),
                 step(held, "cancel", "Accepted", 1), step(held, "commit", "Disposed", 1, 1, 1)]
    assert cancelled[2]["after"][0].worker == 1 and cancelled[3]["after"][0].worker == 0
    histories.update(normal_completion=completed, held_cancellation=cancelled)
    quiet, notified = Executor(guards), Executor(guards)
    for queue in (quiet, notified):
        step(queue, "claim", "Claimed", 1, 1)
        step(queue, "register", "Disposed", 1, 1, 1)
    step(notified, "wake", "Latched", 1, epoch=1)
    a, b = quiet.jobs[0], notified.jobs[0]
    assert a._replace(pending=1, wakes=1) == b
    branches = [step(queue, "commit", "Disposed", 1, 1, 1) for queue in (quiet, notified)]
    assert branches[0]["after"][0].phase == 3 and branches[1]["after"][0].phase == 0
    return {"matrix": {"right": len(right_cases), "wake": 6, "publish": 14},
            "histories": histories, "paired_commit": branches}
