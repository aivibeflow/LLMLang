# Contract and termination from a published acyclic scalar SPG

**Registry study ID** `spg-lean-translation`
**Research item** RT-32 · PLAN §2.4 · `PRODUCTION-ACYCLIC-RANK-01`
**Status** c2 met for the declared acyclic production SPG profile
**Outcome** Exact stored-source extraction, checked Lean contract and rank obligations, and ordinary native correspondence over the complete public input domain
**Decision status** No change to production verification or evidence admission
**Historical baseline** `2c4fecc94ca989f2fc2994f4e8e3df7f38f589f0`
**Current applicability reviewed** `5bafb4212cc153cc0f60515436aa6ee1af673a87`, with no relevant maintained source or prior VCG experiment changes
**Evidence type** Ordinary Toolchain, exact package inspection, kernel proofs and finite native comparison

## Question and admitted source

Can one selected production SPG deliver a meaningful functional and
termination check generated from its stored source and call
occurrences? The [protocol](PRODUCTION-ACYCLIC-RANK-01/protocol.json)
and [execution addendum](PRODUCTION-ACYCLIC-RANK-01/execution-addendum.json)
specify the ordinary authoring and publication route, exact source
resolution, a generated rank and two negative checks.

The package is a pure hosted Linux x86-64 scalar function in ordinary
edition 2.5.8.1.1. It accepts I64 input 0 through 2. Its first call
passes the input to an exact increment provider under a required
contract admitting 0 through 2. Its second call passes the first
result to that same implementation pin under a distinct required
contract admitting 1 through 3. The shared provider promises
input plus one on 0 through 4. The caller's provided and public
contracts promise input plus two. The positive case and source
mutation reuse the authored scope in the
[two dependent call study](../RT-33/RT-33-VCG-TWO-CALL-SITES.md).
The [ordinary countdown](RT-32-PRODUCTION-SPG-COUNTDOWN.md) study
reached stored source and checked a modeled decrease, but ordinary
publication remained unsupported there. The current profile supplies
an actually published acyclic production source rather than
general termination coverage.

## Completion evidence

| c2 test | Expected result or falsifier | Observation | Evidence and independent check | Remaining scope |
| --- | --- | --- | --- | --- |
| Resolve, publish and identify the exact production subject | Both selected source occurrences, signature, stored contracts, public binding and native export agree across authoring, committed package and cold import. An unresolved pin, wrong span or unsupported reference publication falsifies the scope. | Ordinary verify returned `VERIFIED`, commit published, and the selected native O3 export built. All seven selected package tables matched MCP. Both selected compatibility obligations appeared in the exported table. Cold import returned the same snapshot and selected graph, reporting `unchecked`. The decoded source and generated legacy query identities also matched both prior archived VCG runs. | [Exact selected SPG, export hashes and new observations](PRODUCTION-ACYCLIC-RANK-01/raw-37.json), [second replay](PRODUCTION-ACYCLIC-RANK-01/raw-91.json) and [independent selection comparisons](PRODUCTION-ACYCLIC-RANK-01/check.py). | Exact comparison covers this profile. Cold import supplies subject identity without transferring verification authority. |
| Generate and kernel-check contract and termination obligations | For all integers in the stated public I64 contract, both exact calls are legal, checked machine addition yields the promised result, each selected occurrence decreases rank, and the selected call relation is well-founded. Loss of either occurrence or inconsistency with the stored authority falsifies the claim. | Lean checked both provider and required refinements, the caller and public contract, strict rank at both occurrences, well-founded call descent and total modeled evaluation. The native O3 result and Lean model both yielded 2, 3 and 4 on inputs 0, 1 and 2. | [Lean definitions](PRODUCTION-ACYCLIC-RANK-01/Acyclic.lean), [source-derived generation](PRODUCTION-ACYCLIC-RANK-01/check.py), [axioms and exact native and Lean values](PRODUCTION-ACYCLIC-RANK-01/raw-37.json). The finite public oracle was declared before measurement. The older native archive supplies a separate replay check. | The kernel proves the generated model. The restricted source decoder, linking observations and native compiler remain correspondence assumptions outside the kernel. |
| Change the exact provider and invalidate an edge rank | Rebind the second call to an implementation adding two while keeping the provided, required, caller and public contracts. It should fail body conformance and produce an independently checked public counterexample. Equal endpoint ranks must fail strict descent. | Ordinary verification rejected the changed provider, mandatory commit refused and the package catalog retained no changed provider package. The modeled public result is 3 at input 0 under the unchanged requirement of 2. Lean accepted the corresponding disproof and refused a module attempting that false equality. The separate equal-rank control reused the exact positive graph. It failed the first edge inequality, and its attempted strict-rank proof was refused. | [Exact provider-refusal and negative kernel diagnostics](PRODUCTION-ACYCLIC-RANK-01/raw-91.json). Both negative modules were generated by the same runner from the same source-derived definitions. | The equal-rank control is a proof-subject mutation. The actual ordinary source stays unchanged and no production rank rule was introduced. |

