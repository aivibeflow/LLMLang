"""Measure independent package proof replay on the maintained Linux framing graph."""
import argparse
from base64 import b64decode
from collections import Counter
from hashlib import sha256
import json
import os
from pathlib import Path

from verification_maintained_cache import CATALOG, CSTRING, FRAMING_PACKAGE_HITS, comparable_queries, digest, scope, session

PACKAGES = CATALOG.parents[1] / "packages"
FRAMING = "bootstrap_spg_framing"
PROVIDERS = ("builtin", "syscalls", "stdlib")
EXPECTED = {"ordering_trit(result)", "selected_record_writes()"}
# sourced_text_json() and trap_action_json() share one wire. Both
# checks consume a certificate, but only one avoids a solver check.
TOTAL = FRAMING_PACKAGE_HITS
PRIOR = 46
GROUND = 50
LANE = "a948853c293ea21a57353fb0d33943ddcffa2065b7442ec00ebbb2f1babe0d33"
HEADER = "640ab87e027b939bcfaae39514e6bd82ca6eb96d5b16154aa2a9e02cd19cfc87"
TRIM = "13051dc7861f3479c10c875ddf7a0255326e43962e32c086340d4bc33ec026eb"
SEARCH = "abad8e8ae90819bf22af437d84d115cb6833c01f31a774b14b63079e84c0a48e"
LINKED = {
    SEARCH,
    "0564c2d5ea55615a4c6d8867550386d088423abc5ad67861c116af88efaba627",
    "445810030339971fc07211fadb29f3669720a811fef8abe43f5506df349e5d1a",
    "9fe78684ecd8cd950bfce19e7f5a3edb0938e4a146b8bf32a5c4a21896e19bc4",
    "b096200c690a5cab1b39a7269c9b830eba53572787211bf9fedd36891c7b87d2",
}
FRAGMENTS = "llmlang-sequence-fragments/v1"
SEQUENCE = "llmlang-sequence-valuation/v1"
INVENTORY = json.loads(CATALOG.read_bytes())["packages"]


def inspect(client, name):
    data = client.call("inspect_spg", {"package_name": name, "include_record_graph": True})
    expected = INVENTORY[name]
    assert (data["version_hash"], data["imports"]) == (expected["version"], expected["imports"])
    tables = data["tables"]
    assert digest(tables["functions"]) == expected["functions"]
    assert digest(sorted({b["implHash"] for b in tables["bindings"].values()})) == expected["bindings"]
    return tables["verification_runs"]


