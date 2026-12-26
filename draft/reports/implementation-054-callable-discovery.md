# U147 discovery of concrete callback signatures

Base `80ce7f5d2ca93ac5b74f13e4f046541b469af593`.
[ADR-054](../adr/054-structure-operations-and-object-behavior.md) specifies
whole-list multiset equality. Reordering selectors preserves a query.
Arity, repeated positions, nominal identity and constrained passing modes
remain significant. Only the outer passing mode can be ignored by `any`.
Invocation still uses the returned ordered signature. No method dispatch
or implicit receiver is involved.

## Two omitted concrete types

Both queries failed with InvalidArguments on the base server, even using
the exact descriptors of already authored functions. The existing MCP
schema accepts both object and string descriptors.

* A checked [ADR-077](../adr/077-checked-callback-contract-syntax.md)
  consumer contains an object with one `callable` member holding
  `signature_hash` and `required_contract_hash`. The previous selector
  whitelist omitted it. Testing this type inside the artificial one-argument
  signature used for ordinary selectors would also fail because the checked
  callable belongs in slot two. The [matcher](../src/server/parameter_discovery.rs)
  now validates the object with the existing checked requirement decoder
  in its adopted unified edition. Candidate resolution checks the function
  contract, nested signature identity, concreteness, arity and nested pins.
  The [signature and graph checks](../src/library/checked_callback.rs)
  remain responsible for the actual slot, prototype and contract rules.
* A direct C function pointer can have an operand or result of the form
  `Structure<record:layout>`. The generic authored-name rejection also
  caught these resolved operands. The narrow exception uses the existing
  [C function type decoder](../src/library/c_abi.rs) and retains the
  signature edition check. The record must exist and each layout must
  refer to its record. This lookup confers no ABI compatibility, link,
  invocation or ownership evidence.

## Focused MCP evidence

The [callback test](../build/server/tests/unified_callable_discovery_e2e.py)
authors the existing Linux aggregate fixture. It compares the selected
checked requirement against the retained vendor.compute proof. Discovery
returns the local carrier and vendor.adapt with opposite argument orders,
and separately the private checked consumer. The outer verification report
has NO_OBLIGATIONS for the scalar route. The retained callback check is
VERIFIED. The shared C fixture remains an assumed foreign provider.

| Publication or role | Exact identity |
| --- | --- |
| vendor VersionHash | `6fd344e5efa8ca75bc92b586f51c55d4baf90df44b2a30c790a94a07a97046e0` |
| client VersionHash | `e55cc079cf0e8512e837b72c3ff9e1dfd34a8c059d9b51c430dd3f565793bbf3` |
| Carrier ImplHash | `f4aa9c114ae4f46fba503e363e7296fd8209795b3f550a3c1cea743a83eb5b58` |
| vendor.adapt ImplHash | `f3c83c024a7243ad9d1bc6c20e4e0368a8aad5161e644fd84266dfef334ffe6d` |
| Checked consumer ImplHash | `5de22042fcc938a1bd657f92259b01b2721c5dc920a2ee7970c7ac4caf29b7ed` |

Both stores replay clean Git packages and restart. Reversing selectors
continues the same one-row page. Changing the query invalidates the cursor.
Malformed descriptors fail, while well-formed different pins find no match.
The test damages and restores the consumer signature index, provider layout
index and provider feature index separately during warm pagination. Each
damaged input blocks continuation. Equal-shaped east.Range and west.Range
remain distinct in a single importing workspace.

The existing [multiset test](../build/server/tests/unified_parameter_discovery.py)
covers all 16 pairs of modes for repeated positions, reversed and dot-call
rejection, ordered call proof, explicit sum arguments and repinning. A
superseded provider version causes MissingDependency until the caller is
repinned. Even with an unchanged local VersionHash and identical local
matches, the prior cursor then fails.

The [maintained framing test](../build/server/tests/unified_instantiation_discovery_e2e.py)
selects the exact Linux framing builtin, syscalls, stdlib and framing pins.
It checks explicit U8 type arguments against the selected to_vec and
extend_from_slice interface, contract and signature identities. The
two-ByteSlice query finds 20 of the 31 distinct implementations carrying
those calls. It returns 48 concrete rows including local and public
appearances. Generic declarations supply no extra rows for either the
type variable or a proposed concrete instantiation. Type arguments on a
call edge do not create a separate function publication.

## Reproduction

From draft/build/server with the existing tools, C compiler and Python
jsonschema 4 available, run

```sh
CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked --offline --features unified-conformance --bin llmlang-server
CARGO_PROFILE_TEST_DEBUG=0 cargo test --locked --offline --features unified-conformance --lib -- parameter_discovery
server=target/debug/llmlang-server
python3 -B tests/unified_callable_discovery_e2e.py "$server"
python3 -B tests/unified_parameter_discovery.py "$server"
for store in file sqlite
do
  python3 -B tests/unified_instantiation_discovery_e2e.py "$server" "$store"
  python3 -B tests/unified_mcp_schema_e2e.py "$server" --state-store "$store"
done
```

This finite check exercises unfiltered concrete callback discovery.
Eligibility for other runtime profiles and native execution remain
separate gates. No catalog, index format, public schema or inference
policy changed.
