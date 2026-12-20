# RT-01 — T42 operational trace for two exact typed copy bodies

[T42](../../../agent-test-tasks/examples/T42-range-copy.md) asks for a Lean source theorem over the exact typed subject and its ordered memory observations. The [typed copy replay](RT-01-T42-TYPED-COPY-REPLAY.md) publishes a checked-signature function and adapter, compares guarded native observations and proves a pointer-walk abstraction. That abstraction indexes iterations using the original pointers. This study separately interprets the loop as forward recursion over the current two cursors. It tests the connection between the archived bodies, their guard and update order, and the reference proof. The distinction matters because a borrowed-frame proof must account for every temporary access, and the last byte can be representable even when moving one more byte would overflow.

## Exact model inputs

The checker reads both full stored bodies from the preceding Toolchain receipt. It requires the archived signature with a writable destination, a read-only source and a U64 count. A small token matcher recognizes the complete body pattern and binds either a direct byte store or the exact one-byte shifted-store control to the operational function. It recognizes the initial cursor assignments, the positive loop guard, the single byte load and store, the decrement and the guarded pair of pointer advances. It emits [Lean subjects](T42-OPERATIONAL-COPY-01/Subject.lean) with the Implementation and contract identifiers in source comments. These annotations and the [machine receipt](T42-OPERATIONAL-COPY-01/evidence.json) make the interpretation auditable. The matcher is a source-specific adapter written for these two subjects. It has no theorem of correctness for the Toolchain's general parser or typed SPG lowering.

```mermaid
flowchart LR
    A["Archived typed body, signature and premise"] --> M["Match complete supported token sequence"]
    M --> L["Instantiate forward cursor semantics"]
    M -. "Unsupported sequence" .-> U["Refuse to generate a theorem"]
    L --> C["Lean checks ordered trace and memory against the reference"]
    A --> N["Fresh native replay with buffer and guard controls"]
    C --> R["Compare the exact source subjects and premises"]
    N --> R
```

The forward model performs the actual ordered pair of mathematical read and write observations. It makes no accesses or increments for the empty path. It also performs no cursor increment after the last copy. For an admitted nonzero count the final cursors therefore denote the last accessed bytes. The separate reference accumulates prefixes in index order. A Lean lemma exposes the reference's first access pair; induction equates the remainder with the forward loop. The proof compares full mathematical memory and every access, for any natural count. The fixed-width interpretation further requires the count and calculated endpoints to be representable, along with the stable, disjoint borrowed ranges in the assignment.

## Checks and limitations

| Subject or intervention | Result |
| --- | --- |
| Direct store | Exact ordered trace agrees with the reference. The kernel checks the entry-state contents, every read and write frame, unchanged memory outside the destination, final cursors and the bounded decrement. |
| Empty and nonempty witnesses | The empty loop keeps both cursors and memory and records no accesses. A one-byte disjoint case copies a distinct nonzero value. |
| Shifted store | A direct Lean witness retains an expected byte value while writing outside the designated destination. It refutes the frame without relying on a difference in final byte values. |
| Five source changes | The matcher refuses an inclusive zero guard, a non-unit decrement, a changed input increment, exchanged pointer updates and a changed read source. A CRLF-only spelling is admitted by the narrow matcher. |
| Fresh native rerun | The earlier source, subject, proof and categorical native results reproduced, including the Linux guard-page failure for the shifted store. Two fresh unoptimized ELF digests differed from the archive. |

The [operational proof](T42-OPERATIONAL-COPY-01/Operational.lean) uses the standard Lean axioms displayed in the receipt. The matcher refuses unrecognized programs even when they may be semantically equivalent. Those refusals bound the exact translation admitted to the proof. This check supplies a source-specific interpretation and independently checked trace equality. It leaves correctness of the matcher relative to LLMLang's complete parser and semantics, correspondence to compiled machine accesses, and the validity of concrete borrowed pointers as separate premises. The production server retained its `unsafe_source` assumption. No draft change, general verifier support or live agent qualification follows.

The [organizer-control replay](RT-01-T42-ORGANIZER-CONTROLS.md) qualifies all ten public rows, including adjacent disjoint windows, two observed but restored guard writes, and a real immediate-return body with a different evidence binding.

## Reproduce

Use CPython 3.12.14 and Lean 4.36.0. The [runner](T42-OPERATIONAL-COPY-01/run.py) checks both Lean modules and generates the exact proof source. Hash seeds 37 and 91 reproduced the generated file and receipt. The earlier native replay was also run with the locked Toolchain, GCC 14.2.0 and the command in its [reproduction section](RT-01-T42-TYPED-COPY-REPLAY.md#reproduce). The diagram was checked against the runner. Hosted rendering was not exercised. The observed results are theorem checks and categorical reflections of the archived and rerun trials.

```sh
fixture=research/language-design/RT-01/T42-OPERATIONAL-COPY-01
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LEAN" \
  --generated /tmp/t42-operational-subject.lean > /tmp/t42-operational.json
cmp "$fixture/Subject.lean" /tmp/t42-operational-subject.lean
cmp "$fixture/evidence.json" /tmp/t42-operational.json
```
