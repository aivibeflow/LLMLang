"""Check that the new replay rejects missing verification work."""
from copy import deepcopy
from replay import verify, gzip, json, Path, sys, VERSION, VALIDATE

if __name__ == "__main__":
    runs = json.loads(gzip.decompress(Path(sys.argv[1]).read_bytes()))
    verify(runs)
    changes = [
        (0,"consumer.again",lambda r:r["events"].pop(VERSION)),
        (0,"consumer.commit",lambda r:r["events"].pop(VALIDATE)),
        (0,"repin.first",lambda r:r["events"].pop("backend-detail/Z3 version")),
        (0,"consumer.first",lambda r:r["events"].pop("solver/Boogie and Z3")),
        (0,"changed.first",lambda r:r["cache"]["verdicts"].update(misses=0)),
        (1,"wide.again",lambda r:r["selection"].pop()),
        (1,"wide.first",lambda r:r["closure"].pop()),
        (1,"replayed",lambda r:r.update(certificate="unrelated")),
        (1,"commit",lambda r:r["cache"]["verification_runs"].update(certificates_rechecked=0)),
    ]
    for arm,stage,change in changes:
        altered = deepcopy(runs)
        row, = [r for r in altered["b1"][arm]["records"] if r["stage"] == stage]
        change(row)
        try:
            verify(altered)
        except AssertionError:
            continue
        raise AssertionError(stage)
    print(len(changes), "probe, obligation and evidence mutations refused")
