# Local generation of record and state conditions

Baseline `e2095c0640e17420300c7b20ac5c7387f0342eaa`.
Implementation `e89a43f157ce7e4a9a83d41edba147385333702e`.

## Selection and boundary

On the maintained root pair the baseline already restored scalar projections
(eight fresh generations), Boogie procedure chunks (two), composed state
obligations (one) and resolved call plans (seven). Resolved calls cost
880/723 ms on File/SQLite, but they also check selected graphs and provider
assumptions. Their existing graph key remains intact. A narrower key would
need an independent account of every consumed edge. Static layout checks
with literal queries have little rendering work. Native admission, effect
checks, cleanup, managed regions, solver-dependent mutation branches,
callback refinement and provider resolution remain live. No floating-point
or certificate rule changed.

Record result conditions were generated independently at body, public and
call sites, including after reopening a store. This was the largest observed
repeating uncached pure family across the roots and callback repins. State
conditions additionally repeat after proof loss. The baseline had no
separate timing event for those renders. Savings below use the previous
unconditional rendering sites and the measured candidate requests.

* [Record results](../src/server/record_result.rs) use
  `llmlang-record-result/v1`, language and component registry, family,
  implementation identity, full function row including target and body,
  resolved typed signature, actual contract and rule inputs. Unsigned
  constructors and mutations include the declaration, applicable checked
  layouts and ordered final field projections. Signed callback transforms
  include logical paths, widths, reconstruction mapping, checked Linux
  x86-64 layout closure and resolved pre/postconditions. Current nominal,
  ownership and callback checks precede lookup. The caller supplies the
  live obligation envelope on every use.
* [State rendering](../src/server/state_solver/generation.rs) uses
  `llmlang-record-state-conditions/v1`, language and registry, job kind,
  the complete checked job and transitive structure dependencies. Selected
  word geometry, layout pins, enum and static identities, inherited paths,
  staged writes, rules and observations follow the job. Logical inputs gain
  no verifier-host target. Static compatibility and construction render
  only after any eligible existing proof hit has been considered.
* Only successful scripts, predicate strings and witness symbol maps enter
  the existing local derivation mechanism. Memory holds up to 32 entries
  shared by these shapes. Disk reuse requires the server digest, matching
  identity and integrity check in the same bounded directory (four probes,
  512 KiB per slot). No verdict, provider approval, imported assertion or
  proof evidence is supplied by a generation hit. Solver and certificate
  eligibility remain separate under ADR-039/069.

## Matched measurements

Per store, the maintained builtin, syscalls, stdlib and bootstrap_spg_framing
replay ran 31 requests per build and compared 17 journal entries, selected
identities, 140 source/index files excluding variable run rows, sampled
obligation/context pairs and all non-generation counters. Three stdlib
requests rendered once on cold verification. Three after restart restored
all material. Warm verify and commit already reused the plan. Four hits
were in memory and one on disk. Provider sequence renders stayed 6/63 and
closed sequence renders 51/472. Generation hits/misses changed 547/75 to
552/76 and disk 67/61 to 68/62. Verdict hits/misses stayed 406/73, direct
Z3 starts 80, Boogie batches one, local history rows 156, package rows
and certificate rechecks zero.

| Store | Baseline wall/CPU s | Candidate wall/CPU s | Inclusive result lookup ms | Fresh render ms |
| --- | ---: | ---: | ---: | ---: |
| File | 58.18/46.60 | 59.53/50.71 | 3.398 | 1.079 |
| SQLite | 65.41/52.43 | 64.42/57.91 | 7.065 | 2.091 |

These are single paired request totals under concurrent load. CPU increased
and wall results were mixed. There is no measured overall speedup.

A separate Linux callback replacement replay rendered 3/28 requests per
store. Inclusive lookup took 1.259/1.704 ms and the three renders together
14.4/14.8 microseconds. Hashing and storage can cost more than trivial
rendering. Nine journal rows per build matched except workspace identity
and generation counters, including eight direct Z3 starts and 30 Boogie
batches. The timing stream includes operations outside those journals.
The compatible replacement kept the callback requirement and changed the
implementation proof. An incompatible implementation failed commit and
stale build context failed selection.

The invariant constructor driver compared 13 verifications per build per
store, full check rows including counterexamples, all ordered Z3 query and
context digests and outcomes, and non-generation counters. The result
query digest was `04d0c5fc7975fa7beec042c125bce767aa1e740d507d4c82be07f9bcf30676c5`
at both body and public sites.

| Phase | Fresh result / requests | Fresh state / requests | Z3 |
| --- | ---: | ---: | ---: |
| Cold, damaged or missing derivations with proof loss, changed binary, U32 shape (each) | 1/2 | 2/2 | 4 |
| Warm | 0/0 | 0/0 | 0 |
| Restart | 0/2 | 0/0 | 0 |
| Proof loss, recovery with proof loss, changed prover environment (each) | 0/2 | 0/2 | 4 |
| New nominal pair, wrong result, failed invariant (each) | 1/2 | 1/1 | 3 |

Both invalid drafts failed publication. The nominal cases used distinct
packages with identical compatibility shapes. Target and contract controls
also ran through unified_record_target_repin, unified_record_mutation,
unified_invariant_constructor, exact_state_contract_target,
exact_composed_construction_target and record_layout_size_target.
The shipped decimal fixture on both builds originally stopped at absent
append before reaching the expected absent first_byte. Its isolated negative
probe now supplies shipped append and the exact builtin trap prerequisite.
Both expected missing bindings and all three negative publications passed
on the candidate, plus 64 native inputs per Linux O0/O3 build on both stores.

## Reproduction

Build both revisions as in [the sequence report](implementation-069-sequence-generation.md).
From draft/build/server with absolute binary paths, run the following.
The measurements used the paired replay and compare stages of the first
driver (File CPU 0, SQLite CPU 2). The full driver also runs older sequence
damage and header controls. The callback measurements used record_case and
the comparison below on separately captured journals.

```sh
work=$(mktemp -d)
for store in file sqlite; do
  python3 -Bu tests/verification_condition_generation.py "$base" "$candidate" "$work/roots" "$store" || exit 1
  python3 -Bu tests/verification_record_generation.py "$base" "$candidate" "$work/state" "$store" || exit 1
  python3 -Bu tests/verification_record_repin_generation.py "$base" "$candidate" "$work/repin" "$store" || exit 1
done
python3 -Bu tests/unified_decimal_suffix_e2e.py "$candidate"
```
