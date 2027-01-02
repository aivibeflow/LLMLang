# RT-07 — Which source claims survive certificate replay?

**Study** `certificate-source-correspondence/c2` · PROFILE-REPLAY-01 · 2026-12-25
**Baseline** `fc466d203ee400e5f3d482fa11819860e5d53777`, branch `work-1098-certificate-source-dec25`
**Outcome** Both ordinary certificate profiles traced for the pinned server. The study remains partial under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md). No product or policy change.

## Question and preregistration

For each admitted profile, can a reader trace the source terms through the real encoder and parser, reproduce the selected verification run, and distinguish essential premises from redundant assertions and invalid proofs? A profile here is a format with a production writer, a designated checker and an ordinary package replay route, following the [earlier inventory](RT-07-CERTIFICATE-ADMISSION-PROFILES.md). The [mutable cursor result](RT-07-MUTABLE-CURSOR-CERTIFICATE-BOUNDARY.md) showed why package membership alone is insufficient.

The [protocol](PROFILE-REPLAY-01/protocol.md) and paired-bound inputs were pushed at `f5a809f35e71a329c5819740751008aba2ee2668`. After the initial package observations, the [extension](PROFILE-REPLAY-01/extension-protocol.md) at `a43731eaaa6e0f6dad52ffe56a1f6c375cbea5ef` was published as extension.md and renamed unchanged for registry discovery. It added a separate exact-layout source entry and crossed checks. Both full tips were confirmed with git ls-remote on the isolated branch before their respective trials. A wrong history match, acceptance of an invalid proof, a false source claim accepted, or unexplained disagreement with the independent interpreter would falsify the affected finding.

## Admission inventory

The [machine inventory](PROFILE-REPLAY-01/extension.json) scans all draft/src Rust writer calls and the ten shipped verification_runs tables. The example-proof writer is a test. Only stdlib carries certificates, one first-event and one zip. The generic [envelope](../../../draft/src/library/verification_certificate.rs) is a transport. Admission depends on the two checked routes below. CPC, LRAT and Lean/Logos have no such production writer and replay pair at this commit.

| Format | Source and lowering | Admission and parser |
|---|---|---|
| llmlang-bool-enumeration/v1 | [Sequence verifier](../../../draft/src/server/sequence_proof.rs) recognizes the loop syntax, exits, pull order and exact pair. Body history excludes framing and C-string provider dependencies. | [Native checker](../../../draft/src/server/boolean_certificates.rs) parses bounded ASCII declarations and assertions, constants, variables, not, and, or, equality and implication. It checks one false assertion index per valuation in declaration order after a 64-byte query identity. |
| alethe/carcara-qf-lia-v1 | [State extractor](../../../draft/src/server/state_verification.rs) maps parameters, literals and component paths to fields. [State solver](../../../draft/src/server/state_solver.rs) assigns sorted argument names, adds signed or unsigned ranges and asserts the negated invariant. It supports Bool and integer constants, field selection, negation, conjunction, disjunction, equality and inequality, order, addition and subtraction. Staged writes and observations are ineligible. | [Certificate bridge](../../../draft/src/server/proof_certificates.rs) wraps the exact assertions in QF_LIA and sends problem and Alethe bytes to Carcara. Successful process exit, empty stderr and the exact trimmed result valid are required. A producer is optional. |

For both formats [history lookup](../../../draft/src/server/verification_runs.rs) uses a verified run and a matching obligation. The [independent audit](PROFILE-REPLAY-01/audit.py) reconstructs the full active table projection, call obligations, dependency snapshot IDs, Linux target, manifest, selection, rule and query contexts, obligation hashes and run IDs from the captured program and shipped packages. The run ID covers the obligation, verdict, toolchain and timestamp. It does not cover proof bytes. The checker must revalidate those bytes. Legacy state rows without a query digest can also become candidates for rechecking. This experiment uses current rows.

## Ordinary results and independent controls

Each of two complete runs covered six certificate-bearing obligations. Across three cold package imports, all six obligations selected the original evidence and avoided the corresponding solver call. In each run the six truncated and six foreign payloads produced zero history hits for these obligations and twelve fresh exact solver queries. The selected claims were true and verified again. Boolean evidence can be regenerated after a solver check. The damaged state cases had no checked certificate. The stdlib report as a whole remained PARTIALLY_VERIFIED. The initial audit assumed VERIFIED for that aggregate and was corrected to check both levels. An initial development capture lacked the full projection. Two fresh captures include it.

| Source role | Source interpretation conditional on lowering | Discriminating control |
|---|---|---|
| First event | For the stored loop, one pull returns the same item on yield and None on exhaustion. Both valuations select false assertion zero. | Withholding either branch guard admits the opposite valuation. |
| Zip | Left is pulled first, the right pull depends on the left event and both items form the ordered pair. All four valuations select false assertion zero. | Changing order, second-pull condition or pair correctness gives respectively 4, 2 and 1 violating valuations. |
| Paired bounds | A copied U8 floor and I8 peak satisfy low ≥ 0 and high ≤ 127 on all 65,536 pairs. The supplied [proof](PROFILE-REPLAY-01/bounds.alethe) assumes those two bounds and the failed conjunction. | Signed floor or unsigned peak each produces 32,768 failing pairs and an ordinary rejected witness. The computed copy floor + 0u8 is unsupported. |
| Exact-layout left and right | Both stored I64 balances are zero. Each local check refutes the negation of 0 ≥ 0. Identical Alethe payloads remain scoped to different paths and obligation hashes. | Left −1 fails only the left rule. A parameterized exact child fails at authoring. |
| Exact-layout enclosing record | The left and right projections satisfy 0 ≤ 0. The check carries the exact structure, type and layout identities. | Left 1 fails only the enclosing invariant. The two U16 port literals are preserved in state and play no part in either predicate. |

