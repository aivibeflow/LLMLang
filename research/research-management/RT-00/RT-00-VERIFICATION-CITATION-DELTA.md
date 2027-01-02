# RT-00 citation delta for verification and X64 research

[PLAN §0.1](../../../PLAN.md#01-reconcile-the-research-corpus) calls for checking external references and identifying the affected claims. This follow-up compares the [earlier citation checkpoint](RT-00-CITATION-CONTINUATION.md) at `3b05328c8a0157028a78e123fb681674af010fce` with the verification branch at `e80332e5c07acb492cf51fe142cb7d6bda26ba95`. It checks every added request URL in the pinned delta and uses public Git blobs to recover sources for selected inaccessible routes.

```mermaid
flowchart LR
    Old["Earlier immutable citation tree"] --> Delta["New rendered HTTP and HTTPS requests"]
    Current["Verification and X64 checkpoint"] --> Delta
    Delta --> Head["Initial HEAD requests without redirects"]
    Head --> Transport["Preserve the observed route disposition"]
    Transport --> Fixed["Pin relevant alternative source blobs"]
    Fixed --> Claim["Clarify source scope and remaining gaps"]
```

The historical Markdown parser supplies the exact containing path and Git blob, the start line of the containing block and the requested fragment. The request inventory groups links by URL after removing fragments. A HEAD check concerns transport availability on this host. It leaves the returned representation, fragment rendering and claim interpretation as separate checks. For recovered sources, the runner obtains the public GitHub file bytes and independently recomputes each Git blob ID. This process preserves the original route and result in the archival receipts.

## Observations and repairs

| Scope | Earlier pin | Current pin |
| --- | ---: | ---: |
| Research Markdown and MDX files | 1,392 | 1,512 |
| Distinct HTTP(S) request URLs | 1,232 | 1,254 |
| Rendered HTTP(S) occurrences | 2,503 | 2,535 |

The 22 added request URLs account for 22 occurrences, and all earlier request URLs remain in the current pinned tree. Fifteen new routes returned HTTP 200. Seven had no HTTP response because curl exited at the transport layer. Five transport-failed sources have exact public Git alternatives. Their effect on the referenced claims differs:

- Three cvc5 hosted pages have corresponding proof-production, CPC and Alethe documentation files at cvc5 commit `282d5e0c84baf49c780704c532f87ba66d8b513d`. These same source files occur in the pinned [proof-format inventory](../../formal-verification/RT-33/RT-33-SMT-PROOF-INVENTORY.md). The strict-evidence discussion now cites those immutable files.
- The SMTCoq repository README at `53608432daeae58cf1b7e8dfb17c14671b3e47b9` describes the external solvers and certificate scope. The [solver research protocol](../../formal-verification/RT-33/SELF-HOSTED-SMT-RESEARCH.md) uses that exact source.
- The seL4 hardware list at `97021d2f0b9458703d2254a34553a57f1f2ec3a1` names the PC99 x64 platform and support features. The [X64 roadmap](../../runtime-and-systems/RT-38/RT-38-SEL4-X64-END-TO-END.md) cites the pinned hardware list separately from the proof sources it uses to determine coverage.

The cited CeTA site and the paper's DOI route remain unavailable in this observation. The public AFP mirror independently supplies a pinned entry for the [incremental Simplex formalization](https://github.com/isabelle-prover/mirror-afp-devel/blob/b64022d80e2e60ef05a33db53988790d1a48fbd1/metadata/entries/Simplex.toml), which documents an executable Isabelle/HOL implementation, assertion and rollback support, and a total correctness proof. It provides a direct source for the incremental arithmetic comparison while the existing DOI remains a bibliographic reference. This establishes no new observation of the DOI target or hosted CeTA content.

## Reproduction

Use CPython 3.12.14, markdown-it-py 4.0.0, linkify-it-py 2.0.3, curl 8.14.1 and GitHub CLI. The [catalog](CITATION-VERIFICATION-DELTA-01/catalog.json), [HEAD ledger](CITATION-VERIFICATION-DELTA-01/heads.ndjson), [source ledger](CITATION-VERIFICATION-DELTA-01/sources.json) and [summary](CITATION-VERIFICATION-DELTA-01/evidence.json) bind the exact inputs and results. The [runner](CITATION-VERIFICATION-DELTA-01/check.py) reproduces the offline comparison and checks the archived acquisition record. It can fetch the fixed public blobs with `--fetch-sources`. The two seed runs agree. The diagram was checked against the acquisition and review paths. Hosted rendering was outside local validation.

```sh
study=research/research-management/RT-00/CITATION-VERIFICATION-DELTA-01
out=$(mktemp -d)
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$study/check.py" "$out/catalog-$seed.json" \
    --observations "$study/heads.ndjson" --sources "$study/sources.json" > "$out/evidence-$seed.json" || exit 1
  cmp "$study/catalog.json" "$out/catalog-$seed.json" || exit 1
  cmp "$study/evidence.json" "$out/evidence-$seed.json" || exit 1
done
```
