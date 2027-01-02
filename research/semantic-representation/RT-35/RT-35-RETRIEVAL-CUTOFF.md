# RT-35 — Can a longer shortlist make function binding less reliable?

**Status:** Completed for the synthetic catalog. Open architecture question [LL-003](../../../PLAN.md#ll-003--specify-contract-based-analogue-discovery-and-substitution).

**Baseline:** [`be347c58`](https://github.com/aivibeflow/LLMLang/tree/be347c582717020759c73394784dc86ec78c85f4).

**Evidence type:** Executable comparison on a synthetic catalog.

Extending the hybrid shortlist from three to five suggestions raised the number of contexts with a compatible result from 28 to 35 out of 36. It also raised the number of false claims of a unique choice from 17 to 20. This happens when the resolver treats the displayed list as the entire search scope.

## Question, alternatives and scope

The [earlier comparison](RT-35-SCOPED-RETRIEVAL-2026-11-25.md) fixed the shortlist length at three. We tested the hypothesis that checking more ranked functions cannot increase false claims of uniqueness. The experiment compares the verdict from each prefix of the ranking with the verdict from the complete authorized registry at the same snapshot.

### Source catalog and reference verdicts

The [fixture](SCOPED-RETRIEVAL-01/run.py) supplies six function families, two phrasings and three access scopes. Its 36 contexts include 12 with one confirmed match (`core`), 12 with two (`extended`) and 12 with one and an unresolved alternative (`review`). A **false uniqueness claim** occurs when the prefix binds one implementation but the complete registry reports ambiguity or pending evidence. A missed match is a different error.

## Results

**RT35-K1 · Experimental result.** Each entry under *k* counts false uniqueness claims out of 36 contexts. The last column gives the smallest cutoff from which every verdict, including any bound identity, matches the reference for all larger cutoffs tested. A zero in a single column can be misleading. For example, lexical ranking at *k* = 1 finds no compatible result at all.

| Channel | k = 1 | 2 | 3 | 5 | 8 | 39 | 48 (full) | Full agreement from k |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| structured | 4 | 2 | 2 | 2 | 4 | 2 | 0 | 42 |
| lexical | 0 | 24 | 18 | 18 | 12 | 1 | 0 | 47 |
| single_vector | 0 | 16 | 19 | 17 | 10 | 0 | 0 | 39 |
| multi_aspect | 0 | 24 | 18 | 18 | 0 | 0 | 0 | 8 |
| hybrid | 4 | 15 | 17 | 20 | 14 | 0 | 0 | 27 |

For the query `next counting value` in the extended scope, the hybrid ranking places the two eligible implementations at positions 5 and 8. The first hit introduces the error. Seeing the second hit resolves it.

```mermaid
flowchart LR
    A["Top 3 · no match"] -->|"First match at rank 5"| B["Top 5 · falsely unique"]
    B -->|"Second match at rank 8"| C["Top 8 · ambiguous"]
    C -->|"Same verdict"| D["Full scope · ambiguous"]
```

**RT35-K2 · Experimental result.** Even recalling every confirmed match can leave a false claim of uniqueness. Lexical ranking recovers all 48 compatible context–implementation pairs at *k* = 39. In the review scope for the same query, the unresolved alternative ranks 47th. Only then does the verdict change to pending. Conversely, multi-aspect ranking reaches full agreement at eight on this fixture. Its hand-built synonym map and correlated metadata limit transfer to new catalogs.

**Independent check.** A separate agent reconstructed the outcomes from the positions of the first match, the second match and the unresolved alternative without calling the compatibility or selection routines. All 240 channel and cutoff totals agreed, including the two rank examples above. The check shares the synthetic labels and ranking code and cannot establish the quality of either on real packages.

## Limitations, recommendation and draft impact

**Architecture question.** What evidence about omitted candidates would justify a unique binding without scanning the entire authorized catalog on each query? A full scan supplies a reference verdict at the cost of checking each object. A short list is cheaper to check, but misses alternatives on this fixture. An indexed alternative would need to show that excluded rows cannot supply either a match or an unresolved candidate, even after an update.

**Recommendation.** Keep the display budget separate from the evidence for binding. Compare a verified filter with a full scan on held-out packages. Measure false bindings, missed matches, pending verdicts, lookup time and index update cost. Recheck after inserting a second match or withdrawing a receipt. A single false binding refutes the proposed filter for that scope. See [hard compatibility](RT-35-HARD-COMPATIBILITY-AND-AMBIGUITY-2026-11-25.md) and [DEP-215–217](../../research-management/RESEARCH-DEPENDENCY-MAP.md#23-semantic-function-discovery-and-retrieval-rt-35).

These are exact counts for one finite catalog with no sampling. They estimate neither production error rates nor latency. The observed cutoffs depend on the fixture and its tie breaks. This report changes no language rule, call binding or [duplicate discovery policy](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/074-bodyhash-and-duplicate-discovery.md#agent-facing-advisory).

## Method and reproduction

**Fixture:** [Rankings and outcomes at k = 3](SCOPED-RETRIEVAL-01/evidence.json), generated from the pinned source above.

**Tool versions:** CPython 3.12.14 and Git 2.56.1, Linux x86-64, standard library only.

**Expected output:** Exit 0, the five table rows and the JSON below on standard output.

Run from the repository root with the pinned inputs. The command first checks the original replay byte for byte, including its stale and missing index controls. It filters by scope, deduplicates by exact artifact and checks *k* = 1 through 48, retaining the full list once exhausted (42 objects for core, 48 otherwise). A second calculation uses the fixture labels and unresolved variant to check each prefix verdict. The two calculations share the catalog and rankings. The check covers all 8,640 context, channel and cutoff combinations.

```sh
(
set -eu
base=be347c582717020759c73394784dc86ec78c85f4
fixture=research/semantic-representation/RT-35/SCOPED-RETRIEVAL-01
git diff --exit-code "$base" -- "$fixture" research/PROTOTYPES/DEPENDENCY-GRAPH-01/src
cd "$fixture"
LC_ALL=C PYTHONHASHSEED=1 PYTHONOPTIMIZE=0 python3 -B - <<'PY'
import json, subprocess, sys
from pathlib import Path
import run as f

raw = subprocess.check_output([sys.executable, "-B", "run.py"])
assert raw == Path("evidence.json").read_bytes()
ledger = json.loads(raw)
store, snap, cards, proofs = f.catalog()
assert snap.root_hash == ledger["snapshot"] and len(ledger["observations"]) == 36
stats = {ch: [[0, 0, 0, 0] for _ in range(48)] for ch in f.CHANNELS}
for q in ledger["observations"]:
    family, scope = q["family"], q["scope"]
    pool = f.authorized_cards(cards, snap.mapping, scope)
    target = list(map(f.FAMILIES[family][2], f.DOMAIN))
    valid = set(q["compatible"])
    ref = q["complete_selection"]
    for ch, order in f.rank(pool, q["phrase"]).items():
        ids = [card.artifact for card in order]
        assert len(set(ids)) == len(ids) == (42 if scope == "core" else 48)
        assert ids[:3] == q["channels"][ch]["shortlist"]
        verdicts = {}
        for i, row in enumerate(stats[ch]):
            if i < len(ids):
                a = ids[i]
                verdicts[a] = f.compatibility(store.get(a).payload, target, (snap.root_hash, a) in proofs)
            result = f.full_policy(verdicts)
            found = len(valid.intersection(verdicts))
            unknown = snap.mapping[family + "/uncertain"] in verdicts
            expected = "pending" if unknown else ("no_match", "bound", "ambiguous")[found]
            assert result["status"] == expected
            if i == 2:
                assert expected == q["channels"][ch]["shortlist_selection"]
            if i + 1 >= len(ids):
                assert result == ref
            row[0] += found > 0
            row[1] += found
            row[2] += expected == "bound" and ref["status"] != "bound"
            row[3] += result == ref
        if q["phrase"] == "next counting value" and ch == "hybrid" and scope == "extended":
            assert [j for j, a in enumerate(ids, 1) if a in valid] == [5, 8]
        if q["phrase"] == "next counting value" and ch == "lexical" and scope == "review":
            assert ids.index(snap.mapping["successor/uncertain"]) + 1 == 47
steps = {}
for ch, counts in stats.items():
    first = 1 + max(i + 1 for i, row in enumerate(counts) if row[3] < 36)
    cuts = [counts[k - 1][2] for k in (1, 2, 3, 5, 8, 39, 48)]
    print("| " + " | ".join(map(str, [ch, *cuts, first])) + " |")
    steps[ch] = [[i + 1, *r] for i, r in enumerate(counts) if i == 0 or r != counts[i - 1]]
print(json.dumps(steps, separators=(",", ":")).replace(']],"', ']],\n"'))
PY
)
```

### Data

Each row gives `[k, contexts_with_hit, compatible_pairs_found, false_unique, exact_agreements]`. The denominators are 36, 48, 36 and 36 respectively. An omitted cutoff repeats the previous row's counts until the next change or the end of the sweep.

```json
{"structured":[[1,6,6,4,2],[2,6,8,2,4],[7,8,10,0,8],[8,12,14,4,8],[9,12,16,2,10],[13,14,18,2,12],[14,14,18,0,14],[15,18,22,4,14],[16,18,24,2,16],[19,20,26,2,18],[21,20,26,0,20],[22,24,30,4,20],[23,24,32,2,22],[25,26,34,2,24],[28,26,34,0,26],[29,30,38,4,26],[30,30,40,2,28],[31,32,42,2,30],[35,32,42,0,32],[36,36,46,4,32],[37,36,48,2,34],[42,36,48,0,36]],
"lexical":[[1,0,0,0,0],[2,36,36,24,12],[3,36,42,18,18],[6,36,42,12,24],[9,36,42,11,25],[15,36,43,9,27],[16,36,44,8,28],[25,36,44,7,29],[29,36,45,6,30],[31,36,46,4,32],[33,36,47,3,33],[39,36,48,1,35],[47,36,48,0,36]],
"single_vector":[[1,0,0,0,0],[2,24,24,16,8],[3,36,41,19,17],[4,36,43,17,19],[6,36,43,14,22],[7,36,43,11,25],[8,36,43,10,26],[9,36,43,9,27],[21,36,43,8,28],[23,36,44,7,29],[29,36,44,5,31],[33,36,45,4,32],[34,36,45,3,33],[35,36,46,2,34],[37,36,47,1,35],[39,36,48,0,36]],
"multi_aspect":[[1,0,0,0,0],[2,36,36,24,12],[3,36,42,18,18],[6,36,42,12,24],[7,36,43,5,31],[8,36,48,0,36]],
"hybrid":[[1,5,5,4,1],[2,23,23,15,8],[3,28,30,17,11],[4,31,34,18,13],[5,35,38,20,15],[6,36,42,17,19],[7,36,42,16,20],[8,36,43,14,22],[9,36,43,12,24],[11,36,43,11,25],[12,36,44,9,27],[14,36,44,8,28],[17,36,45,7,29],[20,36,45,6,30],[21,36,46,4,32],[25,36,46,3,33],[26,36,47,2,34],[27,36,48,0,36]]}
```
