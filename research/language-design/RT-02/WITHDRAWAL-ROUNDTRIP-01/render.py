"""Render only the typed CF-006 grammar supplied on standard input."""

import json
import sys

RELATION = {"iff": "if and only if", "necessary": "only if", "sufficient": "if"}
LOWER = {"strict": "is positive", "inclusive": "is nonnegative"}
UPPER = {"inclusive": "does not exceed", "strict": "is less than"}
BALANCE = {"subtract": "the old balance minus the amount", "amount": "the amount",
           "preserve": "the old balance"}


def render(clause):
    match clause:
        case ["success", relation, lower, upper]:
            return (f"The operation succeeds {RELATION[relation]} the amount {LOWER[lower]} "
                    f"and {UPPER[upper]} the old balance.")
        case ["post", True, balance]:
            return f"On success, the new balance equals {BALANCE[balance]}."
        case ["post", False, balance]:
            return f"On failure, the new balance equals {BALANCE[balance]}."
        case ["nonnegative"]:
            return "The old balance is always nonnegative."
        case _:
            raise ValueError("outside the controlled withdrawal grammar")


if __name__ == "__main__":
    print(json.dumps([render(clause) for clause in json.load(sys.stdin)]))
