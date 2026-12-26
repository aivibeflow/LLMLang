# Bootstrap SPG framing for Linux x86-64

This directory contains one pre-release unified publication, with 55
functions including the command and launch roots. Import the matching
[provider selection](../profiles/linux-framing) in the order builtin,
syscalls and stdlib, then this directory. Each package uses binary tables
and canonical Protobuf indexes. The default server can inspect an existing
selection. Authoring, import and build require the conformance binary.

| Package | VersionHash |
| --- | --- |
| builtin | `6938aa721b85c7d28a5e7a09fea7a98f5081b1408ee8bae421b02128010878dc` |
| syscalls | `e827c23eea2c12aad0b060fb77ce0e52331ef04db0886ba8633af48b8f4dfe7d` |
| stdlib | `8f53be825faec07d4ce95b2f7934600e5b5e992868ab01c5fdcbfc8deecca918` |
| bootstrap_spg_framing | `f405fb9312b8637d040472a7d3029a339282185fac11d32959e3cc652bca1f0a` |

The framing package imports stdlib. The stdlib selection pins builtin
and syscalls, and syscalls pins builtin. Recheck these edges separately
from VersionHash. A changed dependency pin alone can leave the importer
version unchanged.

## Row disposition

The former V15 selection used snapshot
`39ec1e499ef8473a71bd147f67005c28cf67d2d61639ab47366250803e4c8c55`.
Its single entry reached all 55 functions. The new graph replaces all
55 keys, including the 50 comparison matches whose signatures, contracts,
target scopes or callers also needed current identities. No prior ImplHash
remains selected or stored in this publication. The
[comparison fixture](../../build/server/tests/fixtures/bootstrap_spg_framing/README.md)
is needed for the 694-row classifier, rejection probes, V15 byte reader
and pinned lowering tests. Its historical version label has no release status.

The [complete mapping](../../build/server/tests/framing_contract_pins.py)
uses unique four-digit prefixes of the fixture keys. The
[five corrections](../../build/server/tests/fixtures/framing_readiness.json)
record full old and new identities, contracts and scope. The active
implementations must independently satisfy the current checks. They
provide no equivalence evidence for the refused source bodies.

| Former prefix | Current prefix | Current requirement |
| --- | --- | --- |
| `4ed2e20c2270` | `c3f976b33669` | `selected_record_writes()` |
| `b287925062b7` | `00007c546c4a` | `recognize_constant_row()` |
| `b8c5dde53265` | `1de55d2bf137` | `recognize_rule_row()` |
| `dcba8f545356` | `e4fa40c6b439` | `recognize_type_row()` |
| `fec6b6e4fc4d` | `863ce6bbd76d` | `recognize_structure_json()` |

Across the other 19 V15 packages and examples at the base revision,
four rows had neither bindings nor incoming compatibility obligations.
Compiler helper `184ee038` is an explicit authenticated-source input.
The syscall rules for `vfork` (`20e8194f`), `rt_sigreturn` (`b3922bab`)
and `uretprobe` (`ce9b2060`) still reference their implementations.
Retain all four. No alternative platform or provider profile was removed.

## Reproduction

From the repository root, use distinct binaries built with and without
`--features unified-conformance`. The first command checks the stored
selection. The others regenerate in new directories through ordinary MCP.

```sh
tests=draft/build/server/tests
python3 -B "$tests/current_framing_catalog_e2e.py" "$conformance" "$default"
work=$(mktemp -d)
python3 -B "$tests/bootstrap_current_unified_regenerate.py" base --linux-open "$conformance" "$work/base"
python3 -B "$tests/unified_framing_dispatch_e2e.py" "$conformance" "$work/base/catalog" "$stage0" \
  --refusals --output "$work/graph.json" --export "$work/archives"
```

The authoring checker requires 53 body and public contract pairs, 135
local call refinements and six provider checks. The complete graph has
147 compatibility obligations and 86 distinct generic dependencies.
Three File read checks remain conditional. The primitive syscall and trap
boundaries are assumed. Workspace status is `PARTIALLY_VERIFIED` and
the O0 build remains `unchecked`. A historical run record cannot discharge
a new obligation. Recheck the exact inputs when regenerating.

## Checkpoint evidence

The source base is `92b052d5cdba7fbbe350cd54a429d079dce674a3` with
Rust 1.85.1 on Linux x86-64. The File authoring server SHA-256 was
`30cd60589047dc5b922924b0eeeedc0554f6ffe1704f9065f9179ec614627127`.
The O0 build selected 73 bindings across four packages and reported
generated-source SHA-256
`8278b226b966530446cec224dc4939a9ae2312e229fe69c21c727cbc9fe7bcdc`
and capability graph digest
`e5ae45b95689bee81370e22bf2e06c22f49ebd4a3a9256ef1b7a40bca0199ef8`.
Of 109 package call sites, 100 use vectors and nine use File operations.
The reader and stdout adapter use dedicated File checks outside the
53 sequence contracts. The three conditional checks bind read provider
`90fe191633b62f2cb8405586009c94d3ed6c22ecb44b9bbe6058d0651bccdd2e`
and query `345b98ff27ba5f7d4968272e6c81f348f778f67444ae90a9b722b36af4207451`.

The default inspection regression changes one manifest after startup.
On each store the original daemon returned all seven tested raw views
after provider drift, and five after root drift. The patched daemon
refused all fourteen and returned the original response after restoration.
Use `--inspection-only` on the replay command for this small two-package
control. The full replay also checks the framing root and transitive builtin.

The active history carries 57 optional certificates for 52 distinct
queries. Two function checks share one wire. A fresh reader can recheck
the [Boolean proofs](../../reports/implementation-073-075-package-replay.md),
[residual valuations](../../reports/implementation-073-075-sequence-replay.md),
[integer cuts and concatenation proofs](../../reports/implementation-073-075-fragment-replay.md),
[ground cases](../../reports/implementation-073-075-ground-replay.md),
[unsigned packing](../../reports/implementation-073-075-word-replay.md) and
[framing word and index equalities](../../reports/implementation-073-075-lane-replay.md)
against its own current obligations. Historical statuses alone confer
no portable verdict.
