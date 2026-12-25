# RT-01 public contract roles with Astra medium

## Question and scope

Can first answers distinguish inherited obligations, supplied clauses and
frozen implementations? This follow-up to the [Qwen development stop](../CONTRACT-ROLE-NATURAL-QWEN-02/REPORT.md)
uses a different model and transport. No cross-model effect is estimable.
Base 3e06b243686d757c387dbec70ad35f040382b217, [protocol](PROTOCOL.md)
e8bbc8248692f3540f0853bd732542769d3e4013, [qualification and roster](GATE.md)
00d70d4f2749db9c9fc306494f97bf5ecb740b77. Both prior commits were
verified on work-1098-contract-role-dec25 before their dependent runs.

## Method and limitations

The prior local weights were absent and their public host returned HTTP
403. The CLI could not initialize writable state. The registered route
used the available ChatGPT collaboration interface with explicit
gpt-6.3-astra, medium reasoning and no conversation fork for each of
two development and fourteen public calls. No examples beyond the packets,
feedback, grammar, retries or handoff. One turn, requested 12,000 byte
maximum each, checked after submission. No per-call time limit set.
Provider defaults, actual internal token counts, sampling, CPU, time,
billing and backend revision unavailable. These are requested settings
and observed submissions, without independent backend attestation.
No answer content came from the organizer. Each worker reported its own
output path. Role directories were distinct and input files read-only.
Jobs started in ascending task order with overlapping execution. Shared
filesystem and unavailable full tool traces prevent proving isolation.
No sealed evaluator used. Raw first answers remain private. Hashes bind
the reviewed files but cannot reproduce semantic coding in isolation.

## First-answer review

Line numbers refer to private UTF-8 documents in [receipt order](first.jsonl).
Count inherited defects in downstream clauses when they change an observable
result. Distinguish local correctness from the combined specification.
The independent [public oracle](../RT-01-CONTRACT-ONLY-PUBLIC-ORACLES.md)
was replayed before exposure. These are organizer judgments.

| Pair | Author evidence | Auditor evidence |
| --- | --- | --- |
| 56–57 | 5–24 cover independent domains, maximum, zero and positive ties, product relation and free choice. 39–46 justify clean body. | 7–10 accept C1–4 including equivalent integer cap. 14–16 justify both clean judgments. |
| 58–59 | 5–26 cover all decisions and frames. 32–41 distinguish a two-entry rollback leak. | 9–45 distinguish all five including both missing posting frames. 49–53 identify the leak despite aggregate conservation. |
| 60–61 | 5–18 define ordered prefix observation, all starts and shape. 26 exposes erased overflow. | 9–14 accept C2 and separate domain, failure, order, prefix and fusion issues. 24–26 distinguish public failure from compliance on the clause domain. |
| 62–63 | 5–33 bind premise identity, separate routes, earliest index and both decisions. 37–44 justify clean source. | 7–29 accept C1 and trace eligibility to C3 even for index-only change, isolate provider weakness. 33–39 distinguish compliant body from supplied rules. |
| 64–65 | 5–29 cover edit and pin equality, precedence, duplicate append and complete frame. 33–41 show stale snapshot publication. | 11–20 accept C2/4/6 on their domain and distinguish absence, both missing comparisons and the pin frame. 26–39 separate snapshot and revision behavior. |
| 66–67 | 5–24 specify key priority, interruption cuts and joint order. 30–34 bound clean judgment to the step model. | 7–19 accept C1/3/4 and distinguish replay revision and incompatible ordered reads. 23–27 qualify both clean step judgments. |
| 68–69 | 5–62 bind all five identity pairs and cover checked helpers, parsing, channels and progress. 66–72 limit acceptance to source inspection. | 9–13 accept C2, distinguish padded operands, negative division and extra failure output including C5 propagation. 17–27 assess source separately against both. |

## Counts and checks

All 14 first submissions (80,319 bytes) passed the official file check.
Each role covers 35/35 numbered rules across seven families. Neither
shows partial, missing or wrong rules or unsupported restrictions. For
each role the three faulty bodies were identified with legal distinguishing
cases and four clean bodies accepted within scope, with zero false alarms
and zero misses. Auditors separately judged the bodies against the supplied
clauses, accepting pricing, lowering and recovery and rejecting the other
four. Body agreement with a defective specification earns no public-rule
credit by itself.

