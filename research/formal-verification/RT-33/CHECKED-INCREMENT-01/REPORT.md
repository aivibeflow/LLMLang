# RT-33 checked increment through verify and commit

**Bounded research result for plan-verification §4.** The unmodified server
published both the reviewed shape and a contract with the success clause
deleted. A disposable build kept its Boogie check and additionally required
complete Lean evidence for this subject in both ordinary MCP operations.
It published the exact candidate, refused every negative control and retained
the previous catalog. The decision procedure itself has no soundness theorem.
V7, native verifier adoption and registry criteria remain open.

[Protocol](protocol.md) and [requirement](requirement.json) were committed at
968b0c2ce7ed29a67b7d858d8f6cf1a119584006 before the paired study.
The isolated base is 17ac035a809a40acd5ff17b7b97290075aaaa34e.
This extends the [production correspondence matrix](../RT-33-PRODUCTION-CORRESPONDENCE-MATRIX.md)
and [paired harness](../NATIVE-VCG-PAIRED-01/check.py) without changing their records.

## Subject and theorem

The whole signed I64 domain is admitted. The only allowed successful result
is the mathematical successor. The only error is ArithmeticOverflow at
9223372036854775807. The internal model cell receives the successful value
or retains its entry value on error. The SPG has no exposed cell, external
effect, dependency, provider, additional precondition or ISA premise.

[Harness](harness.py) submits a fresh language 2.5.8.1.1 package, version 1,
one untargeted binding, a public and provided contract with identical hashes,
signature `(n: I64) -> I64` and body `{ return n + 1; }`. It rereads stored
source and signature via MCP using the paired study's reader. The contract
declares ArithmeticOverflow, guards it by equality to I64_MAX and ensures
`result == n + 1`. The captured BPL also constrains the result to I64,
which excludes normal return at the maximum. [Review fixture](review.json)
pins the corresponding stock SPG rule and Contract IR encodings gathered in
the pilot. It implements this experiment's frozen policy. It conveys no owner
approval. A change in those rules requires a new review.

[Proof template](Proof.lean.in) instantiates the previous
[artifact_sound theorem](../VCG-COMPLETE-ARTIFACT-01/Closure.lean).
For the stored signature and body, Lean checks decoding and literal path
equality by reduction. The two predicates partition the domain into strict
success and boundary overflow. Each proof shows the selected observation
list equals a singleton containing the independently specified result.
`complete` derives equality to the reference meaning for every in-range
input and arbitrary initial cell. The separate zero theorem for the wrong
body obtains a returned 2 and final cell 2. Its attempted full proof fails.
Audited dependencies are propext, Classical.choice and Quot.sound.
The [replay record](replay.json) includes the failed attempt's diagnostics
separately from accepted theorems.

## What ran

[Build](build.py) archives the pinned draft, checks the server file digest
and inserts [one hook](hook.rs) in verify_revision before a successful
result can be consumed by verify_workspace or commit_workspace. The ordinary
backend runs first. Failed Boogie checks retain their native diagnostics.
Each invocation of [the additional gate](gate.py) reconstructs the candidate
and mandatory evidence from the live request. A missing packet fails and
exports the expected packet for submission. The checker requires exact
role coverage, typed path constructors, theorem statements, premise list,
proof bytes, candidate, workspace, revision, version and binding. It checks
backend identities, inhabited domains, both verdicts and captured BPL digest.
The envelope includes tool hashes, module inputs and compiled module digests.
Only the two server-maintained histories are excluded from subject equality.
Neither history provides a reason to skip checking.

The checker compiles only its own reconstructed bytes after comparing the
entire supplied envelope. Every success invokes Lean afresh, including commit
after a valid preview. The failure class for a modified certificate comes
from exact comparison before execution. A 1 microsecond subprocess budget
induces a real timeout on valid proof input. The normal budget is 55 seconds.
The unsupported rule control changes the envelope's proof rule.

### Observations

[Paired execution](check.py) checked 8 stock and 33 overlay calls.
Both builds produced the same three distinct BPL byte strings. Both accepted
the prior and current exact subjects. The following decisions cover both
operations unless indicated.

| Control | Observed result |
| --- | --- |
| Complete current packet | ACCEPTED, then published |
| Add 2 | Both builds returned REJECTED on preview and VerificationFailed on commit |
| Delete success clause | Stock verified and published. Overlay required REQUIREMENTS_REVIEW |
| Prior workspace packet with same body and BPL | STALE_SUBJECT |
| No submission | MISSING_EVIDENCE |
| Delete overflow or substitute duplicate success | INCOMPLETE, including a separately checked success-only certificate |
| Alter success query bound to 5 | STALE_QUERY |
| Exclude maximum in submitted premises | STALE_ASSUMPTIONS |
| Change submitted BPL or Lean digest | STALE_BACKEND or STALE_TOOLS |
| Unknown rule, changed proof, short budget | UNSUPPORTED_RULE, UNCHECKABLE_CERTIFICATE, TIMEOUT |
| Swap in success-only evidence after accepted preview | Commit refused INCOMPLETE |
| Regenerate exact packet and recheck | Accepted preview and commit on the same revision |

