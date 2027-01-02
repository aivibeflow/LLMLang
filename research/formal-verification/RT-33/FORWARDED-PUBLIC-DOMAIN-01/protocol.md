# RT-33 · FORWARDED-PUBLIC-DOMAIN-01

Preregistration for `backend-claim-correspondence/c4`. No observation or status
change. Base `01506720` on PR #1098. The running revision R must be the full
published registration SHA, verified reachable from that PR before execution.

## Question and prior evidence

Does the production portable caller retain a valid conditional proof across
version and target changes, reject a newly excluded forwarded input even
though both bodies handle it, and recover on restoration? Does each decision
agree with a pristine consumer of the identical committed provider snapshot?

[BACKEND-ROUTES-01](../RT-33-BACKEND-ROUTES.md) varied a zero-argument
caller. The [internal fixture](../../../../draft/src/server/provider_admission.rs)
weakens the caller and separately changes a scoped body. Here the caller stays
fixed. The provider changes the public domain alone after a version placebo
and a target permutation. All snapshots come through ordinary publication
and unchecked import. No private state injection, simulated cache or remote claim.

## Frozen design

[Inputs](inputs.json) specify the I32 bodies and order. [Operations](operations.json)
give each edit verbatim except that canonicalBody becomes the MCP field
canonical_body. Both functions always accept nonnegative inputs. The caller
requires a nonnegative input and promises a result at least as large.
The special target is aarch64 macOS. Two versions differ in version and
dependency pin even where the table describes no other change.

| Version | Default | Special | Public input | Warm first full caller hits | Publication |
| --- | --- | --- | --- | --- | --- |
| 1 | identity | max(x,81) | x ≥ 0 | 0 | yes |
| 2 | identity | max(x,81) | x ≥ 0 | 1 | yes |
| 3 | max(x,81) | identity | x ≥ 0 | 1 | yes |
| 4 | max(x,81) | identity | x > 0 | 0 | no |
| 5 | max(x,81) | identity | x ≥ 0 | 1 | yes |

```mermaid
flowchart LR
  A[New author per version] --> P[Published snapshot]
  P --> W[One persistent consumer]
  P --> F[New empty consumer]
  W --> C[Compare runs, refusal and files]
  F --> C
```

Each series has five provider commits, ten imports, twenty caller previews
and ten caller commits. One JSON daemon retains versions in order. Each fresh
control uses its own new daemon and state. Author, warm, fresh run in that
order at every version. Fresh first previews must have zero full caller hits.
Both positive repeats must have one. All negative attempts must have zero.
The reuse metric is reused_checks (absent means zero). First previews must
emit a body_portable_caller Boogie input exactly on misses. Retain raw
streams from the [existing observers](../BACKEND-INTEGER-REUSE-01/capture.py),
including available direct solver stdin. A partial subcheck hit is not a full hit.
Provider jobs and successful commit RPCs are not assigned caller hit counts.

## Decision and independent controls

Require every row and both series. [Audit](audit.py) checks the exact ordered
RPC/edit roster and derives the domain result independently of the server.
For the two fixed bodies, splitting I32 at 0, 1 and 81 gives constant guards
and affine differences between result and input on each interval. Endpoints
suffice. At zero both implementations meet the numeric goal but the strict
declaration forbids the call. Require VerificationFailed, rejected conditional
status, a confirmed contract counterexample with argument zero and no observed
outcome, unchanged tables, no run IDs and no package at all three refusals.
For positives, require two distinct verified run IDs per preview and two more
at publication, covering only body conformance and public refinement.
Recompute obligation and run IDs using the [prior independent checker](../BACKEND-ROUTES-01/audit.py).
Require the same obligation pair for warm and fresh within each version,
disjoint across versions, and published source tables matching inspection.
A concrete compatibility row alone confers no run. Across series compare
verdict and reuse vectors, not timestamped snapshot IDs. Require rejection
of omission, duplication, reordering, changed pin, stale import, substituted
publication, erased witness, flipped verdict and changed reuse count.

An accepted strict caller, stale published pair, or warm/fresh semantic
disagreement falsifies this narrow correspondence claim. A missed expected
reuse or changed dispatch fails the registered pattern without establishing
unsoundness. Missing, unsupported, malformed or interrupted evidence and
failed controls are inconclusive. Preserve all deviations and costs.

## Execution limits and trusted boundary

Use the [qualified build](../../../toolchain-and-collaboration/RT-11/PRIMED-ARCHIVE-WITHDRAWAL-01/qualified-build.json)
from `023c590405e6527689e015389b48e3b2ae882f51`, identical draft tree
`42d13d9f7cdfff5fa3a8bc68e782aca64f96a0ea`. Pin that Linux server,
Boogie, dotnet and Z3 by SHA-256. Retain the isolated setup and check its
qualification receipt. Use two distinct clean detached worktrees at R,
one first and one clean invocation respectively, then one archive audit.
Set Q to /workspace/scratch/rt11-qualification-58a180fd, OUT to a new
absolute directory outside either checkout, and R as above. Record status,
elapsed time, stdout and stderr for each command. No rebuild, retry,
network service beyond loopback, or observer changes. Per RPC timeout 90s.
Stop on process failure or timeout, retaining partial checkpoints.

```sh
D=research/formal-verification/RT-33/FORWARDED-PUBLIC-DOMAIN-01
timeout -k 5s 300s sh "$Q/with-tools.sh" python3 -B "$D/run.py" "$R" first "$OUT/first.json.gz"
# Switch to the second clean checkout at R.
timeout -k 5s 300s sh "$Q/with-tools.sh" python3 -B "$D/run.py" "$R" clean "$OUT/clean.json.gz"
timeout -k 5s 120s sh "$Q/with-tools.sh" python3 -B "$D/audit.py" "$R" "$OUT/first.json.gz" "$OUT/clean.json.gz"
```

Trust the local OS, MCP transport, observation wrappers, server instrumentation
and the qualified legacy toolchain for what actually ran. The oracle checks
the fixed source semantics and recorded identities. It cannot independently
derive the opaque admission context, validate arbitrary VCG translations or
prove execution on macOS. [ADR-039](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/039-unified-compilation-and-contract-verification.md)
and [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md)
remain unchanged. Global c4 stays open even on success. This server embeds
one generator and exposes no compatible second production renderer through
MCP. The pre-forwarding revision `775a92b5bb64698f18b34af3d1c82f9dca1e7afa`
cannot accept this same argument shape. A matched generator transition
requires separately qualified compatible builds and its own registration.
