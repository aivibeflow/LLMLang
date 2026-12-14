"""Finite Python calibration for T51. No idle steps, fairness check or proof."""
import argparse
from itertools import product
import json

# A positive instruction transfers A to B. A negative one transfers B to A.
MOVES = (1, 2, 3, 4, -1, -2, -3, -4)


def serial(initial, moves, order):
    """Independent serial oracle using exact signed deltas and revision order."""
    balances, receipts = initial, []
    for rev, client in enumerate(order, 1):
        delta = moves[client]
        proposal = balances[0] - delta, balances[1] + delta
        if min(proposal) < 0:
            status = "Insufficient"
        elif max(proposal) > 5:
            status = "Full"
        else:
            status, balances = "Posted", proposal
        receipts.append((client, status, balances, rev))
    return balances, tuple(receipts)


def schedules(initial, moves, stale=False):
    """Each non-idle step either saves a snapshot or tries to publish it."""
    def visit(balances, receipts, pending, trace):
        if not pending:
            yield balances, receipts, trace
            return
        for client, snapshot in pending.items():
            todo = pending.copy()
            after, log = balances, receipts
            if snapshot is None:
                todo[client] = balances, len(receipts)
                status = "Read"
            elif snapshot[1] != len(receipts) and not stale:
                # The mutant omits this compare and publishes from a stale read.
                todo[client] = None
                status = "Retry"
            else:
                move = moves[client]
                src, dst = snapshot[0] if move > 0 else snapshot[0][::-1]
                amount = abs(move)
                if src < amount:
                    status = "Insufficient"
                elif dst + amount > 5:
                    status = "Full"
                else:
                    status = "Posted"
                    pair = src - amount, dst + amount
                    after = pair if move > 0 else pair[::-1]
                log += ((client, status, after, len(log) + 1),)
                del todo[client]
            step = client, status, after, len(log)
            yield from visit(after, log, todo, trace + (step,))

    yield from visit(initial, (), dict(X=None, Y=None), ())


def measure(stale):
    inputs = runs = retries = local_failures = mismatches = 0
    witness = None
    for initial in product(range(6), repeat=2):
        for x, y in product(MOVES, repeat=2):
            inputs += 1
            moves = dict(X=x, Y=y)
            expected = {order: serial(initial, moves, order) for order in ("XY", "YX")}
            for balances, receipts, trace in schedules(initial, moves, stale):
                runs += 1
                retries += sum(event == "Retry" for _, event, _, _ in trace)
                if any(min(pair) < 0 or max(pair) > 5 or sum(pair) != sum(initial)
                       for _, _, pair, _ in trace):
                    local_failures += 1
                order = "".join(entry[0] for entry in receipts)
                if (balances, receipts) != expected[order]:
                    mismatches += 1
                    if witness is None:
                        witness = dict(initial=initial, moves=moves, trace=trace,
                                       actual=receipts, expected=expected[order][1])
    return dict(inputs=inputs, schedules=runs, retries=retries,
                local_failures=local_failures, serial_mismatches=mismatches,
                first_mismatch=witness)


def results():
    return dict(scope=__doc__, reference=measure(False), stale_publish=measure(True))


def table(rows):
    yield "| Python variant | Schedules | Retries | Local failures | Serial mismatches |"
    yield "|---|---:|---:|---:|---:|"
    for name in ("reference", "stale_publish"):
        row = rows[name]
        cells = [f"{row[key]:,}" for key in
                 ("schedules", "retries", "local_failures", "serial_mismatches")]
        yield f"| `{name}` | " + " | ".join(cells) + " |"


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--table", action="store_true", help="print the Markdown comparison")
    if parser.parse_args().table:
        print("\n".join(table(results())))
    else:
        print(json.dumps(results(), indent=2))
