# Mixed scalar fields in concrete affine records

This extends the [affine record path](implementation-073-075-affine-paths.md)
at `b5aba0c81bb39b6444be8e501b838beae7f7305a`. The
[ordinary MCP test](../build/server/tests/unified_pod_paths.py) uses the
existing Whole / Branch / Part / Last declarations, two inherited aliases,
one nested owned field and four concrete cleanup providers.

## Selected representation

The parent constructor and qualified update paths accept host-order Bool,
I8/U8, I16/U16, I32/U32, I64/U64 and IWord/UWord leaves. Named literals
carry their suffix and sign in the semantic representation. Old I64 literals
and direct parent writes keep their previous encodings. The word forms here
are exact literal conversions such as `4294967296i64 as IWord` and
`18446744073709551615u64 as UWord`. Each must fit the selected profile.
Assignments, snapshots and returns preserve the declared type. A U64 field
cannot supply a UWord place even when their layout is identical.

[ADR-080](../adr/080-target-abi-word-integers.md) supplies the word rules.
Layout uses the registered size and alignment. Proof jobs for concrete
owners carry the reachable word declarations and layout hashes, profile,
width, size and alignment. Compatibility views use matching declarations.
The solver bounds each symbolic field by its resolved type. For example,
the invariant `part_value <= 255` survives a transfer from a different U8
field with no user-supplied bound. Boolean fields have Boolean sort.
Constructor proof formulas use names bound to the selected layout evidence,
so even a formula-level certificate lookup includes those premises.
The build receipt includes the body hash, exact layouts and both word
resolutions. Native emission resolves each word from its selected layout.

## Reproduction

Build the server with `cargo build --locked --features unified-conformance
--bin llmlang-server` in `draft/build/server`. Run
`python3 -B tests/unified_pod_paths.py target/debug/llmlang-server`.
The test reauthors canonical text, recomputes semantic and implementation
hashes and checks a clean Git import in each of File and SQLite. Two workspaces
select identical layouts and release providers. In the reopened workspace
a renamed local reuses the retained row, including its original text.
The independent workspace rejects that spelling after publication.
Reapplying the retained text preserves both implementation and version.
The fixture verifies 43 mutation checks and four construction checks. Its
warm Z3 run reuses 53 state checks including compatibility and composition.
Both stores recovered version
`58aba36b4bffe1de1cf3f8f62b2959a35fe713d79eb67478387f05b5f9a19b2a`.
This run used Z3 without the optional Carcara certificate checker.
The test runs the original Linux x86-64 artifacts at O0 and O3. A separate instrumented
compilation observes the old and new values in the selected providers in
Whole, Branch, Part, Last order. It covers borrow, whole-owner transfer,
consuming return, early error and successful Result transfer. Stale width,
profile, layout and provider pins must fail. Invalid construction, mutation
and cleanup each block commit.

## Limits

Only the existing Linux x86-64 v1 record profile is selected. Unit tests
exercise i686 Linux v1 word metadata and conversion limits and reject
i686 aggregate selection. No new C type, foreign call, target profile or
destructor protocol is introduced. This projection retains static structure
invariants and empty function contracts. Enum fields remain outside the
state-view vocabulary. Arithmetic expressions, implicit numeric conversions,
partial owner moves, non-host byte orders and arbitrary scalar parameter
expressions are outside this qualified update path. The accepted operations
copy typed values or check literals before emission.