def validate(records, mode):
    imports = records[:4]
    assert [r["package"] for r in imports] == [*PROVIDERS, FRAMING]
    # The previous reader solved the provider while importing stdlib.
    # Publication 341 retains the earlier CString certificates alongside
    # the one bound to the current runtime. Only one can satisfy this job.
    certificate_counts = {331: 21, 332: 22, 333: 23, 337: 27, 341: 31}
    repinned = imports[2]["runs"] in certificate_counts
    records_present = repinned or imports[2]["certificates"] == 19
    cstring = records_present or imports[2]["certificates"] == 15
    before_cstring = mode == "cstring-previous"
    if before_cstring:
        assert cstring
        mode = "consume"
    trim = cstring or imports[2]["certificates"] == 13
    if mode == "trim-previous":
        assert trim
        mode = "lane-previous"
        nested_hits = 8
    else:
        nested_hits = {"baseline": 2, "previous": 7, "owner-only": 8}.get(mode, 9 if trim else 8)
    added = int(cstring and not before_cstring and mode in ("consume", "damaged", "word-damaged", "lane-damaged", "lane-publish"))
    nested_hits += added
    linked = mode not in ("baseline", "previous", "owner-only")
    later = 0 if linked else {2: 0, 7: 4, 8: 5}[nested_hits]
    assert [r["direct"] for r in imports] == [0, 0, 10 - nested_hits, later]
    count = imports[3]["certificates"]
    assert count == {"publish": 53, "lane-publish": 55}.get(mode, 57)
    earlier_count = 19 if records_present else 15 if cstring else 13 if trim else 11
    assert [r["certificates"] for r in imports[:3]] == [
        0, 0, certificate_counts.get(imports[2]["runs"], earlier_count)
    ]
    assert not any(r["batches"] for r in records)
    phases = {"lane-publish": ["commit"], "lane-damaged": ["cold"], "publish": ["commit"], "damaged": ["cold"], "word-damaged": ["cold"]}.get(
        mode, ["cold", "warm", "commit", "restart"])
    assert [r["phase"] for r in records[4:]] == phases
    package = {"lane-previous": 51, "lane-publish": 51, "lane-damaged": 51,
               "consume": TOTAL, "owner-only": 51, "damaged": TOTAL - 4, "word-damaged": 51,
               "previous": GROUND, "publish": GROUND}.get(mode, PRIOR)
    generated = {"lane-previous": 2, "lane-publish": 3, "lane-damaged": 3,
                 "owner-only": 2, "publish": 3, "damaged": 6, "consume": 2,
                 "previous": 2, "word-damaged": 3}.get(mode, 1)
    # The owner-only reader regenerated append and scan witnesses during
    # framing verification. Both now replay against selected stdlib rows.
    generated += int(nested_hits >= 8)
    providers = 2 + added if linked else 0
    scoped = int(records_present and bool(added))
    generated -= providers - added + scoped
    for i, row in enumerate(records[4:]):
        stats = row["cache"]
        history = stats["verification_runs"]
        avoided = 52 if i else package
        assert row["direct"] == 52 - avoided
        # Selected output checks also replay selected stdlib proofs.
        # These are nested lookups, outside the framing report itself.
        nested_misses = 14 + added - nested_hits
        # Three standalone provider checks and five linked output checks.
        extra = 8 + added if linked else 0
        assert history["lookups"] == {
            "hits": avoided + providers + nested_hits + extra + 2 * scoped,
            "misses": 54 + added - avoided - providers + nested_misses - (5 if linked else 0)}
        assert history["solver_checks_avoided"] == avoided + providers
        assert history["local_rows"] == avoided - package
        assert history["package_solver_checks_avoided"] == package + providers
        assert history["package_rows"] == history["certificates_rechecked"] == package + providers + scoped
        assert stats["certificates"]["replayed"] == history["package_rows"]
        assert stats["certificates"]["generated"] == generated, stats
        if row["phase"] != "commit":
            assert row["status"] == "PARTIALLY_VERIFIED"
            if linked:
                assert row["linked_proofs"] == records[4]["linked_proofs"]
                assert set(row["linked_proofs"]) == ({CSTRING} if added else set()) | {SEARCH, "0564c2d5ea55615a4c6d8867550386d088423abc5ad67861c116af88efaba627"}
            for key in ("projection", "checks", "queries", "proofs"):
                assert row[key] == records[4][key]
        if row["phase"] == "restart":
            assert stats["generation_disk"]["hits"] > 0


def compare_damaged(directory, paired):
    """Use the full paired run as the intact reference for the damaged publications."""
    changed = set((directory / "changed").read_text().splitlines())
    assert len(changed) == 4
    expected = None
    for store in ("file", "sqlite"):
        rows = json.loads((directory / f"{store}-damaged/observations.json").read_bytes())
        validate(rows, "damaged")
        observed = [dict(row, store=None) for row in rows]
        if expected is None:
            expected = observed
        assert expected == observed
        for mode in ("baseline", "consume"):
            path = paired / f"{store}-{mode}/requests.jsonl"
            cold, = (r for r in map(json.loads, path.read_text().splitlines())
                     if r["package"] == FRAMING and r["phase"] == "cold")
            for key in ("projection", "status"):
                assert cold[key] == rows[-1][key]
            checks = cold["sequence_queries"]
            solved = {c["query"] for c in checks if c["solver"]}
            if mode == "consume":
                refused = {c["query"] for c in checks if (c["reuse"] or {}).get("run_id") in changed}
                assert len(refused) == 4 and refused.isdisjoint(solved)
                solved |= refused
            else:
                # The pre-ground reader also lacks selectors 5 and 8. This control
                # damages only selector 4, leaving both usable.
                assert rows[-1]["proofs"][HEADER]["selector"] == 5
                solved.remove(HEADER)
                assert rows[-1]["proofs"][LANE]["selector"] == 8
                solved.remove(LANE)
            assert solved == set(rows[-1]["solved"])


def comparable(row):
    return (row["projection"], row["status"], row["comparable_checks"],
            tuple(q for q in row["queries"] if q != CSTRING))


