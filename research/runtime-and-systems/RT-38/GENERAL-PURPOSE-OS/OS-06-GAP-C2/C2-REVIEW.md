# OS-06 · Recovery and bounded retry review

**os-recovery/c2 is met for serial private Linux processes.** A replacement
can perform fresh work while a prior request remains unresolved. A single
retry still caused a duplicate when the receiver applied every delivery.
A caller needs an explicit uncertainty result when the replacement lacks
evidence of the old effect.

The [registered test](../../../../research-management/registry/stage-6.json)
asks to “Inject failures before and after effects and replies, stalled
progress and stale generations. Check retry limits, ambiguous outcomes,
service recovery time and resource settlement against a separate effect
ledger.” The [initial report](REPORT.md#criterion-to-evidence-review)
left the retry clause for review. This decision preserves that report.

## Two independently registered experiments

The diagram maps each obligation to the series that tested it. Counts
and timing samples remain separate.

```mermaid
flowchart LR
  A[RETRY protocol] --> B[Six delivery traces and eventfd counts]
  B --> C[Actual reissue limit and duplicate control]
  D[GAP protocol] --> E[Five process pairs and pipe ledgers]
  E --> F[Failure cuts, ambiguity, timing and settlement]
  C --> G[Bounded c2 verdict]
  F --> G
```

The earlier [RETRY protocol](../OS-06-RETRY-C2/protocol.md) at
`c0e67fbbdd0e0b950279cf42067fa94d5c251802` preceded its
[observations](../OS-06-RETRY-C2/raw/attempts.jsonl) in
`048eeec648449d1eecab1c3a95dacdfc5cdffb4d`. That result already
existed at registration of [GAP](protocol.md) in
`ee32cc11b15fea20464b47e2c35fa6a02d0aafe0`. Only the subsequent
[GAP observations](raw/attempts.jsonl) published in
`a0c3430c3b8bc1e2eb685298c20e3046dc34026a` are fresh under GAP.
The review used PR head `1f153a182255997230aa8b3eecd6fbd6de0cb864`.

| Obligation | Reviewed evidence |
| --- | --- |
| Failure boundaries | GAP rows 1–3 all show EOF and exit 41. K7 is absent before the write and present in both cuts after the write, on either side of cache insertion. Row 4 delivers ACK before EOF and preserves K7. Cut placement follows [worker order](worker.py), without inspecting dead process memory. |
| Stall and generation rejection | GAP row 5 records BUSY and 100,332,155 ns without progress before termination. All five successors reject the echoed old request as STALE, including row 1 with no existing K7. No K7@2 appears. |
| Ambiguity and resolution | GAP rows 1, 2, 3 and 5 each permit one read-only resolution query and withhold the second. Three unresolved requests had an effect and one did not. The acknowledged row needs no query. No confirmed effect disappeared. |
| Actual retry limit | [RETRY rows 1–6](../OS-06-RETRY-C2/REPORT.md#six-observed-traces) contain ten calls, four reissues and no third call. Row 5 exhausts the budget after two lost replies with one effect and an ambiguous result. Rows 3 and 6 both confirm after a retry, but the keyed and blind counters read one and two respectively. |
| Time and restoration | [GAP times](REPORT.md#direct-observations) use trigger to EOF or deadline decision for detection and decision to fresh ACK for restoration. Across five cuts these span 521,439–100,449,546 ns and 22,243,222–34,948,561 ns respectively. Each B8 ACK has exactly one B8@2 record. The configured wait contributes to detection. |
| Settlement and separate ledgers | GAP reaped ten children and checked closure of 20 parent control ends and ten ledger ends. The parent drained the effect pipe after settlement. RETRY reaped twelve children, checked 24 parent pipe ends and six eventfds, and read the counter independently of acknowledgements. |

A resolution query cannot establish what a repeated write would do.
RETRY directly exercises repeated delivery while the service survives.
GAP exercises loss of volatile state without authorizing a new write
of the uncertain key. Together these answer the registered checks.
Neither demonstrates safe replay across a crash. The blind duplicate
and unresolved calls are negative outcomes. One trial per fixed schedule
gives no latency distribution or pooled estimate.

## Archive-only verification

I verified commit order, absence of the raw attempts at each protocol pin
and unchanged protocol, fixture, runner, worker, pin and checker through
publication. Neither service was run again. In a clean disposable detached
checkout at the review head, use Linux 6.18.64, UID 1000 and the pinned
system Python 3.13.5. Run from the repository root.

```sh
set -eu
base=$(git rev-parse HEAD)
tmp=$(mktemp -d /workspace/scratch/os06-review.XXXXXXXX)
git merge-base --is-ancestor 048eeec648449d1eecab1c3a95dacdfc5cdffb4d ee32cc11b15fea20464b47e2c35fa6a02d0aafe0
for kind in RETRY GAP; do
  if test "$kind" = GAP; then
    pin=ee32cc11b15fea20464b47e2c35fa6a02d0aafe0
    result=a0c3430c3b8bc1e2eb685298c20e3046dc34026a
    export OS06_GAP_PROTOCOL=$pin
  else
    pin=c0e67fbbdd0e0b950279cf42067fa94d5c251802
    result=048eeec648449d1eecab1c3a95dacdfc5cdffb4d
    export OS06_RETRY_PROTOCOL=$pin
  fi
  dir=research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/OS-06-$kind-C2
  git merge-base --is-ancestor "$pin" "$result"
  git merge-base --is-ancestor "$result" "$base"
  git diff --exit-code "$result" "$base" -- "$dir"
  test -z "$(git ls-tree "$pin" -- "$dir/raw/attempts.jsonl")"
  git diff --exit-code "$pin" "$result" -- "$dir/check.py" "$dir/protocol.md" "$dir/worker.py" "$dir/host.py" "$dir/fixture.json" "$dir/pin.py"
  cp -r "$dir/raw" "$tmp/$kind"
  git checkout -q --detach "$pin"
  (cd "$dir" && /usr/bin/python3 -B check.py "$tmp/$kind/attempts.jsonl") > "$tmp/$kind.new" 2>"$tmp/$kind.err"
  cmp "$tmp/$kind.new" "$tmp/$kind/check.jsonl"
  cmp "$tmp/$kind.new" "$tmp/$kind/audit.jsonl"
  cmp "$tmp/$kind.err" "$tmp/$kind/audit.stderr"
  test ! -s "$tmp/$kind.err"
  head -1 "$tmp/$kind.new" | /usr/bin/python3 -c 'import json,sys; a=json.load(sys.stdin)["accepted"]; print(len(a) if isinstance(a,list) else a)'
  grep -c '"rejected"' "$tmp/$kind.new"
  git checkout -q --detach "$base"
done
```

The accepted and rejected counts in RETRY then GAP order are

```text
6
21
5
26
```

Both checkers exited zero with empty stderr. Full outputs matched
the [RETRY audit](../OS-06-RETRY-C2/raw/audit.jsonl) and [GAP audit](raw/audit.jsonl)
byte for byte. The [RETRY checker](../OS-06-RETRY-C2/check.py) and
[GAP checker](check.py) independently specify expected transcripts. They
rely on honest host recording. No paid runner or human evaluation was used.

**c1 stays open.** A matched comparison over both service versions and
the device operation remains to be established. These fixtures provide
no physical persistence, concurrent writer fencing, production reliability
or LLMLang/seL4 guarantee.

```research-verdict
{
  "study": "os-recovery",
  "criterion": "c2",
  "protocol": {
    "commit": "ee32cc11b15fea20464b47e2c35fa6a02d0aafe0",
    "path": "research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/OS-06-GAP-C2/protocol.md"
  },
  "observations": [
    "research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/OS-06-GAP-C2/raw/attempts.jsonl"
  ],
  "independent_check": "research/runtime-and-systems/RT-38/GENERAL-PURPOSE-OS/OS-06-GAP-C2/check.py",
  "controls": "GAP accepted five intact rows and rejected 26 mutations. Earlier RETRY accepted six rows and rejected 21 mutations.",
  "paired_analysis": "GAP before and gap returned ambiguity with zero and one original effect. RETRY keyed and blind reissues both confirmed with one and two effects respectively.",
  "cost": "GAP launched ten workers and made four resolution calls. RETRY launched twelve children and made four reissues. No extra runs or paid services.",
  "outcome": "Five successors rejected stale work and completed fresh work once per case. Four original requests remained ambiguous. Earlier RETRY separately checked actual retry exhaustion.",
  "limitations": "Serial private Linux fixtures only. One schedule per case. No crash-safe replay, physical persistence, concurrent writer fencing or LLMLang/seL4 implementation claim."
}
```
