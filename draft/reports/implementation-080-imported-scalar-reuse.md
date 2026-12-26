# Imported scalar proof reuse under ADR-039 and ADR-069

Base `34a084b449982e394f2fee4555079b69603ab329`. Run
`python -B draft/build/server/tests/unified_scalar_reuse_e2e.py SERVER FRESH_DIRECTORY`
with the unified server and configured Boogie and Z3. Each row gives local
receipt hits, misses and started Boogie batches on each store. Direct Z3
starts and verification_runs saves or certificate rechecks were zero.
A Boogie batch can itself invoke a solver.

| Request | Hits | Misses | Batches |
| --- | ---: | ---: | ---: |
| First provider | 0 | 1 | 1 |
| Provider warm or commit | 1 | 0 | 0 |
| First caller | 1 | 1 | 1 |
| Replacement provider, including previous implementation | 1 | 1 | 1 |
| Compatible repin | 2 | 0 | 0 |
| Caller or replacement warm or commit, repinned restart | 2 | 0 | 0 |
| Old provider receipt placed under new key | 1 | 1 | 1 |
| Added caller precondition | 1 | 1 | 1 |
| Clean Git consumer verify after provider check at import | 1 | 1 | 1 |
| Clean Git warm verify | 2 | 0 | 0 |

For `pairs::pick(y, x)` the selected context changed from
`6830d02c5e3640e0d5c1bfec1d63c18c48ebdf693b25a8306817331bba2e14d8`
to `8213ab47c329b4e6328ed4d1b3ae3253ea3fd1b22d3188cd8dd7b0526536760c`.
The new implementation proof query changed. The caller modular query
`b9ef0db331a3be3746626a3ca2ccc7af3bb94ee02c0d967ea1eb965662da5e41`
and both body and public refinement obligation rows stayed identical.
All four procedures including both domain checks were restored. A forged
required guarantee failed the dependency gate before any caller check.

No eligible miss was observed under the same invocation environment.
Boogie uses the integrity-checked local canonical query and full verifier
fingerprint. Changed environment can invalidate it. ADR-069's sequence
and construction history routes supply no portable proof for this
Boogie query. Clean packages import unchecked. The independent
`verification_certificate_target.py` wrong-range Alethe control exercises
the separate construction route. No proof policy or native verification changed.
