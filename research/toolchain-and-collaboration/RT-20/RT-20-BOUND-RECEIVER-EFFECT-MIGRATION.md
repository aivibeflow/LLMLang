# RT-20 — Migrate a bound receiver after a provider starts blocking

- **Registry study:** `verified-caller-migration`, criterion c3.
- **Experiment:** BOUND-RECEIVER-EFFECT-MIGRATION-01.
- **Status:** Executed for two genuine provider versions, one rejected dependency edit and two published consumer routes.
- **Baseline:** `fc6035976d5ed00f8f2381864bd3c953780fc447`.
- **Evidence:** Ordinary provider binding, authoring refusal, exact call rows and linked native artifacts.
- **Decision status:** No policy change requested.

## Problem and hypotheses

Changing a dependency version can select a new implementation for an
unchanged local bound method. The replacement can preserve the receiver,
signature and required contract while introducing a blocking effect.
This experiment asks whether that effect reaches the existing inline
coroutine caller and whether an explicit offload preserves the intended
behavior under the new binding.

The [preregistration](BOUND-RECEIVER-EFFECT-MIGRATION-01/protocol.json)
fixes two provider versions, the dependency edit, the corrected
placement and the exact expected results. The claim fails if the
provider change stays invisible in the ordinary call graph, the
dependency-only inline edit is admitted, the refusal mutates the
existing workspace, or the native observations disagree.

## Prior art and alternatives

The [guarded split](RT-20-VERIFIED-GUARDED-CALLER-SPLIT.md) changes
an exact scalar branch provider and its required function contract.
The [projected state caller migration](RT-20-PROJECTED-STATE-CALLER-MIGRATION.md)
changes a projected exclusive call and its enclosing state proof.
The [maintained associated operation fixture](../../../draft/build/server/tests/associated_operations_target.py)
already compares bound associations and rejects a blocking bound
operation in one selected edition. The new comparison changes a
genuinely published dependency, reaches the ordinary authoring gate
from an existing caller workspace, and checks the exact previously
accepted snapshot after refusal.

Retaining inline execution would retain the previous scheduling
assumption. Explicit offload instead moves the new blocking work to
a host worker. It adds a real scheduling and result boundary, and
requires inspecting the exact selected method rather than classifying
the unchanged bound source alone.

## Formal model and assumptions

Provider 1 binds `Entry.read` to a local read of value 7.
Provider 2 preserves the record, signature, public interface and empty
required contract. Its rebind selects another method implementation,
which calls a helper using the ordinary hosted thread spawn and join
operations to return 23. The revised binding is created through an
authorized compare with the exact former implementation.

The baseline consumer constructs `Entry`, uses `bind_method` and
invokes that local value with `call_bound` directly inside an async
worker. The negative case opens the exact baseline and changes only
the dependency pin and consumer binding version. In the corrected
consumer, the identical bound expression runs inside a synchronous
helper invoked through ordinary `task_offload_i64`. The surrounding
Pair fixture reports the selected value as its process exit only when
the independent sibling also returns 17. The expected exits are 7 and
23. Thread timing and arbitrary scheduler interleavings are outside
this comparison.

```mermaid
flowchart LR
    A["Provider 1 selects local read"] --> W["Inline async bound caller"]
    W --> R["Publish and observe 7"]
    B["Provider 2 selects host join"] --> C["Try dependency-only repin"]
    C --> F["Reject effect path before committing the edit"]
    B --> O["Move the same bound expression to explicit offload"]
    O --> S["Publish and observe 23"]
```

The dynamic aspect here is a local value produced by binding a named
operation from a selected dependency. The scope closes that fixture's
one observed binding. It gives no completeness result for arbitrary
callback values.

## Observations

| Case | Ordinary result | Effect and scope evidence | Native observation |
| --- | --- | --- | --- |
| Original selected reader | Published | Bound call pins provider 1 | Exit 7 with sibling 17 |
| Change dependency version, retain inline caller | `ValidationFailed` | Exact blocking chain reported, complete workspace view unchanged | No changed artifact |
| Select provider 2 through explicit offload | Published | Bound expression preserved in the synchronous worker | Exit 23 with sibling 17 |

Both accepted consumers report `ASSUMPTIONS_RECORDED`. The ordinary
builds report `unchecked`. Each accepted package includes one
`call_compatibility` subject for the bound method. The independent
comparison reads the provider binding from the exported files,
checks its exact implementation and required contract in the consumer
SPG, and recomputes the obligation hash from the retained context
digest and subject. The subjects and context hashes differ between
the two accepted cases. Neither subject has a recorded verification
run. Their exact call correspondence and bounded native behavior
remain distinct from generic caller proof.

### Rejected case

The repin is refused before updating the opened revision. The
diagnostic identifies the selected transitive path
`Entry::read → join_worker → builtin::thread_join_i64` under
`thread_block`. The complete earlier workspace view stays at
revision zero. A second ordinary read still recovers the previously
published consumer and its original exact call. No gate is altered
for the allowed migration.

## Reproduction and limitations

Use Linux x86-64, CPython 3.12.14, Rust 1.85.1 and the pinned
ordinary Toolchain from `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`.
The [runner](BOUND-RECEIVER-EFFECT-MIGRATION-01/check.py) pins the
prepared server, maintained associated method helpers and ordinary
hosted builtin fixture. The [canonical bodies](BOUND-RECEIVER-EFFECT-MIGRATION-01/bodies.json)
retain the exact source text. The
[seed 37](BOUND-RECEIVER-EFFECT-MIGRATION-01/replay-37.json) and
[seed 91](BOUND-RECEIVER-EFFECT-MIGRATION-01/replay-91.json) receipts
agree on source, package and call identities, result counts and
native observations. Their whole ELF digests differ and are retained.
The cause of that byte variation was not investigated. The independent
[comparison](BOUND-RECEIVER-EFFECT-MIGRATION-01/compare.py) recreates the
[scoped summary](BOUND-RECEIVER-EFFECT-MIGRATION-01/evidence.json).

```sh
study=research/toolchain-and-collaboration/RT-20/BOUND-RECEIVER-EFFECT-MIGRATION-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" --server "$LLMLANG_SERVER_RESEARCH" > "$out/$seed.json" || exit 1
done
python3 -B "$study/compare.py" "$out/37.json" "$out/91.json" | cmp "$study/evidence.json" -
```

The table and flow diagram convey the exact categorical and native
observations directly. This experiment does not measure latency.
Hosted diagram rendering and separate human review remain pending.

## Decision boundary and traceability

[ADR-029](../../../draft/adr/029-caller-scoped-verification-obligations.md)
places caller compatibility in its exact context. The selected binding,
transitive effect path and publication disposition advance one ordinary
indirect caller case of criterion c3. The criterion remains open for
complete dynamic call discovery and applicable verification evidence at
each site. Criterion c4 still needs the complete plan-aware workflow
with ordinary Git integration.
[PLAN §7.7](../../../PLAN.md#77-llm-patch-planning-caller-migration-hash-propagation-and-verified-commit-rt-20) · [Stage 7 registry](../../research-management/registry/stage-7.json)
