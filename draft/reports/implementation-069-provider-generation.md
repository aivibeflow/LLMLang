# Exact local generation for selected sequence providers

Baseline `aabead8da9e63f5123ebab893355f2b0783b3e17`.
Implementation `7354062f5653dfadbf3294f520d59e687ad74160`.

## Reuse boundary

ADR-069 separates derivation from admission, premise evidence and proof
results. The existing whole-plan cache already covered warm verification
and commit. On a plan miss each check previously regenerated its own
sequence conditions even when another check consumed identical material.

* [Dispatch](../src/library/canonical_ast/dispatch/assurance.rs) now renders
  command exits, output, selection and bundle iteration against a private
  map of the exact direct helper rows named by the canonical program.
  The renderer cannot read other package tables. The key contains that
  map, including helper bodies and provided contract identities, and the
  canonical caller with required contracts, signatures and import nodes.
  Ordinary validation, direct pin resolution and selected publication
  checks remain live. Missing pins and malformed programs cannot seed a hit.
* [Selected rendering](../src/server/sequence_proof/selected.rs) covers
  byte joins, text copy and append, checked UTF-8 ownership, C-string
  conversion and errno diagnostics. The key includes the generator variant
  and arguments, language and component registry, exact caller row, typed
  signature, contract, rule and applicable trap assumption. Each resolved
  input binds the Linux x86-64 selection scope, interface name and identity,
  required contract, signature, provided contract and rules. The digit
  record declaration is resolved through the actual nominal result hash.
  The numeric digit algorithm and proof rules are unchanged.
* On a portable interface edge, ADR-069 permits reuse across an
  implementation change behind the same public facts. Resolution and
  provider checks run again, and the current provider roster is attached
  anew. Scoped edges conservatively retain version, selected implementation
  and body. Direct pins remain in the caller material. If the supplementary
  projection cannot be formed, generation runs without reuse.
* The existing per-store sequence cache retains up to 32 entries in
  memory and uses bounded 512 KiB disk slots with integrity and renderer
  checks. The key domain is `llmlang-selected-sequence-conditions/v1`.
  Only successful condition strings enter this cache. No verdict,
  admission, proof history, provider status or imported obligation table
  enters it. Solver environment and toolchain evidence are checked separately.

This change leaves whole-plan, resolved-call, scalar and Boogie storage
policies unchanged. It does not cache arbitrary package-reading generators,
boundary resolution, native lowering or solver decisions. It adds no
generic, foreign or hardware capabilities.

## Reproduction on Linux

Use the two optimized development builds described in
[the preceding report](implementation-069-sequence-generation.md).
With absolute paths in base and candidate, from `draft/build/server` run

```sh
work=$(mktemp -d)
for store in file sqlite; do
  python3 -Bu tests/verification_condition_generation.py "$base" "$candidate" "$work/roots" "$store" || exit 1
  python3 -Bu tests/verification_provider_generation.py "$base" "$candidate" "$work/consumers" "$store" || exit 1
done
```

Each store ran its paired root driver under a single parent process
(File on CPU 0 and SQLite on CPU 2). Keep the process environment
stable through the restart and damage controls. Initial split runs
launched the damage phase under another shell and obtained new sequence
toolchain fingerprints, zero history hits and 62 direct checks on both
stores. Matching affinity alone did not restore the fingerprints. The
consumer driver tests a controlled one-variable environment change.

## Evidence per store

Each root pair ran 31 requests per build with 17 journal entries,
including maintained builtin, syscalls, stdlib and bootstrap_spg_framing
imports, same-pin apply, cold and warm verification, commit, restart
and numeric and authoring controls. The driver compares all 140 source
and index files excluding variable verification run files, selected
identities, sampled obligation and context pairs, outcomes and every
non-generation counter. It also rejects an out-of-band manifest change.

| Operation | Provider requests | Fresh renders |
| --- | ---: | ---: |
| stdlib import | 9 | 4 |
| stdlib verify | 10 | 0 |
| framing import | 10 | 0 |
| framing verify | 7 | 2 |
| stdlib restart | 19 | 0 |
| framing restart | 8 | 0 |

Warm verification and commit used whole plans. Of 63 requests, 47 hit
memory and 10 restored disk entries. Six rendered fresh. The old sites
rendered unconditionally, so the inferred saving is 57 of 63 (90.5%).
Overall generation hits/misses moved from 490/69 to 547/75 and disk
hits/misses from 57/55 to 67/61. The previous closed route still rendered
51 times for 472 requests. Direct Z3 starts stayed at 80, Boogie batches
at one, verdict hits/misses at 406/73, local history rows at 156,
package rows and certificate rechecks at zero. Both versions still ran
221 dump scans, 900 function validations and 791 signature parses.

In the first pair the provider lookup stage including generation took
46.72 ms File and 56.46 ms SQLite. Rendering alone took 9.91 and
13.05 ms respectively. These timers exclude preceding resolution.
The second pair took 56.94 / 44.30 ms for lookup including generation
and 10.20 / 8.73 ms for rendering alone. Total request wall / server
CPU seconds went from 47.27 / 44.43 to 46.19 / 43.77 on File and
43.21 / 40.83 to 42.45 / 40.27 on SQLite. Inclusive workspace obligation
time actually increased from 1228 to 1272 ms and 1091 to 1120 ms in
that pair. Load varied and exact input hashing has a cost. The result
establishes fewer derivations without establishing a latency gain.

With the same process environment, damage and loss each forced six
provider renders in 17 requests and 51 closed renders in 236 requests
while retaining 52 local proof hits and zero solver starts. Reopening
then required zero renders. The driver also refuses stale stdlib selection
and a repin incompatible with the exact File-buffer inputs.

The separate MCP consumer test authors the existing stdlib byte scan,
append, join, text and C-string bodies. It compares the baseline and
candidate sequence checks and current provider receipts. Cold generation
was 4/9, warm 0/0 and restart 0/9. Direct solver starts were 7, 0 and 0.
No Boogie batches or certificates were needed.

* Replacing the scan's loop-local name changed its implementation while
  keeping the C-string caller identical. All nine requests hit. Two
  solver checks still ran. A broken scan also hit all nine, but the
  provider proof failed and commit was refused. Both cases checked the
  exact replacement ID in the wrapper's provider roster.
* A changed separator generated once and gave a countermodel. Changing
  scope or renaming the formal parameter and its public predicate each
  generated one fresh condition. Removing the guarantee or substituting
  U16 for U8 refused the wrapper before rendering its conditions.
* Rotated disk slots, corrupted entries and directory loss each forced
  four fresh renders and zero solver starts. Reopening restored all four.
  An environment-only change forced seven solver checks with zero renders.
  A changed executable image forced four renders and seven checks.
* Additional focused drivers passed for join_bytes_target,
  owned_text_target, verification_reuse_target, unified_selected_repin_e2e,
  record_layout_size_target and errno_message_target, including shipped
  diagnostic provider identities and negative framing cases.

The trace is sampled and does not establish exhaustive per-query proof
coverage. No full CI matrix or unrelated historical solver campaign ran.
