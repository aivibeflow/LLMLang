"""Derive T11 expiry outcomes from immutable order records and an event timeline."""
from collections import Counter

PRICES = {1: 606, 2: 250}


def demand(lines):
    return Counter(product for product, quantity in lines for _ in range(quantity))


def stock_state(total, orders):
    result = []
    for product, baseline in enumerate(total, 1):
        held = sum(demand(order[3][3])[product] for order in orders.values() if order[0] == 1)
        sold = sum(demand(order[3][3])[product] for order in orders.values() if order[0] == 3)
        assert held + sold <= baseline
        result.extend([baseline - held - sold, held, sold])
    return result


def ordered_expiries(order_map, predicate, by_deadline):
    due = {identifier for identifier, (phase, _, deadline, _) in order_map.items()
           if phase == 1 and predicate(deadline)}
    if not by_deadline:
        return sorted(due)
    deadlines = sorted({order_map[identifier][2] for identifier in due})
    return [identifier for deadline in deadlines for identifier in sorted(due, reverse=True)
            if order_map[identifier][2] == deadline]


def retire(orders, due):
    updated = dict(orders)
    effects = []
    for identifier in due:
        order = orders[identifier]
        updated[identifier] = (4, *order[1:])
        effects.extend([identifier, item, quantity] for item, quantity in sorted(demand(order[3][3]).items()))
    return updated, effects


def resolve_command(submission, tick, duration, orders, journal, total):
    key = submission["key"]
    action, identifier, member = submission["action"], submission["order"], submission["member"]
    lines = tuple(tuple(pair) for pair in submission["lines"])
    commands = (action, identifier, member, lines)
    if action == 3:
        return (0, 0), [0] * 4, orders, journal
    original = journal.get(key)
    if original is not None:
        result = original[:2] if original[2] == commands else (8, 0)
        return result, [0] * 4, orders, journal
    updated = dict(orders)
    calls = [0] * 4
    value = 0
    if action == 0:
        reserved = demand(lines)
        free_stock = stock_state(total, orders)[::3]
        if identifier in orders:
            tag = 2
        elif any(quantity > free_stock[item - 1] for item, quantity in reserved.items()):
            tag = 3
        else:
            gross = sum(PRICES[item] for item, quantity in reserved.items() for _ in range(quantity))
            offers = [100 if gross >= 1000 else 0]
            if member:
                offers.append(min(250, gross // 12))
            value = gross - max(offers)
            calls[0], calls[3] = len(reserved), 1
            updated[identifier] = (1, value, tick + duration, commands)
            tag = 1
    elif identifier not in orders:
        tag = 6
    elif orders[identifier][0] != 1:
        tag = 7
    else:
        original_order = orders[identifier]
        updated[identifier] = (action + 1, *original_order[1:])
        calls[action] = len(demand(original_order[3][3]))
        tag = 4 if action == 1 else 5
    return (tag, value), calls, updated, journal | {key: (tag, value, commands)}


def command_words(command):
    action, identifier, member, lines = command
    padded = list(lines) + [(0, 0)] * (4 - len(lines))
    return [action, identifier, member, len(lines), *(value for pair in padded for value in pair)]


def flattened(table, width):
    return [value for identifier in range(1, 17) for value in table.get(identifier, [0] * width)]


def expected(case_index, case, *, omit=False):
    axis = None if omit else case["axis"]
    limit = case["limit"]
    duration = limit if axis == "duration" else 5
    grace = limit if axis == "grace_window" else 0
    horizon = limit if axis == "maximum_tick" else 1000
    clock, orders, journal = 0, {}, {}
    for step, event in enumerate(case["history"]):
        tick = event["tick"]
        if not clock <= tick <= horizon:
            result, calls, events, releases = (12, 0), [0] * 4, [0], []
        else:
            clock = tick
            exact_after = axis == "equal_time_precedence" and event["action"] != 3
            before = ordered_expiries(orders,
                lambda deadline: deadline + grace < tick if exact_after else deadline + grace <= tick,
                axis == "expiry_order")
            orders, releases = retire(orders, before)
            result, calls, orders, journal = resolve_command(event, tick, duration, orders, journal, case["totals"])
            after = ordered_expiries(orders, lambda deadline: exact_after and deadline == tick, False)
            orders, later_releases = retire(orders, after)
            releases += later_releases
            events = before + [0] + after
        ordered_rows = {identifier: [phase, value, deadline, *command_words(command)]
                        for identifier, (phase, value, deadline, command) in orders.items()}
        journal_rows = {key: [tag, value, *command_words(command)] for key, (tag, value, command) in journal.items()}
        yield [case_index, step, tick, clock, *result, *calls, *stock_state(case["totals"], orders),
               *flattened(ordered_rows, 15), *flattened(journal_rows, 14),
               len(events), *events, len(releases), *(value for item in releases for value in item)]
