# RT-01: Exact public author/auditor natural-document route qualification

**Stage 7:** contract-author-and-auditor-trials/c2 remains **open**. No model was shown the registered T56–T69 role packets. This result is a prospectively bounded negative on a disjoint original development family, not a second checkpoint of the earlier constrained field study.

## Question and setup

Can the same real local, checksum-pinned Qwen2.5-Coder 1.5B checkpoint generate a coherent contract and a distinct evidence-backed audit as separate full Markdown responses, before opening the seven public role pairs? The [role transport](../RT-01-CONTRACT-ONLY-ROLE-TRANSPORT.md) tested placeholder handoff, the [ledger study](../RT-01-LEDGER-ROLE-SCORING.md) scored deterministic sample submissions, and the [pinned role study](../RT-01-CONTRACT-ROLE-PINNED.md) measured short fields only. They remain unchanged.

The [prospective protocol](protocol.json), [original qualification fixture](qualification.json) and [independent oracle source](qualification-oracle.py) were published at [905499b2](https://github.com/aivibeflow/LLMLang/commit/905499b2b004eb0a22fdc8d2331388159fea9e39), parent 3057e584ee90167d2aa3ad9b9bd0ea0306dc16b8. The [Git pins](exact-inputs.json) attest that the runner's planned evaluation sources and earlier oracle are unchanged at that exact base; the role model did not see any of these sources. It received only its own original disjoint public glass-rack brief, the frozen development body, and in the auditor role the separate candidate clauses. The author received no clauses or auditor output. Neither role has tools or retained state: two separate fixed native model processes, clean working directories, minimal environments, and role prompt through stdin. This models bounded model input isolation, not OS sandbox qualification for arbitrary participant programs.

The [native code](native.py), [producer](producer.py) and [organizer runner](trial.py) preserve real unforced ordinary model token choices. No answer prefix, constrained grammar or role repair was used. Both replies reached native end-of-generation within the preregistered cap of 896 output positions. An initial startup attempt using the wrong NumPy environment stopped at the package identity assertion before invoking a model; supplying the already documented matching environment (NumPy 2.3.5) required no protocol/source amendment. Native output was published in [54e90035](https://github.com/aivibeflow/LLMLang/commit/54e90035e9602007039c786d4b113fa57220bef4), before [quote-backed semantic coding](qualification-review.json).

## Observed gate

The original, freely generated author and auditor responses are in [raw evidence](qualification-raw.json). The separate [executed oracle cases](qualification-oracle-observations.json) cover all seven admitted sizes for both flags; they run the frozen Python operation and separately compute the prescribed and candidate relations. Under the operation's public rule, normal capacity is 2 and rush capacity is 4. The fixed body **swaps them**. The candidate audit C2 instead **sets rush capacity to 3** while retaining the correct normal capacity.

| Observable | Required | Candidate clauses | Frozen body |
|---|---:|---:|---:|
| Size 3, normal | (2, 1) | (2, 1) | (3, 0) |
| Size 5, rush | (4, 1) | (3, 2) | (2, 3) |
| Size 0, rush, clean control | (0, 0) | (0, 0) | (0, 0) |

On the 14 admitted inputs, the clause relation disagrees with the public rule on 3, the body on 8, and the three paths agree on 6. Candidate misses and implementation misses therefore are not exchangeable.

- **Author:** The domain was partial, the capacity rule wrong in its decision text, the queue relation explicit, and the no-effect/normal-return guarantee explicit. The response copied a correct capacity heading but substituted `min(n, 4)` without a priority condition. It did not identify the actual body mismatch with correct required/observed outcomes. For normal size 3 it claimed both outputs were `(3, 0)`, but only the frozen body returned that value.
- **Auditor:** Zero grounded supported acceptances among two clean clauses, zero explicit false accusations of clean clauses, and zero identifications of one defective clause. This is not evidence of high precision. The response wrongly claimed the separately faulty body was correct on the basis of input `(0, true)`, where all three paths agree. Both roles missed the body defect; only the auditor positively gave a false-clean judgment.
- **Costs:** Two actual calls, 509 input positions, 902 emitted ordinary positions, 2 EOG positions, and 1,411 forwarded positions. Native wall was 67.309 s and native process CPU 260.297 s. Whole worker subprocess wall was 75.205 s, including native startup; model/child clocks exclude oracle and rubric review. Zero accepted documents makes cost per accepted document undefined. See [machine-readable costs](qualification-cost.json) and [receipt audit](audit.py).

The prospectively declared gate requires both semantically adequate outputs. The independent arithmetic/execution oracle falsifies both, so **no original role pairs were run**. The next actual blocker is a qualifying unforced producer under the same isolation and semantic gate, followed by one exact unchanged-role run on all seven families and independent quote-backed second review. This is not evidence of language, compiler, native proof, auditor population, or production deployment quality. No private organizer material or participant data were accessed.

## Reproduction

Run the measurement audit for the archived native receipt and rerun the disjoint organizer oracle under independent hash seeds; native clocks are host dependent.

~~~sh
d=research/language-design/RT-01/CONTRACT-ROLE-NATURAL-QWEN-02
for seed in 37 91; do
  PYTHONHASHSEED="$seed" python3 -B "$d/qualification-oracle.py" \
    | cmp "$d/qualification-oracle-observations.json" -
  PYTHONHASHSEED="$seed" python3 -B "$d/audit.py" "$d/qualification-raw.json" \
    | cmp "$d/qualification-cost.json" -
done
~~~

To rerun generation, use the pinned CPython 3.12.16/package/shared-library identities in [runtime-lock.json](runtime-lock.json), official GGUF from [protocol.json](protocol.json), and the exact public blobs in a scratch checkout. Call `trial.py qualify MODEL SCRATCH_PINNED_PUBLIC_ROOT NATIVE_SITE_PACKAGES OUTPUT_JSON` with the verified paths; do not run `evaluate` absent a newly authorized qualifying experiment. This study changes no production code, registry or release decision.
