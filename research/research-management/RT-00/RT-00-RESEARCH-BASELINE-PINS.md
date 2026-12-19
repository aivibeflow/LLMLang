# RT-00 — Exact baseline pins and executable study revisions

[PLAN §0.1](../../../PLAN.md#01-reconcile-the-research-corpus) requires tracing gaps to exact revisions. After a malformed reference was recovered in the [ADR status study](RT-00-ADR-STATUS-REFERENCES.md), this audit checks research baseline fields at branch revision `fdc0c642d4c8f37252906ffa4d41b28b02063ecd`. It distinguishes the base used for a study from the later revision that contains the runnable experiment. A valid Git object alone cannot establish that the recorded code ran at that revision.

~~~mermaid
flowchart LR
    P["Extract internal and upstream baseline references"] --> G["Resolve exact objects or pinned upstream source"]
    G --> T["Resolve the revision that contains the executable study"]
    T --> C["Replay exact fixture or compare the pinned tree"]
    C --> R["Retain the reference, observations and remaining limitations"]
~~~

## Reference census

The scanner finds 209 metadata occurrences of 133 distinct full commit strings across 1,347 research Markdown and MDX files. Of these pins, 130 resolve to internal commit objects after fetching the named public history, two identify exact upstream seL4 release sources, and one is a malformed internal reference. Links and short IDs in arbitrary prose, incomplete record fields, and the semantic claims in those documents remain outside the census.

| Initially unresolved | Outcome |
| --- | --- |
| RT-11 measurement study | The stated hash did not resolve. The original timing ledger names the actual PR #411 merge, whose subject independently confirms the PR. The published timing runner is in PR #420. |
| RT-24 merge-tree source completeness | The full hash resolves when fetched from the repository. Its parent matches the named main baseline. The test fixture was added at the later publication commit. |
| Scenario 16 historical research | Fetching `research/all` supplies the exact recorded commit. This checks the search input's availability. The prior search still supplies the topic findings. |
| RT-05 public interface proposal | The original PR #433 head resolves after fetching the public pull ref. The original and integrated commits have the same tree, matching the report's claim. |
| seL4 and l4v | Both explicit revisions match the pinned release manifest and supply the retrieved upstream source files. The availability check does not rebuild Isabelle or validate the implementation. |

The same exact archive check at Python hash seeds 37 and 91 produces identical evidence. The [ledger](RESEARCH-BASELINE-PINS-01/evidence.json) includes every counted field with source path, line and digest. It also preserves the two upstream file digests and immutable manifest revision.

## Executed checks

The [RT-11 report](../../toolchain-and-collaboration/RT-11/RT-11-ACTION-TIMING-INSTRUMENTATION-2026-11-24.md) now separates the PR #411 base from the version of `binding_build_benchmark.py` published in PR #420. The base driver lacks the timing switch. Two runs of the published driver match all 24 archived linkage and phase action counts and the witness distinguishing compilation from behavioral proof reuse. Clean-build semantics agree in both runs. The original timing samples and their interpretation remain in the original ledger. The new evidence is the categorical projection, with no pooled timing numbers.

The exact [RT-24 publication](../../toolchain-and-collaboration/RT-24/RT-24-MERGED-TREE-SOURCE-COMPLETENESS.md) contains the seven-test fixture absent from its valid earlier base. All seven tests pass from the published archive. They check missing exact call targets, reconstruction with retained history, missing source occurrences, slot identity and same-semantics replay at a different physical tree. This is a new run with Git 2.56.1. The original report names Git 2.52.0. The result provides a version-separated reproduction within the fixture's closed declaration schema.

## Reproduce

Use Git 2.56.1, CPython 3.12.14, Debian GCC 14.2.0-19 and Linux x86-64. The [checker](RESEARCH-BASELINE-PINS-01/check.py) independently checks Git metadata, exact source outputs, executable chronology and the numeric action-count projection. The flow diagram was checked against the process. Hosted rendering was not tested.

~~~sh
fixture=$PWD/research/research-management/RT-00/RESEARCH-BASELINE-PINS-01
work=$(mktemp -d)
git fetch --no-tags origin refs/heads/research/all refs/pull/433/head 66863d1684fa366425c36961d60c57395c0511d0
curl -fsS https://raw.githubusercontent.com/seL4/verification-manifest/769124de60692b1ad9f52596a1db439f4fccd8f6/17.0.0.xml -o "$work/sel4-release17-pinned.xml"
curl -fsS https://raw.githubusercontent.com/seL4/l4v/12c300e75bb0ca0c82f76496fafacd7e614c0aba/README.md -o "$work/revision-l4v.txt"
curl -fsS https://raw.githubusercontent.com/seL4/seL4/62e345c240a15671484530b4e6e069ce266c28d7/CMakeLists.txt -o "$work/revision-seL4.txt"
mkdir -p "$work/rt11" "$work/rt24"
source=research/PROTOTYPES/DEPENDENCY-GRAPH-01
git archive e8a197a84262eca430b4549ee1d28c1cfdd8fbdd "$source" | tar -xf - -C "$work/rt11"
git archive 017e64b87c87371309197a392165258b8b088dd1 "$source" | tar -xf - -C "$work/rt24"
(cd "$work/rt11/$source" && python3 -B -m src.binding_build_benchmark --timings --repeat 2 --output "$work/rt11-baseline-replay.json")
(cd "$work/rt24/$source" && python3 -B -m unittest -v tests.test_rt24_merge_tree_gate) > "$work/rt24-publication-tests.log" 2>&1
PYTHONHASHSEED=91 python3 -B "$fixture/check.py" "$work" > "$work/results.json"
cmp "$fixture/evidence.json" "$work/results.json"
~~~
