# OS-02-PAIR-02 · Replacement under pressure with an independently checked audit

**Prospective, one new boot, no authorization implied.** This continues
RT-38 OS-02 on wave 3 at `e6e790707fa9339bcc724f8475091c338e478392`.
Development commit `e3b89915fd89db0bb8a9ab5fb27dcbb29fa73d00` adds
an audit consuming the existing selector. [Inputs](SHA256SUMS) bind source,
old evidence for development, the exact external bundle and tool digests
via [pins.json](../OS-02-PAIR-01/pins.json). The approved protocol commit
binds this document and the manifest. Record that full revision and tree
externally before collection.

## Why another boot

The [first comparison](../OS-02-PAIR-01/REPORT.md) stopped before editing
the pressure reply. Its four rejections and seven missing verdicts stand.
The [development selector](../OS-02-PAIR-OFFLINE-01/README.md) knows the
old trace. A new capture tests whether the actual service allocator can
admit a replacement during sibling retention under an audit fixed *before*
collection. This is the same OS-02 allocator decision, fixed order and cost
as the [first protocol](../OS-02-PAIR-01/protocol.md). The previous boot
is excluded from the denominator. No pooling, tuning or retry.

Use the original protocol's exact guest, upstream sources, preparation,
framework, charged resources, trace, assumptions and decision rule. One
independent PC99 boot runs central then delegated in the same 16 KiB pool.
Each must retain two sibling frames, grant two of three partial requests,
deny the third with status 10 and zero bytes left, roll back, attempt one
replacement before sibling retirement, reread sibling addresses, refill
all four original frames simultaneously and reconcile teardown. Report
both replacement counts and delegated minus central. Only a sole successful
arm advances for this one-page requirement. Two successes retain both,
two failures require redesign. A demonstrated violation disqualifies that
path. Any incomplete evidence, identity mismatch, unexpected reply,
checker disagreement, timeout or failed control makes the comparison
inconclusive. Even a complete audit leaves c1 and c2 open. It cannot
establish physical reclamation, general superiority, sandbox authority,
zeroing, performance or LLMLang correctness.

## Changed audit and development checks

[check.py](check.py) retains frozen preparation, identity, marker and
ledger checks. It uses the [parsed producer](../OS-02-PAIR-OFFLINE-01/diagnose.py)
on the actual bytes. [replay.py](replay.py) independently parses those
bytes and reconstructs the ordered deltas. It binds pressure to the slot
immediately before the pending endpoint in each arm, revoke to the
delegated authority, rereads and reuse to initial addresses, and the
cookie to reserve. Require exact edit maps, unchanged diagnostics,
distinct streams and frozen verifier rejection at the relevant receipt,
unexpected success status or failed suite marker. Neither implementation
is an independent guest or proof of ledger completeness.

In order, omit then duplicate the first central partial cancellation on
separate copies, reverse the two cancellations, change delegated begin to
central, change central partial denial to success, revoke the sibling
region, change delegated replacement generation to the partial owner,
flip address bit 12 in the first delegated sibling reread and separately
the first central reuse, flip the low return cookie bit, then reverse the
suite verdict. Require all eleven rejections after baseline acceptance.
Stop on first failure. Keep the stderr prefix and original streams.

Development only, from this directory with Debian Python 3.13.5, no guest.

```sh
set -eu
sha256sum -c SHA256SUMS
timeout 30 /usr/bin/python3 -B check.py
timeout 30 /usr/bin/python3 -B test_replay.py
```

The first command after digest verification compares all eleven archived
edit hashes, source locations and rejection details. The boundary tests
exercise diagnostic interleaving, omitted and duplicated controls, wrong
target, collateral diagnostic deletion and incomplete baseline.

## Prospective execution only

Require coordinator confirmation of the published exact SHA, applicable
grant, clean detached checkout, matching manifest and original host,
bundle, firmware, tool, RAM and disk prerequisites. If unavailable, defer.
Never substitute reconstructed output or the old log. Record approval,
preflight, exact commands, streams, exits, monotonic elapsed times and
SHA-256 of every raw artifact outside the checkout. Preserve identity,
stop, serial and stderr even on failure. Run once from this directory,
with REV supplied independently by the coordinator. OUT must be absent.

```sh
set -eu
test "$(git rev-parse HEAD)" = "$REV"
test -z "$(git status --porcelain)"
sha256sum -c SHA256SUMS
BUNDLE=/workspace/shared/os02-pair-bundle
TOOLS=/tmp/tcg
OUT=/workspace/shared/os02-pair-attempt-02
test ! -e "$OUT"
timeout 30 /usr/bin/python3 -B ../OS-02-PAIR-01/prepare.py "$BUNDLE" "$TOOLS"
timeout 155 /usr/bin/python3 -B ../OS-02-PAIR-01/collect.py "$BUNDLE" "$TOOLS" "$OUT" "$REV"
timeout 30 /usr/bin/python3 -B check.py --fresh "$OUT" "$REV" "$BUNDLE" "$TOOLS"
```

Maximum 215 command seconds, one TCG CPU, 3 GiB guest, 120 seconds
guest deadline plus three seconds termination, 8 MiB per guest stream.
Record failed attempts in full. No second boot or altered protocol in
this registration.
