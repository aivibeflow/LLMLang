# Darwin I/O

This package declares the macOS AArch64 interfaces for file descriptors,
metadata and thread-local error access. Import the directory through
`import_package`. The only [external dependency](imports.dump) is the
`System` shared library. The loader resolves its symbols on macOS.

| Operation | Interfaces |
| --- | --- |
| Acquire, duplicate and release descriptors | `open`, `duplicate`, `close` |
| Transfer data and set the offset | `read`, `write`, `lseek` |
| Inspect descriptors and paths | `get_flags`, `stat`, `fstat` |
| Access the error slot | `errno_location` |

The [selected bindings](bindings.dump) and [declarations](functions.dump)
encode the target and exact signatures. The
[provider check](../../../tools/bootstrap/current_darwin_providers.py)
opens the published [stdlib](../stdlib/README.md) in a scratch workspace
and selects the Darwin descriptor type alongside the Linux type. Both
resolve the same public `StructureByName<stdlib.File>` prototypes. The
scratch Darwin declaration puts its protected `descriptor` field after
`access`. The published Linux declaration puts `fd` first.

For each proposed Darwin operation, `verification.darwin_file.request`
records the concrete signature, layouts, required calls, selected foreign
declarations, target ABI contracts and remaining obligations. For fixed
linkage, the tool checks the C prototype against the declared effect.

The `effect_checks` entries compare local uses with their selected
`foreign_effect` rules. A nonnegative acquisition declares a fresh
descriptor and a successful read declares the returned prefix. Neither
rule promises a failure frame. A close declares consumption on both
nonnegative and negative returns. These are ordinary C results. The
status `CHECKED_LOCAL_USE` covers the source under the stated condition.
Provider conformance and permission to use an external assumption remain
separate requirements.

For `open` and the three standard streams, `acquisition_exits` follows the
success owner through the descriptor inspection and the final transfer.
Each error after acquisition leaves an outstanding cleanup obligation
for that same owner. The producer must separately establish a fresh
acquisition on success, no issuance on failure and that the inspection
returns the loan without invalidating ownership.

For `close` and `dispose`, `release_helper` checks the slot transition
and `release_dispatch` ties the source callback to the selected declaration.
An occupied slot passes the taken descriptor to the callback once.
Only a consuming return discharges this local obligation. A retaining or
unknown disposition leaves the acquisition outstanding under
[ADR-065](../../adr/065-affine-resource-contracts.md).
The check establishes no disposition for `System.close`. The status
`REQUIRES_PROOF` leaves the operation unpublished pending evidence for
all ordinary returns, descriptor table exclusivity and native lowering.
Building the foreign declarations requires the target SDK. Testing the
operating system behavior requires the matching Darwin target.
