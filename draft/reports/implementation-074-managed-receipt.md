# 0010 mixed receipts and edition admission

Base `b4fe611c8acba7bc353550babf2c370f26d29e72`. The CLI, its current
contracts, the historical transfer generator and its published selections
remain unchanged. This extends the [guarded transfer evidence](implementation-074-managed-status.md).

## Owner decision proposed, not applied

Keep unified authoring on 2.5.8.1.1. Decide whether to adopt a second
**exact-layout edition** for unified packages, with a reviewed admission
matrix for each AST family and its ABI, proof and replay paths. Require
the [unified profile](../adr/implementation-073-075-unified-profile.md)
C-6, O-2 through O-4 and AG-3 gates before enabling it. A positive
decision on the matrix alone would leave implementation coverage due.

* [ADR-038](../adr/038-composite-language-version.md) and
  [the registry](../../language-components.toml) place the delta at
  `type_system` 8 → 9. Syntax 2, core semantics 5, effects/execution 1
  and modules/packages 1 stay fixed. The ordered registry digest is
  `455f7cd2d2d7a113645df451b5b3bed3ddfe1d98099b71eabae516d4060c11e6`.
  Registry membership does not enable a profile. Both editions exist in
  [language_version.rs](../src/library/language_version.rs), while unified
  creation still refuses 2.5.9.1.1 with `UnsupportedProfile`.
* For `Structure<name>`, [signature resolution](../src/library/signature.rs)
  selects a logical `struct_impl_hash` on 2.5.8.1.1 and a `type_hash`
  on 2.5.9.1.1. Current unified records already need selected exact
  layouts. In the requested edition the signature itself commits to
  the target layout through the type. For this application require
  Linux x86-64 SysV v1, ordered nested host representations and matching
  results, field widths, alignment and offsets. Preserve logical domain
  role declarations and their exact mapping independently of layout.
  Rebind constructors and admission strings to the right revisions.
* Recompute signatures, typed body and implementation hashes, interfaces,
  selected type bindings, callers, export closure, manifest and proof
  eligibility from source in a fresh selection. Retain unchanged content
  identities only when their preimages still match. Recheck layout,
  domain, rules, guarded paths, verifier and target before reusing receipts.
  Preserve v15/v16/v17 bytes and reject a relabelled dump. A successful
  internal Rust call does not admit a C export, a historical system
  dependency exception or other target and foreign families.
* Keep the original runtime function's `plain` provided/public contract.
  Its seven domain predicates apply to publication. They do not define a
  public input-to-result relation for the six-field mixed return value.
  A public guarantee of status, rollback and correspondence to the original
  arguments needs a separate accepted contract decision. This checkpoint
  neither widens `record_result` nor asserts that relation for the provider.

## What is implemented on 2.5.8.1.1

The immutable copyable record reader now projects checked U64 addition
and subtraction in value choices, including the exact preflight expression
`destination > 18446744073709551615u64 - amount`. The model retains
the evaluation path and range goal of every operation, including nested
and discarded intermediates. Each construction query proves those goals
together with the existing invariant and every executed construction site.
No bound is assumed. Raw arithmetic in emitted Rust uses the same replayed
source after verification. This path requires an attached static invariant
and empty function clauses. It adds no signed arithmetic, direct field
arithmetic operand, statement arm, call, alias or transfer of ownership.

[The MCP fixture](../build/server/tests/unified_transfer_receipt.py)
pins the generator digest and extracts the actual preflight, two update
expressions, injected credit and committed status. The fixture manually
models the local decision and five visible fields. One constructor chooses
fields, the other chooses entire records. Both retain original inputs as
additional fields to express a test-only operation-exit invariant. Success
instantiates all seven original domain predicates against the visible
receipt and empty old journal, with debit equal to the requested amount.
Zero (2), insufficient funds (1), overflow (3) and injected rejection (4)
require unchanged balances and an empty journal in priority order.
The construction proof relates fields within a value. Input copies are
checked by replay of the pinned body and by native comparisons. No managed
handle exists in this fixture, and no managed publication proof is counted.

