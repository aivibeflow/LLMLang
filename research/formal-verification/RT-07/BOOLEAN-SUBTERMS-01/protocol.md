# RT-07 BOOLEAN-SUBTERMS-01 prospective protocol

Study certificate-source-correspondence/c4, PLAN §2.3. Development selected,
no held-out claim. Pending shared publication and coordinator approval.
No change to ADR-083, the verifier, existing CI policy or criterion status.

## Question and decision

Can an offline CI prerequisite for the [required preview replay target](../../../../draft/build/server/tests/required_boolean_replay_target.py)
detect incorrect declaration-order variable decoding or evaluation even if
the actual history checker still accepts the certificate? Recommend adding
this prerequisite to that target's CI invocation only if all checks below
pass. Otherwise defer integration and retain the first discrepancy.

[BOOLEAN-ROWS-01](../BOOLEAN-ROWS-01/REPORT.md) proves the row loop subject
to an evaluator contract. [Wire.lean](../../RT-33/BOOL-WIRE-REFINEMENT-01/Wire.lean)
defines variables by declaration index and testBit. The earlier wire study
compares root truth tables and accepted suffixes. This check inspects every
parsed occurrence, including short-circuited children. It neither repeats a
suffix census nor supplies a universal proof. The [history path](../../../../draft/src/server/sequence_proof.rs)
calls boolean::replay on a freshly lowered query. Here the wire comes from
the retained service archive. The source-to-wire translation, toolchain,
extraction, observer, archived manifest and pin provenance remain trusted.
No live daemon, new workspace verdict, Logos discharge or proof CI receipt.

```mermaid
flowchart TD
  P[Stdlib run and body obligation] --> K[Match payload and exact query key]
  W[Archived service wire] --> K
  K --> R[Production Rust parse, check and subterm values]
  W --> B[Client parser and bit sets]
  T[Typed replay target and scalar values] --> A[Ordered trace audit]
  B --> C[Compare every node and row]
  R --> C
  C --> A
  P --> A
  A --> G[CI exit status and preview pins]
```

## Frozen inputs and procedure

Base f694e6169a311265a79992b59103e05efb8b8d98, tree
626cf46aa5c1352ec1c50dcbfbd12ddf6645a7cc. [Manifest](manifest.json)
binds exact bodies by SHA-256 of UTF-8 canonicalBody, implementations,
contexts, obligations, runs, language and registry, exact wires and complete
certificates. All premises are inline. No separate assumptions. The
[checksums](inputs.sha256) cover executable inputs and references.
Never regenerate the manifest during collection.

After the coordinator confirms the reachable registration SHA, its tree
and authorization, use a clean detached checkout of that SHA. Record both
identities, clean status, Linux x86-64, CPython 3.12.16, rustc 1.85.1
(4eb161250), executable digests, stdout, stderr, exit and elapsed time
outside the tree. One attempt, one worker, 300 seconds, 2 GiB RAM and
256 MiB temporary disk. No network, retries or substitutions. From root,
with OUT set to a fresh external directory, run

```sh
set -eu
d=research/formal-verification/RT-07/BOOLEAN-SUBTERMS-01
sha256sum -c "$d/inputs.sha256"
timeout 300 python3 -B "$d/ci.py" > "$OUT/traces.jsonl" 2> "$OUT/pins.log"
```

[check.py](check.py) includes the unchanged production block from MAX_VARIABLES
through Query and the full rows module. [probe.rs](probe.rs) visits the actual
AST in postorder with arities, assertion separators and row zero first.
The independent reference maps names to sets of valuation numbers and
computes set operations on the separately parsed client tree.
[ci.py](ci.py) also reconstructs each node from the existing typed target
and its scalar evaluator, independently recomputes the obligation and
query pins via the live adapter and compares them to package pins.

Require exactly 16 ordered traces. For first then zip require the original
accepted, last close removed, first not made binary and appended xor each
undecodable, then final selection 255, missing last byte and appended wire
space with original payload each decoded and refused. Recompute the expected
key on every changed wire. Require exact per-node agreement and both pins.
Finally on zip alone, compile two independent temporary substitutions
specified in check.py, clamping either decoded variable index or evaluated
bit index to zero. Require acceptance and unchanged root in both, with
exactly one mismatch each. The right variable must change from v1 0011 to
v0 0101 or v1 0101 respectively. Any missing, extra, reordered or altered
record, unexpected refusal, acceptance, discrepancy or control failure
defeats the recommendation. Infrastructure failure is inconclusive.
Preserve failures and unobserved cases. Report all 16 individually with
costs and scope, without treating related rows as independent samples.
