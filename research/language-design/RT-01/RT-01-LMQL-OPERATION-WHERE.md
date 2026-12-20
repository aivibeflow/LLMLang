# RT-01 — LMQL operation constraints before reply completion

PLAN §4.1 asks which invalid operation choices LMQL can prevent during generation and which valid choices a constraint might exclude. This experiment compiles real LMQL queries with an intermediate `where` clause, then uses a separate finite constraint for the proposal revision. It compares three restrictions on the operation choice. The standalone reader checks that the resulting operation is available for the intended task context.

The scalar context admits `replace_body`. The binding context admits `pin_provider`. The mixed context admits both. Older and current revisions are legal transport values. The fixture also puts `update_contract` and `delete_row` in the broader grammar as unavailable operations. The broad arm lets LMQL choose from all four and checks only the completed proposal. The exact arm narrows to the context's operation set before generating the revision. A deliberately narrow arm restricts the mixed context to one of its two valid operations. No selected operation is applied to a repository.

```mermaid
flowchart LR
    S["Same prompt and random seed"] --> B["Broad operation roster"]
    S --> E["Exact contextual where clause"]
    S --> N["Deliberately narrow where clause"]
    B --> R["Generate allowed revision and return proposal"]
    E --> R
    N --> R
    R --> V["Independent check of admitted operations and excluded alternatives"]
```

The decoder runs the shipped in-process LMQL random model, with a deterministic synthesized byte vocabulary registered through the tokenizer service. Access to the default GPT-2 vocabulary endpoint was unavailable. The fixture replaces that vocabulary input explicitly. The synthetic tokenizer retains the built-in backend's expected vocabulary width and end token ID and uses individual ASCII bytes for every substring in this corpus. Consequently, this is a comparison of actual LMQL masking under a controlled artificial vocabulary and decoder. It does not measure an LLM's task understanding or the behavior of the standard GPT-2 tokenizer.

## Results

There are 24 seeds per context and one proposal per arm and seed, for 216 decoded replies.

| Task context | Broad proposals refused after completion | Exact clause proposals refused | Valid operation kinds excluded by narrow clause |
| --- | ---: | ---: | ---: |
| Scalar body | 14 of 24 | 0 of 24 | 0 of 1 |
| Provider binding | 13 of 24 | 0 of 24 | 0 of 1 |
| Mixed | 8 of 24 | 0 of 24 | 1 of 2 |

The exact clause prevents all 35 broad-arm refusals at equal attempt counts and excludes no fixture-valid operation kinds. In the mixed context, the exact clause generates replacement 15 times and provider pinning nine times. The narrow clause admits only replacement, changing those nine matched choices. It also passes a final check of each proposal it emits. This illustrates why a high acceptance fraction alone cannot establish that the generator preserves the full edit space. Count excluded alternatives against an independent task roster.

Use intermediate constraints where the permitted operation set is current and exact. Keep revision applicability and behavior under the independent Toolchain gates. The [Guidance replay](RT-01-GUIDANCE-DEPENDENT-EDITS.md) compares dependent fields and the separate acceptance of scalar edits. The present LMQL fixture tests operation choice and a syntactic revision field, with no live model, latency, proof comparison or publication.

## Reproduce

Use CPython 3.12.14, LMQL 0.7.3, tiktoken 0.14.0 and NumPy 2.5.5. The LMQL wheel SHA-256 is `010efc4816fd811e55efd5cef4acc6c0956cd1bc2101f051a371881ebee19fc8`. The [runner](LMQL-OPERATION-WHERE-01/run.py) creates the synthetic tokenizer and a disposable LMQL cache. The [ledger](LMQL-OPERATION-WHERE-01/evidence.json) pins the tokenizer digest, seeds, exact operation and revision replies, and per-context exclusions. Hash seeds 7 and 37 agree. The diagram was checked against the runner. GitHub rendering remains unverified.

```sh
fixture=research/language-design/RT-01/LMQL-OPERATION-WHERE-01
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" > lmql-operations.json
cmp "$fixture/evidence.json" lmql-operations.json
```
