"""Independent ordered-offer and basket state model for T15."""
from collections import Counter


def choice(probe, policy):
    gross, member, bonus, exclusive = probe
    base = max(100 if gross >= 1000 else 0, min(gross // 12, 250) if member else 0)
    members_only = policy.get("members_bonus", False)
    stacking = base if member or not policy.get("members_stack", False) else 0
    offers = {2: base}
    if bonus and gross >= policy.get("threshold", 600) and (member or not members_only):
        offers[1] = stacking + 75
    if exclusive and gross >= 1200:
        offers[0] = 180
    if "cap" in policy:
        offers = {tag: min(policy["cap"], offered) for tag, offered in offers.items()}
    amount = max(offers.values())
    winners = {tag for tag, offered in offers.items() if offered == amount}
    priority = (1, 0, 2) if policy.get("bonus_wins_tie") else (0, 1, 2)
    tag = next(tag for tag in priority if tag in winners)
    return tag, amount, winners


def requirements(lines):
    return Counter(product for product, quantity in lines for _ in range(quantity))


def stock(case, orders):
    output = []
    for item, total in enumerate(case["totals"], 1):
        held, sold = [
            sum(requirements(row[4][5])[item] for row in orders.values() if row[0] == phase) for phase in (1, 3)
        ]
        assert held + sold <= total
        output.extend((total - held - sold, held, sold))
    return output


def serialized(command):
    action, identifier, member, bonus, exclusive, lines = command
    padded = list(lines) + [(0, 0)] * (4 - len(lines))
    return [action, identifier, member, bonus, exclusive, len(lines), *(value for line in padded for value in line)]


def flatten(records, width):
    return [value for i in range(1, 17) for value in records.get(i, [0] * width)]


def output_rows(case, *, omit):
    policy = {} if omit else case["policy"]
    for probe in case["probes"]:
        yield [0, *choice(probe, policy)[:2]]
    orders, journal = {}, {}
    for step, event in enumerate(case["history"]):
        action, identifier = event["action"], event["order"]
        flags = tuple(int(value == 1) for value in event["flags"])
        lines = tuple(tuple(line) for line in event["lines"])
        command = (action, identifier, *flags, lines)
        held_action = orders.get(identifier)
        old = journal.get(event["key"])
        effects = [0] * 4
        quote = 0
        if old is not None:
            tag, quote = old[:2] if old[2] == command else (8, 0)
        elif action == 0:
            free = stock(case, orders)[::3]
            needs = requirements(lines)
            if held_action is not None:
                tag = 2
            elif any(needs[item] > free[item - 1] for item in needs):
                tag = 3
            else:
                gross = sum(case["prices"][item - 1] for item, amount in needs.items() for _ in range(amount))
                winner, discount, _ = choice((gross, *flags), policy)
                quote = gross - discount
                orders[identifier] = (1, winner, discount, quote, command)
                effects[0], effects[3] = len(needs), 1
                tag = 1
        elif held_action is None:
            tag = 6
        elif held_action[0] != 1:
            tag = 7
        else:
            orders[identifier] = (action + 1, *held_action[1:])
            effects[action] = len(requirements(held_action[4][5]))
            tag = 4 if action == 1 else 5
        if old is None:
            journal[event["key"]] = (tag, quote, command)
        order_rows = {key: [phase, tag, discount, net, *serialized(source)]
                      for key, (phase, tag, discount, net, source) in orders.items()}
        journal_rows = {key: [tag, amount, *serialized(command)] for key, (tag, amount, command) in journal.items()}
        yield [1, step, tag, quote, *effects, *stock(case, orders), *flatten(order_rows, 18), *flatten(journal_rows, 16)]