[Raw package A](PROFILE-REPLAY-01/raw-a.json.gz) and [B](PROFILE-REPLAY-01/raw-b.json.gz) preserve requests, checks, captured solver assertions, Carcara calls, imported program and history. [Exact layout A](PROFILE-REPLAY-01/layout-a.json.gz) and [B](PROFILE-REPLAY-01/layout-b.json.gz) extend the [earlier nested study](RT-07-NESTED-CONSTRUCTION-CERTIFICATES.md) to type-pinned records in edition 2.5.9.1.1. The flat and shipped runs use 2.5.8.1.1. The supplied state proofs were untrusted cache inputs for initial publication only. A fresh daemon imported each ordinary package without that cache or a producer. Damaged images were disposable, never published.

The [detached results](PROFILE-REPLAY-01/audit.json) pair actual checker outcomes with Z3 and independent Boolean valuations. The [Rust entry](PROFILE-REPLAY-01/replay.rs) imports the maintained checker unchanged. Rebinding the query key after each premise change isolates the truth test. The actual filter wire declares nine Booleans, exceeding the parser limit of eight even with all 512 witness bytes. The wrong-sort control also fails. The integer cursor remains outside this format.

Removing the floor lower bound, peak upper bound or failed conjunction separately makes the state problem SAT and Carcara rejects the unchanged proof. Removing the floor upper or peak lower bound separately leaves UNSAT and the proof valid. Removing the sole assertion from either literal problem leaves SAT and invalidates the corresponding proof. These are detached premise tests. The production lookup still uses the exact current scope even for redundant bounds. [Crossed controls](PROFILE-REPLAY-01/extension.py) recorded 42 checker calls, comprising 38 truncated or mismatched inputs, two unchanged literal proofs with missing assertions and two valid literal controls. Only the last two passed. Seven ledger mutations covering omission, duplication, stale selection, wrong subject, flipped status, substituted query and changed invariant were refused.

## Reproduction and dependencies

Run from a clean checkout containing the study with CPython 3.12.14, rustc 1.85.1, Z3 4.13.3 and [Carcara 1.2.0](https://github.com/ufmg-smite/carcara/releases/tag/carcara-1.2.0). Set Z3 and CARCARA to absolute executable paths. The persisted runs bind executable hashes, including the debug server. A different build path can change that hash. Compare fresh receipts with each other first.

~~~sh
set -eu
s=research/formal-verification/RT-07/PROFILE-REPLAY-01
out=$(mktemp -d)
export SERVER=$PWD/draft/build/server/target/debug/llmlang-server REPLAY=$out/replay
cargo build --locked --manifest-path draft/build/server/Cargo.toml
bash "$s/build.sh"
for seed in a b; do
  timeout 900 python3 -B "$s/collect.py" > "$out/raw-$seed.json"
  timeout 900 python3 -B "$s/layout.py" > "$out/layout-$seed.json"
  gzip -n "$out/raw-$seed.json" "$out/layout-$seed.json"
done
python3 -B "$s/audit.py" "$out/raw-a.json.gz" "$out/raw-b.json.gz" > "$out/audit.json"
python3 -B "$s/extension.py" "$out/raw-a.json.gz" "$out/layout-a.json.gz" "$out/layout-b.json.gz" > "$out/extension.json"
cmp "$s/audit.json" "$out/audit.json"
cmp "$s/extension.json" "$out/extension.json"
~~~

Both comparisons were silent on success with the pinned executable and archived raw captures. Volatile IDs are checked within each run. The comparison retains semantic outcomes, obligations and detached results. The initial server build produced unused-code warnings. No CI or human review is claimed.

The result covers each current admission profile at concrete source sites. It does not certify all terms, the extraction implementation, executable behavior, checker soundness or the generality of automatic proof production. The trusted base includes SPG source resolution, lowering and context selection, the native checker or configured Carcara binary and process boundary. A required-certificate deployment would need a separate admission policy because fresh trusted Z3 can discharge a claim. Filter support would require a changed encoding or checker budget. Cursor support would require a checked integer route. Neither change was made.

```research-verdict
{
  "study": "certificate-source-correspondence",
  "criterion": "c2",
  "protocol": {"commit": "f5a809f35e71a329c5819740751008aba2ee2668", "path": "research/formal-verification/RT-07/PROFILE-REPLAY-01/protocol.md"},
  "observations": [
    "research/formal-verification/RT-07/PROFILE-REPLAY-01/raw-a.json.gz",
    "research/formal-verification/RT-07/PROFILE-REPLAY-01/raw-b.json.gz",
    "research/formal-verification/RT-07/PROFILE-REPLAY-01/layout-a.json.gz",
    "research/formal-verification/RT-07/PROFILE-REPLAY-01/layout-b.json.gz",
    "research/formal-verification/RT-07/PROFILE-REPLAY-01/audit.json",
    "research/formal-verification/RT-07/PROFILE-REPLAY-01/extension.json"
  ],
  "independent_check": "research/formal-verification/RT-07/PROFILE-REPLAY-01/audit.py",
  "outcome": "Both ordinary formats traced through actual encoders, parsers and cold verification runs. Each of six exact obligations rechecked. All damaged history candidates missed. Detached premise controls separated essential from unused bounds.",
  "limitations": "Concrete profiles at the pinned revision. Automatic export, arbitrary source soundness, trusted solver fallback and separate Logos verdict trust remain outside this result."
}
```
