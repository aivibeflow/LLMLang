# F64 square root through a public binding

The isolated five-provider closure with one named caller verified **16/16**
cold on both File and SQLite at
`0ca9e99eee3ca7a118e66a9b9df1eb37c369714c`, starting from
`3b07123e057292fce144e8c480978076a3e29505`. Both stores committed
`99133b0fbe477cba46ee0b3d9494dbce823abe50a1ab6412d9b0f67b40fa08ba`.
The [machine record](implementation-080-modular-sqrt.json) includes all
16 cold checks, the live obligation and verification context hashes for
both implementations and their edges, associated history run IDs,
per-phase counters and the two concrete rejection witnesses per store.

## Boundary

The actual body of forwarding caller
`50ad1952bb775db2ec88bea71dcf5b992e9c9da8d2f884e8ac459d8598bf76a8`
is `{ libm::sqrt_f64(value) }`. Its required public contract is
`2dd95ba8e0fe04433a58c2826d3116fd6b4ad1134eff542dbb9714de89b4daaa`.
Provider `f90f7f390fcb960b10ace69420f8a072a933a1a6d34b8dd7af6264b966e02a20`
and caller each offer the stronger syntactic guarantee
`bb0af53b5351270ec65d0c4da05547ae02d64e492693d02476471920db9802f4`.
The selected provider has four direct summaries. The caller has one
bound triple and no direct summary. The existing binding check requires
current provider evidence under its provided contract and a verified
refinement to the required public contract. All these checks remain.

Both contracts have no input requirements. Four of the five public rules
match the exceptional cases directly. On positive finite inputs the public
relation guarantees a finite, bit-exact root. The caller additionally owes
83 normalization clauses and coverage. Their mathematical content is
derivable from this relation plus identities involving only the input.
The earlier [baseline](implementation-080-f64-sqrt-cost.md) already lowered
the binding correctly. It spent the remaining family budget expanding
square-root formulas repeatedly to recover those identities.

### Independent implication proof

1. The normal provider route still checks each conjunct. Its existing
   input-only reconstruction probes assert just the domain and negated
   guarded input claim, without any body or summary assertions. Only
   Z3 UNSAT on such a probe enters the bounded per-verification lemma
   set. The exact query key normalizes complete internal vN symbol tokens
   by a bijection in first occurrence order in these binder-free
   definitions. Sorts, constants, fixed-bit fragments, declarations,
   domains and assertions remain in the key. The solver fingerprint is
   fixed for the run and checked on replacement.
2. For a dense F64 guarded caller claim with a bound public summary and
   no direct or primitive summaries, check each input-only conjunct first.
   A missing lemma must be proved. A failed probe supplies no premise.
   In these runs the provider's independent probes and the caller's
   probes matched in all 83 cases. No provider body verdict enters this
   lemma set. The set expires after this verification.
3. Assert the caller domain, all current call constraints, the proved
   input identities and the negation of the **entire original guarded
   guarantee**. In this additional query replace each binary64 root
   definition by an unconstrained value of its original FP sort. Every
   concrete counterexample extends to an abstract one by choosing the
   actual roots. Thus abstract UNSAT suffices. An abstract SAT or
   UNKNOWN establishes nothing and proceeds to concrete checking.
   Only the ordinary concrete path can return a counterexample. All
   public refinement, compatibility and callee precondition jobs remain
   separate. The previous failed provider scheduling experiment is absent.

## Measurements

| Phase | File | SQLite | Direct Z3 starts per store |
| --- | ---: | ---: | ---: |
| Cold verify, wall seconds | 170.777 | 166.618 | 800 |
| Provider body, solver seconds | 153.859 | 151.202 | 425 |
| Caller body, solver seconds | 0.896 | 0.841 | 89 |
| Warm verify, wall seconds | 0.540 | 0.667 | 0 |
| Commit, wall seconds | 1.052 | 0.738 | 0 |
| Reopen and verify, verify wall seconds | 2.072 | 1.157 | 0 |

Body rows are subsets of the cold measurement. The caller made 83
independent public implication checks. The cold runs had no prior
verdict hits. Warm, commit and restart each recorded 16 local verdict
hits and no package-history lookups or certificate replay. Both stores
returned identical cold proof rows and unchanged warm and restart rows
apart from the reuse flag. The first seven cold rows including the
provider match their respective baseline rows exactly. The baseline
timed out after 61.654 and 62.250 solver seconds on the caller, so a
completed baseline solver-start saving cannot be inferred.

Both stores separately persisted the provider body obligation
`22114c52ef613d34ce642a650f783e67dbb83fae4c1e03ee40d0d8dbad7697b7`,
the caller compatibility obligation
`142656d4cd283640072c5cdd8b052a17f5c8825eee256ea12d50901a7581b0fb`
and caller body obligation
`8b87c64ae9b7dfd92536cf828baf5dc15a80acb906d8267bf55aecfe93f2b87f`.
History was inspected after commit and was never used as proof authority.

## Controls and rerun

A distinct forwarding implementation offering only the public contract
verified through the same triple. Each store refused a changed provider,
a target override, a public hash used as a direct provided hash and a
missing operand. Each stale expected-provider edit returned Conflict
with unchanged revision. At input 4 the false promise of 4 yielded the
actual result 2. Passing the negated operand while promising 2 yielded
`0xfff8000000000000`. Both bad workspaces refused commit.

Use the release flags and Python path in the [earlier report](implementation-080-f64-proof-scaling.md#reproduction-and-controls)
with Z3 4.13.3. Use fresh directories. The driver preserves the cold
outcome even if an inconclusive run is followed by a successful warm run.

```sh
taskset -c 2 python -Bu tools/bootstrap/check_modular_sqrt.py "$binary" "$root/file" file &
taskset -c 3 python -Bu tools/bootstrap/check_modular_sqrt.py "$binary" "$root/sqlite" sqlite &
wait
cargo test -j2 --manifest-path draft/build/server/Cargo.toml --locked \
  --features unified-conformance --lib -- floating_terms::tests:: floating_native::tests:: --include-ignored
python -B tools/check_unified_coverage.py
```

The two cold runs were concurrent. The stale compare-and-set and history
readback were tested separately on the resulting stores and added to
the driver. Ten focused Rust tests passed, including a spurious abstract
model and a missing public premise. Unified coverage passed (694 rows).
The result is limited to this isolated closure. Provider cost and load
sensitivity remain. No mixed replay, full matrix or timeout change.
