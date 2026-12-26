"""Trace a finite order map and independently derive stock and saved quotes."""
EMPTY = (0,) * 7
PRICES = {1: 606, 2: 250}


def stock_by_orders(totals, records):
    result = []
    for item, total in enumerate(totals, 1):
        held = sum(row[2] for row in records.values() if row[:2] == (1, item))
        sold = sum(row[2] for row in records.values() if row[:2] == (3, item))
        assert total >= held + sold
        result.extend((total - held - sold, held, sold))
    return result


def independent_net(product, quantity, member):
    gross = sum([PRICES[product]] * quantity)
    offers = [100 if gross >= 1000 else 0]
    if member:
        offers.append(min(gross // 12, 250))
    return gross - max(offers)


def simulate(case, *, apply_change=True):
    records = {}
    totals = case["totals"]
    prefix = case["prefix"]
    for step, (action, identifier, product, quantity, member, tick) in enumerate(prefix + case["commands"]):
        policy = case["axis"] if apply_change and step >= len(prefix) else None
        limit = case["limit"]
        current = records.get(identifier, EMPTY)
        phase, _, saved_quantity, _, saved_net, created, generation = current
        before = tuple(records.items())
        amount = 0
        if action == 0:
            enough = stock_by_orders(totals, records)[3 * (product - 1)] >= quantity
            duplicate = phase != 0 and not (phase == 2 and policy == "order_id_reuse")
            if duplicate and (policy != "duplicate_priority" or enough):
                reply = 2
            elif not enough:
                reply = 3
            else:
                amount = independent_net(product, quantity, member)
                records[identifier] = (1, product, quantity, member, amount, tick, generation + 1)
                reply = 1
        elif phase == 0:
            reply = 6
        elif phase == 2 and action == 1 and policy == "terminal_reply":
            reply, amount = 9, saved_net
        elif phase == 3 and action == 2 and policy == "terminal_reply":
            reply, amount = 10, saved_net
        elif phase != 1:
            reply = 7
        elif action == 1 and policy == "cancel_window" and created + limit < tick:
            reply = 8
        elif action == 2 and policy == "shipping_restriction" and saved_quantity > limit:
            reply = 11
        else:
            reply = 4 if action == 1 else 5
            records[identifier] = (2 if action == 1 else 3, *current[1:])
        if reply not in (1, 4, 5):
            assert tuple(records.items()) == before
        stocks = stock_by_orders(totals, records)
        roster = [field for order_id in range(1, 17) for field in records.get(order_id, EMPTY)]
        yield [step, reply, amount, *stocks, *roster]
