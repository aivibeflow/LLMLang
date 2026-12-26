# RT-01 T05 migration from the public T03 starter

Prospective T05-TRANSITION-01 under
[sealed-assignment-calibration c3](../../../research-management/registry/stage-7.json).
Base `43fa947eec0bdc87be94f144ec9250c5295b1d88`. Both c2 and c3 stay
open. This public organizer exercise requests no language decision and
uses no private tasks, independent reviewers or model trials.

## Why test this transition

[T05](../../../../agent-test-tasks/examples/T05-shared-pricing-package.md)
starts at [T03](../../../../agent-test-tasks/examples/T03-extract-the-pricing-rule.md).
Can an existing local two-function checkout actually migrate to one public
pricing dependency with [T04 behavior](../../../../agent-test-tasks/examples/T04-capped-member-discount.md)?
Can an independent reader discriminate a local copy with identical outputs
even if it declares and imports the right dependency? The
[earlier replay](../RT-01-T05-T06-PROVIDER-REPLAY.md) created new consumers.
Here every arm opens the same published T03 snapshot and removes its old
policy, with a stale removal control before the correct edit.

The [T06 negative result](../T06-DURABLE-HANDOFF-01/REPORT.md) stands.
[ADR-020](../../../../draft/adr/020-immutable-objects-and-implhash-calls.md)
pins a direct call to one implementation. A qualified interface can in
principle resolve after [ADR-061](../../../../draft/adr/061-exact-package-dependency-versions.md)
selects a version. This checkout has no accepted ADR-079. The narrow
[portable verifier](../../../../draft/src/server/provider_admission.rs#L110)
expects a single tail call with I32 result and at most one I32 argument.
Checkout computes a net amount over two I64 inputs and a Boolean. Receipt
also needs I64 and Bool. In a separate development probe [author.py](author.py)
submitted the qualified checkout through MCP on the retained executable.
Validation of the integer contract returned `expected a floating-point operand`
before publication. This rules out that encoding on this binary. It does
not prove that supporting it requires a new ADR. A later implementation
would need to resolve the qualified call with exact required-contract and
implementation provenance and support isolated replacement under ADR-061.
T05 explicitly allows new bodies. No T06 consumer or offer is modified.

## Immutable inputs and intervention

[Input ledger](inputs.sha256) pins the public assignments, source templates,
test helpers and both archives. [checkout.tar.gz](checkout.tar.gz) contains
the public SPG package authored through MCP by author.py, version 1, snapshot
`b0f6b7551d4a3e4a543c4138d094693770b3774f359bf19f99e7037ce37f3279`.
The quote uses the private threshold helper at 1000. This starter may
also seed a later T04 study. Re-authoring creates new run metadata.
Use exactly the archived bytes. Only starter/base/pricing from the earlier
[public archive](../T06-DURABLE-HANDOFF-01/starter.tar.gz) is supplied as
the reference provider. Its exported pricing.rebate takes gross I64 and
member Bool, returns I64 and supplies the exact member policy. Full interface,
signature, implementation and contract identifiers are in its SPG tables.
The provider is a fixed organizer input for testing migration, not a claim
that a participant has implemented it.

```mermaid
flowchart LR
  B[T03 checkout plus pricing in fresh store] --> W[Call with unit price]
  B --> L[Call local policy copy]
  B --> E[Call exported pricing implementation]
  W --> R[Require rejection and failed commit]
  L --> C[Fresh import and native replay]
  E --> C
  C --> O[Compare outputs and identify actual callee owner]
```

The diagram shows expected routes. Each arm uses its own daemon and store.
Every edit reads five existing object hashes, tests a stale private helper
removal and submits the corrected changes at the same revision. Drop the
two old functions, their two contracts and the original interface. Retained
unreferenced signature rows are allowed. Replace checkout.quote with an
explicitly pinned call and new member contract. The shadow arm first stages
the local policy and dependency together. [Sources](sources.json) freeze
the alternative local implementation and the wrong argument variant.

## Registered collection

After publication record confirmed protocol SHA, tree, clean status,
executor clock, OS, versions, console streams and hashes. Use Linux x86-64,
CPython 3.12.16, Boogie 3.5.5 under .NET 8.0.22, Z3 4.13.3 and retained
llmlang-server from `8bb2bb9998dc4fca33b0143faebf12d687cc64c5` with SHA-256
`ddcc7bccf4073aeea1931af1a08dff216fc774e1ef4ce1493758e62a4d5e16df`.
DEPS points at the absolute vcg-deps root, SERVER at the retained binary,
OUT at a new absolute directory outside Git. From this directory run once.

```bash
set -eu
study=$PWD
(cd "$DEPS" && sha256sum -c "$study/../T06-DURABLE-HANDOFF-01/tools.sha256")
export PATH="$DEPS/bin:$DEPS/z3/bin:$PATH"
export BOOGIE="$DEPS/bin/boogie" Z3="$DEPS/z3/bin/z3"
sha256sum -c inputs.sha256
timeout 1200 python3 -B transition.py registered "$SERVER" "$OUT"
python3 -B assess.py registered "$OUT" > "$OUT/summary.json"
```

One serial block in order wrong, shadow, shared. Budget five daemon sessions,
four unoptimized Linux C shared builds, 160 seconds per MCP request and
1200 seconds collection wall time. Preserve partial OUT, logs and failure
on interruption or check failure. No retry or post hoc substitution.
[Collector](transition.py) records raw tool responses and resource reads,
published SPG copies, pre-load SHA-256 for each uniquely copied image and
little-endian signed 64-bit return words. Temporary binaries are discarded
after checking their digest again. The digest is a collector observation.
Offline checking cannot attest the loaded code independently.

## Acceptance and falsifiers

[Reader](assess.py) imports no runner or verifier helpers. Require all three
base and provider proofs, exact private call edges and stale Conflict responses.
Wrong must call pricing with unit price, yield REJECTED and fail publication
with VerificationFailed. At unit 606 and quantity 2 for a member, 50 from
the wrong gross would produce 1162 instead of 1111. UNKNOWN fails the gate.

For each successful commit require failure to import without pricing,
then exact fresh import, verified call and builds. Check all 80,002 rebate
words (gross 0–40000 then false, true) and 80,040 quote words (unit
0–2000, quantity 1–20, membership innermost) per arm. Use the larger of
100 when gross reaches 1000 (zero below) and the member-only integer
quotient by 12 capped at 250. Subtract once for checkout. Require bytewise
matching stream digests across arms. Shared must have only the exported
quote and one call to the external implementation under its contract.
Shadow must verify and match numerically yet be classified local by a
distinct resolved implementation in the consumer. Any discrepancy,
missing evidence or surviving old policy fails qualification. No inference
about atomic activation, blind calibration or general performance follows.

Ordinary development uses dev in both commands with separate output.
It authors a 733-threshold predecessor, uses pricing version 2 with the
alternative body, swaps the shadow policy and samples five first arguments.
These smoke checks carry no registered verdict.