The verifier independently chose 9223372036854775806 for the wrong body,
where adding 2 overflows. The existing VIR interpreter and independent
direct arithmetic oracle compared minimum, −1, 0, 1, maximum minus one and
maximum. At zero the observed 2 violates the required 1. Lean reproduced
that source witness on clean replay. No native error ABI is assumed.

The runner compared all snapshot digests and every published file digest
before and after every call. Only successful commits changed this catalog.
The prior package and a fresh candidate used different names in one store.
This tests preservation across a refused addition, leaving same-name upgrades
and concurrent writers outside scope. A daemon restart retained each final
catalog. Published rows were ordinary body_conformance and public_refinement
with VERIFIED runs. The additional evidence lives in the research ledger,
outside the production receipt schema.

### Exact joins and costs

| Overlay item | Value |
| --- | --- |
| Current workspace and revision | workspace-4, 1 |
| Implementation | 2beae16f7c3a1b8c0a4aa06339200f53d9b5f0de231c12693639e1c3dfb795ad |
| Contract | bed742efff4d08cdb95de8b210b568a4f075bc375b638275ac566a3625b26838 |
| BPL SHA-256 | 392a0b55646ffb3cdef2001492802fefb21a0345e2460698cfde22b30aa718f6 |
| Checked packet SHA-256 | 795e0c08c0156cc2190a245f9849a416b49cb0b162f887e2c6f7b5c12f81aa4e |
| Published snapshot | 2335675cd4229de1a91b7033e6aecd0a7235c75182dea3d4c6b91b8af580e16e |
| Recovered catalog SHA-256 | 2a4341859fa51a7ab2425099f521ec06f4810141dfadffa9cc360320e1f03ddc |

Single Linux x86-64 debug run. Initial compilation of four modules took
3.546 s with largest child 464120 KiB. Final preview and commit wall times
were 2.545 and 2.590 s. Envelope generation including tool hashing took
0.671 and 0.690 s with Python high water 34948 KiB and largest child 36516
KiB. Lean checking took 0.861 and 0.904 s with child peaks 450808 and
456860 KiB. Clean reference replay took 0.744 s for the full proof after
imports, with Python peak 16236 KiB and child high water 463300 KiB.
Linux getrusage child peaks are cumulative maxima per parent, including
earlier subprocesses, so the replay peak bounds the individual invocation.
There is no dedicated memory cap or performance claim.

## Reproduction

Use the pinned base with this directory, CPython 3.12.14, Rust/Cargo 1.85.1,
Lean 4.36.0 (611c117bfaf7b7ae1cfcf246ce6fba31e8f509e9), Boogie 3.5.5.0,
.NET 8.0.34 and Z3 4.13.3. Set LEAN, BOOGIE and Z3 to absolute executables
and DOTNET_ROOT to the runtime root. Use the repository's cached Cargo
dependencies and MCP test environment. Run from this directory with the
default local Cargo target directory.

```sh
sha256sum evidence.json.gz
python3 -B audit.py evidence.json.gz
out=$(mktemp -d)
server=../../../../draft/build/server
(cd "$server" && cargo build --locked --offline --bin llmlang-server)
python3 -B build.py "$out/overlay"
python3 -B check.py "$server/target/debug/llmlang-server" \
  "$out/overlay/draft/build/server/target/debug/llmlang-server" "$out/fresh.json.gz"
python3 -B audit.py "$out/fresh.json.gz"
```

[Ledger](evidence.json.gz) SHA-256 is
c516aae63bdd243d1621edf17417cf4e5c854bca3713e5b0e62435ecfd787e6b.
Decompress as JSON. Each variant has subjects, exact BPL by digest, cases,
catalogs and packets. Gate expected and received digests address canonical
JSON packets. Cases contain ordinary responses and live gate requests when
applicable. Rebuilds can change debug paths, executable hashes, timestamps,
run IDs and snapshots. [Audit](audit.py) checks joins and recompiles the
retained proof from closed inputs in a fresh directory. It does not attest
the historical executable or authenticate a replacement ledger.

## Remaining boundary

The trusted base includes the Lean distribution and kernel, imported
libraries and listed axioms, Python generator, JSON readers, reviewed
predicate mapping, Rust hook, production parser and binding resolution,
Boogie/Z3, host runtime and private filesystem. This single-client study
trusts tool selection and prepared modules. Hashes detect mismatched
submissions within that setup. They cannot establish toolchain integrity.
The correspondence of production source, Contract IR, generated Boogie
and solver internals to the reference model remains unproved. The gate
checks a Lean source proof alongside ordinary verification. It does not
check a Boogie proof certificate or replace that verifier. Mutations target
the submitted evidence against regenerated live claims. No alternative
assumption policy was approved. A maintained native checker, authenticated
persistent receipts, proof of the implementation decision, independent
review, and any compilation or machine theorem all remain separate work.
