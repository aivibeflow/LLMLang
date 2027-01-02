# Edit an existing scalar package over MCP

**About this document:** A short workflow for authors changing an existing
scalar package, from importing its baseline to building the verified edit.

## References

- [Documentation index](index.md) — read first for MCP discovery and resource reads.
- [Server guide](server.md#tools-and-resources) — response envelopes, inspection, and the live tool interface.
- [Scalar syntax](lang.md#scalar-mcp-authoring) and [contract rules](lang.md#contract-rules) — function bodies and predicates.
- [Native authoring](native-package-authoring.md#batches-identities-and-exact-call-pins) — pass exact call pins between batches.

## Import, open, and inspect

1. Use `import_package` with an absolute `path` on the server's filesystem.
   Import pinned dependencies before their consumers. Use the
   [conformance server](server.md#author-a-unified-profile-package) for
   unified packages; the ordinary build refuses that profile. Keep the
   returned `package_name`, `version_hash`, and complete `imports` for a
   unified package, or `snapshot_id` for a historical package. If replacing
   a different unified publication already loaded, supply its current
   `version_hash` and complete `imports` in `expected_current`.
2. Call `open_workspace` by `package_name` (unified) or `snapshot_id`
   (historical). For project work, default to `trust`: start the daemon
   with `--config PATH` containing `{"verification_policy":"trust"}`. On
   an existing daemon without a default, pass `verification_policy:
   "trust"` to `import_package` and `open_workspace`. Respect explicit
   policies, forced checks, and required proof and CI gates. A reused
   `VERIFIED` verdict is trusted evidence, not independent verification.
   See [policy and evidence fields](server.md#contract-verification-policies).
3. Keep `workspace_id` and `revision`. Read `inspect_workspace` for the
   current label, bindings, and entry point. Use `inspect_spg` with
   `workspace_id`, `mode: "inline"` and `table: "functions"` for bodies,
   signatures, and provided contracts. Inspect the affected interfaces,
   calls, and target scopes before changing them; a direct call retains
   exact implementation and required-contract pins.

## Apply

Call `apply_change_set` with `workspace_id`, the current `expected_revision`,
a fresh nonempty `idempotency_key`, and an `operations` array. To inspect
only the advertised `bind` operation schema, run this from the checkout
root with the daemon URL in `url`:

```sh
python3 draft/build/server/mcp_client.py tools/list --url "$url" |
  jq -e --arg op bind '.tools[] | select(.name == "apply_change_set")
    | .inputSchema.properties.operations.items.oneOf[]
    | select(.properties.op.const == $op)'
```

| Change | Operation and precondition |
| --- | --- |
| Change the binding version label | `set_version` with `version` and the current label as `expected_version` (`null` if unset). Use a new label for a changed historical selection. On a unified package the label is optional and does not change the computed `version_hash`. Neither changes the language edition. |
| Change a provided contract or implementation | `put_contract` with `id` and `rules` when the contract changes; `put_function` with `id`, `signature`, `canonical_body` and `provided_contract`. Preserve the function's `arch` and `os` if restricted. A changed definition gets a new identity; the operation does not rewrite references to the old one. |
| Replace a public binding | To keep the public contract, reuse the existing interface. If it changes, use `put_interface` with `id`, `name`, `public_contract` and, for unified packages, exactly one of `signature` or `function_signature_hash`. Then use `bind` with `interface`, `implementation` and the old implementation hash as `expected_implementation`, at the existing `arch` and `os` scope. Use `null` only for a new binding. |
| Add a private helper | Author its contract and implementation without a public interface or binding. For a direct `call`, the helper must be platform-independent: omit `arch` and `os` and avoid platform-dependent operations. Call it from a selected function so it is reachable from the published package. |

For a historical scalar package, add the new interface and bind it under
the same public name with these two operations:

```json
[
  {"op":"put_interface","id":"new_api","name":"<public name>","public_contract":"<new contract hash>"},
  {"op":"bind","interface":{"local":"new_api"},"implementation":"<new implementation hash>","expected_implementation":"<currently bound implementation hash>"}
]
```

Use the exact name and current `impl_hash` from the matching
`inspect_workspace.exports` entry. Use the new contract and implementation
hashes from the prior apply result's `identities` map. The old implementation
hash goes only in `expected_implementation`; `interface` points to the new
`new_api` declaration, not the old interface hash. The example omits
`arch` and `os` for a portable binding; preserve them for a scoped binding.

For `put_contract`, `put_function`, and `put_interface`, omit `previous`
and `expected_hash` together when adding an immutable record without
checking a predecessor. If guarding against a specific predecessor,
provide both: `previous` is its row key. For that guard or for
`remove_object`, read the row with `resources/read` at
`llmlang://workspace/{workspace_id}/object/{table}/{id}`, using the row key
as `{id}`. Parse `result.contents[0].text` as JSON and use its
`content_hash` as `expected_hash`, not the row key.

Use `{"local":"id"}` only for object references within the same batch.
Braced source has no such shortcut: first apply the helper and its contract,
then construct the caller's `call("implementation_hash", "required_contract_hash", ...)`
from the returned `identities` map or existing inspected records. Carry
exact hashes in client variables, not by retyping them. Re-pin affected
callers, and inspect for superseded rows. To explicitly remove an unreferenced
row that still remains, use `remove_object` with `table`, the row key as
`identity`, and the `expected_hash` described above.

If a public contract changes and the same name has bindings for several
`arch` and `os` scopes, point all those bindings at the new interface in
the same Change Set. Mixing old and new interface hashes under one name
is rejected as `ambiguous public binding`.

If the old implementation is the entry point, use `set_entry_point` with
the new `implementation` and the old `expected_implementation`. If a
changed interface has an explicit C export, move its declaration in the
same batch using `remove_export` for the old `interface` and `put_export`
with the new `interface` and `declaration`.

Check every response for the top-level JSON-RPC `error` or `result.isError`
before reading `result.structuredContent`. On a tool error, read
`result._meta["llmlang/toolError"]` or its JSON text fallback. Carry forward
the returned revision after each successful apply. On stale or conflicting
input, re-inspect and reconcile instead of blindly advancing the revision.
For a lost reply, see [idempotent recovery](server.md#recover-from-a-conflict-or-interrupted-request);
a replay returns the original receipt, so check `inspect_workspace` for
the current revision before proceeding.

## Verify, commit, and build

1. Call `verify_workspace` with `workspace_id` and the latest revision as
   `expected_revision`. Check that the response identifies that workspace
   and revision, then check `report.ok`, `report.report.status`, and
   `failures`. A successful MCP call does not by itself establish that
   verification passed.

   On a public refinement failure, compare the reported function and
   contracts with the current `inspect_workspace` export for that name and
   target: check `revision`, `interface_hash` and `impl_hash`, then read the
   interface's `public_contract_hash`. If the binding is stale, rebind the
   intended interface and implementation using the currently selected
   `impl_hash` as `expected_implementation`. If the binding is correct, fix
   the implementation and its provided contract so they establish the
   intended public promise. Do not weaken that promise to clear the check.
   Apply the correction at the current revision with a new idempotency
   key, then verify the returned revision.
2. When fresh verification is required, use `force_verify` only on
   `verify_workspace`. Select a nonempty list of distinct, lowercase
   current `obligation_hashes` of one supported kind, or use
   `{"scalar_contracts":true}` with `skip_update: true` and no process
   execution. Do not combine the two selectors. `skip_update` is invalid
   without `force_verify`; with it, `true` returns a report without
   updating stored evidence. Expect `InvalidArguments` for a malformed
   selection or incompatible flags, and `VerificationFailed` when exact
   hashes cannot be resolved to supported obligations for that revision.
   Resolve the reported problem rather than falling back to reuse. Check
   `fresh_obligations` and, when requested, `evidence_update: "skipped"`.
3. Call `commit_workspace` with the same workspace ID and the verified
   `expected_revision`. If the revision or its selected inputs changed,
   verify again. Commit checks publication eligibility; it does not take
   `force_verify` or `skip_update`. For packages with recorded process
   cases, follow the [process-case workflow](server.md#verify-executable-contracts).
4. Call `build_package` with `target: "linux-x86_64"` and the committed
   `snapshot_id`, or with the committed `package_name` and exact
   `version_hash` and `imports` as `expected_version_hash` and
   `expected_imports`. Use `artifact_kind: "c_shared"` only when the
   package declares the necessary C exports. The returned `artifact`
   path is on the daemon's filesystem. Build output is not a proof
   verdict; retain the verification response separately.
