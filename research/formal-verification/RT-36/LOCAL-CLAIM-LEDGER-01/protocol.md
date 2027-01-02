# LOCAL-CLAIM-LEDGER-01 — Signed publication after an ordinary MCP commit

**Study** `conditional-proof-authority`, c2 in the
[registry](../../../research-management/registry/stage-2.json).
**Status** Prospective. Base `aa6074dbf2ea2333acca53531f2267a66abe8d3c`.
No observations or decision. Preserve the exact published protocol commit.
[ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md)
and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md)
continue to apply.

Can the [server client API](../../../../draft/build/server/premise_authority.py)
publish a revocable claim about an exact scalar implementation under two
issuer policies while preserving its ordinary local verdict? The previous
[signed comparison](../SIGNED-PREMISE-POLICIES-01/REPORT.md) simulated the
policy gate and used a dispute flag. This study requires persistent signed
objections and independent readers of the actual owner database through the
supported API. It distinguishes an authoritative local claim from an SPG
commit. No change to package eligibility or native proof policy follows.

~~~mermaid
flowchart LR
    V[Verify workspace] --> P[Commit package]
    P --> S[Inspect exact snapshot]
    V --> R[Register local verdict and obligations]
    S --> R
    R --> A[Check signed votes in transaction]
    W[Withdraw issuer] --> A
    A --> H[Publish immutable receipt]
    H --> C[Recheck current applicability]
    W --> C
~~~

The package remains published. Separate transactions must check current
authority both at claim publication and at subsequent use. This trades
offline availability for immediate local withdrawal. A preview alone would
retain stale authority.

## Frozen comparison

Use [operations.json](operations.json) in file order. Separate fresh daemons
publish direct and two-edge callers of the same leaf returning 31 and an
unrelated control returning 73. Each issuer signs the full captured request,
response, revision, query digest and snapshot by reference through the claim
digest and exact obligation. The server supplies the trusted local caller
body and public refinement verdict. Require approvals on every edge and
non-root body. This measures issuer authorization of trusted solver results.
No independently checked proof or strict solver admission is inferred.

Use [run.py](run.py) once. Generate three fresh local Ed25519 keys and label
them A, B, C in ascending raw public key order. Never record private keys.
Use one and two distinct approvals per role with an active objection veto.
Both stores receive the same inputs. Freeze the following sequence for each.

1. Attempt publication empty and after submitting votes signed over another
   claim. Each stale signature must be rejected.
2. Preview one signature per role, then two. Use A and B on both related
   callers and B and C on the control. Only the single threshold may close
   with one. Both previews must then close.
3. Publish direct and control, leave chain pending, retire A and request
   publication on all. All A receipts remain historical and inactive.
   Only the single threshold can still publish either related subject.
   The control stays active under both policies.
4. Add C for both affected subjects and republish all. Both policies must
   admit all three. B then signs objections to all chain premises. Closure
   stays complete, chain publication and applicability fail, and other
   subjects remain eligible. Reopen for readback. No historical erasure.

Record 3 upstream attempts, 2 policies × 9 phases × 3 subjects = 54 decisions,
including 34 publication requests (17 per policy), and every ballot outcome.
A repeated publication with the same consumed votes returns the existing ID.
These are paired deterministic cases with shared inputs, unsuitable for
population estimates. Report all failures, elapsed cost, missing units,
actual signatures, requests, responses, query bytes and tool versions. A
missing upstream verifier, timeout or unsupported profile leaves the affected
claim inconclusive. Count any stale grant, wrong quorum, missing role admitted,
unexpected refusal on valid input, changed local verdict, active withdrawn
receipt, collateral invalidation or lost history as a falsifier.

## Execution after publication only

Use a clean Linux checkout at the confirmed shared SHA in PROTOCOL_SHA.
Use Python 3.11+ with cryptography 50.0.0, Rust 1.85.1, Boogie 3.5.5 on
.NET 8 and Z3 4.13.3. Export absolute BOOGIE and Z3 paths. Use an external
empty build directory. The existing Boogie capture wrapper copies exact input
bytes and delegates to the selected tool. No paid services or retries.
Allow 30 minutes for compilation, 600 seconds for collection and 60 seconds
for checking. Preserve stderr, exit codes and incomplete output on failure.

~~~sh
set -eu
study=research/formal-verification/RT-36/LOCAL-CLAIM-LEDGER-01
out=$(mktemp -d)
export CARGO_TARGET_DIR="$out/build" CARGO_PROFILE_DEV_DEBUG=0 PYTHONHASHSEED=91
sha256sum -c "$study/inputs.sha256"
timeout 1800 cargo build --locked --manifest-path draft/build/server/Cargo.toml --bin llmlang-server -j2
export SERVER="$CARGO_TARGET_DIR/debug/llmlang-server"
timeout 600 python3 -B "$study/run.py" "$PROTOCOL_SHA" "$out/raw.json"
timeout 60 python3 -B "$study/audit.py" "$PROTOCOL_SHA" "$out/raw.json" > "$out/counts.json"
~~~

[The checker](audit.py) imports neither producer nor server. It reconstructs
source chains, native obligation and run identities, checks query bytes and
signatures, and derives the exact ordered trace from a separate phase table.
Output rows give threshold, phase, closure, allowance, successful publication
request and count. Require rejection of omission, duplication, wrong subject,
changed eligibility, erased history and flipped stale outcome. The oracle
shares Python, cryptography, raw MCP responses and the trusted server.
The owner controls the ledger and delivery of votes. No claim about a
remote issuer, OS rollback, concurrency races, general theorem checking or
withdrawal inside commit_workspace is tested. Retain any unmet part of c2.

## Amendment 1 before collection

The published protocol at `06b32a5fc61fc4e8d961017f2a23cb28e452663a`
failed its mandatory input check. The original manifest pinned the MCP
client from the development base. The integrated tree already included
`82c7331e69ab06245d6ea362415fff75b025716b`, adding the offline Boolean
evidence branch to the command-line main function. The imported MCP
transport and calls used here are unchanged. A second checksum-only
inspection on the clean original commit preserved the [diagnostic
receipt](preflight-06b32a5f.json), including the expected and actual hashes.
Twelve other files matched. No build, collection, vote, decision or audit
was attempted on that revision. Initial elapsed time was not separately
recorded. The receipt times only the diagnostic check.

Pin the integrated MCP client in [the manifest](inputs.sha256). Keep the
other inputs, eligibility rules, commands and budgets unchanged. Run the
single planned series only after publication of this amendment, with
PROTOCOL_SHA set to its confirmed shared commit. Require a clean tree and
all thirteen matching files before starting the build.
