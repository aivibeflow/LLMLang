"""Enumerate an independent queue and task-state model for the T33 reference."""

from collections import Counter, deque
from dataclasses import dataclass, replace


@dataclass(frozen=True)
class Task:
    """Retain task-local wait and disposition through every visible transition."""
    phase: str = "absent"
    location: str = "none"
    worker: int = -1
    claims: int = 0
    cancelled: bool = False
    generation: int = 0
    signalled: bool = False
    armed_before: int = 0
    cleaned: bool = False
    outcome: str = "undecided"


def next_states(state, early=False):
    """List explicit state-changing steps; invalid operations can only stutter."""
    tasks, queue = state

    def event(name, index, t, pending=queue):
        after = list(tasks)
        after[index] = t
        return (name, index, (tuple(after), pending))

    free = {0, 1} - {task.worker for task in tasks}
    for index, t in enumerate(tasks):
        if t.phase == "absent":
            yield event("admit", index, replace(t, phase="body", location="ready"), queue + (index,))
        if queue and queue[0] == index:
            for worker in sorted(free):
                skip = t.phase == "body" and t.cancelled
                yield event("dispatch", index, replace(t, phase="cleanup" if skip else t.phase,
                            outcome="cancelled" if skip else t.outcome,
                            location="run", worker=worker, claims=t.claims + 1), queue[1:])
        if t.phase == "body" and not t.cancelled:
            if t.location == "park":
                yield event("cancel", index, replace(t, cancelled=True, location="ready", generation=0),
                            queue + (index,))
            else:
                yield event("cancel", index, replace(t, cancelled=True))
        if t.location == "park":
            yield event("wake", index, replace(t, location="ready", generation=0), queue + (index,))
        if t.location != "run":
            continue
        if t.generation:
            if not t.signalled:
                yield event("wake_early", index, replace(t, signalled=True))
            requeue = t.signalled or (t.phase == "body" and t.cancelled)
            yield event("park", index, replace(t, location="ready" if requeue else "park", worker=-1,
                        generation=0 if requeue else t.generation, signalled=False),
                        queue + (index,) if requeue else queue)
            continue
        if t.phase == "body":
            if not (t.cancelled or t.armed_before & 1):
                yield event("arm", index, replace(t, generation=1, armed_before=t.armed_before | 1))
            outcomes = ("completed", "cancelled") if t.cancelled else ("completed",)
            for outcome in outcomes:
                yield event("body_exit", index, replace(t, phase="cleanup", outcome=outcome))
        elif t.phase == "cleanup":
            if not t.cleaned:
                if not t.armed_before & 2:
                    yield event("arm", index, replace(t, generation=2, armed_before=t.armed_before | 2))
                yield event("finish", index, replace(t, cleaned=True))
            if t.cleaned or early:
                yield event("settle", index, replace(t, phase="done", location="none", worker=-1))


def safety(state):
    """Check queue uniqueness, execution rights, wait and settlement invariants."""
    tasks, queue = state
    held = [t.worker for t in tasks if t.worker >= 0]
    return (len(set(queue)) == len(queue) and len(set(held)) == len(held)
            and all((t.location == "ready") == (i in queue)
                    and (t.location == "run") == (t.worker >= 0) and 0 <= t.claims <= 3
                    and (not t.signalled or t.location == "run" and t.generation > 0)
                    and (t.location != "park" or t.generation > 0 and not t.signalled)
                    and (t.generation == 0 or t.generation == (1 if t.phase == "body" else 2))
                    and (t.phase != "done" or t.cleaned and t.outcome != "undecided")
                    for i, t in enumerate(tasks)))


def trace_to(node, parents):
    """Reconstruct the shortest sequence chosen by the independent BFS."""
    prefix = []
    while parents[node] is not None:
        node, action, task = parents[node]
        prefix.append([action, "AB"[task]])
    return prefix[::-1]


def enumerate_states(early=False):
    """Collect exact state count, observable edges and deterministic witnesses."""
    start = ((Task(), Task()), ())
    parents = {start: None}
    depth = {start: 0}
    edges = {}
    incoming = Counter()
    pending = deque([start])
    witnesses = {}
    stutter_count = 0
    while pending:
        state = pending.popleft()
        if not safety(state):
            return {"first_safety_failure": trace_to(state, parents)}
        choices = list(next_states(state, early=early))
        edges[state] = [node for _, _, node in choices]
        assert all(node != state for node in edges[state])
        for action, index, node in choices:
            incoming[node] += 1
            if node not in parents:
                parents[node] = (state, action, index)
                depth[node] = depth[state] + 1
                pending.append(node)
        tasks, queue = state
        if any(t.phase not in ("absent", "done") for t in tasks):
            assert any(action not in ("admit", "cancel", "wake_early") for action, _, _ in choices)
            if not any(action not in ("admit", "cancel", "wake_early", "dispatch") for action, _, _ in choices):
                stutter_count += 1
                if "unfair_stutter" not in witnesses:
                    witnesses["unfair_stutter"] = trace_to(state, parents)
        for outcome in ("completed", "cancelled"):
            if any(t.phase == "done" and t.outcome == outcome for t in tasks) and outcome not in witnesses:
                witnesses[outcome] = trace_to(state, parents)

    # All explicit progress edges are acyclic. Therefore an infinite execution
    # on this finite model eventually stutters, if it has not settled.
    pending = deque([node for node in parents if not incoming[node]])
    visited = 0
    while pending:
        state = pending.popleft()
        visited += 1
        for after in edges[state]:
            incoming[after] -= 1
            if incoming[after] == 0:
                pending.append(after)
    assert visited == len(parents)
    return {"distinct": len(parents), "edges": sum(len(rows) for rows in edges.values()),
            "depth": max(depth.values()), "acyclic": True, "dispatch_gap_states": stutter_count,
            "witnesses": witnesses}
