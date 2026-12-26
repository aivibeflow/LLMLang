# Complete current libm verification on File and SQLite

Starting at `2c5b1464c00f542937c9733b6e336d6f0b435ee6`, both stores
returned **VERIFIED on all 388 obligations in one ordinary MCP reply**.
Both committed linux-core libm
`a8d5a70d86c5d6d0570a61fd490a5e162ecbf9cfc1adb94796917dffa4313a27`
at unchanged revision 0. Reopening found every successful run in the
published history and independently returned VERIFIED on the same IDs.
The [record](implementation-080-selected-package.json) contains the
388 successful run IDs per store, proof-path difference, request counters,
timings and negative controls. No shared catalog was republished.

## Evidence boundary

The [earlier grouped evidence](implementation-080-selected-roots.md)
identified the 388 IDs. Its reports supplied no proof inputs. The original
focused launches included a scheduling variable in the receipt scope.
Removing it for an ordinary request changes the exact environment.
We used fresh local stores, no focus variable and the same locked
server image and toolchain. No receipts were copied or rewritten.
The imported package's status history did not authorize any checks.
Package hits and certificate rechecks were zero throughout.

Within each store one workspace and daemon retained the ordinary
verified local receipts across deadline-limited requests. Each request
still went through the normal complete verifier. The first three returned
UNKNOWN, with only time-limit and call-expansion deadline diagnostics.
The fourth checked all 362 floating jobs and reported all 388 run IDs
VERIFIED. No timeout, contract, fingerprint or proof rule changed.
The only cross-store check difference after removing reuse flags was
F64 floor `2f4ab809a0bc`. File completed the inline proof. SQLite used
the earlier verified truncation body `4e739ecfae5b` under `9bd0c82be7f1`.

| Store | Request | Verified IDs | Verdict hits / misses | Reused floating jobs | Direct Z3 starts | Wall s |
|---|---|---:|---:|---:|---:|---:|
| File | 1 | 197 | 0 / 718 | 0 | 1060 | 248.472 |
| File | 2 | 199 | 175 / 343 | 164 | 214 | 247.053 |
| File | 3 | 201 | 321 / 336 | 166 | 329 | 247.045 |
| File | 4 | 388 | 179 / 530 | 168 | 1490 | 197.376 |
| File | Commit | — | 373 / 0 | — | 0 | 7.605 |
| File | Reopen | 388 | 373 / 0 | 362 | 0 | 5.920 |
| SQLite | 1 | 196 | 0 / 718 | 0 | 1046 | 248.324 |
| SQLite | 2 | 199 | 174 / 390 | 163 | 275 | 246.509 |
| SQLite | 3 | 202 | 366 / 331 | 166 | 340 | 245.882 |
| SQLite | 4 | 388 | 220 / 489 | 169 | 1392 | 187.897 |
| SQLite | Commit | — | 373 / 0 | — | 0 | 7.310 |
| SQLite | Reopen | 388 | 373 / 0 | 362 | 0 | 7.191 |

The four verify requests cost 3,093 starts and 939.946 s on File and
3,053 starts and 928.612 s on SQLite. Wall times exclude import, startup
and evidence inspection. Both stores ran concurrently and the smaller
controls overlapped early requests. Verdict counts include constituent
guard checks. One job can need multiple solver calls. Each request after
the first saved 11 explicitly counted solver checks through local history.
On restart the other 362 hits covered the floating jobs. Both disk
generation lookups hit. There is no measured single-cold-run baseline
for inferring additional avoided starts.

## Launch environment and refusal controls

The command runner supplies a different CODEX_TOOL_CALL_ID for each
tool invocation. Consecutive shell launches compared unequal by digest.
We did not record identifier values. The original daemon passes its
environment to Z3, apart from removing the MCP credential. A controlled
Z3 launcher saw the marker on the inherited path, so simply ignoring
it in a receipt key would be unsafe. The new package harness omits only
this correlation marker **before spawning the daemon**. The configured
backend therefore cannot receive it through the launch environment.
The daemon and verifier still fingerprint the actual environment and
configured solver image. Other callers retain their existing behavior.

Each store ran a separate disposable F32 control with a Z3 launcher
recording marker presence and passing a seed to Z3. Its toolchain is
different from the complete package run. The inherited and first
marker-free launches each missed 22 times and started 55 checks.
A new marker-free daemon recovered 22 hits with zero starts. Changing
the solver seed or launcher image caused 22 misses and 55 starts each.
Damaging one exact sqrt_f32 refinement receipt gave 21 hits, one miss
and ten starts. The initial File diagnostic matched both aliases and
stopped before mutation. The corrected test selected the exact interface
and ran fresh on both stores. Restoring the original launcher recovered
22 hits. A stale bind conflicted. Binding abs_f32 in place of sqrt_f32
started five fresh checks and failed the public guarantee at input
`0x80000001` with result `0x00000001`. Commit was refused.

## Reproduction

Use fresh OUT, Z3 4.13.3, the locked unified-conformance release server
SHA-256 `99e7912380412743690827f24be57b9c6bed91ff7ad208697ed755ede845fc61`
and the prior toolchain. Invoke reopen in a separate launcher with the
same backend environment. The driver bounds continuations and stops
on lack of progress. Timings and the request count can vary.

```sh
export PYTHONPATH=draft/build/server/tests:tools/bootstrap:tools
for store in file sqlite
do
  python -B tools/bootstrap/check_selected_float_package.py "$SERVER" "$OUT" "$store"
  python -B tools/bootstrap/check_selected_float_environment.py "$SERVER" "$OUT/test" "$store"
done
for store in file sqlite
do
  python -B tools/bootstrap/check_selected_float_package.py "$SERVER" "$OUT" "$store" --reopen
done
python -B tools/bootstrap/compare_selected_float_package.py "$OUT" "$OUT/report.json"
```

Unified coverage passed. No full release matrix, hardware admission,
foreign implementation or other publication was exercised.
