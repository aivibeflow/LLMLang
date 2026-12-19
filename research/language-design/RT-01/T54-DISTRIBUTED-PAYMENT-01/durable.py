"""Replay sender and recipient writes in separate SQLite stores through real process exits."""

from contextlib import closing
import os
from pathlib import Path
import sqlite3

VISIBLE = ("Missing", "Pending", "Pending", "Insufficient", "Cancelled", "Paid", "Rejected")


class Stores:
    """Hold one payment in two independent durable files and a harness-owned message set."""

    def __init__(self, directory, initial, guards):
        directory.mkdir()
        self.sender, self.recipient = (directory / name for name in ("sender.sqlite", "recipient.sqlite"))
        self.initial = initial
        self.guards = guards
        self.messages = set()
        self.lost = False
        with closing(sqlite3.connect(self.sender)) as sender, closing(sqlite3.connect(self.recipient)) as recipient:
            for db in (sender, recipient):
                db.execute("PRAGMA journal_mode=WAL")
                db.execute("PRAGMA synchronous=FULL")
                db.execute("CREATE TABLE history(event TEXT PRIMARY KEY, balance_delta INTEGER, escrow_delta INTEGER)")
            sender.execute("CREATE TABLE payment(wallet INTEGER, escrow INTEGER, stage INTEGER, cancel INTEGER, sent INTEGER)")
            sender.execute("INSERT INTO payment VALUES (?,0,0,0,0)", (initial[0],))
            recipient.execute("CREATE TABLE bank(balance INTEGER, verdict INTEGER)")
            recipient.execute("INSERT INTO bank VALUES (?,0)", (initial[1],))
            sender.commit()
            recipient.commit()

    def snapshot(self):
        """Open fresh connections and reconstruct each balance from that store's separate history."""
        send, bank, amount = self.initial
        with closing(sqlite3.connect(self.sender)) as left, closing(sqlite3.connect(self.recipient)) as right:
            wallet, escrow, stage, cancel, dispatched = left.execute("SELECT * FROM payment").fetchone()
            balance, verdict = right.execute("SELECT * FROM bank").fetchone()
            events = [tuple(db.execute("SELECT * FROM history ORDER BY rowid")) for db in (left, right)]
        assert wallet == send + sum(row[1] for row in events[0])
        assert escrow == sum(row[2] for row in events[0])
        assert balance == bank + sum(row[1] for row in events[1])
        assert (wallet + balance + (0 if verdict == 1 else escrow)) == send + bank
        return {"state": (*self.initial, wallet, balance, escrow, stage, verdict, cancel,
                          bool(dispatched), frozenset(self.messages), self.lost),
                "histories": tuple(events), "visible": VISIBLE[stage]}

    def change_store(self, action, cut=None):
        """Perform a single local transaction and optionally exit before or after its commit."""
        amount = self.initial[2]
        if action == "DeliverInstruction":
            with closing(sqlite3.connect(self.recipient, isolation_level=None)) as db:
                db.execute("PRAGMA synchronous=FULL")
                db.execute("BEGIN IMMEDIATE")
                balance, verdict = db.execute("SELECT * FROM bank").fetchone()
                if not verdict:
                    accepted = self.guards["credit"](balance, amount)
                    delta = amount if accepted else 0
                    db.execute("UPDATE bank SET balance=?,verdict=?", (balance + delta, 1 if accepted else 2))
                    db.execute("INSERT INTO history VALUES (?,?,0)", ("Credit" if accepted else "Refuse", delta))
                self.finish(db, cut)
            return
        if action == "DeliverReply":
            with closing(sqlite3.connect(self.recipient)) as receiving:
                received, = receiving.execute("SELECT verdict FROM bank").fetchone()
            assert received in (1, 2)
        with closing(sqlite3.connect(self.sender, isolation_level=None)) as db:
            db.execute("PRAGMA synchronous=FULL")
            db.execute("BEGIN IMMEDIATE")
            wallet, escrow, stage, cancelled, sent = db.execute("SELECT * FROM payment").fetchone()
            balance_delta, held_delta, event = 0, 0, None
            if action == "Start":
                assert stage == 0
                if self.guards["hold"](wallet, amount):
                    stage, balance_delta, held_delta, event = 1, -amount, amount, "Hold"
                else:
                    stage, event = 3, "Insufficient"
            elif action == "Cancel":
                assert stage and not cancelled
                if stage == 1:
                    stage, cancelled, balance_delta, held_delta, event = 4, 1, escrow, -escrow, "Cancelled"
                else:
                    cancelled, event = 2, "TooLate"
            elif action == "Dispatch":
                assert stage == 1 and not sent
                stage, sent, event = 2, 1, "Dispatch"
            else:
                assert action == "DeliverReply"
                if stage == 2:
                    held_delta = -escrow
                    if received == 1:
                        stage, event = 5, "Paid"
                    else:
                        stage, balance_delta, event = 6, escrow, "Rejected"
            if event is not None:
                db.execute("UPDATE payment SET wallet=?,escrow=?,stage=?,cancel=?,sent=?",
                           (wallet + balance_delta, escrow + held_delta, stage, cancelled, sent))
                db.execute("INSERT INTO history VALUES (?,?,?)", (event, balance_delta, held_delta))
            self.finish(db, cut)

    @staticmethod
    def finish(db, cut):
        """Exit at the requested local persistence cut, bypassing Python cleanup in the child."""
        if cut == "before":
            os._exit(63)
        db.execute("COMMIT")
        if cut == "after":
            os._exit(64)

    def ordinal(self, action, cut=None):
        """Run a durable, loss or replay step and keep channels outside local database transactions."""
        before = self.snapshot()
        if action == "Restart":
            assert cut is None
        elif action == "LoseInstruction" or action == "LoseReply":
            self.messages.remove(1 if action == "LoseInstruction" else 2)
            self.lost = True
        elif action == "SendInstruction" or action == "SendReply":
            self.messages.add(1 if action == "SendInstruction" else 2)
            self.lost = False
        else:
            if cut:
                child = os.fork()
                if child == 0:
                    try:
                        self.change_store(action, cut)
                    except BaseException:
                        os._exit(65)
                    os._exit(66)
                _, code = os.waitpid(child, 0)
                assert os.waitstatus_to_exitcode(code) == (63 if cut == "before" else 64), (action, cut, code)
            else:
                self.change_store(action)
            if cut != "before":
                if action == "DeliverInstruction":
                    self.messages.remove(1)
                if action == "DeliverReply":
                    self.messages.remove(2)
                self.lost = False
        after = self.snapshot()
        return before, after


