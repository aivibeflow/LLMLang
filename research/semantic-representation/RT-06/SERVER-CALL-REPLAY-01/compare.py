import json
from pathlib import Path
import sys


def observations_without_receipts(path):
    evidence = json.loads(Path(path).read_text())
    for row in evidence["rows"]:
        del row["snapshot"]
        del row["native_projection"]["snapshot"]
    return evidence


assert observations_without_receipts(sys.argv[1]) == observations_without_receipts(sys.argv[2])
