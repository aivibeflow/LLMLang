"""Decision and state updates for the host journal under test."""
from dataclasses import dataclass


@dataclass
class Entry:
    envelope: dict
    reply: list
    replays: int = 0


class Session:
    def __init__(self, totals, axis, omit):
        self.totals = totals
        self.stock = [totals[0], 0, 0, totals[1], 0, 0]
        self.orders = [[0] * 5, [0] * 5]
        self.axis = axis
        self.omit = omit
        self.active = 0
        self.entries = {}

    def index(self, event):
        scope = event["client"] if self.axis == "key_scope" and not self.omit else 0
        epoch = event["epoch"] if self.axis == "journal_key_rollover" and not self.omit else 0
        return scope, epoch, event["key"]

    def submit(self, event, execute_domain):
        if event["op"] == "advance":
            assert self.axis == "journal_key_rollover" and event["epoch"] == self.active + 1
            self.active = event["epoch"]
            return self.observe([9, 0], False)
        identity = self.index(event)
        entry = self.entries.get(identity)
        if entry is not None:
            equal = (entry.envelope["command"] == event["command"] and
                     (entry.envelope["label"] == event["label"]
                      or self.axis == "payload_equivalence" and not self.omit))
            if not equal:
                return self.observe([8, 0], False)
            if self.axis == "retry_counter" and not self.omit:
                entry.replays += 1
            return self.observe(entry.reply, False)
        if event["epoch"] != self.active:
            return self.observe([10, 0], False)
        answer = execute_domain(self, event["command"])
        self.stock = answer[2:8]
        self.orders = [answer[8:13], answer[13:18]]
        reply = answer[:2]
        if not (self.axis == "rejection_caching" and not self.omit and reply[0] == 3):
            self.entries[identity] = Entry(event, reply)
        return self.observe(reply, True)

    def observe(self, reply, called):
        return {
            "reply": reply, "native_called": called, "generation": self.active,
            "stock": self.stock, "orders": self.orders,
            "journal": [[*identity, entry.envelope, entry.reply, entry.replays]
                        for identity, entry in sorted(self.entries.items())],
        }