SCENARIOS = {
    "cancel_before_dispatch": ((3, 2, 2), [("Start", None), ("Cancel", "before"), ("Restart", None),
                                            ("Cancel", "after"), ("Restart", None)]),
    "durable_credit_lost_reply": ((3, 2, 2), [("Start", "before"), ("Start", "after"), ("Dispatch", "before"),
                                              ("Dispatch", "after"), ("Cancel", None), ("SendInstruction", None),
                                              ("DeliverInstruction", "before"), ("Restart", None), ("DeliverInstruction", "after"),
                                              ("Restart", None), ("SendReply", None), ("LoseReply", None),
                                              ("SendInstruction", None), ("DeliverInstruction", None),
                                              ("SendReply", None), ("DeliverReply", "before"), ("Restart", None),
                                              ("DeliverReply", "after"), ("SendReply", None), ("DeliverReply", None)]),
    "durable_refusal_lost_reply": ((3, 3, 2), [("Start", None), ("Dispatch", None), ("SendInstruction", None),
                                               ("LoseInstruction", None), ("SendInstruction", None),
                                               ("DeliverInstruction", "after"), ("SendReply", None),
                                               ("LoseReply", None), ("Cancel", None), ("Restart", None),
                                               ("SendReply", None), ("DeliverReply", "after"),
                                               ("SendReply", None), ("DeliverReply", None)]),
    "insufficient": ((1, 0, 2), [("Start", "after"), ("Restart", None), ("Cancel", None)]),
}


def experiments(folder, guards, edges):
    """Check every process cut against the independent transition oracle and both local logs."""
    results = {}
    for label, (initial, scheduled) in SCENARIOS.items():
        pair = Stores(folder / label, initial, guards)
        trace = []
        for action, cut in scheduled:
            before, after = pair.ordinal(action, cut)
            if cut == "before" or action == "Restart":
                assert before == after
            else:
                operation = "Lose" if action.startswith("Lose") else action
                assert (before["state"], operation, after["state"]) in edges
            trace.append({"action": action, "cut": cut, "before": before, "after": after})
        end = trace[-1]["after"]
        results[label] = {"steps": trace, "final": end}
    credited = next(step["after"] for step in results["durable_credit_lost_reply"]["steps"]
                    if step["action"] == "DeliverInstruction" and step["cut"] == "after")
    assert credited["state"][3:7] == (1, 4, 2, 2) and credited["visible"] == "Pending"
    expected = {"cancel_before_dispatch": ("Cancelled", (3, 2, 0)),
                "durable_credit_lost_reply": ("Paid", (1, 4, 0)),
                "durable_refusal_lost_reply": ("Rejected", (3, 3, 0)),
                "insufficient": ("Insufficient", (1, 0, 0))}
    for label, result in results.items():
        observed = result["final"]
        assert (observed["visible"], observed["state"][3:6]) == expected[label]
    return results
