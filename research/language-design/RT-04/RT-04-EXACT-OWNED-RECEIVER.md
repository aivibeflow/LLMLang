# RT-04 — Exact-layout invariant at a private by-value receiver

- **Registry study** — `type-provider-composition`, criterion `c2`
- **Local ID** — `RT04-EXACT-OWNED-RECEIVER-01`
- **Baseline** — `489f4f227125481d5ae194185a82c8ef04a6b109`
- **Evidence** — Ordinary v16 authoring, exact layout and type readback, state observation proof, publication and native scalar results
- **Outcome** — Verified observations across two layouts and two providers, with a definite limit on the matched move-only route
- **Decision status** — Exploratory
- **Updated** — 2026-12-20

## Question and workload

The [v15 static receiver comparison](RT-04-STATIC-OWNED-PROVIDERS.md)
verified flat move-only and embedded copyable receiver mutations. Its
direct authored conversion into a distinct nominal post-state remained
unsupported. The [managed receiver](RT-04-MANAGED-RECEIVER-HANDOFF.md)
uses runtime checks and typed branded handles instead. This experiment
tests another maintained route. A v16 exact-layout function can take
an explicit owned argument to a private scalar observation whose
caller constructs the record and checks its invariant. The experiment
checks what remains exact when the record layout and private provider
change.

The logical `Pair` consists of U16 fields `left` and `right`, and
an invariant that both are positive. Its two exact layout selections
hold the same logical declaration and invariant. Both have four
bytes, alignment two and field offsets zero and two. The host layout
uses the default host order. The network layout marks both U16 fields
as network order. They have distinct layout and type hashes. This
study reads the exact persisted layout descriptor and observes
logical scalar values. It does not inspect the in-memory bytes.

The private observation takes an explicitly named by-value parameter
`receiver`. The scalar wrapper creates a complete literal with
left `0x1234` and right `0x4321`, then calls the exact private
implementation with its exact required function contract. Two
immutable versions publish the public scalar entry. The second
compares and replaces the first binding with a wrapper selecting
the right-hand observer. Its type and whole-record invariant stay
fixed within each layout lane. The observation footprint moves
from the single left field to the single right field.

```mermaid
flowchart LR
    A["One logical Pair and two-field invariant"] --> H["Host-order exact type"]
    A --> N["Network-order exact type"]
    H --> L["Private by-value left observer"]
    N --> L
    L --> V["Verify and publish scalar wrapper"]
    V --> R["Rebind wrapper to exact right observer"]
    R --> P["Verify changed read footprint and run both versions"]
    A --> M["Try matching move-only declaration"]
    M --> F["Refuse unmodeled invariant-bearing call"]
    L --> X["Change only the unread right field to zero"]
    X --> Y["Reject whole-record invariant at observation"]
```

The provider rebind is the public scalar binding. The selected
observer remains private in both versions. Its exact type, contract,
call and proof role stay independently inspectable.

## Checked observations

| Comparison | Ordinary result | Scope |
| --- | --- | --- |
| Host exact type, providers one and two | Both versions verify and publish. Exact observations read `left` and `right`, with native results 4,660 and 17,185. | One logical declaration and exact host-order layout. |
| Network exact type, providers one and two | Both versions verify and publish with the same footprints and logical results. | Exact network-order layout and distinct type. |
| Change only the unread right field under the left provider | Commit fails with `state-invariant-on-observation`; the checked state is left 4,660 and right zero. | Both layout lanes. The observation still reads only `left`, so the refused condition is independent of the would-be scalar output. |
| Pair literal and private observer on different exact layouts | Ordinary authoring fails with `ValidationFailed` and “exact field operations require an admitted state and cleanup model”. | The opposite-layout observer alone authors successfully, with its exact alternate type in the signature. |
| Same invariant and full valid literal with move-only copy policy | Ordinary authoring of the call fails with the same model diagnostic. | The separate move-only record and private observer author successfully. The persisted logical declaration changes only the copy policy; its structure identity changes as required. |
| Reserved `self` on the exact observer | Ordinary authoring rejects it with “exact field operations require a regular synchronous Linux x86-64 function”. | The regular explicit owned parameter is the accepted exact form. No implicit receiver syntax is assumed. |

The [source guard for exact ordinary functions](https://github.com/aivibeflow/LLMLang/blob/489f4f227125481d5ae194185a82c8ef04a6b109/draft/src/server/lib.rs#L1353)
explicitly rejects a parameter named `self` in the v16 exact body
route. The [state construction model](https://github.com/aivibeflow/LLMLang/blob/489f4f227125481d5ae194185a82c8ef04a6b109/draft/src/server/state_verification.rs#L169)
requires copyable records in the closed exact literal path. These
source checks and the matched ordinary refusals identify the current
profile boundary. The shared generic authoring diagnostic by itself
does not distinguish all possible unsupported cases.

## Method and evidence

The [preregistration](EXACT-OWNED-RECEIVER-01/protocol.json) and
[canonical bodies](EXACT-OWNED-RECEIVER-01/bodies.json) fix the
positive representations and the rejected controls. The
[runner](EXACT-OWNED-RECEIVER-01/check.py) reads the actual stored
structure declarations, types, layout descriptors and private function
signatures. It collects the ordinary verifier's exact observation
proof and independently loads the public scalar ABI from a fresh
package import. Each of two replays builds two versions for each
layout at O0 and O3, giving sixteen native calls in total. Each
build reports `unchecked` and remains separate from the ordinary
verified source obligation. No timing measurements were taken.

The [seed 37](EXACT-OWNED-RECEIVER-01/replay-37.json) and
[seed 91](EXACT-OWNED-RECEIVER-01/replay-91.json) records retain
the exact versions and ELF identities. Both agree on the checked
state, call pins, read footprints, observed scalar values and
refusals. The [independent audit](EXACT-OWNED-RECEIVER-01/audit.py)
derives the expected values from the original hexadecimal inputs,
checks the denied invariant's selected layout and unchanged left
observation, and compares the persisted logical declarations and
representation metadata. Its [result](EXACT-OWNED-RECEIVER-01/audit.json)
preserves the distinct selected type and layout identities.

Use Linux x86-64, Rust 1.85.1 and the prepared ordinary server built
from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`. The runner checks
the server digest and the versioned ordinary fixture inputs.

```sh
study=research/language-design/RT-04/EXACT-OWNED-RECEIVER-01
out="$(mktemp -d)"
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER_RESEARCH"     > "$out/$seed.json" || exit 1
done
python3 -B "$study/audit.py" "$out/37.json" "$out/91.json" |
  cmp "$study/audit.json" -
```

## Remaining criterion

This is a positive comparison for exact by-value delivery of a
copyable invariant-bearing record and an exact negative result for
the matching move-only route. The observation proof explains which
field is read at the selected call, with neither general callable
effect inference nor a verified transfer of unique ownership through
a nominal post-state. The [Stage 5 criterion](../../research-management/registry/stage-5.json)
retains those two obligations. An ordinary noncopy exact construction
and call verifier would need to preserve the selected layout and
state rules together with a move and any cleanup obligation. The
experiment adopts no new rule under [ADR-026](../../../draft/adr/026-structure-contracts-and-invariant-verification.md)
or [ADR-052](../../../draft/adr/052-ownership-and-memory-model.md).
Local links and evidence were checked. Hosted Mermaid rendering and
independent human review remain pending.
