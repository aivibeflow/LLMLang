# Reference qualification for scheduler, range copy and stale publication

[PLAN §7.5](../../../PLAN.md#75-developer-experience-and-adoption) and the [formal trial protocol](../../../agent-test-tasks/FORMAL.md) require reference checks before scoring submissions. T33 tests finite scheduler safety and progress. T42 tests exact source bytes and complete memory-access scope. T51 tests whether a conserved local state can still yield a stale published decision. These experiments qualify specific reference and checker boundaries. The assignments also require source-to-tool correspondence and, for the joint route, one proved relation connecting source, model and publication. Those are separate evidence obligations. No live agent or human trials ran.

## T33 reference scheduler and wait handoff

The [TLA+ model](T33-SCHEDULER-QUALIFICATION-01/Scheduler.tla) represents two tasks, two workers, one FIFO, one body wait and one cleanup wait per task. Worker rights are represented by the owner and a monotonically increasing claim counter. Wait generation 1 serves the body, and generation 2 serves cleanup. Visible state changes distinguish registration, readiness before park, ownership surrender, wake after park, cancellation, frozen body outcome, cleanup completion and settlement. Disabled calls and duplicate/stale signals have no state-changing edge. External invalid-return messages and polls are abstracted as stuttering events. The model leaves implementation-level overlapping-call linearization unmeasured.

```mermaid
stateDiagram-v2
    [*] --> Ready: admit
    Ready --> Running: claim exact right
    Running --> Ready: park with pending signal
    Running --> Parked: park without signal
    Parked --> Ready: matching wake
    Parked --> Ready: cancel a parked body
    Running --> Cleanup: freeze body outcome
    Cleanup --> Running: claim after a cleanup wait
    Cleanup --> Done: finish cleanup then settle
    Done --> [*]
```

The wait/requeue loop is shared by body and cleanup, with the parked-body cancellation guard applied only in the body. For readability the picture separates the cleanup phase. In the model, a resumed cleanup right stays in cleanup even when its location is running. A pending cancellation records a request independently of the outcome. Terminal publication releases the right and retains the frozen outcome. This is a candidate reference model.

TLC and a separately implemented Python enumerator agree on all 10,152 reachable states and 24,836 distinct labeled state-changing edges. The graph check parses the actual TLC state and edge dump rather than relying only on the state count. The full TLC run generates 25,429 states including repeats; its graph has 25,428 edge rows before deduplication. TLC checks the safety invariant without fairness and checks eventual settlement of admitted tasks with weak fairness for dispatch of a continuously claimable task, a valid step for a worker-held task, and matching readiness delivery to a parked generation. The independent reachable graph is acyclic without stutter, and every nonterminal configuration with an admitted unfinished task has at least one enabled fair action. The environment can stutter before admitting any task, which does not violate eventual settlement for admitted tasks.

| Change | Observed distinction |
| --- | --- |
| Remove dispatch fairness | TLC produces a nonsettling stutter. The Python graph identifies 460 states where dispatch is the only enabled fair action under the original conditions. |
| Allow publication before cleanup | TLC reports an invariant violation, and the independent shortest prefix confirms settlement can follow a body exit with no cleanup completion. |
| Omit a wake before park | TLC still passes the scoped safety invariants. The independent validator identifies 2,112 missing `WakeBeforePark` transitions in the remaining 7,912 reachable states. |

Normal and cancelled terminal states have independent reachable witnesses. A successful safety check alone would miss the translation omission. The [runner](T33-SCHEDULER-QUALIFICATION-01/run.py) and [ledger](T33-SCHEDULER-QUALIFICATION-01/evidence.json) preserve the configurations, normalized witnesses and graph comparison. Typed-SPG projection, invalid-operation response checking, actual concurrent queue execution and hidden-step refinement remain open.

## T42 copy invariant and access scope

The [Lean model](T42-RANGE-COPY-QUALIFICATION-01/Copy.lean) treats memory as byte values at mathematical natural addresses. Each recursive step reads one source byte and writes one destination byte, and appends the corresponding two ordered access events. This is structural recursion on the count. For any admitted count and disjoint intervals, the checked result copies every entry-state byte and preserves every address outside the destination. The access theorem includes temporary locations, and the end-address premises ensure every access is representable in U64. Empty ranges leave memory unchanged and perform no access. The term for nonempty disjoint input checks an actual copied byte. Memory stability, exclusive writable borrowing and disjointness are premises. General aliasing and concurrency remain outside this model.

```mermaid
flowchart LR
  E["Entry-state bytes and disjoint ranges"] --> P["Structural recursion on prefix length"]
  P --> F["Unchanged outside the destination"]
  P --> V["Copied bytes equal entry source"]
  P --> T["Ordered read and write events"]
  T --> B["Check range and U64 representability"]
```

The Lean kernel checks the invariants, bounds and a distinguishing shifted-store witness using only the reported standard axioms. The independent Python oracle compares ordered accesses and both memory buffers across 90 valid bounded cases and 90 shifted controls. The correct cases all agree. A one-byte shift violates the write scope in every nonempty case (72/90) and changes memory in 36/90. In 36 nonempty equal-byte cases the final memory agrees while the access frame fails. The [receipt](T42-RANGE-COPY-QUALIFICATION-01/evidence.json) retains all bounded cases and the exact Lean output. The formal obligations use arbitrary natural counts with the stated memory premises. The bounded comparison checks correspondence between two experimental evaluators for its exact input set. The theorem is about the Lean source model and has no exact typed-LLMLang SPG or machine-artifact correspondence.

## T51 stale publication and local conservation

The [T51 seed](../../../agent-test-tasks/FORMAL.md#t51-calibration) starts from balances (0, 1). Y moves the unit to A. A fresh X can then move it back. A stale X instead reports insufficient funds. Both states retain sum one. The [Lean proof](T51-PUBLICATION-QUALIFICATION-01/Receipt.lean) proves conservation of the modeled step and checks a concrete stale result that preserves the sum while contradicting the serial receipt. The conservation theorem uses `propext` and `Quot.sound`. The counterexample has no axioms.

The real server control translates the serial balance sequence into three published LLMLang packages. Two clients share a reopened workspace. A verified edit advances the current revision to one. A stale attempt to verify or commit revision zero gets `StaleRevision`; publication refuses before verification, and inspection confirms the edited workspace is unchanged by the refusal. The current client then commits. A fresh workspace based on that publication provides the retry. A second daemon imports all three exact packages and calls independently named native exports for balances A and B. The results are (0, 1), (1, 0) and (0, 1). The [runner and receipt](T51-PUBLICATION-QUALIFICATION-01/evidence.json) bind the native server, mathematical step, verified snapshot history and stale request. This is an actual workspace publication control, with precomputed scalar snapshots from the independent ledger oracle. It does not execute a concurrent ledger implementation or prove a concrete shared-state refinement.

## Reproduction and research use

Use CPython 3.12.14, OpenJDK 21.0.13, TLC 2.19 from the [TLA+ 1.7.4 release](https://github.com/tlaplus/tlaplus/releases/tag/v1.7.4) and Lean 4.36.0. The T33 runner binds the TLC archive digest, worker count, seed and fingerprint polynomial. For T51 supply the locked LLMLang server and its Boogie 3.5.5, Z3 4.13.3-1 and rustc 1.85.1 dependencies. The new publication can have fresh evidence history, so compare exact imported identity within each run and the semantic observation between runs.

```sh
fixture=research/language-design/RT-01
PYTHONHASHSEED=1 python3 -B "$fixture/T33-SCHEDULER-QUALIFICATION-01/run.py" "$TLC_JAR" > /tmp/t33.json
PYTHONHASHSEED=1 python3 -B "$fixture/T42-RANGE-COPY-QUALIFICATION-01/run.py" "$LEAN" > /tmp/t42.json
PYTHONHASHSEED=1 python3 -B "$fixture/T51-PUBLICATION-QUALIFICATION-01/run.py" "$LLMLANG_SERVER" "$LEAN" > /tmp/t51.json
```

The qualified discriminators are absence of a projected wake, lack of dispatch fairness, early publication, shifted-store access, and a stale request against a newer workspace. Use them before accepting a formal trial subject. The follow-up needs actual SPG compilation for T33 and T42, concrete finite trace comparison and a compositional observation relation for T51. Equal local values or independent favorable tool verdicts cannot substitute for those links. [Formal trial protocol](../../../agent-test-tasks/FORMAL.md)

## Template storage and historical replay

The T33 and T41–T51 studies use 23 authored templates. Each local `*.body.json` record stores a single `canonicalBody` string, including the original final newline. For example, the [copy record](T42-TYPED-COPY-REPLAY-01/copy.body.json) supplies both the T42 and T50 runners. These are experiment inputs. The Toolchain creates the actual semantic program graph records after the runner applies its existing whitespace, substitution and mutation rules.

The [archived tree](https://github.com/aivibeflow/LLMLang/tree/e6e13777ac4a6ed5af457c60e89d1abf6ae2e64c/research/language-design/RT-01) preserves the original input files and scripts. For comparisons against the published receipts, run the study commands in a separate checkout of `e6e13777ac4a6ed5af457c60e89d1abf6ae2e64c` with the listed tools and study-specific pins. Keep each study’s exclusions for fresh artifact identities. Current runs hash the JSON files and updated scripts, including scripts imported by other studies. Their provenance fields therefore differ. Keep current output separate and compare observations and subject identities independently of file packaging. Do not replace archived digests.

From the repository root, verify the mapping and original UTF-8 bytes without writing standalone source files. This checks storage fidelity only. The native, proof and runtime checks still require the study environments.

```sh
python3 -B - <<'PYTHON'
from hashlib import sha256
import json
from pathlib import Path
import subprocess

pin = "e6e13777ac4a6ed5af457c60e89d1abf6ae2e64c"
base = Path("research/language-design/RT-01")
paths = subprocess.check_output(["git", "ls-tree", "-r", "--name-only", pin, "--", str(base)], text=True)
pairs = {Path(name).with_suffix(".body.json"): name for name in paths.splitlines() if name.endswith(".llmlang")}
assert len(pairs) == 23 and set(pairs) == set(base.glob("T*/*.body.json"))
for path, name in pairs.items():
    raw = subprocess.check_output(["git", "show", f"{pin}:{name}"])
    assert raw.endswith(b"\n") and json.loads(path.read_bytes()) == {"canonicalBody": raw.decode("utf-8")}
    assert sha256(raw).hexdigest() in (path.parent / "evidence.json").read_text()
print("23 archived templates matched")
PYTHON
```
