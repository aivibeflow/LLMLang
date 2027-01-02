# RT-33 parallel reuse of raw SMT models across typed revision changes

- **Registry study** `smt-32-37-integration`, criterion c4.
- **Experiment** SMT-PARALLEL-CACHE-REVISION-01.
- **Baseline** `c884fbbabf09a6c7c5369a1b102600d2fe0a5e13`.
- **Evidence** Executed detached adapter, two exact solver processes and independent finite model checks.
- **Decision status** Research comparison under [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

The [parallel typed projection comparison](RT-33-SMT-PARALLEL-TYPED-PROJECTION.md) shows two different source implications with identical emitted SMT-LIB and model bytes. It checks each returned model against its originating request. This experiment asks whether a local transport cache can revalidate those same bytes for a second typed job and still prevent an obsolete completion from entering the active publication ledger. The [preregistered fixture](SMT-PARALLEL-CACHE-REVISION-01/protocol.json) uses two Boolean inputs and checks every assignment independently.

## Subjects and method

The raw storage key binds the exact solver executable, supported transport profile, whole query and counterexample polarity. It stores only the solver response and its digest. A typed receipt binds the originating job and exact source and projection. For publication the checker additionally compares the current SQLite revision and context in one transaction. The active revision records are a research SQLite coordinator. The ordinary LLMLang service was outside the experiment.

```mermaid
flowchart LR
    A["Original exact Boolean wire"] --> B["Pinned Z3 or cvc5 process"]
    B --> C["Raw model cache by exact solver and wire"]
    C --> D["Decode under the current typed projection"]
    D --> E["Check named model by complete enumeration"]
    H["Current job revision and exact context"] --> F["SQLite transaction compares current revision"]
    E --> F
    F -->|current| G["Append typed receipt"]
    F -->|stale| I["Refuse completion"]
```

For each solver, three isolated serial executions supply reference results. A paired run starts both subprocesses and holds their input until their distinct process lifetimes overlap at a barrier. This establishes overlapping live processes. Scheduling within the solver is outside the observation. A warm run revalidates the retained raw bytes for all three jobs. Another pair completes solving, waits for the main thread to change one active typed job through a separate SQLite connection, then submits both completions. A final independent process checks the updated typed job in isolation.

| Comparison per solver and per seed | Observed result | Boundary |
| --- | --- | --- |
| Fresh, parallel and warm | Three serial and two parallel real solver calls match exactly for the paired sources. Three warm lookups agree with all isolated typed receipts and make zero solver calls. | Positive complete SAT models of the exact Boolean query. |
| Revision-cut pair | Two real solver calls finish before the head edit. The changed job's old receipt is refused as stale, and the current peer's receipt is published. Revalidation at the new typed revision agrees with the eighth fresh solver call. | One scheduled cut, with separate SQLite connections. No production admission or arbitrary schedule proof. |
| Additional controls | One altered wire misses the raw cache. A foreign job and a stale typed subject each fail exact binding. A complete false model with an updated digest fails the source check. | Detached controls on the exact evidence class. No malformed data entered production. |

For both solver executables the old model says the grant holds without an audit under the original projection. At the new revision the same raw assignment maps to an audit without a grant. Both statements are counterexamples to their respective implications. After the race the ledger contains only the unaffected epoch-one publication. After the successful revalidation it also contains the changed job at epoch two. No stale receipt is present. The [raw evidence](SMT-PARALLEL-CACHE-REVISION-01/evidence.json) includes exact wire, complete receipts, named witnesses and snapshots. There were no disagreements or false admissions in the exercised cells.

## Elapsed observations

Observed wall time in milliseconds for the two seeded repetitions. Serial and warm phases each contain three jobs. The fresh parallel phase contains two. It includes whole process startup and comparison. Warm includes revalidation and SQLite publication. The race includes both process executions, the head update and publication attempts. These measurements are descriptive at this sample size.

| Solver | Serial three | Parallel two | Warm three | Race two and revision advance |
| --- | ---: | ---: | ---: | ---: |
| Z3 | 53.18, 55.35 | 18.08, 31.39 | 13.62, 14.80 | 38.26, 28.16 |
| cvc5 | 24.83, 26.17 | 14.19, 8.69 | 14.86, 17.18 | 14.58, 13.72 |

![Recorded wall-clock ranges for the detached SMT fixture](SMT-PARALLEL-CACHE-REVISION-01/elapsed.svg)

The cache identity prevents reuse across different solver executables and across the exact changed wire. A raw-only reuse design is sufficient to distinguish the judged cases after recomputing the typed claim. A stored published receipt requires a stronger scope. A production design still needs maintained typed-command coverage, scoped native concurrency, cancellation, resource accounting and coverage of proof results as well as models. Criterion c4 remains open beyond the detached finite two-solver profile.

## Reproduction and evidence review

Use CPython 3.12.14, SQLite 3.53.1, Z3 4.13.3-1 and cvc5 1.4.2 on hosted Linux x86-64. The [runner](SMT-PARALLEL-CACHE-REVISION-01/check.py) checks input Git blobs and full executable digests. The [audit](SMT-PARALLEL-CACHE-REVISION-01/audit.py) recomputes model orientation, scoped ledger state, refusal counts and timing summaries from the retained [seed 37](SMT-PARALLEL-CACHE-REVISION-01/timing-37.json) and [seed 91](SMT-PARALLEL-CACHE-REVISION-01/timing-91.json) observations. The receipt bytes match across seeds. The time and visual output are reproduced from the archived sample, while fresh time values can vary.

```sh
study=research/formal-verification/RT-33/SMT-PARALLEL-CACHE-REVISION-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED=$seed python3 -B "$study/check.py" "$PWD" "$Z3" "$CVC5"     --timing "$out/timing-$seed.json" > "$out/evidence-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
python3 -B "$study/audit.py" "$study/evidence.json" "$study/timing-37.json" "$study/timing-91.json"   --svg "$out/elapsed.svg" > "$out/summary.json"
cmp "$study/summary.json" "$out/summary.json"
cmp "$study/elapsed.svg" "$out/elapsed.svg"
```

Q1–Q5 review covers preregistered scope, exact two-seed replay, independent truth and ledger checks, negative cases, and production coverage left open. Hosted Mermaid rendering and external reproduction were outside the recorded run.
