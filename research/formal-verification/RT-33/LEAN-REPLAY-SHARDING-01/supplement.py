"""Additional reduction and independent checking of transitive theorem exports."""

from pathlib import Path
import collections, gzip, json, sys, tempfile, time, traceback
import run as r

roots = [line.split("'")[1] for m in r.ORDER for line in r.REF["modules"][m]["log"].splitlines()]
assert len(set(roots)) == len(roots) == 25


def describe(f, bad=None):
    names = {0: ""}
    counts = collections.Counter()
    found = {}
    axioms = []
    altered = 0
    with f.open("rb") as src:
        for raw in src:
            item = json.loads(raw)
            kind = next(iter(item))
            if "in" in item:
                entry = item.get("str", item.get("num"))
                prefix = names[entry["pre"]]
                names[item["in"]] = (prefix + "." if prefix else "") + str(entry.get("str", entry.get("i")))
            for k in ["thm", "axiom", "def", "opaque", "inductive", "constructor", "recursor", "quot"]:
                if k not in item:
                    continue
                counts[k] += 1
                if k not in ("thm", "axiom"):
                    continue
                v = item[k]
                name = names[v["name"]]
                if k == "axiom":
                    axioms.append(name)
                if k == "thm" and name in roots:
                    assert name not in found
                    found[name] = v
                    if bad and name == "Bridge.decoder_history":
                        v = v | {"value": v["type"]}
                        raw = json.dumps({"thm": v}, separators=(",", ":")).encode() + b"\n"
                        altered += 1
            if bad:
                bad.write(raw)
    return dict(
        size=f.stat().st_size, sha=r.sha(f), counts=counts, roots=found, axioms=axioms, changes=altered
    )


def collect(tmp):
    d = tmp / "A"
    log["A"] = r.build(d)
    assert log["A"] == baseline["A"]

    def probe(label, ns):
        return r.replay(d, label, ns, large=True, one=True)["signal"] == "SIGSEGV"

    reduced = None
    for gap in range(1, len(r.ORDER)):
        for i in range(len(r.ORDER) - gap):
            pair = [r.ORDER[i], r.ORDER[i + gap]]
            if probe(f"pair-{gap}-{i}", pair):
                reduced = pair
                break
        if reduced:
            break
    if not reduced:
        reduced = r.ORDER.copy()
        for m in r.ORDER:
            smaller = [x for x in reduced if x != m]
            if len(smaller) > 1 and probe("without-" + m, smaller):
                reduced = smaller
    log["reduced"] = reduced
    for m in reduced:
        probe("alone-" + m, [m])
    for i in range(2):
        probe("again-" + str(i), reduced)
        probe("reverse-" + str(i), reduced[::-1])
    for dispatch in ["serial", "task"]:
        for cleanup in ["release", "retain"]:
            r.invoke(
                d, dispatch + "-" + cleanup, ["../probe", dispatch, cleanup, *reduced], large=True, one=True
            )
    r.replay(d, "forward", r.ORDER)
    r.replay(d, "backward", r.ORDER[::-1])
    for order, names in [("primary", roots), ("back", roots[::-1])]:
        row = r.invoke(
            d, "export-" + order, [sys.executable, str(r.HERE / "export.py"), order, *names], large=True
        )
        r.check(row)
        if order == "primary":
            with (d / "bad").open("xb") as bad:
                log[order] = describe(d / order, bad)
        else:
            log[order] = describe(d / order)
    log["bad"] = describe(d / "bad")
    for tool in ("leanchecker", "leanchecker-paranoid", "lean4lean"):
        for case in ("primary", "bad"):
            r.invoke(
                d,
                tool + "-" + case,
                [tool, "--import" if tool == "lean4lean" else "--from-export", case],
                large=True,
            )
    assert log["A"] == r.objects(d)


if __name__ == "__main__":
    if not __debug__:
        sys.exit("assertions required")
    r.T = Path(sys.argv[1]).resolve()
    baseline = json.load(gzip.open(sys.argv[2]))
    out = Path(sys.argv[3])
    assert not out.exists()
    r.begin = time.monotonic()
    log = r.log = dict(
        rows=[],
        head=r.subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip(),
        tools={k: r.sha(r.T / k) for k in r.TOOLS + ["bin/leanexport", "bin/leanchecker-paranoid"]},
        files={k: r.sha(r.HERE / k) for k in ["supplement.py", "supplement.md", "export.py"]},
    )
    try:
        with tempfile.TemporaryDirectory() as work:
            tmp = Path(work)
            (tmp / "Probe.lean").write_text(r.generate(r.T))
            r.check(
                r.invoke(
                    tmp, "compile-probe", ["lean", "-DwarningAsError=true", "-c", "Probe.c", "Probe.lean"]
                )
            )
            r.check(r.invoke(tmp, "link", ["leanc", "-O2", "Probe.c", "-o", "probe"]))
            log["probe"] = {k: r.sha(tmp / k) for k in baseline["probe"]}
            collect(tmp)
    except BaseException:
        log["failure"] = traceback.format_exc()
        raise
    finally:
        log["elapsed"] = time.monotonic() - r.begin
        out.write_bytes(gzip.compress(json.dumps(log, sort_keys=True).encode(), mtime=0))
