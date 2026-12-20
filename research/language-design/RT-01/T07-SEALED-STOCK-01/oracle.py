"""Check per-command outcomes independently by tracking individual stock units."""
from custody import AXES

ORIGINS_DESTINATIONS = ((0, 1), (1, 0), (1, 2))


def expected_rows(index, case, *, apply_policy=True):
    stock = [list(range(case["total"])), [], []]
    pending = []
    axis = case["axis"]
    prior = case["prior_hold"]
    configured = 0
    limit = case["limit"]

    def row(step, tag):
        return [index, step, tag, *(len(pool) for pool in stock), case["total"],
                len(pending), configured, limit if configured else 0]

    if prior:
        stock[1] = stock[0][:prior]
        stock[0] = stock[0][prior:]
        yield row(-2, 0)
    configured = AXES.index(axis) + 1
    yield row(-1, 0)
    for step, (command, size) in enumerate(case["script"]):
        origin, destination = ORIGINS_DESTINATIONS[command]
        source, receiver = stock[origin], stock[destination]
        wanted = source[:size]
        if len(wanted) != size:
            # Tickets count only unmet units. They name no physical unit.
            unmet_count = size - len(wanted)
            capacity = [None] * limit
            free_tickets = capacity[len(pending):]
            if apply_policy and command == 0 and axis == "backorder_bound" and len(free_tickets) >= unmet_count:
                pending.extend(free_tickets[:unmet_count])
                yield row(step, 2)
            else:
                yield row(step, 1)
            continue
        inconsistent = False
        if apply_policy and command == 0:
            if axis == "minimum_reserve":
                reserved = set(source[-limit:])
                inconsistent = bool(reserved.intersection(wanted))
            if axis == "lot_size":
                inconsistent = any(len(wanted[left:left + limit]) != limit for left in range(0, size, limit))
        if apply_policy and command == 1 and axis == "release_limit":
            inconsistent = any(True for _ in wanted[limit:])
        if apply_policy and command == 2 and axis == "sale_constraint":
            slots = [None] * limit
            inconsistent = len(slots[len(receiver):]) < len(wanted)
        if inconsistent:
            yield row(step, 3)
            continue
        receiver.extend(wanted)
        del source[:size]
        assert sorted(unit for pool in stock for unit in pool) == list(range(case["total"]))
        yield row(step, 0)
