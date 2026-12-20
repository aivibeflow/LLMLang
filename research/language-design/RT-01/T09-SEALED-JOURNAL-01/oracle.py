"""Independently reconstruct each sealed journal prefix as an ordered event log."""


def expected_history(case, domain, *, omit=False):
    axis = case["axis"]
    enabled = not omit
    for stop in range(1, len(case["history"]) + 1):
        active = 0
        entries = []
        replay_events = []
        orders = (domain["EMPTY"], domain["EMPTY"])
        totals = case["totals"]
        for event in case["history"][:stop]:
            called = False
            if event["op"] == "advance":
                assert event["epoch"] == active + 1
                active = event["epoch"]
                reply = [9, 0]
                continue
            owner = event["client"] if enabled and axis == "key_scope" else 0
            generation = event["epoch"] if enabled and axis == "journal_key_rollover" else 0
            coordinate = (owner, generation, event["key"])
            prior = next(((first, saved) for at, first, saved in entries if at == coordinate), None)
            if prior is None and event["epoch"] != active:
                reply = [10, 0]
                continue
            if prior is not None:
                first, saved = prior
                exact_command = first["command"] == event["command"]
                same_metadata = first["label"] == event["label"]
                if exact_command and (same_metadata or enabled and axis == "payload_equivalence"):
                    reply = saved
                    if enabled and axis == "retry_counter":
                        replay_events.append(coordinate)
                else:
                    reply = [8, 0]
                continue
            called = True
            outcome, orders = domain["step"](totals, orders, tuple(event["command"]))
            reply = list(outcome)
            if not (enabled and axis == "rejection_caching" and reply[0] == 3):
                entries.append((coordinate, event, reply))
        yield {
            "reply": reply, "native_called": called, "generation": active,
            "stock": list(domain["derive_stock"](totals, orders)),
            "orders": [list(row) for row in orders],
            "journal": [[*at, command, result, replay_events.count(at)]
                        for at, command, result in sorted(entries)],
        }
