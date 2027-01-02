# BOOLEAN-SUBTERMS-01 · Development traces for the Boolean evaluator

**Development only.** The [protocol](protocol.md) was never registered
for collection. No proof CI receipt, production gate or criterion change
follows. [certificate-source-correspondence c4](../../../research-management/registry/stage-2.json)
remains open. The [row proof](../BOOLEAN-ROWS-01/REPORT.md) assumes an
evaluator contract. This prerequisite compares values inside parsed
expressions, including occurrences that leave the root unchanged.

## Original scope

[Published development commit](https://github.com/aivibeflow/LLMLang/commit/63f3e1ff944f5fa6f036c1bd395b5e01b3574e46)
and local ccf47680fe6827a1e7d31e83577fbdf58d4a3986 have tree
88dc1c60fa45e8e4f490cf65eec03e8f560caa86 and parent
f694e6169a311265a79992b59103e05efb8b8d98. The six original files,
including [input checksums](inputs.sha256) and [manifest](manifest.json),
remain byte-identical. All 16 checksums match the original parent of
this merge that contains the certificate work.

The retained [development trace](dev/cert-c4-final-dev.jsonl) contains
seven records each for first and zip and two zip substitution controls.
The [probe](probe.rs) emits ordered subterms. The [set reference](check.py)
and [typed adapter comparison](ci.py) provide separate checks. In the
archived zip records, the original right variable has trace `v1 0011`.
The decoder control gives `v0 0101` and the evaluator control gives
`v1 0101`. All three show acceptance and the same root `or/3 0000`.
Root comparison alone misses these differences. The archived
[checker output](dev/cert-c4-final-pins.log) contains both preview pins.

The local files cert-c4-dev.jsonl, cert-c4-ci-dev.jsonl and
cert-c4-final-dev.jsonl were byte-identical, archived once with SHA-256
`40a29837ca98a03c37665f41a3cff8f82105b6a2dff8f8309150d020082b9786`.
The pins log SHA-256 is
`9cc0a7dd105f12471f0bef4b780a0a57aadcd29ea2e2c2e3984b33b8a2a145a8`.
These files do not independently attest the build, timings or exit status.
No new execution was performed during integration.

## Applicability after the merge

The [preview budget development](../../RT-33/HISTORY-ROWS-01/DEVELOPMENT.md)
changed two of the 16 pinned inputs. In the combined tree,
`draft/build/server/boolean_replay.py` has SHA-256
`ab93fbf2c7a6cc4847c8a565313cbc30b7a1c3a00bf36acc48117b072b18445c`
and `draft/build/server/tests/boolean_replay_target.py` has SHA-256
`9540f8d3421bc6f53bcaabcc641dc3622d2aa28d960b363444ab2b1d6bcbc04b`.
The other 14 hashes match. The historical preflight would therefore
stop on this tree. Preserve those pins. Any future test of the merged
adapter needs separate review and registration against its actual inputs.

The [registered HISTORY-ROWS-01 result](../../RT-33/HISTORY-ROWS-01/REPORT.md)
is separate and inconclusive. Its control stopped before either commit
or the independent audit. The offline traces here supply none of those
missing observations. Both open criteria retain their original tests.
