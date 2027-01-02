"""Checkout and direct promotion queries. Amounts are cents."""


def rebate(gross: int, member: bool) -> tuple[int, str]:
    store = 100 if gross >= 1000 else 0
    loyalty = min(gross // 12, 250) if member else 0
    if store == loyalty == 0:
        return 0, "None"
    if loyalty > store:
        return loyalty, "Member"
    return store, "Store"


def quote(unit: int, count: int, member: bool) -> tuple[int, str]:
    subtotal = unit * count
    amount, label = rebate(subtotal, member)
    return subtotal - amount, label
