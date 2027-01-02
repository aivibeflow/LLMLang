# RT-11 · PRIVATE-ACTION-EXCHANGE-01

Prospective [Stage 3 build-action-authority/c2](../../../research-management/registry/stage-3.json).
Base `8f89c48f6cb05c7f2870756802946b8926f4fd6c`. No change to the
[native ABI](../../../../draft/adr/019-bidirectional-native-library-abi.md)
or [binding rules](https://github.com/aivibeflow/VeriLang/blob/85daf7e5593ea150ee325d316bb4e45e8cd370a1/draft/adr/039-unified-compilation-and-contract-verification.md).

> Classify actions by determinism. Compare action encodings and dependency discovery against a clean rebuild and test remote reuse after changing an input, registry order, tool identity or authority.

## Scope and hypothesis

Can a separately authorized reader obtain an exact native result
from another MCP daemon through the [private exchange](../../../../draft/build/server/native_action_exchange.py)
without running its backend compiler, while still respecting current
dependencies and revocation? The [local register](../LOCAL-ACTION-REGISTER-01/REPORT.md)
made post-build predictions. The [search-order study](../STATIC-SEARCH-ORDER-01/REPORT.md)
changed selected files and the [process cache](../FIXED-TOOLCHAIN-REUSE-01/REPORT.md)
reused ELF bytes in one daemon. Here the producer, reader, broker
and cold controls have different processes. Only the broker transports
the ELF between their separate state directories.

~~~mermaid
sequenceDiagram
    participant W as Publisher MCP
    participant B as Private broker
    participant R as Reader MCP
    participant C as New cold MCP
    W->>W: Resolve imports and compile on miss
    W->>B: Offer complete ELF under exact action
    B->>B: Check publisher and admit first offer
    R->>R: Resolve current archive and lower again
    R->>B: Authenticated lookup
    B->>B: Check current reader and original publisher
    B-->>R: ELF on hit or refusal or miss
    R->>R: Restore or compile, generate header, probe
    C->>C: Resolve and compile with no broker
    C-->>R: Harness compares both files and probes
~~~

This is a same-host remote process test using authenticated loopback
on one trusted image. It cannot establish a deployed service,
cross-host isolation, privacy against other host users, complete
toolchain closure, proof reuse or general reproducibility. No user
keys or credentials are inputs. The [harness](harness.py) generates
temporary peer keys, retains only their public identifiers and uses
the repository's isolated MCP test sessions. The broker holds a
single complete output per action. The consumer independently emits
the header. The test checks both successful files and refusal. It
does not claim transactional publication of the server's two files.

## Frozen inputs and deterministic classes

Use the exact published protocol tree, including [schedule](schedule.json),
[runner](run.py), [compiler observer](compiler.py), [independent checker](audit.py)
and the adapter. Use the previously built unmodified Linux server from
[the build receipt](../FIXED-TOOLCHAIN-REUSE-01/commands.jsonl) at
`8bb2bb9998dc4fca33b0143faebf12d687cc64c5`, SHA-256
`ddcc7bccf4073aeea1931af1a08dff216fc774e1ef4ce1493758e62a4d5e16df`.
The server's RUSTC hook is the maintained extension point. Keep its
process cache off. This study does not rebuild or substitute a server.
The [archived packages](../PRIMED-ARCHIVE-WITHDRAWAL-01/first.json.gz)
supply only the version 2 SPG files. Materialize and import them anew
using the [pinned helper](../STATIC-SEARCH-ORDER-01/run.py) and its
[request, inputs and C oracle](../STATIC-SEARCH-ORDER-01/inputs.json).
Keep the real [ordered registry](../../../../language-components.toml)
unchanged. Run Linux x86-64, Python 3.12, rustc 1.85.1, GNU cc and
binutils with fixed PATH and the previous server runtime environment.
Record the executable and image inventories before and after each
series, including Rust libraries, selected startup files and GNU
linker inputs. Keep all tools, lookup roots and ambient loader state
immutable except for the scheduled compiler driver replacement.

* Predict repeatable content for lowering, header generation, static
  archive preparation and optimized single-import Linux cdylib linking
  given identical observed inputs on this image. A discrepancy falsifies
  the corresponding classification. Rustc stages the same relative
  source name in both arms.
* Archive resolution depends on local presence and ordered search.
  Recreate each slot and record both files, GNU digests and independent
  linked C probe. The server validates and selects before adapter lookup.
  Compare the winning slot with the output probe and the actual staged
  library digest observed by the cold driver. A changed unused archive
  should preserve the key. Reversing the same slots must select B and
  miss before the second publisher seeds B.
* Policy, process identities, timestamps and timing records are
  stateful. Recheck the current policy for every lookup and offer.
  Keep authorization separate from content. No inference about
  path-sensitive debug builds, providers, executables or other profiles.

## Controlled interventions

Follow the 15 pairs in schedule order. For every exchange request use
a new independent cold daemon immediately afterward with the same
slot layout, order, installed packages and compiler. Cold calls the
physical compiler driver directly. Four exchange daemons stay live.
Only writer and second are publishers by default. Keep all peers
readable except for no-reader. In no-publisher remove the original
publisher from active policy. Then explicitly restore the policy.
The reader may attempt to publish its own misses. Require denial.

Registry reverses the ordered coordinate file presented to the
adapter, preserving the original package edition. Require local
fallback and zero broker traffic. Also import a provider copy whose
manifest names that reversed registry in both arms. Require
ValidationFailed for unknown registry. This does not mutate the
append-only repository registry. Tool replaces the driver at the
same path with code that passes an additional real rustc option
`-C codegen-units=1`. Return to the original driver afterward. No
claim about a new rustc release. Absent removes both slots. Invalid
puts a malformed first archive before a valid second one. Require
both refusals before launcher activity and a hit on recovery.

## Independent decisions, cost and falsifiers

Compare exact ELF and header bytes live, retain GNU and Python digests,
header bytes, both probes, physical compiler inputs, daemon imports,
slot inventories, requests, results, policy and separate broker and
adapter events. The server timing category rustc names the launcher
even on hits. Only the physical observer records backend starts.
Require a different authorized producer for each hit, a corresponding
earlier admitted artifact digest, zero backend launches on hits, one
on each successful cold request and one on each exchange fallback.
Require all 13 successful pairs equal, two refusal pairs, five hits,
two admissions, three denied writes, one denied read, one revoked
lookup and one registry bypass per series. Thus eight exchange and
thirteen cold backend launches per series. No stale or unauthorized
hit or unexplained miss is allowable.

Reconstruct action keys from the independent cold source, normalized
argv, selected archive bytes, executable and environment identities,
current registry and image. Compare equality partitions over all 78
unordered pairs of the 13 successful requests. The length-framed
field representation and sorted compact JSON must agree on equality.
A request-only encoding, unordered slot map and compiler-omitting
encoding must each alias distinct exact actions. The whole ordered
slot inventory must split equivalent actions when unused content
changes. Record alias and split counts against exact input identity.
These are dependent contrasts on one graph. Equal output bytes
alone do not prove that a different compiler or registry is admissible.

Reject all fourteen checker mutations per series, covering spurious
launch, substituted broker event, changed input, order, denial,
revocation, registry, tool, missing and malformed refusals, stale probe
and product, omission and duplication. Preserve unexpected failures.
Any observed contradiction falsifies its prediction. Missing witnesses,
unsuccessful controls, failed setup or timeout are inconclusive.
Report preparation and RPC nanoseconds separately by pair, setup and
total including refusals, command elapsed times and exits. The
fixed-order same-host comparison supports no population speedup claim.

## Budget and execution

Only after confirming the full protocol SHA on the shared branch,
use a clean detached checkout at that SHA. Record ref, commit, tree,
versions, commands and exits outside the checkout. Use the exact
server above, no paid services, no public listener and no user tokens.
One preflight, two serial series of 600 s each with 615 s outer limits,
one 180 s audit. Stop on failure. No retries, exclusions or substitution.
No execution before publication. Preserve partial output and stderr.
Any amendment requires publication before affected observations.

~~~sh
set -eu
d=research/toolchain-and-collaboration/RT-11/PRIVATE-ACTION-EXCHANGE-01
test "$(git rev-parse HEAD)" = "$PIN"
test -z "$(git status --porcelain)"
test "$(sha256sum "$SERVER" | cut -d' ' -f1)" = ddcc7bccf4073aeea1931af1a08dff216fc774e1ef4ce1493758e62a4d5e16df
unset LLMLANG_FIXED_TOOLCHAIN_CACHE LIBRARY_PATH
for label in first replay
do
  timeout 615 python3 -B "$d/run.py" "$PIN" "$SERVER" "$OUT/$label.json.gz"
done
timeout 180 python3 -B "$d/audit.py" "$PIN" "$OUT/first.json.gz" "$OUT/replay.json.gz" > "$OUT/audit.jsonl"
~~~

The unrelated [smoke test](smoke.py) can run before publication with
`python3 -B "$d/smoke.py" "$SERVER"`. It authors a different graph,
uses different archives and no scheduled pairs. Its checks are
development tests only.
