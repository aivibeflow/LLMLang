# Which benchmark obligations reach ordinary verification?

**Study** `contract-corpus-routing/c3` · C3-FULL-ROSTER-01 · 2026-12-25
**Outcome** Full availability refuted at the pinned build. Criterion open.
**Decision** Exploratory under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

All 40 cases reached the ordinary Toolchain. The decisive gaps remain
POB-006 O1 and POB-025 O1 and O2. Neither a passing finite example nor
a successful nearby scalar proof supplies those missing roles.

## Prospective comparison

The [protocol](protocol.md), [generator](freeze.py) and [expected roster](expected.json)
were pushed to `work-1098-corpus-routing-dec25` and confirmed by
`git ls-remote` at `7eccdcb8a37f15c1887a37e66fe68bca2efb7387` before
the build and measurements. Base `1233bb1dc2c38873df7735e62ec8f39e9300a982`
pins the benchmark, helpers, source and lockfile. The draft tree is
`42d13d9f7cdfff5fa3a8bc68e782aca64f96a0ea`. Original case claims,
dependencies and finite controls define the oracle. The route assignments
use the selected representations and prior knowledge of dispatch. This
is a prospective regression comparison with known fixtures, without a blind sample.

```mermaid
flowchart LR
  C[40 case specifications] --> E[56 expected obligations]
  C --> F[108 finite controls]
  A[Pinned ordinary authoring helpers] --> V[MCP verify_workspace]
  V --> R[Role and subject records]
  V --> W[Forwarded solver input or built-in model]
  R --> J[Compare by case and profile]
  W --> J
  E --> J
  J --> G[Three missing formal obligations]
```

The [binding table](summary.json) maps each original obligation to
[raw files](raw) by filename stem. Its profile rows give stem, selected
implementation label, observed route, workspace status and number of
checks in that route, including helpers. POB-013 and POB-024 rerun the
same joint package and select admit and translate respectively. POB-005
uses all ten concrete increasing triples. POB-029, 032 and 034 separate
the two claims. Multiple obligations can share one conjunction. The
[finite controls](finite.json) independently yielded 68 bounded passes
and 40 counterexamples across the original variants.

| Route | Ordinary profiles | Comparison |
| --- | ---: | --- |
| Scalar Boogie | 38 | Body and refinement procedures matched the captured input. The omitted sum tail failed body conformance with verified refinement. |
| Direct Z3 sequence | 2 | First match verified. Skipping the first position yielded UNKNOWN with a countermodel on the same predicate. |
| Direct Z3 state | 11 | Four construction checks per tree and 11 managed updates for the frame fixture. |
| Direct Z3 floating | 1 | Identity body and public refinement verified. |
| Built-in concurrency | 1 | Both checks verified under primitive assumptions. The workspace was PARTIALLY_VERIFIED. |

These 53 profiles cover selected encodings of 38 cases and include two
negative controls. Profile counts measure executions. The [earlier scope
review](../C3-RESIDUAL-REVIEW.md) separately classifies the original
obligations. Its conditional and finite limits still apply. The current
comparison checks roles, contracts and dispatch, without independently
proving formula equivalence for every encoding or running every original
mutant as a production program. Solver and server verdicts remain trusted.
No native execution, new proof certificate or language change is claimed.

## Exact refusals and next test

The [five strict attempts](raw/strict.json) used the [existing probe](../C3-MAINTAINED-TOOLCHAIN-01/probe.py)
and [separate finite oracle](../C3-MAINTAINED-TOOLCHAIN-01/oracle.py).
All five commits refused without solver input. Both cleanup bodies
had pending process cases and recorded assumptions. Independent inner
scope cleanup succeeds on 8/8 reference inputs and 5/8 deferred inputs.
No generated trace role distinguishes them. Test a source-derived,
once-only release after acquisition at that same inner boundary on the
multi-owner Drop body, including the three failing paths.

The direct typed reference, decrement alternative and shifted request
all returned UNSUPPORTED. Of 20 diagnostic inputs per body, six satisfy
admission. Both positives satisfy each claim six times. The shift keeps
three selected positions in bounds and returns the requested element on
zero. Test signed index generation before the redirect guard and the
dependent address and value on that same ByteSlice. An eventual safe
load alone would miss the shifted position. These two families prevent closure.

## Reproduction

Linux x86-64, CPython 3.12.14, Rust 1.85.1, Boogie 3.5.5.0, Z3 4.13.3.
Use executable boogie and z3 on PATH, the normal server test dependencies
and a C compiler. Exact SHA-256 identities follow. Debug executable bytes
can vary with the build directory.

| Artifact | SHA-256 |
| --- | --- |
| Cargo.lock | ea9db76288df58b696d713508d2745c8d8a7d12e8b1469bfe78a54035547f6aa |
| Server | c6a96a1349faa7195ce8062f8767b53283860302248741114ffed3911ce2b576 |
| Boogie launcher | f12bb65978acce5285020d3bfa1d187a3818a84cdfc76b104d658cbb866ceea9 |
| Z3 | 1cc0766515f49af2b79d2243685f496814b0feb9ceab28744cfecdbf7c5f5d9c |

From repository root, audit the archive first. Then reproduce live.

```sh
set -eu
d=research/formal-verification/PROOF-OBLIGATION-BENCHMARK/C3-FULL-ROSTER-01
(cd "$d" && sha256sum -c SHA256SUMS)
out=$(mktemp -d)
python3 -B "$d/check.py" > "$out/archive"
cmp "$out/archive" "$d/summary.json"
cargo +1.85.1 build --locked --manifest-path draft/build/server/Cargo.toml \
  --bin llmlang-server --target-dir "$out/target"
python3 -B "$d/live.py" "$out/target/debug/llmlang-server" "$out/live"
python3 -B "$d/check.py" "$out/live" > "$out/result"
cmp "$out/result" "$d/summary.json"
```

[Checker](check.py) rejects omission, duplication, stale revision, subject
swap, altered verdict and changed wire. It invokes the separate strict
checker with its five corruptions. An early launch preceded linking.
Setup retries fixed helper imports for 004/029/032/034, error response
decoding for 016, string bodies for 026 and directory selection for 028.
No changes to the server, fixtures, expected outcomes or protocol.
The clean sequential replay at `7be2a64b1011c3b06ec589c341ab49d9fd824132`
used the same built server and reproduced authoring operations and
backend streams byte for byte for all 53 routed profiles, plus the five
strict dispositions. Workspace IDs and temporary paths vary.
