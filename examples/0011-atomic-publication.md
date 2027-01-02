# Atomic publication

- **Task ID:** `0011`
- **Title:** Publish a payload between scoped threads
- **Difficulty:** Intermediate
- **Status:** Proposed
- **Prerequisites:** Scoped threads and atomic loads and stores
- **Related tasks:** None

## 1. Purpose

Practice publishing data so a reader that sees a ready flag also sees the published payload.

## 2. Problem Statement

Run a scoped reader and writer over a payload and a ready flag. Both start at zero. The writer stores one in the payload before publishing a ready flag of one. The reader observes the flag and then the payload.

## 3. Behavior and Interface

A parameterless library probe returns the signed 64-bit value `2 * ready + payload`. If starting the reader fails, the probe returns `-1`. The probe takes no input and writes no output.

## 4. Requirements

- **R-0011-01** A successful probe returns `0`, `1`, or `3`. A reader that sees the published flag must also see the published payload.
- **R-0011-02** A failure to start the scoped reader returns `-1`.

## 5. Constraints and Non-Goals

There is one reader and one writer. The probe does not wait for the flag to become ready. The test need not observe every allowed interleaving in native execution.

## 6. Acceptance Criteria

- The selected probe's bounded concurrency proof excludes `2` and includes the thread-start failure outcome (R-0011-01, R-0011-02).
- Ordinary native calls stay within the success results, and an injected thread-start failure returns `-1` (R-0011-01, R-0011-02).

## 7. Test Scenarios

| Test ID | Scenario | Input or action | Expected result | Requirements |
| --- | --- | --- | --- | --- |
| T-0011-01 | Publication | Verify and call the probe | The proof admits `[-1, 0, 1, 3]`. The native call returns an allowed success result. | R-0011-01 |
| T-0011-02 | Start failure | Inject a thread-start failure before calling the probe | `-1` | R-0011-02 |

## 8. Concepts Exercised

Scoped threads, atomic publication, and a bounded concurrency contract.

## 9. Completion Definition

Provide an importable package with a bound probe, verification of its selected contract, and native tests of the two scenarios.

## 10. Implementation Notes

Release/acquire ordering on the flag can carry the publication without requiring a stronger ordering on the payload.

The [checked-in SPG fixture](../draft/build/server/tests/fixtures/hosted_typed/0011-atomic-publication)
uses the same probe and contract as the
[native concurrency suite](../draft/build/server/tests/host_threads_target.py).
The suite checks the release/acquire proof, rejects an all-relaxed flag
with witness `2`, and runs the imported probe at O0 and O3. An injected
thread startup failure must return `-1`.
