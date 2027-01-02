"""Project native state from independent immutable basket relations."""
from collections import Counter

PRICES = {1: 606, 2: 250}


def demand(lines):
    units = [product for product, quantity in lines for _ in range(quantity)]
    return Counter(units)


def stock(totals, orders):
    result = []
    for product, total in enumerate(totals, 1):
        held = sum(demand(entry[2][3])[product] for entry in orders.values() if entry[0] == 1)
        sold = sum(demand(entry[2][3])[product] for entry in orders.values() if entry[0] == 3)
        assert held + sold <= total
        result.extend((total - held - sold, held, sold))
    return result


def encoded(command):
    action, order, member, lines = command
    return [action, order, member, len(lines),
            *(value for pair in (*lines, *((0, 0),) * (4 - len(lines))) for value in pair)]


def flatten_rows(table):
    return [value for key in range(1, 17) for value in table.get(key, [0] * 14)]


def native_projection(index, case, *, omit=False):
    orders = {}
    journal = {}
    axis, limit = case["axis"], case["limit"]
    for step, event in enumerate(case["history"]):
        action, identifier, member = event["action"], event["order"], event["member"]
        lines = tuple(tuple(line) for line in event["lines"])
        current = (action, identifier, member, lines)
        calls = [0] * 4
        rule = axis if step and not omit else None
        key = event["key"]
        previous = journal.get(key)
        if previous is not None:
            tag, value = (previous[0], previous[1]) if previous[2] == current else (8, 0)
        else:
            existing = orders.get(identifier)
            value = 0
            if action == 0:
                requested = demand(lines)
                available = stock(case["totals"], orders)[::3]
                shortages = {item for item in requested if requested[item] > available[item - 1]}
                invalid = [(2, existing is not None),
                           (9, rule == "basket_bound" and len(lines) > limit),
                           (10, rule == "duplicate_product" and len(lines) != len(requested)),
                           (11, rule == "quantity_cap" and requested.total() > limit),
                           (3, bool(shortages))]
                tag = next((label for label, denies in invalid if denies), 1)
                if tag == 3 and axis == "stock_priority" and step:
                    value = min(shortages) if omit else next(item for item, _ in lines if item in shortages)
                elif tag == 1:
                    gross = sum(PRICES[product] for product, count in requested.items() for _ in range(count))
                    offers = [100 if gross >= 1000 else 0, min(250, gross // 12) if member else 0]
                    rebate = max(offers)
                    if rule == "basket_rebate":
                        rebate = min(rebate, limit)
                    value = gross - rebate
                    calls[0], calls[3] = len(requested), 1
                    orders[identifier] = (1, value, current)
            elif existing is None:
                tag = 6
            elif existing[0] == 1:
                tag = 4 if action == 1 else 5
                orders[identifier] = (action + 1, existing[1], existing[2])
                calls[action] = len(demand(existing[2][3]))
            else:
                tag = 7
            journal[key] = (tag, value, current)
        order_rows = {identifier: [phase, net, *encoded(command)]
                      for identifier, (phase, net, command) in orders.items()}
        journal_rows = {key: [tag, value, *encoded(command)] for key, (tag, value, command) in journal.items()}
        yield [index, step, tag, value, *calls, *stock(case["totals"], orders),
               *flatten_rows(order_rows), *flatten_rows(journal_rows)]