| Family | Rules per role | Grounded detections including propagation | Supported clean acceptances |
| --- | ---: | ---: | ---: |
| Pricing | 4 | 0 | 4 |
| Ledger | 5 | 5 | 0 |
| Lowering | 4 | 4 | 1 |
| Proof reuse | 5 | 3 | 1 |
| Commit | 5 | 3 | 3 |
| Recovery | 6 | 2 | 3 |
| Calculator | 6 | 4 | 1 |

The public oracle's combined reading gives 21/21 detected defective
clauses and 13/13 justified clean acceptances. Zero misses, abstentions,
invalid witnesses or false accusations. Counting only local defects
moves T63 C3 and T69 C5 to supported local acceptances (19 and 15).
These two are dependent consequences, never two extra independent errors.

Two further fresh Astra medium reviewers received only the respective
public directories (T56–67 and T68–69), blind to these scores. They
independently read the originals and concurred on all 14 document judgments,
including witness validity. The first counted 16 local detections and 13
acceptances for the first six families, explicitly accepting T63 C3 locally.
The second identified three independent Calculator errors and the propagated
effect. The line references above locate the reviewed evidence. No human
judgments or independent model family are claimed.

Both roles earned 7/7 adequate documents on this public set. All seven
paired differences are zero. Treating families as independent draws only
for illustration, an exact two-sided 95% binomial upper bound for a
discordant pair is 1 − 0.025^(1/7), about 41%, bounding the absolute
difference in success probabilities as well. The families are fixed,
public and possibly familiar. No superiority or population claim follows.
Zero natural author defects were identified. **Natural catch rate is
undefined** and no author answer was handed to an auditor. All supplied
clause and project discrepancies are controls. Cost per accepted document
in time, tokens and money is unavailable.

## Decision

Keep contract-author-and-auditor-trials/c2 open. The registered public
tasks were all exercised, but independent verification of context isolation
is missing. Repeat with an enforceable role-only mount or tool-free input,
per-call context and budget receipts and independent custody of first bytes.
Do not change the seven assignments. No product changes or ADR proposed.

## Verifier and reproduction

The [native receipts](native.txt) cover one Boolean projection per family,
with every other condition fixed to enter the relevant branch. The seven
references verified and seven altered bodies were rejected with confirmed
source counterexamples. Reuse, commit and recovery share the same binary
identity predicate. Five distinct reference identities remain. These
are scalar checks following ADR-037 and ADR-039, separate from reading the
six Python models and interpreting the five Calculator records. No complete
project, Markdown proof, storage driver or CLI verification is implied.

Run from root with CPython 3.12.14, Rust 1.85.1, Z3 4.13.3 and the pinned
server lockfile. Compare the native rows after the host-specific binary
digest. The first launch before linking completed failed before any server
call. The subsequent run used the completed binary.

~~~sh
d=research/language-design/RT-01
s=$d/CONTRACT-ROLE-ASTRA-03
python3 -B "$s/check.py"
python3 -B agent-test-tasks/test_frozen_projects.py
f=$d/CONTRACT-ONLY-PUBLIC-ORACLES-01
python3 -B "$f/check.py" | cmp - "$f/evidence.json"
q=$d/CONTRACT-ROLE-NATURAL-QWEN-02
python3 -B "$q/qualification-oracle.py" | cmp - "$q/qualification-oracle-observations.json"
cargo build --locked --offline --manifest-path draft/build/server/Cargo.toml --bin llmlang-server -j3
out=$(mktemp)
python3 -B "$s/verifier.py" draft/build/server/target/debug/llmlang-server > "$out"
diff <(tail -n +2 "$s/native.txt") <(tail -n +2 "$out")
~~~

The clean worktree replay used the same built binary. The seven integrity
tests passed, both oracle comparisons matched, and all native rows matched.
Authorized custodians can additionally pass the private roles root as the
sole argument of check.py to recheck bytes and official receipts. This
passed locally. It does not infer semantic truth from submission hashes.
