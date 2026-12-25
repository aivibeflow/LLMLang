# Cold round-to-nearest-even body timing

The 69-check workspace run recorded at `174293fa` retained its verdicts
and [identities](implementation-073-075-libm-guarded-evidence.json).
No per-job timing journal survived. Its wall duration is unknown.

This new sample used the unified-conformance debug binary built from
`c537edab3addaf362fb091d2b12c9aec93483ce6`, Linux x86-64, Z3 4.13.3.
The floating verifier and timing code did not change between the two
checkpoints. Other family runs were in progress. These elapsed measurements
are a single observation for each format.

| Measurement | [F32 journal](implementation-073-075-libm-round-f32.jsonl) | [F64 journal](implementation-073-075-libm-round-f64.jsonl) |
| --- | ---: | ---: |
| Cold rounder body solver calls | 29 | 58 |
| Sum of body Z3 command times | 2.029598078 s | 10.262384773 s |
| Body contract preparation | 7.867558 ms | 14.970226 ms |
| Body expansion | 3.992283 ms | 7.162774 ms |
| Start of body preparation through last body solver return | 2.062823586 s | 10.341869652 s |
| Entire measured MCP verify_workspace request | 2.382004039 s | 10.706342735 s |

Both bodies verified. The exact implementation pins were
`85281efeb1bf627a50f592f0cee22be8ceb8f1cf369338a44c4f413afb1f4f98`
and `abd7cce15e6f507bca8eabcc6bbbd67972255e29440ed9c06ba9bcac4fc75707`.
The source, implementation and provided contract identities matched the
focused packet. Each temporary workspace first verified the four exact
dependencies for that width (bit conversion both ways, truncation and
absolute value). Its first verification with the rounder then reused
those four body receipts and four existing refinements. The rounder
had no receipt. Its three new call refinements were checked separately.

Each journal begins with the verification request after applying the
rounder. The single `expand floating scalar body` record on line 18
identifies the only cold body. Line 17 measures its contract preparation.
The following Z3 records through the next contract preparation are its
solver commands (lines 19–47 or 19–76 inclusive). Exclude the three
subsequent call refinements, which add nine solver calls in each request.
Times include solver communication. The measured request includes the
publication gate, workspace preparation, receipt processing and the
refinements. The body interval omits receipt serialization after the final
solver return. No solver duration is inferred from a configured limit.

The verifier starts with a 30-second shared family deadline. A body with
at least 64 eligible fixed cases can add three seconds per qualifying case,
up to 240 seconds for the family. Neither rounder triggers this extension.
