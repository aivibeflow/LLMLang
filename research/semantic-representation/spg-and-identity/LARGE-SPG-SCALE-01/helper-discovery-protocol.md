# Proposed U135 amendment for read-only verifier discovery

**Registration** — `unified-spg-scale`, criterion `c1` in the [research registry](../../../research-management/registry/stage-4.json).

**Status** — Proposed follow-up protocol. No follow-up control or workload observations. The [original protocol](protocol.md) and [first campaign report](../ADR-073-075-LARGE-SPG-SCALE-2026-12-15.md) remain in force for the first campaign. Its [raw archive](stage-rss-data/campaign.tar.gz) is immutable.

The first campaign at `a983820fcf127c49749613a76ed6efdc69cc22c0` established stage-attributed test-process samples. Its workload helper attribution was unavailable because the host returned `ENOENT` for every attempted `/proc/<pid>/task/<tid>/children` read. The helper isolation control used a known child PID. The follow-up asks whether this host's read-only `/proc/<pid>/stat` can locate exact verifier descendants during the existing migration workload. It covers process samples and does not establish a full invocation census or exact process peaks.

Confirm this amendment's full SHA on the shared branch before any follow-up controls or workload observations. Publish the observation harness and independent checker in a separate reviewed revision before collecting. Changes to the scan caps, roster, metrics or decision rule require publication of a protocol amendment before repeating affected cells.

## Roster and unchanged scope

Rerun only the affected migration suite from implementation commit `a5f281104e367bb13d2d644b0a1e0d1b3d683dce`, using the original seed 0 and fixed sizes of 100, 2,000 and 5,000 generated functions plus one entry. Use three new paired rounds with fresh process and fixture state. Start with the instrumented arm in rounds 1 and 3 and with the original uninstrumented control in round 2. Preserve the seven migration stages, release build, exact verifier paths/versions, existing package checks and independent audit. Reuse the prior executable only with its recorded digest and source and toolchain identities. Use the original 2 ms test-PID and 10 ms helper sampling schedules. Follow the original helper RSS bracket, no-summing, and whole-process control rules. The first campaign's library and migration parent-stage results keep their original scope; report this follow-up's workload and parent readings in separate evidence.

## Bounded process discovery

Add an explicit instrumented-arm discovery selection named `proc-stat`. Leave the existing task-children route and ordinary control arm as originally selected. Do not fall back silently during a run.

```mermaid
flowchart LR
    Tick[Helper deadline] --> Index[Ephemeral PID, PPid and start tick index]
    Index --> Chain[Candidate chain reaches launched test identity]
    Chain --> Verify[Recheck held proc directories and exact verifier role]
    Verify --> RSS[Bracket the matched helper RSS read]
    Verify --> Omit[Record bounded unavailability reason]
    RSS --> Judge[Recheck chain and role, then join to stage]
```

The index is a discovery hint. A sample becomes attributable only after a fresh matched-chain check on both sides of the read.

1. Enumerate the observer's existing `/proc` using read-only directory and file descriptors. Accept numeric PID directories. In each `stat`, validate the PID from the row and retain only PID, parent PID and start ticks in a per-sweep in-memory index. The process name is an opaque delimited field used only to find the position of the numeric fields. Read no status, executable, command line or environment for index entries. Discard vanished or unreadable individual entries. Record only aggregate omission counts for entries without a checked chain.
2. Budget at most 1,024 directory entries, 256 numeric PIDs and 4 ms elapsed per discovery pass, including candidate rechecks and samples. Limit accepted ancestry chains to 16 edges from the launched test and check no more than 16 candidate leaves per pass. Use one monotonic clock and preserve the existing parent-first schedule. Skip expired deadlines. A pass cut short during enumeration yields no candidate samples, with an explicit reason. After enumeration, check eligible candidates in ascending PID order and stop initiating samples when a time or candidate cap is reached, retaining already validated samples and recording that the pass was limited. A blocked procfs read can overshoot the elapsed check; do not attribute a sample completed past that deadline. Keep scheduler misses, cap events and missing coverage in the result.
3. Select only candidates whose parent walk reaches the launched test's PID and start ticks, without a missing node, cycle, duplicate PID or exceeding the depth cap. The launched test process is represented by its retained open proc directory and its launch-time identity. Open read-only proc directory handles for the candidate and each ancestor to that root. Re-read their descriptor-relative `stat` records in chain order, checking each PID, PPid and start ticks against the proposal and matching child PPid to next node PID. A failed read, changed record or missing relationship yields no sample.
4. Only after the ancestry check, confirm exact verifier executable identity as in the original protocol. For the managed route require the configured .NET executable identity and the exact Boogie target. Compare only the selected target argument and never retain the full command line. Check the same held chain and role after the bracketed `VmRSS` read. Do not promote an old proposal if a process exits or is reparented. Inspect helper RSS and executable evidence only for nodes that first pass the root ancestry check.
5. Keep stage brackets, matched roles and matched process identities, aggregate omission counts, applied caps, and bracket and sweep timing. Allow ancestry diagnostics with identifiers only for chains that already passed the root ancestry check. Do not persist or print the namespace index, unrelated identifiers, unrelated executable names or any command lines. Delete the temporary index after each pass. Verify role and stage attribution separately from discovery success.

