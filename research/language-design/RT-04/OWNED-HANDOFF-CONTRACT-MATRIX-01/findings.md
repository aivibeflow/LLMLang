# RT-04 ordinary owned handoff contract matrix

**Registry study** `type-provider-composition/c2` · **Experiment** `RT04-OWNED-HANDOFF-CONTRACT-MATRIX-01`

**Outcome** Partial. The ordinary Toolchain distinguishes receiver effects and exact caller types. Direct owned transfer with either structure contract remains unsupported.

**Decision status** Exploratory under [ADR-026](../../../../draft/adr/026-structure-contracts-and-invariant-verification.md) and [ADR-052](../../../../draft/adr/052-ownership-and-memory-model.md).

**Source baseline** [main at 153976c60f209f761da543f3a8b7e3e3760287f9](https://github.com/aivibeflow/LLMLang/commit/153976c60f209f761da543f3a8b7e3e3760287f9).

## Scope and prior evidence

The [Stage 5 criterion](../../../research-management/registry/stage-5.json)
asks for an invariant-bearing owned record with an explicit receiver and a
comparison of admission, inferred effects, ownership transfer and typestate
across representations and provider changes. At the baseline it is open.
The [historical #1090 head](https://github.com/aivibeflow/LLMLang/commit/b617cd30bd2c407cb17679585d8855d7b9f540eb)
and main have byte-identical Stage 5 registry entries, RT-04 paths and relevant
server and library paths. The historical head is outside main's ancestry.

The [historical receiver comparison](../RT-04-OWNED-RECEIVER-PROVIDERS.md)
already contrasts a combined contracted refusal with a typed-only transfer.
The [exact-layout receiver](../RT-04-EXACT-OWNED-RECEIVER.md) covers a private
copyable observer. The [rebinding study](../RT-04-OWNED-PROVIDER-REBIND.md)
already shows that an old exact pin survives a public rebind and observes
verified, transitive footprints on an exclusive receiver. The
[managed prepare-and-retain study](../RT-04-MANAGED-PREPARE-RETAIN.md) uses
separate candidate admission. Here the new comparison isolates each
contract, contrasts the by-value body with a nullary function that constructs
the identical destination, and moves the public binding across nominal
receiver types before testing exact calls in both directions.

## Protocol and method

The [initial publication](https://github.com/aivibeflow/LLMLang/commit/f45fff29838f77d5a807f9dfc3c17c9e972c10dc)
fixed the matrix and body templates. The [matrix freeze](https://github.com/aivibeflow/LLMLang/commit/caea497abdbb04aa79c143f4711c3cc1613bb7f3)
added the matched factories and froze the runner and initial oracle.
After the first run falsified the expected public rebind refusal, the
[exact-call follow-up](https://github.com/aivibeflow/LLMLang/commit/3be83e78f8a595b7229898ed4bc89559aa9d5d2e)
froze the matched and crossed receivers. Each execution was gated on
`git ls-remote` returning the full freeze SHA from the isolated branch.
The original protocol and prediction remain in history. The subsequent
audit reflects the falsified prediction and corrects the expected
destination-only compatibility status from `NO_OBLIGATIONS` to
`VERIFIED`. The second observation set comes from its own prior publication.
The raw matrix and follow-up preserve the exact inputs and responses.

The compact move-only records have `phase` and `credit` fields. The extended
records add an I64 sentinel with value 31. Each representation has nominally
distinct `Open` and `Sealed` declarations. At operation exit, both invariants
require `0 ≤ credit ≤ 9`. The `Open` phase range is 0 through 1 and
`Sealed` requires phase 1. A nullary constructor starts with phase 0 and
credit 7. The first explicit exclusive receiver sets phase to 1. Its
replacement adds a credit self-assignment. For this fixture both versions
preserve the same credit and resulting phase. The replacement adds one
source read and one ordered write to the state footprint.

```mermaid
flowchart LR
    A["Publish Open receiver v1"] --> B["Rebind to Open receiver v2"]
    B --> C["Try Open-by-value to Sealed"]
    C --> D["Compare no, source, destination and both contracts"]
    D --> E["Match constant and invalid bodies against nullary factories"]
    B --> F["Rebind same public interface to Sealed"]
    F --> G["Pin old Open or new Sealed in an exact caller"]
    G --> H["Compare matched and crossed receiver types"]
```

The top path isolates ownership and structure obligations by changing one
contract attachment or the presence of an owned input. The lower path keeps
the public interface identity fixed while changing the receiver selected by
its binding. The exact caller names an implementation and a required
function contract explicitly.

## Results

All 16 baseline and same-type replacement publications completed. In the
two masks carrying the `Open` contract, the first provider's state report
read no fields and wrote `phase`. The replacement read `credit` and wrote
`credit, phase` in order. For the destination-only mask the report verifies
the compatibility of the declared `Sealed` contract at baseline and after
rebind. Neither receiver has a structure mutation proof in that mask.

| Contract on an owned transfer | Projected credit | Constant credit | Invalid phase | Matched nullary destination controls |
| --- | --- | --- | --- | --- |
| Neither | Published, native phase 1 | Published, native phase 1 | Published, native phase 0 | Outside this mask |
| `Open` only | Unsupported, exact `Open` obligation | Same | Same | Outside this mask |
| `Sealed` only | Unsupported, exact `Sealed` obligation | Same | Same | Valid published, invalid rejected |
| Both | Unsupported, one obligation on each exact record | Same | Same | Valid published, invalid rejected |

Both layouts produced the same dispositions. All 24 transfer candidates
authored. All 18 with structure contracts failed publication because the
required checks were `UNSUPPORTED`. Across those refusals the two
single-contract masks each contribute six unsupported obligations, and the
both-contract mask contributes twelve. The four valid nullary factories
published and the four invalid factories failed with a construction
invariant counterexample at phase 0 and credit 7. The extended witnesses also
retain sentinel 31. The constant and invalid factory bodies are identical
to their by-value counterparts. In the source-only mask even the constant
body with an unused owner had one unsupported `Open` obligation.
Each refusal left the previous published package bytes intact, without
a candidate directory.

All six published transfers without structure contracts built from a fresh
import and ran at O0. The four valid bodies yielded phase 1 and credit 7.
The two deliberately invalid bodies yielded phase 0 and credit 7. The
compact and extended records were 16 and 24 bytes, respectively, with
sentinel 31 in the extended representation. A generated Rust consumer of
each projected-transfer archive received `E0382` for using the moved
`Open` again and `E0308` for offering the returned `Sealed` to the
`Open` receiver. These native observations establish move and nominal
type behavior on the published type-only route. Its ordinary source
status was `NO_OBLIGATIONS` and its native build status was `unchecked`.

The two original crossed public bindings also published with
`NO_OBLIGATIONS`, falsifying the predicted public binding refusal.
The four follow-up rebinds in the none and both masks preserved the
public interface hash and changed the implementation hash. The matched
exact callers used either the old or the new provider from that same
snapshot.

| Follow-up exact caller | Neither contract | Both contracts |
| --- | --- | --- |
| `Open → Open` and `Sealed → Sealed` | Four published and built | Four verified, published and built |
| `Open → Sealed` and `Sealed → Open` | Four published as `NO_OBLIGATIONS`, then failed build with Rust `E0308` | Four authored, then failed publication as `UNSUPPORTED` with both record obligations |

For matched contracted callers, the exit checks cite the selected exact
implementation and the required contract. The retained `Open → Open`
call reads `credit` and writes `credit, phase`; the new
`Sealed → Sealed` call has an empty read footprint and writes `phase`.
The four cross-type compiler failures name the expected mutable reference
with the exact callee's record identity. Thus the public binding can
publish a changed receiver under a shared function contract. Contracted crossed calls were blocked at publication because their
contract checks were unsupported. Rust directly diagnosed the nominal
type mismatch only for the uncontracted crossed cases. The follow-up built
eight archives and did not execute those separate wrapper exports.

## Interpretation and remaining test

The [obligation discovery](https://github.com/aivibeflow/LLMLang/blob/153976c60f209f761da543f3a8b7e3e3760287f9/draft/src/server/verification_report.rs#L9)
collects structure checks from the function signature and source.
The [ordinary extractor](https://github.com/aivibeflow/LLMLang/blob/153976c60f209f761da543f3a8b7e3e3760287f9/draft/src/server/state_verification.rs#L260)
requires a single exact record for the simple extraction path, so it
cannot discharge the two exact-record checks in the both-contract body.
The source-only signature's result does not match the contracted source
record, and an owned by-value parameter is outside the explicit exclusive
mutation and shared projection forms. With only a destination rule, the
[construction path](https://github.com/aivibeflow/LLMLang/blob/153976c60f209f761da543f3a8b7e3e3760287f9/draft/src/server/state_verification.rs#L919)
requires [scalar parameters](https://github.com/aivibeflow/LLMLang/blob/153976c60f209f761da543f3a8b7e3e3760287f9/draft/src/server/state_verification.rs#L1164).
An owned formal parameter fails that condition even if the literal uses
only constants. The nullary matched controls separate this limitation
from solver rejection of a false result invariant.

The measured effects are ordered state footprints. General inferred
callable effect rows, dynamic dispatch, nested move-only records and
cleanup-bearing transfer remain outside this fixture. Criterion c2 stays
open for the composed guarantee. The direct follow-up for a maintained
profile that admits the owned formal parameter is to repeat this mask
matrix and require a checked nominal `Open → Sealed` transfer, the
independent invalid-phase refusal, and preserved state and ownership
across the exact provider change. No language implementation or normative
document changes are part of this study.

## Reproduction and independent checks

The server was built from unmodified source with
`cargo build --locked --manifest-path draft/build/server/Cargo.toml`.
The observed executable SHA-256 is
`96a069f4bd78a687fe9c5eb7b0aae29076855731e11b151084792b9fb294f4d3`.
The host was Linux x86-64 with Rust 1.85.1, Cargo 1.85.1, Boogie 3.5.5.0
and Z3 4.13.3. The state reports identify Z3 4.13.3. Both studies used
ordinary daemon HTTP MCP and separate author and import state directories.

The [matrix receipt](matrix-raw.json.gz) has 50 rows and 212 tool calls.
The [follow-up receipt](exact-raw.json.gz) has 8 setup rows, 4 public
rebind rows, and 16 exact-call rows, with 136 tool calls in total. The
[separate matrix audit](matrix-audit.json) reconstructs expected native
values, effects, parent snapshots and matching obligation owners from
raw requests and responses. It refused five mutations for missing rows,
duplicates, changed verdicts, wrong parent snapshots and wrong obligation
subjects. The [separate exact audit](exact-audit.json) reconstructs the
callee and required contract from the published binding and raw caller
body, then checks the two refusal gates and the recorded footprints.
Both audits share the maintained recording API and raw inputs. Neither
requires the runners' computed summaries. There was no external reviewer.

For a new run use isolated worktrees at the matrix freeze and the exact-call
freeze respectively, with the ordinary `BOOGIE` and `Z3` environment
and a server built at the named source baseline. Run the following from
the corresponding frozen checkout. Use a separate output path for each.

```sh
d=research/language-design/RT-04/OWNED-HANDOFF-CONTRACT-MATRIX-01
# At the matrix freeze.
python3 -B "$d/check.py" --server "$LLMLANG_SERVER_RESEARCH" --output /workspace/matrix-replay.json.gz
# At the exact-call freeze.
python3 -B "$d/exact_followup.py" --server "$LLMLANG_SERVER_RESEARCH" --output /workspace/exact-replay.json.gz
# At the findings revision, verify the archived receipts.
python3 -B "$d/audit.py" "$d/matrix-raw.json.gz" | cmp "$d/matrix-audit.json" -
python3 -B "$d/exact_audit.py" "$d/exact-raw.json.gz" | cmp "$d/exact-audit.json" -
```

The question, prospective controls, ordinary entry points, raw attempts
and independent arithmetic and subject reconstruction were checked.
The study records the falsified source and publication predictions.
There are no participant outcomes or timing claims. Hosted rendering
and independent human review were outside this run.

The transition checker retained the existing obligations and counted zero
new criterion verdicts. The registry comparison against main reports this
branch-only findings file as an unassigned new report. This isolated
delivery intentionally leaves the shared registry and indexes untouched.