## Source, model and rank

```mermaid
flowchart LR
    P["Ordinary authored caller and selected provider"] --> S["Verified published package and cold SPG readback"]
    S --> D["Decode two exact call spans, pins, contracts and leaves"]
    D --> E["Lean checked I64 additions and public result"]
    D --> R["Compute longest-path rank for both occurrence edges"]
    R --> W["Check strict decrease and well-founded call relation"]
    E --> N["Compare whole public domain with ordinary native export"]
    D --> V["Changed actual provider and equal-rank controls"]
```

The restricted decoder uses exact stored canonical body bytes, I64
signatures, two half-open source offsets, the named first-result slot,
required contract identities and exact selected implementation hashes.
It compares call edges from published MCP with the stored
`call_compatibility` rows. The model uses signed mathematical integers
with explicit I64 overflow bounds before each addition. Its operational
semantics for this closed grammar are sequential. The proof covers all
values satisfying the public domain, which happens to contain only
three inputs. The finite native observations additionally check that
the actual reference artifact agrees with the generated evaluator
for every admitted input.

Both source occurrences descend from the caller of rank one to a
terminal provider of rank zero. The caller rank is computed from the
exact occurrence list as one plus the maximum callee rank. The stored
leaf body is ordinary straight-line checked arithmetic with no child
calls. Lean checks strict decrease on both occurrence records and
uses the well-founded natural-number measure to establish
well-foundedness of their projected call relation. Total modeled
evaluation on the admitted domain is a separate result. In the
equal-rank control, changing the shared vertex ranks makes both edges
non-decreasing. The first occurrence alone witnesses failure.
This rank records interprocedural descent and gives no bound on host
latency, stack consumption or any general runtime scheduler.

Source extraction, exact table comparison and linkage of the selected
ABI symbol to the public interface are inspected executable
boundaries. The native binary result is a finite check, and the
artifact digest binds each actual run. No general compiler theorem
or deployed Lean admission follows from the check. The [RT-32
pipeline design](RT-32-VERIFIED-SPG-TO-LEAN-PIPELINE.md) separates
those responsibilities. Provider issuer rotation, repeated identical
pins, loops, recursion, indirect dispatch, heap effects and production
admission of Lean evidence remain separate work.

## Reproduction

The [runner](PRODUCTION-ACYCLIC-RANK-01/check.py) checks the prepared
server hash and equality of the selected server, library and Cargo
build inputs against archival source
`a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. It reuses the
earlier Toolchain author, canonical decoder and normal verification
route. A fresh positive package is built through the optimized hosted
C shared route and run directly. Both exact published bodies and
all selected table rows are read back through the package, MCP and
cold import. The Lean definitions and obligations are generated in a
temporary directory. The replayer preserves the generated module hash,
separate kernel refusal outputs, exact native artifacts and tool
identities. No previous binary is relabeled as another run's evidence.

```sh
probe=research/formal-verification/RT-32/PRODUCTION-ACYCLIC-RANK-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$probe/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH" "$LEAN" \
    > "$out/raw-$seed.json" || exit 1
done
python3 -B "$probe/compare.py" "$out/raw-37.json" "$out/raw-91.json"
```

Measurements used Linux 6.18.64, CPython 3.12.14, Rust 1.85.1,
Boogie 3.5.5.0, Z3 4.13.3, .NET 8.0.419 and Lean 4.36.0 at
`611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9`. Each replay includes
two ordinary authored cases, one fresh publication, one cold reimport,
three native observations, 11 audited Lean theorem statements and two
deliberate false-proof refusals. The kernel audit records at most
`propext`, `Classical.choice` and `Quot.sound`. The two model
witness proofs for the changed provider contain no axioms. Runtime
performance was not measured. The flow diagram and finite outputs
represent the categorical evidence directly.

## Quality gates and disposition

| Gate | Assessment |
| --- | --- |
| Q1 · Traceability | Pass. Plan criterion, protocol, addendum, exact source baseline and two case identities are recorded. |
| Q2 · Inspectable method | Pass. The independent source extraction and selection checks, exported table content, Lean source generator and ordinary native observations can be replayed with the pinned tools. |
| Q3 · Evidence classification | Pass. Kernel judgments, ordinary legacy publication, cold-import identity and finite native comparison are separate and scoped. The recorded compilation path does not grant Lean proof authority. |
| Q4 · Falsifiers | Pass for the selected source and rank mutations. A production correspondence theorem, additional graph shapes, separate reviewer adjudication and hosted Mermaid rendering were outside the run. |
| Q5 · Decision boundary | Pass. This satisfies [c2](../../../PLAN.md#24-verified-spg-to-lean-pipeline-rt-32) for one ordinary acyclic profile. It makes no claim about the study's open issuer-admission criterion. |
