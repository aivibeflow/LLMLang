"""Exercise all five preregistered refusal controls on in-memory capture copies."""
import copy
import json
from pathlib import Path
import sys

from audit import review

def main():
    raw = json.loads(Path(sys.argv[1]).read_text())
    review(raw)
    def exercise(label, alter, why):
        bad = copy.deepcopy(raw)
        alter(bad)
        try: review(bad)
        except ValueError as error:
            if str(error) != why: raise
        else: raise AssertionError(label)
        print(label, ": refused (" + why + ")")
    exercise("swapped wire", lambda x: x["runs"][0]["observation"].update(wire=x["runs"][1]["observation"]["wire"]), "wrong query or budget")
    exercise("missing process", lambda x: x["runs"].pop(), "roster")
    exercise("altered batch length", lambda x: x["runs"][0]["observation"]["batch_ns"].pop(), "wrong query or budget")
    exercise("nonpositive duration", lambda x: x["runs"][0]["observation"].update(first_ns=0), "invalid duration")
    exercise("changed source identity", lambda x: x.update(source_sha256="0"*64), "unregistered source")
if __name__ == "__main__": main()
