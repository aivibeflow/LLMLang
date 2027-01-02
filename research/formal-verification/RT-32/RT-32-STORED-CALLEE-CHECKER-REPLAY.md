# RT-32 — An exact stored callee across ordinary checker changes

- **Registry study** `spg-lean-translation/c3`
- **Experiment** `RT-32-STORED-CALLEE-CHECKER-REPLAY-01`
- **Status** Completed for ordinary scalar checker availability and replacement. Issuer retirement remains open.
- **Decision status** Exploratory
- **Baseline** `489f4f227125481d5ae194185a82c8ef04a6b109`
- **Evidence** Maintained Toolchain, genuine stored runs, exact Boogie inputs and independent identity review
- **Updated** 2026-12-20

## Question and scope

The [stored callee issuer study](RT-32-STORED-CALLEE-ISSUER-BOUNDARY.md) checked the exact fixed caller and its callee in two Lean builds and compared issuer policies offline. This follow-up asks whether genuine ordinary run rows permit a new verification or publication after the currently configured checker becomes unavailable. It holds the original caller, selected callee, signatures and provided and required contracts fixed. It uses two actual Z3 4.13.3 executables of different provenance under the same Boogie route.

The legacy edition `0.1.0.0.0` caller is a no-argument I64 function that makes one exact pinned call. The callee returns literal 42 and both use the postcondition `result == 42`. The call compatibility obligation ID is `d788bb5d7c6c63ffd447b582a0b2dfcdd82e75d0327c96679cc11d97487a12dd`, matching the prior experiment. An ordinary run records the scoped obligation, status and verifier context. The public API and stored call-run projection in this build provide no Lean evidence admission or authenticated retirement operation for this role.

## Methods

The [initial protocol](STORED-CALLEE-CHECKER-REPLAY-01/protocol.json) fixes the original caller and checker identities. A routine package version edit clears verification rows before the server regenerates obligations. The [follow-up protocol](STORED-CALLEE-CHECKER-REPLAY-01/version-follow-up.json) records this observed boundary before the retained replay and separates two workspace routes.

1. In a clean catalog, import the genuine package verified under Z3 A, then open it without editing. Preview with the configured checker unavailable, with Z3 B, on a repeat B request, with the checker unavailable again and after restoring B. Read the source and exact run history after each action.
2. Open the same imported snapshot separately and edit only the version from `1.0.0` to `1.0.1`. Observe the removal of prior verification rows from the draft and the unchanged caller and selected callee. Attempt the required commit with no current checker, then retry that same revision with B restored.

```mermaid
flowchart LR
  original["Genuine package and two verified A runs"] --> imported["Exact cold import"]
  imported --> frozen["No source or version edit"]
  frozen --> error["Missing checker yields ERROR"]
  error --> check["Current B verifies"]
  check --> miss["Missing B yields ERROR with A/B history visible"]
  miss --> restored["Restored B verifies"]
  imported --> edit["Version-only draft clears previous run rows"]
  edit --> reject["Required commit refuses without a current checker"]
  reject --> publish["Restore B and publish the same revision"]
```

The two paths distinguish historical applicability from ordinary edit invalidation. The harness never adds historical runs to the draft. The version changes the binding row's version identity while preserving its interface, implementation and scope fields.

The [runner](STORED-CALLEE-CHECKER-REPLAY-01/check.py) captures actual Boogie input separately in the A and B catalogs. It extracts the emitted caller, confirms the exact call to the required callee procedure, reads literal 42 and compares the reconstructed calling scope with the prior SPG facts. The [independent comparison](STORED-CALLEE-CHECKER-REPLAY-01/compare.py) recomputes every run identity from the exact sidecars and checks their order, retained membership and current outcomes.

## Results

| Request | Current outcome | Retained call history after request |
| --- | --- | --- |
| Imported unchanged workspace, checker unavailable | ERROR with no current proof closure | Two A VERIFIED runs, one new ERROR |
| First B preview | VERIFIED with a toolchain digest distinct from A | Three VERIFIED, one ERROR |
| Repeat B preview | VERIFIED, zero reported verdict reuse | Four VERIFIED, one ERROR |
| B unavailable again | ERROR despite earlier successful A and B history | Four VERIFIED, two ERROR |
| Restore B | VERIFIED | Five VERIFIED, two ERROR |
| Version-only candidate, required commit while checker unavailable | VerificationFailed, no new package | One ERROR after the edit cleared candidate runs |
| Restore B and retry the version-only candidate | VERIFIED, published | One ERROR and one new VERIFIED for the same obligation |

All three unavailable checks identify the missing configured Z3 executable. The original package retains its two verified runs after the version edit and refused commit. B's ordinary toolchain digest differs from A's while both report the same upstream version. Their actual submitted Boogie assertion inputs match at SHA-256 `06e78abc57598a4f115a195cbe8bb2f819844bdcbfd089f997ea04c1a7349a6c`.

The [stable ledger](STORED-CALLEE-CHECKER-REPLAY-01/evidence.json) is byte-identical under Python hash seeds 37 and 91. The [first](STORED-CALLEE-CHECKER-REPLAY-01/exact-37.json) and [second](STORED-CALLEE-CHECKER-REPLAY-01/exact-91.json) sidecars preserve separate snapshot, run and timestamp identities. The [summary](STORED-CALLEE-CHECKER-REPLAY-01/summary.json) derives the counts from both. The results table presents categorical observations.

## Decision boundary and reproduction

The [portable provider work](RT-32-PORTABLE-PROVIDER-CLOSURE.md) compares selected provider versions. The [local conditional authority experiment](RT-32-CONDITIONAL-PROOF-PUBLICATION-AUTHORITY.md) models transactional authority in an isolated fixture. Here configured checker availability changes in the maintained ordinary route while the scalar call remains exact. Its verifier digest identifies observed toolchain inputs. Authenticated issuer retirement and acceptance of genuine Lean evidence for this obligation still require a maintained admission surface. The [registry criterion](../../research-management/registry/stage-2.json) remains open under [ADR-082](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/082-native-verification-ir-and-vcg.md) and [ADR-083](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/083-self-hosted-sat-smt-and-certified-proof-checking.md).

Use the Linux x86-64 prepared Toolchain and libraries. The server build source is `a2a7aeafc57fea583161ce7ab5b8aa4e7ba56cb1`; its selected source and lockfile agree with the baseline. Tools are CPython 3.12.14, Boogie 3.5.5 and two Debian builds of Z3 4.13.3. The ledger records exact source and executable hashes. Set `Z3_A` to the cached executable `z3-4.13.3/usr/bin/z3` and `Z3_B` to `z3-debian-pinned/usr/bin/z3`.

```sh
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$PWD" "$LLMLANG_SERVER" \
    "$BOOGIE" "$Z3_A" "$Z3_B" "$out/exact-$seed.json" > "$out/stable-$seed.json" || exit 1
  cmp "$out/stable-$seed.json" "$study/evidence.json" || exit 1
done
python3 -B "$study/compare.py" "$study/evidence.json" "$out/exact-37.json" "$out/exact-91.json" \
  | cmp - "$study/summary.json"
```

Self-reviewed Q1–Q5 against ordinary source, exact scope and run identities, current failure and restoration controls, and the open authority edge. Hosted Mermaid rendering and separate researcher review remain pending.
