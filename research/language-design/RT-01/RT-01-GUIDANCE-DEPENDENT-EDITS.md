# RT-01 — Operation-dependent edit generation in Guidance

PLAN §4.1 asks whether selecting an operation before its dependent fields prevents inconsistent proposals, and what that decomposition costs. This fixture uses Guidance 0.3.1 and the released local Mock engine. Each case supplies the same preferred and compatible fallback completion to three generation routes. A fixed independent reader checks the operation, key, value and revision. The two operations are a scalar body replacement with value 41 or 42 and a provider pin with value left or right.

```mermaid
flowchart LR
    P["Fixed preferred and compatible replies"] --> A["Whole reply with independent field domains"]
    P --> B["Whole reply with operation-dependent grammar"]
    P --> C["Select operation, then constrain value and revision"]
    A --> R["Independent reply reader"]
    B --> R
    C --> R
    R --> T["Send three admitted scalar controls to the Toolchain"]
```

The independent-fields grammar admits both keys and all four values in either operation. The whole dependent grammar encodes their legal combinations as alternatives in one expression. The staged route selects the operation, emits its field label, chooses among that operation's allowed values, and selects the revision. Each control uses one completion attempt per route. The comparison separates the effect of narrower allowed combinations from the effect of decomposing generation.

| Route | Reader refusals / 32 | Compatible reply emitted | Generation segments | Mock logits calls |
| --- | ---: | ---: | ---: | ---: |
| Whole, independent fields | 24 | 8 | 32 | 144 |
| Whole, dependent fields | 0 | 32 | 32 | 96 |
| Staged, dependent fields | 0 | 32 | 96 | 160 |

All eight already compatible preferences survive on each route. The 24 incompatible preferences include eight wrong fields, eight wrong values and eight with both wrong. The independent-fields route returns those preferences, and the reader refuses them. Both dependent routes produce the designated compatible alternative on all 24 cases. In this corpus, legality comes from using operation-specific domains in either route. The staged route makes three generation segments per proposal and incurs more local Mock logits calls than either whole route. Logits calls here are actual calls into a deterministic test double. They are neither hosted API calls nor production inference latency. The small fixed vocabulary and supplied compatible alternative influence them.

For the three selected legal shapes, the independent Toolchain publishes the current revision returning 42, refuses the current revision returning 41 with `VerificationFailed`, and refuses the older revision with `StaleRevision`. The provider-pin shape is checked by the independent reader only in this fixture. Constraining the whole reply is a candidate when the alternatives can be written as one grammar. Staged selection remains a candidate when allowed fields depend on external state available only after selecting the operation. Live agent performance and cost on held-out tasks require separate measurements.

## Reproduce

Use CPython 3.12.14, Guidance 0.3.1, LLGuidance 1.5.0, Guidance Stitch 0.1.5 and NumPy 2.5.5. The Guidance wheel SHA-256 is `6d69dee7fb9ca3d5d50928571a5a34a6fb4de92d454c6dcfccd805501ee6987f`. The Mock initializes its local RNG with seed 42. The [runner](GUIDANCE-DEPENDENT-EDITS-01/run.py) and [ledger](GUIDANCE-DEPENDENT-EDITS-01/evidence.json) pin the exact test cases, engine version and Toolchain executable. Use the locked proof and Toolchain environment of the [scalar replay](RT-01-XGRAMMAR-SCALAR-REPLAY.md). The ledger matches byte for byte under two Python hash seeds. No latency was measured. The diagram was inspected against the runner. GitHub rendering remains unverified.

```sh
fixture=research/language-design/RT-01/GUIDANCE-DEPENDENT-EDITS-01
PYTHONHASHSEED=37 python3 -B "$fixture/run.py" "$LLMLANG_SERVER" > guidance-edits.json
cmp "$fixture/evidence.json" guidance-edits.json
```
