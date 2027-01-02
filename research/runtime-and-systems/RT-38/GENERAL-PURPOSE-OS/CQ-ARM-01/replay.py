"""Execute the single-slot protocol once per registered attempt."""

import json
import sys
from copy import deepcopy
from dataclasses import asdict, dataclass, field

from provenance import inputs


@dataclass
class Client:
    operation: dict
    server_read: bool = True
    leased: bool = True
    reserved: bool = True
    slot: object = None
    cancelled: bool = False
    armed: bool = False
    pending: bool = False
    wait: str = "idle"
    signals: int = 0
    wakes: int = 0
    terminals: list = field(default_factory=list)
    violation: str = ""

    def record(self):
        return {
            "operation": self.operation,
            "transport": "OK",
            "status": "cancelled" if self.cancelled else "success",
            "bytes": 0 if self.cancelled else self.operation["length"],
        }

    def step(self, token, arm, fault):
        if token == "E":
            if self.slot is not None:
                raise ValueError("Expected empty CQ")
        elif token == "A":
            self.armed = True
        elif token == "R":
            if self.slot is not None and fault != "skip-recheck":
                self.armed = False
                self.wait = "bypass"
        elif token == "W":
            if self.wait == "bypass":
                return
            if self.pending:
                self.pending = self.armed = False
                self.wait = "completed"
            else:
                self.wait = "blocked"
        elif token == "P":
            self.server_read = False
            self.slot = self.record()
        elif token == "S":
            if fault == "drop-signal" or (arm == "armed" and not self.armed):
                return
            self.signals += 1
            if self.wait == "blocked":
                self.wakes += 1
                self.armed = False
                self.wait = "completed"
            else:
                self.pending = True
        elif token == "C":
            self.cancelled = True
            if fault == "release-on-request":
                self.leased = False
                if self.server_read:
                    self.violation = "premature reuse"
            elif fault == "overwrite-reply":
                previous = self.slot
                self.slot = self.record()
                if previous != self.slot:
                    self.violation = "wrong disposition"
            elif fault == "settle-twice":
                self.terminals.append(deepcopy(self.terminals[0]))
                self.violation = "duplicate terminal"
        elif token == "D":
            if self.wait == "blocked":
                self.violation = "missed wake"
                return
            if self.wait not in ("completed", "bypass") or not self.slot:
                raise ValueError("Drain without wait or record")
            if self.slot["operation"] != self.operation or self.server_read:
                raise ValueError("Invalid drain authority")
            record = self.slot
            self.slot = None
            self.reserved = self.leased = False
            self.terminals.append(record)
        else:
            raise ValueError(token)


def replay(fixture, source, arm, name, fault=None):
    client = Client(fixture["operation"])
    trace = []
    for token in dict(fixture["schedules"])[name].split():
        before = asdict(client)
        client.step(token, arm, fault)
        trace.append({"token": token, "before": before, "after": asdict(client)})
    print(json.dumps({
        "source": source, "arm": arm, "schedule": name, "fault": fault,
        "trace": trace, "verdict": client.violation or "ok",
    }), flush=True)


if __name__ == "__main__":
    cases, provenance = inputs(sys.argv[1])
    for policy in cases["arms"]:
        for schedule, _ in cases["schedules"]:
            replay(cases, provenance, policy, schedule)
    for schedule, mutation in cases["faults"]:
        replay(cases, provenance, "armed", schedule, mutation)
