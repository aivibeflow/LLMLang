# U147 explicit construction from qualified parent fields

Parent `0d28ec6c82db7cc16a95e4447e5a7a613a44903b`.
[ADR-054](../adr/054-structure-operations-and-object-behavior.md#composition-inheritance-and-specialization)
requires explicit construction or conversion for an independent owned
parent. This implementation uses complete ordered record literals and
qualified scalar reads. No alias is extracted as an owned object.

## Supported route

The ordinary function receives one explicitly typed copyable child by
value, optionally followed by a Boolean guard. It returns a complete
literal of an exact ancestor revision. The test assembles a Positive
record using the existing source spelling, substituting actual declaration
hashes for the two placeholders below.

```text
{ Record_positive {
    base: Record_base { id: child.left.base.id },
    amount: child.other.amount
} }
```

A valid cross-sibling construction is permitted. The new value must
satisfy every applicable destination invariant. A construction using
`child.right.amount` in that same slot fails because the source permits a
negative value. The checker also supports a guard selecting whole literals
or nested record members. It checks both shapes, the selected order of
parents and fields, and each scalar leaf type before proving the guarded
values. There is no new surface syntax or public function clause.

The named body includes the child declaration, occurrence paths and
destination type. Named replay reconstructs it from the signature and
source. The graph records the source and constructed declarations and
the destination type. The server resolves the complete child layout,
including separate base occurrences, before lowering any leaf to a
bounded input. All participating declarations must be copyable, with
static invariant-only contracts and without resource or cleanup duties.

The solver checks satisfiability of the conjunction of the child and
component entry invariants. Each scalar has its own bounded symbol at
its exact physical path. Only input invariants are assumptions. The
destination and each newly constructed component get separate goals.
The solver formula and verification context bind the source premise
digest. Cached rows must match its digest, the destination occurrence,
rule, declaration, type, layout and check boundary. An exact source
path or layout change cannot reuse a sibling receipt.

## Focused evidence

Seven library tests, five server tests and all five HTTP MCP scripts passed.
The new script ran four unchecked Linux native harnesses.

From `draft/build/library` run with `CARGO_PROFILE_DEV_DEBUG=0`

```sh
cargo test --locked --lib -- named_function_text::parent_record
```

From `draft/build/server` use the same profile

```sh
cargo build --locked --features unified-conformance --bin llmlang-server
cargo test --locked --features unified-conformance --lib -- state_solver::projected_receipts record_mutation::evidence
for test in unified_explicit_parent unified_parent_record unified_component_joins_e2e unified_multiple_parents unified_nested_failure
do
    python3 -B tests/"$test".py target/debug/llmlang-server || exit 1
done
```

The new HTTP MCP script publishes one package, imports a clean Git
checkout on File and SQLite and reauthors seven named constructors.
Each store checks 13 destination obligations, recomputes BodyHash and
ImplHash and checks dependency edges. Three negative programs per store
supply solver witnesses for an invalid parent, invalid nested base and
invalid else arm. Each fails commit. Additional controls reject implicit
conversion, a bare parent result, shared input in this by-value profile,
borrowing an initializer, missing or ambiguous paths, incorrect nominal
revisions, duplicate or reordered fields, wrong scalar type and noncopyable
input. The library tests exercise forged pins and paths and a renamed
parameter. The server test mutates source and destination receipt premises.

| Source | Implementation hash |
| --- | --- |
| fromleft | `db8ae29875f8e225ade0dda092739fa0d9fd228eed5fddb0dc179c7f91186566` |
| fromother | `cd677c4f410dcb6ee26a52e9b6353c5b5c4f6a3dd7a4d61748037fcba95f8750` |
| guarded | `8c17ce6476ce35f615ed7be2c33495b3e4acc051eac0692a32c48e69abdae088` |
| nested | `172e012e420ac8a30d499a651a490d5d03e8b8b21369b04fd657d493106aa5fc` |

Linux x86-64 O0/O3 harnesses compare the three physical base ids,
both guard outcomes and an independently modified result with expected
values. The harness composes the factory and constructor as native
calls. These observations are unchecked. The existing nested fallible
factory regression exercises a separate supported LLMLang call path.
A call expression inside a projected scalar initializer remains refused.
The current initializer-call representation covers a pinned staged
factory, and the whole-record tail route requires a result matching
an input type. Neither supplies a typed call-result place and proof
obligation for arbitrary nested reads. This work adds no public
signed, nested or input-field mapping, ownership conversion, destructor,
foreign authority, edition adoption, Darwin execution or full matrix.