| Selection | SHA-256 |
|---|---|
| Fixture version | `916556b071c16d1b0a66ec839e14206359ff04ce5c9afafcc20270e4058a7dd3` |
| Receipt declaration | `e71e244a16b5b6dafa0ec6cea5632182d1649223accba4d84e6a308fdd19c5f7` |
| Receipt layout | `1b0b24dadc9db48130aeba1b130f1865eb9ad0c0cf0f3ca59d25e887225abac6` |
| Receipt type | `fffa86e926a524c686ea925f106d69f0f61fa173a763a42348c28e4f7513046c` |
| Settlement invariant contract | `a3a68a359a410ef7944c0bb277266168c48a646989af0ec0f24cf2cc68554d84` |
| Field choices BodyHash | `f0ea393d8383fd84ba057a03efd039146be8d9692c19e6172c1e69965f60b1c8` |
| Field choices ImplHash | `6eed3bd78268c9ceb940ce01e38a51184cc2ad6aa7be7941cfc771e19cd17f5f` |
| Entire record choices BodyHash | `a988e7bca19e5d316c07fe3e878298366364283d07c5dd45a8c2ac22bf9c3a35` |
| Entire record choices ImplHash | `ba651458cbc2cce1bc8a337519d34ddc9d5c875cbb6b0a03c09fe9316a243b3b` |

## Exact runtime path and remaining limits

The [focused reader test](../src/server/native_region/receipt.rs) instantiates
the original generator's four declarations and runtime domain in memory,
resolves the actual named constructors and type pins, and passes the
original body to `lower_exact_runtime` with native type checking enabled.
This exercises the existing non-unified exact-layout implementation.
No historical package is reauthored or selected for unified execution.

| Original runtime input | SHA-256 |
|---|---|
| Runtime domain | `041369a6fc2515e28c103b8f9489f8ed62f4f45249874e27c14040a0fd0b4779` |
| Ledger type | `0e15d9f5030186f86274a2030bbf7229ed3e2a9a9e8f360039f4a9da3dceccfb` |
| TransferResult type | `aad3d8dc15665c9466a2a1b7db9cf3580188979e89c7fd13889e6982510d9dc3` |
| Exact signature | `4ab91f9bafa90e7228734699d038db5716325690808eaaf3151149bec436a45a` |

The runtime route already supports the initial status, early record return,
one local admission, conditional journal credit, one exclusive update with
checked U64 subtraction and addition, and five bounded shared reads after
the edit. All five use the same live local handle. The source gives no
other writer this handle. The reads are separate observations and cannot
be generalized to concurrent snapshots. Ten changed sources fail exact
lowering or type checking, including the wrong region, wrong loan mode,
borrow escape, outer capture, alias mapping, stale type and wrong status
width. The Rust harness executes the lowered body with the production
runtime and record definitions, without a C ABI or public export.

[ADR-026](../adr/026-structure-contracts-and-invariant-verification.md) requires individual checks
even under runtime compatibility. [ADR-054](../adr/054-structure-operations-and-object-behavior.md)
distinguishes staging, validation, discard and publication. The guarded
static AST requires publication for every admitted input. In this runtime
case the injected credit deliberately violates validation and status 4
must expose the old state. No verified static replacement by true is sound.
A unified reader still needs distinct scoped admission, update and read
operations, preserving the exact role mapping, exclusive edit lifetime,
discard on failure and observation boundary. The current general record
reader still refuses the original statement sequence. The isolated
runtime match is also refused. Neither the proposed edition decision nor
the mixed constructor projection establishes atomicity. C05 and C08 stay
partial. This fixture adds no inheritance or external observer coverage.

## Evidence and reproduction

* File and SQLite each applied, verified, committed and restored the same
  clean Git fixture. Both constructors retained exact declaration, type,
  contract and signature dependencies through named reauthoring. Each store
  rejected seven ill-typed or unsupported changes at apply and eleven
  well-typed replacements at verification and commit after restore.
  The latter include a false commit, wrong priority, wrong destination,
  a leaked debit or journal, and discarded overflowing intermediates.
  With source U64 maximum and amount one, `(source + amount) - amount`
  fails even though the mathematical final result equals the original.
* All four focused native-region tests passed. Each Linux x86-64 O0/O3
  exact runtime execution matched 1,458 outcomes. Each of four unified
  builds matched 1,458 cases on each of two constructors. These 2,916
  runtime and 11,664 constructor observations are unchecked. Existing
  signed and unsigned record regressions also passed on both stores.
* The independent rollback check reproduced six UNSAT and nine SAT
  controls on each store and retained the edition, full-body and alias
  refusals. It remains a model under the previously documented assumptions.

From the repository root with the unified-conformance server, Rust,
Python and the existing proof tools including z3-solver 4.13.3

```sh
server=draft/build/server/target/debug/llmlang-server
(cd draft/build/server && CARGO_PROFILE_DEV_DEBUG=0 cargo test --locked --lib --features unified-conformance -- native_region:: --nocapture)
python3 -B draft/build/server/tests/unified_transfer_receipt.py "$server"
python3 -B tools/bootstrap/check_guarded_rollback.py "$server"
python3 -B draft/build/server/tests/unified_signed_record_values_e2e.py "$server"
python3 -B draft/build/server/tests/unified_record_values_e2e.py "$server"
```
