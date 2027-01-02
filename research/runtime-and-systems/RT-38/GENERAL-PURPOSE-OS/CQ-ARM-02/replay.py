"""Single-slot producer with an untagged sticky notification and a retry loop."""

import json
from dataclasses import asdict, dataclass, field

from pin import pinned


@dataclass
class Queue:
    request: dict
    generation: int = 0
    lease: bool = False
    reader: bool = False
    cancelled: bool = False
    slot: object = None
    armed: bool = False
    pending: bool = False
    phase: str = "idle"
    terminals: list = field(default_factory=list)

    def step(self, token, fault):
        if token.startswith("B"):
            if self.lease or self.slot or self.reader:
                raise ValueError("busy frame")
            self.generation = int(token[1:])
            self.lease = self.reader = True
            self.cancelled = False
            self.phase = "idle"
            return "begin"
        if token == "A":
            self.armed = True
            self.phase = "armed"
            return "arm"
        if token.startswith("P"):
            if int(token[1:]) != self.generation or not self.reader:
                raise ValueError("invalid publication")
            self.reader = False
            self.slot = [self.generation, "cancelled" if self.cancelled else "ok",
                         0 if self.cancelled else self.request["length"]]
            return "publish"
        if token.startswith("S"):
            if not self.armed:
                return "silent"
            if self.phase == "blocked":
                self.armed = False
                self.phase = "inspect"
                return "wake"
            event = "merge" if self.pending else "set"
            self.pending = True
            return event
        if token.startswith("C"):
            if int(token[1:]) != self.generation:
                if fault == "match-id-only":
                    self.cancelled = True
                    return "wrong cancellation"
                return "ignore"
            self.cancelled = True
            if fault == "release-at-cancel":
                self.lease = False
                return "early reuse"
            return "request"
        if token == "R":
            if self.slot:
                if fault == "omit-recheck" and self.generation == 8:
                    return "empty"
                self.armed = False
                self.phase = "ready"
                return "bypass"
            return "empty"
        if token == "W":
            if fault == "clear-before-wait":
                self.pending = False
            if self.pending:
                self.armed = self.pending = False
                self.phase = "inspect"
                return "consume"
            self.phase = "blocked"
            return "block"
        if token == "V":
            if self.phase == "blocked":
                return "missed wake"
            if self.phase != "inspect":
                raise ValueError("no wait return")
            if self.slot is None:
                if fault == "trust-bit":
                    self.terminals.append(self.terminals[-1].copy())
                    return "false terminal"
                self.phase = "idle"
                return "retry"
            self.phase = "ready"
            return "validated"
        if token == "D":
            if self.phase != "ready" or self.reader or self.slot[0] != self.generation:
                raise ValueError("invalid drain")
            self.terminals.append(self.slot)
            self.slot = None
            self.lease = False
            self.phase = "idle"
            return "drain"
        raise ValueError(token)


def run(name, fault, cases, source):
    model = Queue(cases["request"])
    trace = []
    verdict = "ok"
    tokens = dict(cases["schedules"])[name].split()
    if fault == "omit-recheck":
        tokens[-1:] = ["W", "V"]
    for token in tokens:
        event = model.step(token, fault)
        trace.append([token, event, asdict(model)])
        if event in ("missed wake", "false terminal", "wrong cancellation", "early reuse"):
            verdict = event
            break
    print(json.dumps(dict(source=source, name=name, fault=fault, trace=trace,
                          verdict=verdict)), flush=True)


if __name__ == "__main__":
    fixture, provenance = pinned()
    for label, _ in fixture["schedules"]:
        run(label, None, fixture, provenance)
    for label, mutation, _ in fixture["controls"]:
        run(label, mutation, fixture, provenance)
