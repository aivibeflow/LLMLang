"""Independent order-map projection and legal complete serial witnesses."""
from collections import Counter
from itertools import permutations

PRICES = {1: 606, 2: 250}


def demand(lines):
    return Counter(product for product, count in lines for _ in range(count))


def stock(totals, orders):
    result = []
    for item, total in enumerate(totals, 1):
        held, sold = [
            sum(demand(row["command"][3])[item] for row in orders.values() if row["phase"] == phase)
            for phase in (1, 3)
        ]
        assert held + sold <= total
        result.extend([total - held - sold, held, sold])
    return result


def step(case, state, request, rule):
    action, order, member, lines = [request[name] for name in ("action", "order", "member", "lines")]
    original = [action, order, member, lines]
    group = request["group"] if rule == "shared_key_rule" else 0
    key = f'{group}:{request["key"]}'
    saved = state["journal"].get(key)
    empty = [0, 0, 0, 0]
    if saved is not None:
        return (saved[1] if saved[0] == original else [8, 0]), empty, state
    orders = dict(state["orders"])
    active = orders.get(str(order))
    effects = empty.copy()
    tag, net = 6, 0
    if action == 0:
        required = demand(lines)
        available = dict(enumerate(stock(case["totals"], orders)[::3], 1))
        group_held = sum(demand(row["command"][3]).total() for row in orders.values()
                         if row["phase"] == 1 and row["group"] == request["group"])
        tags = ((2, active is not None),
                (3, not all(available[item] >= number for item, number in required.items())),
                (10, rule == "capacity_limit" and group_held + required.total() > case["limit"]))
        tag = next((code for code, denied in tags if denied), 1)
        if tag == 1:
            gross = sum(PRICES[product] for product, count in required.items() for _ in range(count))
            offers = [100 if gross >= 1000 else 0, min(gross // 12, 250) if member else 0]
            net = gross - max(offers)
            effects[0], effects[3] = len(required), 1
            orders[str(order)] = {"phase": 1, "group": request["group"], "deadline": case["tick"] + 5,
                                  "net": net, "command": original}
    elif active is not None and active["phase"] == 1:
        orders[str(order)] = active | {"phase": {1: 2, 2: 3}[action]}
        tag = {1: 4, 2: 5}[action]
        effects[action] = len(demand(active["command"][3]))
    elif active is not None:
        tag = 7
    return [tag, net], effects, state | {"orders": orders, "stock": stock(case["totals"], orders),
                                         "journal": state["journal"] | {key: [original, [tag, net]]}}


def initial(case):
    state = {"clock": case["tick"], "stock": stock(case["totals"], {}),
             "orders": {}, "journal": {}, "events": []}
    observations = []
    for request in case["prefix"]:
        reply, effects, state = step(case, state, request, None)
        observations.append([reply, effects])
    return state, observations


def witnesses(case, observation, rule):
    starts = {actor: pos for pos, (name, actor) in enumerate(observation["events"]) if name == "invoke"}
    ends = {actor: pos for pos, (name, actor) in enumerate(observation["events"]) if name == "return"}
    requests = case["requests"]
    admitted = tuple(range(min(case["limit"], len(requests))) if rule == "batch_width" else range(len(requests)))
    refused = set(starts) - set(admitted)
    if any(observation["replies"].get(str(actor)) != [9, 0] or observation["effects"].get(str(actor)) != [0] * 4
           for actor in refused):
        return []
    pairs = set()
    for predecessor, successor in product_pairs(admitted):
        if ends[predecessor] < starts[successor]:
            pairs.add((predecessor, successor))
        if rule == "precedence":
            a, b = requests[predecessor]["priority"], requests[successor]["priority"]
            if a > b or (a == b and predecessor < successor):
                pairs.add((predecessor, successor))
        elif rule == "cancellation_priority":
            a, b = requests[predecessor]["action"], requests[successor]["action"]
            if a == 1 and b != 1 or ((a == 1) == (b == 1) and predecessor < successor):
                pairs.add((predecessor, successor))
    matches = []
    for order in permutations(admitted):
        if not all(order.index(i) < order.index(j) for i, j in pairs):
            continue
        state, _ = initial(case)
        replies = {str(index): [9, 0] for index in refused}
        effects = {str(index): [0] * 4 for index in refused}
        for actor in order:
            replies[str(actor)], effects[str(actor)], state = step(case, state, requests[actor], rule)
        if replies == observation["replies"] and effects == observation["effects"] and state == observation["reopened"][0]:
            matches.append(list(order))
    return matches


def product_pairs(actors):
    return ((left, right) for left in actors for right in actors if left != right)