The scan can miss helpers that start and finish between reads, are reparented, are obscured by permissions, or are skipped by caps. PID and start ticks guard identity comparisons and held directory handles guard the descriptor-relative reads. These are observed process relationships before and after the RSS read. They do not prove uninterrupted ancestry between observations, and scan overhead can increase scheduling gaps. Preserve those limits when comparing this follow-up with the first campaign.

## Controls and acceptance

Run the original held-allocation, isolation and missed-pulse controls before workload collection. Add these controls for the new discovery route.

| Control | Required result |
| --- | --- |
| Discovery, helper isolation and off-tree decoy | In the control fixture, start a helper as a descendant of the launched test through an intermediate process, plus a sibling decoy outside the test tree from the same executable. Keep both alive across at least three discovery deadlines. Without providing either leaf PID to discovery, require the matched helper's two-edge ancestry and at least one interior read. Use the original held 48 MiB control and independent live read thresholds for the helper and parent. The decoy must produce neither a helper reading nor a retained process identity. Test the decoy absence against separately held fixture identities. |
| Unstable or ambiguous ancestry | Use synthetic journal mutations covering changed leaf start ticks, changed intermediate start ticks, broken PPid, a chain that reaches a numeric root PID with the wrong start ticks, a missing ancestor, a cycle, and a read bracket crossing the stage boundary. The independent checker must reject any such claimed sample. |
| Bounded discovery | Use a synthetic proc index above a discovery cap and one with an inaccessible entry. Confirm oversized enumeration yields no helper samples and a cap outcome. Confirm an inaccessible required ancestor yields no attribution for that chain. Report these as coverage limits. |

A separate checker must validate both fresh ancestry chains against exact matched role evidence and recompute stage membership and per-process maxima from raw read brackets. No rejected or outside-stage read contributes to a stage maximum. If a required control fails, stop before workload collection. For each size, role and stage, report valid pairs with at least one attributable observation out of three, with per-process counts and omission reasons. A role, size and stage combination with zero interior readings remains unobserved, even when snapshots found matching descendants outside that stage. Retain all valid observations and do not substitute the first campaign's parent readings for this follow-up.

Use the original 180-second attempt and 30-minute observation budgets and the original free-disk, per-run, retained-data and interruption limits. Apply the same package audit and time and storage guards. Use the prior campaign runner with an explicit migration-only roster and instrumented helper mode. The reviewed harness revision will supply the options below.

```sh
python3 -B "$controls_runner" --collect --helper-discovery proc-stat \
  --output "$work/helper-discovery-controls.json"
python3 -B "$checker" --controls "$work/helper-discovery-controls.json"
python3 -B "$campaign_runner" --suite migration --helper-discovery proc-stat \
  --library "$library_exe" --migration "$migration_exe" --audit "$audit_exe" \
  --observer "$observer" --checker "$checker" --scratch "$scratch" \
  --out "$out" --controls "$work/helper-discovery-controls.json" \
  --harness-revision "$shared_harness_sha"
```

Publish the raw matched observations, independent checker outputs and reproducible summary separately from the amendment. Show helper coverage and missed schedules in the summary. Report sampled RSS ranges by process and role without adding them to each other or to the test PID. Unobserved roles, exact helper peaks, total concurrent memory and the uncovered stages of the original campaign remain outside any follow-up result.
