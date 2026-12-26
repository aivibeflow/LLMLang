# Concrete parameter discovery over unified publications

Parent `160a1fb6ca2e04c7f46f800f012df995276dbcec`. This exercises
[ADR-054](../adr/054-structure-operations-and-object-behavior.md) through
the existing read-only MCP tool `find_functions_by_parameter_types`.
It provides focused evidence for target and identity handling under U132.

## Query and result

```json
{
  "scope": {"package_name": "client"},
  "parameters": [
    {"type": {"name": "points.Other"}, "passing": "exclusive"},
    {"type": {"name": "points.Range"}, "passing": "shared"}
  ],
  "target": "linux-x86_64"
}
```

The example selects three visible public interfaces. Two point to the
same implementation. The third takes its parameters in the opposite
order. Use the returned `function_signature_content` for argument order.
For example, the caller of `points.ab` passes the shared Range first,
then the exclusive Other. Reversing those arguments fails ordinary call
admission. Querying the owner additionally exposes its exact local rows.

The existing matcher compares all positions and consumes explicit modes
before unconstrained occurrences of the same descriptor. It retains
multiplicity and excludes generic declarations. The selector reader now
checks quoted composite spellings such as `Result<Bool, I32>` through
the existing annotation parser and checks unified size spellings.
The canonical signature descriptor remains the equality key.

Unified matches include the owner's `version_hash`. Interface matches
also disclose the selected `interface_hash` and `binding_target`.
Empty arch or OS components denote unrestricted dimensions. A private
exact row has no binding. The contract of a public result comes from
its interface. For eligibility beyond the initial scalar profile see
[concrete eligibility](implementation-076-concrete-eligibility.md). A structure or enum match alone supplies
no proof of applicability or permission to call.

A unified cursor binds to the selected publication inputs of every
owner, normalized selectors, target, profile filters and ordered rows.
The caller's local VersionHash can stay fixed when an import changes.
The fixture changes an alias binding in a provider and repins a client
whose local scalar matches remain identical. Continuing the old query
then fails. Reordering equivalent selectors on an unchanged scope works.
Historical cursors retain their existing format.

## Focused checks

From `draft/build/server` build with
`cargo build --locked --features unified-conformance --bin llmlang-server`.
Run each command with the same conformance binary.

```
python3 -B tests/unified_parameter_discovery.py target/debug/llmlang-server
python3 -B tests/unified_enum_discovery.py target/debug/llmlang-server
```

The structure fixture uses two same-shape nominal records, shared and
exclusive loans, complete moves, scalar permutations and concrete sums.
It checks the real ordered call proof, raw signatures, exact contracts,
workspace immutability, eligibility filtering, stale revisions, missing
pins and cold File and SQLite imports. Its initial provider VersionHash
is `373ae7760e721c6e1495aaf807b6e9939425c75408500dd6835994a42a11a4f5`.

The enum fixture reuses the reviewed Linux package authors and
`stdlib.io.seek`. Its exact implementation is
`a008b64fa34da2986fa08cd7aa32faace544b0f4ac8dc8099f904e627c6f7b08`.
The underlying seek proof remains CHECKED_CONDITIONAL with its original
assumptions. The query compares `stdlib.File` and `stdlib.SeekFrom`
against exact descriptors and rejects a shared receiver or a different
enum as a match. No method lookup, implicit parent substitution, type
argument inference, presentation change or new persisted table is involved.
