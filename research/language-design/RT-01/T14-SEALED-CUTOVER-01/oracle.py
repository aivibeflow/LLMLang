"""Independent price and frozen-image model for T14 activation."""
from copy import deepcopy

PRICES = {1: 606, 2: 250}


class Image:
    def __init__(self, case, omit):
        self.case = case
        self.omit = omit
        self.pricing = {} if omit else case["new_spec"]
        self.tags = [1, 2] if omit else case["tags"]
        self.active = 1
        self.paused = False
        self.admitted = self.tick = 0
        self.orders = {}
        self.journal = {}
        self.events = []

    def quantity(self, product, phase):
        return sum(row[3] for row in self.orders.values() if row[1:3] == [phase, product])

    def price(self, product, quantity, member):
        gross = sum([PRICES[product]] * quantity)
        cutoff = 1000 if self.active == 1 else self.pricing.get("cutoff", 1500)
        bonus = 100 if self.active == 1 else 150
        divisor = 12 if self.active == 1 else self.pricing.get("divisor", 12)
        offered = [bonus if gross >= cutoff else 0]
        if member:
            offered.append(min(250, gross // divisor))
        fee = self.pricing.get("fee", 0) if self.active == 2 else 0
        return gross - max(offered) + fee

    def observe(self):
        status = {"active": self.active, "paused": self.paused, "admitted": self.admitted,
                  "tick": self.tick, "tagged": self.active == 2, "consistent": True,
                  "tags": self.tags if self.active == 2 else [None, None]}
        stock = []
        for product, total in enumerate(self.case["totals"], 1):
            held, sold = self.quantity(product, 1), self.quantity(product, 3)
            stock.append([product, total - held - sold, held, sold])
        return {"status": status, "stock": stock,
                "orders": deepcopy([row for _, row in sorted(self.orders.items())]),
                "journal": [[key, *entry] for key, entry in sorted(self.journal.items())],
                "events": list(self.events)}

    def command(self, item):
        if self.paused:
            return {"reply": [12, 0], "events": [], "pricing_generation": None}
        self.tick = item["tick"]
        new_events = []
        for identifier in sorted(self.orders):
            row = self.orders[identifier]
            if row[1] == 1 and row[6] <= self.tick:
                row[1] = 4
                event = [len(self.events) + 1, self.tick, identifier]
                self.events.append(event)
                new_events.append(event)
        key, payload = item["key"], item["payload"]
        generation = None
        if payload is None:
            reply = None
        elif key in self.journal:
            expected, saved = self.journal[key]
            reply = saved if payload == expected else [8, 0]
        else:
            identifier, product, qty, member = payload
            available = self.case["totals"][product - 1] - self.quantity(product, 1) - self.quantity(product, 3)
            if identifier in self.orders:
                reply = [2, 0]
            elif qty > available:
                reply = [3, 0]
            else:
                generation = self.active
                amount = self.price(product, qty, member)
                self.orders[identifier] = [identifier, 1, product, qty, member, amount, self.tick + 5,
                                           self.tags[1] if generation == 2 else None]
                reply = [1, amount]
            self.journal[key] = [payload, reply]
        return {"reply": reply, "events": new_events, "pricing_generation": generation}

    def activate(self):
        assert self.active == 1 and self.paused and self.admitted == 0
        self.active = 2
        for order in self.orders.values():
            order[7] = self.tags[0]


def model(case, omit):
    image = Image(case, omit)
    out = {"historical_replies": [image.command(event) for event in case["prefix"]], "frozen": image.observe()}
    image.paused, image.admitted = True, 1
    out["while_paused"] = image.command(case["fresh"])
    out["drain_block"] = "drain-required"
    image.admitted = 0
    interrupted = case["starter"] == "interrupted_cutover"
    if interrupted:
        out["before_crash"] = {"exit": 61, "output": None}
        out["before_reopened"] = [image.observe(), image.observe()]
    if case["axis"] == "migration_fallback":
        out["fallback"] = "old-paused" if omit else "old-resumed"
        image.paused = omit
        out["failure_reopened"] = [image.observe(), image.observe()]
        out["old_work"] = image.command(case["fallback"])
        out["after_old_work"] = image.observe()
        image.paused = True
    image.activate()
    out["activation"] = {"exit": 62, "output": None} if interrupted else {"exit": 0, "output": "activated"}
    out["activated"] = [image.observe(), image.observe()]
    out["repeat"], out["after_repeat"] = "already-active", image.observe()
    image.paused = False
    out["followup"] = [{"reply": image.command(event), "snapshot": image.observe()} for event in case["followup"]]
    out["final_reopened"] = [image.observe(), image.observe()]
    return out
