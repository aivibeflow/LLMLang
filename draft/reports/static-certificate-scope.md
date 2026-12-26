# Static initializer proof ownership

**Superseded on 2026-12-26.** The owner rejected a static subject. [ADR-062](../adr/062-package-private-static-variables.md) requires a real initializer function. The proposal below is historical only.

Base `2c3d9d9d967d238a2c04289abbebf764fc50b229`. This was an open schema decision. The implementation continues checking initialization
locally. No new package record or proof authority is enabled.

## Rejected proposal

**May a structure construction obligation for a package-private static
select its declaration revision as its sole owner instead of a function?**

The smallest proposed change is a mutually exclusive subject on
`structure_contract_check`. Keep the function case unchanged. For the
static construction case only, omit the caller and require a typed
reference to the selected static row using the existing physical triple
(package, local name, ContentHash). Require the exact `struct_impl_hash`
in both cases. Reject missing or dual subjects, nonlocal declarations,
unselected revisions, a different structure, and the static alternative
on any other kind. This needs an adopted obligation encoding, hashing and
graph-validation rule, with unchanged encoding for existing obligations.
Until then the local checked cache is the only supported path.

[ADR-029](../adr/029-caller-scoped-verification-obligations.md) and the
[RFC](../RFC.md) require a caller function even for a structure check.
The [wire fields](../build/library/proto/spg.proto) and
[typed graph](../src/library/graph.rs) implement that requirement.
A context digest cannot replace a mandatory functions-table foreign key.
[ADR-062](../adr/062-package-private-static-variables.md) settles
declaration identity and selective invalidation. It does not supply
a function revision. Neither [ADR-039](../adr/039-unified-compilation-and-contract-verification.md)
nor [ADR-069](../adr/069-package-verification-run-history.md) changes the
allowed subject. The latter requires a run to reference an obligation.
Assigning the proof to the unrelated exported function would assert a
false dependency and fail for an unbound declaration.

## Worked identity and invalidation

The [exact observations](static-certificate-scope.json) contain hashes
and lengths only. The [MCP test](../build/server/tests/static_certificate_scope.py)
reconstructs the full wire and rechecks the certificate in temporary
storage. No certificate bytes are stored in the report.

1. For statics.counter, the logical key is the canonical JSON **string**
   encoding `["statics","counter"]`. Hash the generic content domain,
   zero byte and canonical object containing this key and the row.
   The row contains name, selected structure and canonical initializer.
   Exclude the revision suffix, VersionHash, proof, runtime value and
   language registry from declaration identity.
2. Select that revision first. Generate the initializer construction
   obligation from the closed typed literal, resolved structure, field
   types, applicable invariant and rule, component ordinal and boundary.
   The observed I8 fixture uses the static construction premise with
   owner, name, revision, component 2, structure and contract. Its digest
   names the two integer symbols. Both field equalities and the negated
   invariant are in the QF_LIA wire. The query digest covers the exact
   wire, format, language edition and registry. Reconstruct these from
   current inputs before any reuse.
3. If the subject extension is adopted, bind that subject and exact
   construction context in the obligation, then reference the obligation
   from the existing run with its status, toolchain digest and timestamp.
   Keep evidence only in the run's certificate field. Validate consumed
   premises and recheck the complete proof with the applicable checker.
   Do not feed the run, certificate or publication hash back into the
   declaration or query. No new declaration hash is needed.
4. Changing `State { n: 0, other: 0 }` to `State { n: 0, other: 1 }`
   changes ContentHash from `f5b83bdd…` to `10a9b14b…` and query
   from `e3f43b2f…` to `7fe9063a…`. The unchanged invariant tests
   only n. The type, invariant and unrelated function remain identical.
   Each wire is 489 bytes and each Alethe payload is 303 bytes. A claim
   about initialized storage establishes nothing about later mutable state.

## Ordinary HTTP MCP results

Both File and SQLite produced identical observations with cvc5 1.4.2
and Carcara 1.1.0. Counts below are direct Z3 checks per store.

| Path | Cold | Warm | Restart |
| --- | ---: | ---: | ---: |
| Initial static declaration | 2 | 0 | 0 |
| Clean import of the changed static package | 2 | 0 | 0 |
| Function-owned U64 construction on clean import | 1 | — | 0 |

The function-owned control needed two checks on creation and zero on
warm verification. Clean import independently replayed its original run
ID and proof. The remaining check was compatibility. The static import
preserved all tables and regenerated the proof locally. An initializer
change in the source store required just one new check. Each misplaced
proof (another package, another declaration of the same structure,
previous revision or a function role) and truncated payload required one
fresh check and restored the correct bytes. No static result claimed
run reuse. The existing AG1 suite also rejects invalid initializers,
rechecks changed invariant inputs and repairs damaged local evidence.

Run with the conformance binary and the two pinned executables configured
in `LLMLANG_CERTIFICATE_CVC5` and `LLMLANG_CERTIFICATE_CARCARA`.

```sh
tests=draft/build/server/tests
server=draft/build/server/target/debug/llmlang-server
python3 -B "$tests/static_certificate_scope.py" "$server" > /tmp/static-scope.json
cmp /tmp/static-scope.json draft/reports/static-certificate-scope.json
python3 -B "$tests/unified_static_contract_e2e.py" "$server" --certificates
```
