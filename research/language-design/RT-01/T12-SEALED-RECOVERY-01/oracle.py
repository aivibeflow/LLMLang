"""Pure T12 commit histories, independent of SQLite tables and native execution."""
from copy import deepcopy


class History:
    def __init__(self, case, domain, omit):
        self.case = case
        self.domain = domain
        self.omit = omit
        self.axis = case["axis"]
        self.origin = case["limit"] if self.axis == "event_numbering" and not omit else 1
        self.interval = case["limit"] if self.axis == "checkpoint_interval" and not omit else 0
        left, right = case["totals"]
        self.commits = [{"tick": 0, "head": 0, "stock": [left, 0, 0, right, 0, 0],
                         "orders": [[0] * 5, [0] * 5], "deadlines": [None, None], "journal": [], "history": []}]

    def view(self):
        current = self.commits[-1]
        head = current["head"]
        checkpoint = head - head % self.interval if self.interval else 0
        keys = {entry[0] for entry in current["journal"]}
        if self.axis == "journal_recovery" and self.omit and head:
            keys.difference_update(entry[0] for entry in self.commits[-2]["journal"])
        return {"state": deepcopy(current), "recovery": {"checkpoint": checkpoint,
                "suffix": list(range(checkpoint + 1, head + 1)), "lookup_keys": sorted(keys)}}

    @staticmethod
    def response(reply, events=(), receipt=None, effects=(), cut=None):
        return {"exit": {"before_commit": 73, "after_commit": 74, None: 0}[cut],
                "output": None if cut else {"reply": reply, "events": list(events), "receipt": receipt},
                "trace": {"native_effects": list(effects), "reached_fault": cut}}

    def operation(self, event, cut=None):
        before = self.view()
        state = before["state"]
        tick, key, command = event["tick"], event["key"], event["command"]
        saved = {row[0]: row for row in state["journal"]}
        original = saved.get(key)
        if tick < state["tick"]:
            reply = [12, 0]
            if self.axis == "replay_boundary" and not self.omit and original is not None:
                reply = original[2] if original[1] == command else [8, 0]
            return self.response(reply)
        if original is not None and key not in before["recovery"]["lookup_keys"]:
            return self.response([13, 0])
        order_map = [tuple(order) for order in state["orders"]]
        due = [i for i, order in enumerate(order_map) if order[0] == 1 and state["deadlines"][i] <= tick]
        order_map = tuple((4, *order[1:]) if i in due else order for i, order in enumerate(order_map))
        count = len(state["history"])
        events = [[self.origin + count + i, tick, index + 1] for i, index in enumerate(due)]
        effects = [["expire", index + 1] for index in due]
        head = state["head"] + 1
        cursor = self.origin + count + len(events) - 1
        receipt = [head, cursor] if self.axis == "acknowledgment" else None
        if command is None:
            reply = None
        elif original is not None:
            exact = original[1] == command
            reply = original[2] if exact else [8, 0]
            if exact and self.axis == "acknowledgment" and not self.omit:
                receipt = original[3]
        else:
            reply, order_map = self.domain["step"](self.case["totals"], order_map, tuple(command))
            effects.append(["command", command[1]])
            reply = list(reply)
            if reply[0] == 1:
                state["deadlines"][command[1] - 1] = tick + 5
            saved[key] = [key, command, reply, receipt if not self.omit else None]
        if cut != "before_commit":
            self.commits.append({"tick": tick, "head": head, "orders": [list(order) for order in order_map],
                                 "stock": list(self.domain["derive_stock"](self.case["totals"], order_map)),
                                 "deadlines": state["deadlines"], "journal": [row for _, row in sorted(saved.items())],
                                 "history": state["history"] + events})
        return self.response(reply, events, receipt, effects, cut)


def model(case, domain, omit):
    history = History(case, domain, omit)
    prefix_acks = [history.operation(event) for event in case["prefix"]]
    prefix = history.view()
    crash = history.operation(case["target"], case["cut"])
    after_crash = history.view()
    retry = history.operation(case["target"])
    after_retry = history.view()
    tail = [{"call": history.operation(event), "after": history.view()} for event in case["followup"]]
    return {"prefix_acks": prefix_acks, "prefix": prefix, "crash": crash,
            "recovery": [after_crash, after_crash], "retry": retry, "retry_after": [after_retry, after_retry],
            "tail": tail, "final": history.view()}
