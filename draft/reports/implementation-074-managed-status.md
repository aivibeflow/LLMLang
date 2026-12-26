# 0010 guarded publication and status verification

Base `bb55e893d6d021077f8622984c0dee41962c9f25`. The
[current Linux CLI](implementation-074-balance-current.md), its dependencies,
contracts and historical managed packages are unchanged. All new publications
below are isolated test fixtures on unified 2.5.8.1.1.

## Admitted and checked

[ADR-054](../adr/054-structure-operations-and-object-behavior.md) specifies
a synchronous, one-I64-parameter guarded variant of static publication.
The new reader consumes the entire guard, admission match and exclusive
edit. The AST retains bounds, domain, ordered nested literals, physical
mapping, and ordered writes. The one input, local handle, draft and request
are distinct positions with their spellings preserved in canonical text.
A failed range check returns false before admission. None returns false.
Only Some can lend the handle exclusively, for exactly one synchronous
update. No alias, reentry, suspension, nested edit, read or escape is
expressible in this path.

The fixture uses the [managed generator](../examples/0010-balance-transfer/managed.py)
with the guarded declarations, exact logical record pins in place of
authoring aliases, explicit Linux layout selection and the original eight
domain rules. Every nested layout must agree with its selected declaration,
member order and host byte order. This path requires unattached copyable
records with I64 leaves. Source publication uses the existing managed
checker and runtime lowerer. The scalar verification view can use the
guard only alongside its managed proof job, never as an effect summary.
Neither native emission nor a scalar caller receives that substitution.

From 100 and 50 with an empty journal, for every integer amount 1 through
100, the prover checks three admission invariants, both intermediate I64
operations, then three invariants and five transitions at transaction
commit. These include nonnegative balances, matching debit and credit,
one entry, both deltas and total conservation. The function body and
refinement establish the original Boolean guarantee. The guard's refusal
path creates no region. The successful arm cannot require rollback under
the static premises. Runtime admission, checked arithmetic, validation
and synchronization still execute.

The same package independently verifies the exact conditional
`let initial_status = if ...` from the U64 transfer through the existing
scalar path. The public predicate covers zero (2), insufficient funds
(1), destination overflow (3) and readiness (0), in that priority order.
Readiness alone says nothing about publication.

| Fixture identity | SHA-256 |
|---|---|
| VersionHash | `f100b96693fbb07ed5346e2254e243cedddf7a420b6e9f32022493e9455d5f8b` |
| Guarded transfer ImplHash | `ae49ab54cac5a89590328e6bacfea972f941a7f810992dbc9f0f0042d8980a1e` |
| Guarded transfer BodyHash | `7a3e996e4f1e6c8c4894cfba41f91392d140c1dcb05e00bbe4d55ff1c02f7846` |
| Domain | `468d9a62d94b798664ee2fadb09b7f98542b88db768642da20f2a7e5d21515b4` |
| Ledger type | `817f1d213a3b868a277bdfc0d6ee81c112c382320d6cb6cd92aebc76171fb36f` |
| Ledger layout | `016eefbf05a84387306f193bd609e6379c77b7afee2b9ea66d7a448d94747378` |
| Preflight ImplHash | `89d7f7e8de79462da6f56b96c2fed5f7daab68b1d93aaa1b461974a40e82c6be` |
| Preflight BodyHash | `2862817b230c73d76bc15d7774ce5649cd54c21b567ee800fa11dfca799ebdb6` |
| Verification program | `93c1dc934255f929fd022b58fd4e6b5dde68b91d299196f0a1d1366c810edf1f` |

File and SQLite each applied, verified and committed through HTTP MCP,
restored a clean Git checkout, reproduced the proof rows and reauthored
both named bodies. The checks independently recompute BodyHash and
ImplHash and inspect the domain, structure, signature and contract edges.
Each store refused ten malformed changes at apply. Seven replacements
failed verification and commit after restore despite the original evidence
remaining available. These cover credit, swapped roles, opening journal,
overflow, guard threshold, zero status and equality priority. The failed
implementation is distinguished by hash from any retained good row.

## Remaining C05/C08 gates

Unified creation of the requested exact managed edition 2.5.9.1.1 still
returns `UnsupportedProfile`. Using that edition for unified publication
requires explicit adoption. On 2.5.8.1.1 the general record constructor
still refuses the conditional local and the isolated runtime match tail.
An ordinary scalar conditional is already available. Composing it with
an early mixed-record return, U64 runtime-compatible edit, conditional
credit, five scoped reads and a final mixed receipt requires a different
typed body and proof path. The static profile requires successful admission
and publication throughout the guard. It cannot soundly substitute true for
an update that deliberately fails. The runtime generator supplies a plain
function contract and domain predicates. Publishing a stronger public
mixed-result relation would require an adopted way to bind that relation
to these inputs and outcomes. No new result contract or edition was adopted.

An optional independent Z3 check binds a manual model to the generator
digest and the verified preflight contract IR. It consumes all seven
runtime domain predicates. With one private candidate and whole-version
publication on success only, it checks status priority, representability,
admission, failure injection, conservation and unchanged balances and
empty journal on refusal. Each store produced six UNSAT results and nine
SAT controls covering all five statuses and four wrong outcomes. The model
assumes the runtime selects the complete previous or new version. It
cannot establish that implementation correspondence or issue an MCP
receipt. The separate native runtime tests observe the old snapshot
during staging, refuse an overlapping edit, and check rollback and retry
after explicit rejection, overflow and invalid credit. All native results
are unchecked observations, including the 10 guarded and 125 preflight
calls in each of four Linux builds. No general atomicity claim follows.

## Focused reproduction

From the repository root with the unified-conformance server, existing
verification tools and optional z3-solver 4.13.3

```sh
server=draft/build/server/target/debug/llmlang-server
(cd draft/build/library && CARGO_PROFILE_DEV_DEBUG=0 cargo test --locked --lib -- named_function_text::managed)
python3 -B draft/build/server/tests/unified_guarded_region.py "$server"
python3 -B tools/bootstrap/check_guarded_rollback.py "$server"
work=$(mktemp -d)
for level in 0 3
do
    rustc --edition=2021 -C opt-level=$level --test draft/build/server/tests/guarded_region_runtime.rs -o "$work/runtime" && "$work/runtime" || exit 1
done
```