def compare(directory):
    """Check the same six isolated consumer arms and the exact corrupt run IDs."""
    changed = set((directory / "changed").read_text().splitlines())
    assert len(changed) == 4
    semantics = set()
    for mode in ("baseline", "consume", "damaged"):
        stores = []
        for store in ("file", "sqlite"):
            path = directory / f"{store}-{mode}" / "observations.json"
            rows = json.loads(path.read_bytes())
            validate(rows, mode)
            stores.append([dict(row, store=None) for row in rows])
            for row in rows:
                if "projection" in row:
                    semantics.add(comparable(row))
        assert stores[0] == stores[1]
        cold = stores[0][4]
        solves = set(cold["solved"])
        hits = set(cold["proofs"])
        assert len(solves | hits) == 52 and not solves & hits
        if mode == "baseline":
            original = solves
        elif mode == "consume":
            assert original - solves == {k for k, p in cold["proofs"].items() if p["format"] == FRAGMENTS and p["selector"] in (4, 5, 8)}
            intact = solves
            refused = {k for k, p in cold["proofs"].items() if p["run"] in changed}
            assert len(refused) == 4
        else:
            assert solves == intact | refused
    assert len(semantics) == 1


def run(binary, root, source, mode, store, *, stdlib_path=None):
    root.mkdir(parents=True)
    journal = root / "events"
    os.environ["LLMLANG_TIMING_JOURNAL"] = str(journal)
    state = root / "state"
    image = sha256(binary.read_bytes()).hexdigest()
    records = []

    def call(name, phase, operation, args):
        journal.write_text("")
        response = client.call(operation, args)
        events = Counter()
        for line in journal.read_text().splitlines():
            event = json.loads(line)
            if event["category"] == "certificate":
                events["proof_" + event["status"]] += event.get("count", 1)
            if event["category"] == "solver":
                events[event["step"]] += event.get("count", 1)
        direct, batches = events["Z3"], events["Boogie and Z3"]
        row = dict(package=name, phase=phase, direct=direct, batches=batches, server=image, store=store)
        if stdlib_path is not None:
            row.update(passed=events["proof_passed"], refused=events["proof_failed"])
        if phase in ("import", "commit"):
            expected = INVENTORY[name]
            assert response["version_hash"] == expected["version"] and response["imports"] == expected["imports"]
            row["version"] = response["version_hash"]
        if phase != "import":
            stats = response["cache_stats"]
            assert direct == stats["direct_z3_checks_started"] and batches == stats["boogie_batches_started"]
            row["cache"] = stats
            if phase != "commit":
                assert response["report"]["ok"]
                report = response["report"]["report"]
                row["status"] = report["status"]
                row["projection"] = digest(response["publication_projection"])
                checks = report["sequence_checks"]
                row["checks"] = digest([{k: c.get(k) for k in (
                    "implementation_hash", "kind", "rule_hash", "history_query_digest", "status")} for c in checks])
                row["comparable_checks"] = digest([{k: c.get(k) for k in (
                    "implementation_hash", "kind", "rule_hash", "history_query_digest", "status")}
                    for c in comparable_queries(checks)])
                selected = [c for c in checks if c["kind"] == "body_conformance" and c["predicate"] in EXPECTED]
                if name == FRAMING:
                    assert {c["predicate"] for c in selected} == EXPECTED and len(selected) == 2
                    proofs, linked_proofs = {}, {}
                    for c in checks:
                        evidence = c.get("verification_run_reuse", {})
                        if evidence.get("source") != "package":
                            continue
                        assert not c["solver_check"] and evidence["certificate_rechecked"]
                        provider = evidence.get("provider")
                        assert provider in (None, "stdlib")
                        source = stdlib if provider else archived
                        run = source[evidence["run_id"]]
                        assert run["obligationHash"] == evidence["obligation_hash"]
                        cert = run["certificate"]
                        assert cert == c["checked_certificate"]
                        payload = b64decode(cert["payload"], validate=True)
                        key = c["history_query_digest"]
                        assert payload.startswith(key.encode()) and len(payload) < 10_000
                        if not evidence["solver_check_avoided"]:
                            assert not provider and c["predicate"] == "trap_action_json()"
                            assert proofs[key]["predicate"] == "sourced_text_json()"
                            assert archived[proofs[key]["run"]]["obligationHash"] != run["obligationHash"]
                            continue
                        assert key not in proofs and key not in linked_proofs
                        table = linked_proofs if provider else proofs
                        table[key] = dict(predicate=c["predicate"], format=cert["format"],
                                           selector=payload[64], size=len(payload), run=evidence["run_id"])
                        if provider or key == LANE:
                            assert c["kind"] == "body_conformance"
                            table[key].update(implementation=c["implementation_hash"], rule=c["rule_hash"],
                                              contract=c["contract_hash"], obligation=run["obligationHash"],
                                              issuer=run["toolchainDigest"], checker=c["certificate_evidence"]["tools"])
                    assert all(c["history_query_digest"] in proofs for c in selected)
                    assert sum(p["format"] == SEQUENCE for p in proofs.values()) == 26
                    assert sum(p["format"] == FRAGMENTS for p in proofs.values()) == len(proofs) - 28
                    row["proofs"] = proofs
                    if linked_proofs:
                        row["linked_proofs"] = linked_proofs
                    row["queries"] = sorted(c["history_query_digest"] for c in checks
                                            if c.get("history_query_digest"))
                    if phase == "cold":
                        row["solved"] = sorted(c["history_query_digest"] for c in checks if c.get("solver_check"))
                        assert len(row["solved"]) == direct
        records.append(row)
        print(name, phase, direct, batches, row.get("cache", {}).get("verification_runs", {}), flush=True)
        return response

    with session(binary, state, store) as (client, _):
        for name in (*PROVIDERS, FRAMING):
            path = source if name == FRAMING else PACKAGES / "profiles/linux-framing" / name
            if name == "stdlib" and stdlib_path is not None:
                path = stdlib_path
            call(name, "import", "import_package", {"path": str(path)})
            runs = inspect(client, name)
            if name == "stdlib" and len(runs) in (331, 332, 333, 337, 341):
                if len(runs) == 341:
                    assert runs["52a5288cc4697522a92d8abd27b9fa7dabea91f2b37599d423d3b8707c1a49dc"]["obligationHash"] == (
                        "0af75fb35de38cbb0a8b4a27e12f42a67a0bc7a4d460d5bcdd1ff664925fcc73")
                    assert runs["df077014d42e5ec351c7d58689cedd7d2fc22f9d358fab4f0c956de7190ec31b"]["obligationHash"] == (
                        "2b77fe49c69db589450d96abbd30b0057786fc6e7812b4f406c2f3b8e789eb2c")
                    assert runs["62712f715447b80f9fa925cd131b706109a42e36d82ead3f6af863dd7d4b5261"]["obligationHash"] == (
                        "bc9956729d226ef88bc93a34c0539ba74da34d78abc59f2d29f2ce1a6d330dce")
                    assert runs["5db3cf68a37b29971add9e3fdd756f8247cf5606137fd807f5712cb44e9c7aad"]["obligationHash"] == (
                        "c94d6c428c9cdde194b1662afac01be7f5dd6f5009a179192795c40b14e61be5")
                if len(runs) in (337, 341):
                    assert runs["dd8bcc65cb2a14d06b356a45cb6ae4b3720a7349c78f0fbdc3e4bf005f4255a8"]["obligationHash"] == (
                        "339898de7a7c5ed805da27f23172295c45c8bad9acb2a359b9cf3faf7ea331f9")
                    assert runs["d22195fa46705f2290e5454b1342d21c3b196b0e2480ca4293a4bd3c9985543f"]["obligationHash"] == (
                        "cc1bac2ad92a53bc313b3803fecc06cadfcfff788ac6ac64c5f84003c34c0bd2")
                    assert runs["061bd4bb36bb097bcb88b094a4253aae330e694c5f1a06fbe141f6fbd4048812"]["obligationHash"] == (
                        "1816c56901038a52a2ea1695528c83b863aa772dfe9b17fc61308f4498308211")
                    assert runs["fd96c26828a16438c4bcdf92122faa1875dcac695662977fda40a503896855a2"]["obligationHash"] == (
                        "116646f37bfc90b5e835475c653bc154691765bebde43b0f8b8ed96ca90531e7")
                if len(runs) in (333, 337, 341):
                    assert runs["cb8c5f7632166d710c92edab32af3ac2becf5dbe52371904aa919ba55977b0ac"]["obligationHash"] == (
                        "3c62006c689c767e0b9feb9c4bc033a67fc3357d4d4654b1a270756407253dfa")
                if len(runs) in (332, 333, 337, 341):
                    assert runs["bb74533bf06fed7958d5dadc7c9ec3dd8dd6b395b5337174de602ab02b2f35e4"]["obligationHash"] == (
                        "f44c0373e79080a9f2571baeca6f4b7daab7b826d2b4fc0c1b0985370830fa44")
                assert runs["f74523adcae8095a860091d5617136619ca272a6e39cad0f9ad3396e11b5cfc8"]["obligationHash"] == (
                    "b153dcac3dc1a6c78524474f0c4bc6d48f6d47a90e445898685a1708957cfae6")
                assert runs["f71f89e97657a0a5f3458dc7305e779c107e065977edd1931160d78168f6445e"]["obligationHash"] == (
                    "73269a7aed6c84b6213c937137c136178afd0c3824504baa64908efcfc0868b7")
                assert runs["d0a795552f1c290179741d2a9e0ebc73c75ffc1b0f57a0dc17255ecacc9b61ac"]["obligationHash"] == (
                    "2bb7afbaa41d165258ddcec41985b7aa72380b5a3d63340091fb6db450d5e5d2")
            records[-1]["runs"] = len(runs)
            records[-1]["verified"] = sum(r["status"] == "VERIFIED" for r in runs.values())
            records[-1]["certificates"] = sum("certificate" in r for r in runs.values())
            if name == "stdlib":
                stdlib = runs
            if name == FRAMING:
                archived = runs
        args = scope(client.call("open_workspace", {"package_name": FRAMING}))
        if mode not in ("publish", "lane-publish"):
            call(FRAMING, "cold", "verify_workspace", args)
            if mode in ("damaged", "word-damaged", "lane-damaged"):
                (root / "observations.json").write_text(json.dumps(records, indent=2, sort_keys=True) + "\n")
                validate(records, mode)
                return
            call(FRAMING, "warm", "verify_workspace", args)
        pub = call(FRAMING, "commit", "commit_workspace", args)
        current = inspect(client, FRAMING)
        assert archived.items() <= current.items()
        assert not (set(stdlib) & (current.keys() - archived.keys()))
        assert inspect(client, "stdlib") == stdlib
        if mode in ("publish", "lane-publish"):
            issued = [r for k, r in current.items() if k not in archived and "certificate" in r]
            assert all(r["status"] == "VERIFIED" for r in issued)
            # A duplicate wire gets a new checked row on each commit.
            assert Counter(r["certificate"]["format"] for r in issued) == {
                FRAGMENTS: 1, SEQUENCE: 1,
            }
            word, = [r for r in issued if r["certificate"]["format"] == FRAGMENTS]
            proof = b64decode(word["certificate"]["payload"], validate=True)
            if mode == "lane-publish":
                assert (proof[:64].decode(), proof[64], len(proof)) == (LANE, 8, 118)
                run, = [k for k in current if current[k] == word]
                records[-1]["issued"] = dict(run=run, obligation=word["obligationHash"],
                                             issuer=word["toolchainDigest"], after=len(current))
            else:
                assert proof[64] == 5 and len(proof) == 322
                assert proof[:64].decode() == HEADER
            output = Path(pub["package_path"])
            for f in source.iterdir():
                if f.suffix in (".dump", ".pb") and not f.name.startswith("verification_runs."):
                    assert f.read_bytes() == (output / f.name).read_bytes(), f.name
            (root / "source").write_text(str(output))
    if mode not in ("publish", "lane-publish"):
        with session(binary, state, store) as (client, _):
            args = scope(client.call("open_workspace", {"package_name": FRAMING}))
            call(FRAMING, "restart", "verify_workspace", args)
            inspect(client, FRAMING)
    (root / "observations.json").write_text(json.dumps(records, indent=2, sort_keys=True) + "\n")
    validate(records, mode)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("publish", "owner-only", "baseline", "consume", "damaged", "previous", "word-damaged"))
    parser.add_argument("server", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("source", type=Path, nargs="?", help="previous 53-certificate publication required for publish, otherwise defaults to current framing")
    parser.add_argument("--store", choices=("sqlite", "file"), default="sqlite")
    opts = parser.parse_args()
    if not __debug__:
        parser.error("assertions required")
    if opts.mode == "publish" and not opts.source:
        parser.error("publish requires the previous 53-certificate framing package")
    source = opts.source or PACKAGES / FRAMING
    run(opts.server.resolve(), opts.work.resolve(), source.resolve(), opts.mode, opts.store)
