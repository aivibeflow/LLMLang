# RT-38 OS-05 · os-namespace-routing/c1 · protocol 1

Open, unmeasured. Baseline `b4f03d8d52800de5300c700cc951f979044e1d05`.
[OS-05](../README.md#os-05-namespaces-and-translators) asks whether a
client can customize names without affecting its sibling. Can delegated
prefix lookup preserve central VFS routes and launches, and what extra
messages would LLMLang services need? ADR-084 remains proposed.

## Frozen inputs

The tables below define the fixtures. Each profile starts with empty caches.
Clients A and B use roots RA and RB and credentials a and b respectively.
Both roots contain the following edges. Grant read only throughout.
Each target is a distinct server serving exactly the indicated leaf.

| Prefix | Target | Leaf | Object | Initial state |
|---|---|---|---|---|
| /data in RA | DA | report | ABC | active |
| /data in RB | DB | report | XYZ | active |
| /bin | I | sh | stock | active |
| /net | N | socket | direct | passive |
| /bin override | J | sh | custom | active |
| /net override | F | socket | filtered | passive |

Run central then delegated. Within each run use profiles none, bin, net,
both, in that order. Apply only the named overrides to A before lookup.
Reset all server states per profile. For each path /data/report, /bin/sh,
/net/socket in order, open as A, B, A, B. Close each object immediately.
Cold and warm mean first and second access per client and path. Passive
servers start once per server per profile, even across clients.

```mermaid
flowchart LR
  Client -->|central| VFS
  Client -->|delegated| Root
  Root -->|suffix| Target
  VFS -->|leaf| Target
  Target -->|central object| Client
  Target -->|delegated object| Root
  Root -->|delegated object| Client
```

Charge one message per arrow traversed. Central VFS selects a target by
full path. Delegated lookup uses the root server and forwards the suffix.
Before forwarding to a dormant target charge a launcher request naming
the target and a ready acknowledgement at the selecting server. Each
message carries the client credential and read right. Exclude closes.
No route cache or retry. The central policy uses a direct reply while the
delegated policy relays it through the root. This assumption determines
the predicted difference and cannot establish an inherent performance
penalty for delegation. Both policies use the same underlying bindings.

## Independent check and decision

Build the producer from prefix maps. Independently enumerate full-path
rows per profile from the table, without producer imports. Compute starts
by earliest ordinal per target and messages by path length in the message
graph plus twice the start indicator. Check every ordered event, suffix,
credential, right, object and charge. Compare delegated minus central
messages per paired open, split by profile and temperature. This is a
finite census with no sampling inference or latency claim.

Require a clean trace accepted and separate copies rejected after dropping,
duplicating or swapping rows, changing revision, swapping client, leaking
an override to B, repeating a launch, removing a reply, adding write or
flipping only the verdict. Mutate the first applicable event independently.
A route or launch mismatch falsifies equivalence. Require exactly one extra
delegated message per pair for the cost prediction. Failed controls or
incomplete traces leave both claims unresolved. Preserve all failures.

## Reproduction after publication

Confirm the protocol commit is reachable on the shared PR branch and
check out its exact SHA in a clean worktree. Record that SHA, the remote
tip and ancestry check in the eventual report. From this directory run
the following once with a fresh output directory outside the worktree.
Use Python 3.10 or later. The shared pin.py checks input identity only.
The oracle compares canonical JSON lines, including message order.
The mutation log records change names, lengths and first differences.
The exact changes are defined in mutate.py and applied to a clean copy
each time. The repeated launch control changes the reported count.

```sh
export OS05_PROTOCOL="$(git rev-parse HEAD)"
export OUT="$(mktemp -d)"
timeout 30s sh -c '
  python3 -B run.py > "$OUT/attempts.jsonl"
  r=$?
  python3 -B check.py "$OUT/attempts.jsonl" > "$OUT/check.json"
  c=$?
  python3 -B mutate.py "$OUT/attempts.jsonl" > "$OUT/controls.jsonl"
  m=$?
  echo "$r $c $m" > "$OUT/exits.txt"
  exit $((r || c || m))
' 2> "$OUT/errors.txt"
echo "$?" > "$OUT/timeout-exit.txt"
```

Archive the output directory unchanged alongside the English report.
Retain ordered requests, messages, launches, results, charges, verdicts,
input and implementation hashes, Python version, control diffs and exits.
Budget one local run, 96 opens, at most six messages each, ten mutations,
30 seconds total, no retries or paid calls. Stop on exhaustion.

Keep c1 open for real IPC timing, invalidation, concurrent activation and
failure cleanup. Leave c2 untouched. This model supplies no OS, seL4,
authority isolation or binary verification evidence.
