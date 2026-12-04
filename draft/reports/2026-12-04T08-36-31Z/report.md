# Report — Concurrency-verification server hang: two-iteration investigation

| Field | Value |
| --- | --- |
| Commit(s) under test | server base `4b5cf8f96f9606e4e4f15ea5819915a67c33ddd7` (clean HEAD both iterations; pristine server binary md5 `bd7b38f8042216aa13678379c37adc53`); packaging branch `issue-experiment-reports` base `0f9813d7771633da775cfb8aa52d6e09d940bf02` (PR #875); packaging commit `6735b14f21e2f6d56322552d12bf7b516ad3b6ae`; the investigation itself shipped no commits |

## Objective

The native build e2e suite hangs intermittently in its concurrency path
(`check_atomics` / `check_host_threads`): the server process enters an
apparently endless single-thread spin at 100 % CPU after the last recorded
timing step (`bounded memory model`), and the scenario wedges or the
harness dies. PR #876 carries this as the "Known bug: native concurrency
suite hangs" section and verifies around it. Two bounded investigation
iterations were run to find the root cause and either fix it or stop with
a diagnosis. The outcome matters to the toolchain because the mechanism
turned out to be the server's own state persistence: every operation pays
a state.json rewrite that grows with the repository state, and the
original "hang" evidence was partly manufactured by the diagnostic tooling
itself.

## What was produced

- No fix commit from the investigation itself: both iterations stopped
  under their stop rules (iteration 1: root cause not confirmed; iteration
  2: bounded stop after the evidence was captured).
- The write-side fix exists as the separate open **PR #877** ("Buffer
  state.json writes in write_atomic", BufWriter with 64 KiB capacity).
- This report directory with trimmed, machine-readable evidence in
  `evidence/`:

| Evidence file | Content | Size |
| --- | --- | --- |
| `evidence/hunt-scripts/iteration-1/` (17 files) | hunt loops, gdb wrappers, watchers, replay driver `mcp_replay.py`, fixture replay `repro_loop.py`, serialization A/B bench `serialize_bench.rs`, spin/journal watchers | ~34 KB |
| `evidence/hunt-scripts/iteration-2/` (5 files) | `hunt2.sh`, `strace-server.sh`, `watch_hang.py` (signal-free v3 watcher), `spin.py`, `ts-tee.py` | ~21 KB |
| `evidence/ANALYSIS.md` | verbatim copy of the iteration-2 findings summary | 7.0 KB |
| `evidence/runs.log` | verbatim copy of the iteration-2 run log (a1–a5 chronology) | 3.3 KB |
| `evidence/hunt2-output.log` | verbatim watcher output for a1–a5 | 4.3 KB |
| `evidence/hang-a1-evidence.txt`, `hang-a2-evidence.txt` | verbatim hang-window captures: process state, `/proc/io` deltas, fd tables, journal tails | 3.0 + 7.1 KB |
| `evidence/hang-a1-strace-tail.log`, `hang-a2-strace-tail.log` | verbatim syscall skeletons of the main-server hang windows (530/535 lines; `openat → rename` save pattern with the 44 s gap and the never-renamed final `openat`) | 93.7 KB each |
| `evidence/journals/hung-a1-timing-journal.jsonl`, `hung-a2-timing-journal.jsonl` | verbatim LLMLANG_TIMING_DIR journals of the two hung windows | 7.1 + 66 KB |
| `evidence/gdb-frames-excerpt.log` | trimmed gdb stack samples: `write(fd=4, nbytes=1)` inside the serde_json string-escape loop, BTreeMap deep clone, BTreeMap::retain | 13.7 KB |
| `evidence/instrumented-store-timings.log` | trimmed `[store#N]`/`[slow-write]`/`[tool] commit_workspace` lines from the instrumented iteration-1 runs | 9.6 KB |
| `evidence/strace-a2-import-server-excerpt.log` | trimmed excerpt proving the suite's only child spawns (rustc) belong to import-server instances | 4.8 KB |

Not committed (volatile, see [Regeneration](#regeneration)): the full
strace logs (up to 697 KB each), the preserved 19–21 MB state snapshots,
the 157 MB server binaries, and the remaining iteration-1 gdb logs.

## Signature and repro

- Command: `python3 -B draft/build/server/tests/native_build_e2e.py
  draft/build/server/target/debug/llmlang-server --suite concurrency`
  (harness spawns the server itself with a private `--state-dir`).
- Signature while wedged: server process in R state, 100 % CPU (cpu-tick
  delta 984–1171 per 10 s across captures), exactly 1 thread, 0 children;
  last completed timing steps are ordinary (`verify_workspace` passed,
  `bounded memory model` passed); no response ever arrives on the MCP
  stdout pipe.
- The full suite run ends with an 18.8–19.4 MB state.json, and every
  completed MCP call in the hung windows had already rewritten the whole
  state file on its way through `Server::store`.

## Facts

### Iteration 1 (~8.5 h, 2026-12-03 19:09 UTC – 12-04 ~03:40 UTC)

All numbers below are measured unless marked otherwise (approximate rows
are session-reported; see log.md → Recording notes).

1. Repro on clean `main` under `timeout 900`: run 1 produced no pass line;
   run 2 (`...192257Z`) passed; the first hang capture came in the hunt
   loop (server R-state, cpu delta 984 ticks/10 s, 1 thread, 0 children).
2. gdb SIGINT sampling of the spinning server captured stable stacks:
   `write(fd=4, nbytes=1)` inside `serde_json::ser::format_escaped_str` →
   `llmlang_server::write<NamedTempFile>` (`src/server/lib.rs:2503`),
   i.e. the state serializer emits one write syscall per JSON token;
   sibling samples showed `BTreeMap` deep clone and `BTreeMap::retain`
   inside `llmlang_server::backend` (`evidence/gdb-frames-excerpt.log`).
   A sha256-over-serialized-buffer frame was reported by the executing
   agent but is not present in the surviving samples (session-reported).
3. The slowdown is confined to the long-lived process: instrumented runs
   show store cost growing within one process from 7.3 ms (store#1) to
   222–349 ms (store#50–#200), with full atomic saves of 4.68–5.73 MB
   taking 492–619 ms serialize + 7–16 ms sync (`[slow-write]` lines); a
   fresh process's store#1 is 5.4 ms. The executing agent summarized the
   spread across call kinds as 200–8000× (session-reported, approximate).
   Isolated replay of the same calls against the preserved ~19–21 MB
   state returned in 1.6–3.2 s per call and never hung
   (session-reported, approximate; replay tooling committed).
4. State growth: full-suite final state.json 19,371,891 bytes (preserved
   copy); experiment snapshots reached 21,106,441 bytes with 162 snapshot
   entries (a final green run's state has 92); the largest snapshot
   (1,002,654 bytes) is a builtin publication carrying ≈718 contract
   obligations and 359 verification runs. A single commit grew the state
   from 4,005,008 to 4,014,309 bytes, consistent with the iteration-1
   observation that commits duplicate program content into the snapshot
   set (observation; not independently re-verified in this packaging).
5. Seven consecutive runs with fixed/BufWriter build variants
   (fixed-idle ×2, BufWriter 8K ×3, instrumented, BufWriter 1M) ended
   with the harness dying `EOFError: MCP server closed stdout` even on an
   idle machine, while three green controls (old binary, pristine-fresh,
   pristine-control2) passed. This was read at the time as "hang 7/7" and
   left unexplained; iteration 2 identified it as an investigation
   artifact (below).
6. Hypotheses H1–H4 were stated and none was confirmed; **STOP without a
   fix**.

### Iteration 2 (~2.1 h, 2026-12-04 06:22 – 08:26 UTC)

1. Server rebuilt from clean HEAD (17.9 min); binary md5 matched the
   iteration-1 pristine binary — both iterations tested identical code.
2. Smoke probe: loading the 19.37 MB state.json proceeds as
   `read(fd, "7", 1) = 1` — 249,742 one-byte reads in a 60 s strace
   window; a full load is ≈ 19.37 M one-byte reads. The read path is the
   twin of the write storm.
3. a1/a2 captured the hang windows under strace from process start with
   signal-free observation:
   - the terminal activity is the state.json full-rewrite crawl; a1's
     syscall skeleton records 59 completed atomic saves whose durations
     grow monotonically with state size: 0.06 → 7.0 → 15.8 → 19.8 →
     22.9 → 24.7 → 31.2 → 33.8 → 44.0 s (at a 2.4 MB state under strace),
     and the final `openat` is never followed by a `rename` — the save is
     in flight when observation ends;
   - the write storm targets fd 4 = `state/.tmpXXXX`; average write size
     ~7–11 bytes (fdinfo position deltas; gdb frames show 1-byte writes
     per token); io deltas: 6,466–6,778 syscw/s under strace vs
     125,255–212,993 syscw/s and 0.92–1.58 MB/s wchar after the tracer
     detaches (ptrace costs ≈ 20–30×);
   - zero child spawns in the main-server strace log across the whole
     run (1 execve — its own; 0 clone/fork). The suite's only spawns are
     rustc children of import-server instances, all successful
     (`evidence/strace-a2-import-server-excerpt.log`);
   - fd 1 (MCP stdout) is never closed or replaced by the server: no
     `close(1)`, no `dup2(*, 1)`, no exit in any strace log.
4. In a2, after the tracer was detached and the in-flight save completed
   at native speed (~8 s), the server's io counters froze for ≥ 5 s
   (syscw/wchar/utime static, fd 4 closed, fds 0–3 present, alive, no
   response on fd 1, harness still blocked). Open question: a genuine
   post-crawl deadlock or an artifact of SIGKILLing the tracer. The clean
   runs never reached this state, so it stayed unresolved.
5. Clean controls: a3 (10 spinners) GREEN in 1004 s; a4 (6 spinners +
   parallel `--suite all`) GREEN in 985 s; a5 (32 spinners + parallel
   suite, load average 35) GREEN in ~30 min, slowest call 11.7 s — all
   with the same 18.8 MB final state. The hang therefore requires a load
   profile that slows the crawl one to two orders of magnitude below this
   machine's native crawl rate; the process is not deadlocked during the
   observed windows — it is crawling at glacial speed, which matches the
   R-state / 100 % CPU / 1-thread / 0-children signature sampled by
   iteration 1.
6. **Bounded STOP** per the iteration rule.

## The resolved EOF anomaly (investigation-artifact lesson)

Iteration 1's most confusing signal — the harness dying
`EOFError: MCP server closed stdout` 0.08–0.36 s into a call (timing
session-reported) — is fully explained by the diagnostics themselves:

- the iteration-1 watchers signalled the "hung" server during diagnosis:
  `hunt_watch.py:83` sends **SIGSEGV** (for a core dump that never
  materialized), `hunt_watch3.py:94` sends **SIGINT** (for stack
  sampling), and both also fired on stale/quiet journals;
- the dying server closes fd 1; the harness, blocked in
  `StdioTransport.receive`, immediately reads EOF and dies with the
  traceback;
- "the server keeps spinning" mixed up the timeline: the spin
  observations predate the signal; after it the server is dead;
- iteration-2 runs with signal-free watchers show the harness staying
  alive and waiting; `mcp_client.DEFAULT_TIMEOUT = 180` (enforced via
  `selector.select`) followed by `Popen.kill()` is the natural death
  path, and no fd-1 close event exists anywhere in the strace logs.

Lesson recorded for future investigations: **diagnostics must not signal
the examined process before the evidence is captured**; a watcher that
kills its subject manufactures the very failure it chases. Seven
iteration-1 "hangs" (the BufWriter-variant series) are EOF artifacts and
must not be cited as evidence about buffering.

```mermaid
sequenceDiagram
    participant S as llmlang-server (crawling in Server::store)
    participant W as iteration-1 watcher
    participant H as e2e harness
    Note over S: journal quiet ≥ 60 s (crawl between saves)
    W->>S: SIGSEGV / SIGINT (hunt_watch.py:83 / hunt_watch3.py:94)
    S->>S: dies, closes fd 1 (MCP stdout pipe)
    H-->>H: blocked read on fd 1 returns EOF
    H->>H: raise EOFError("MCP server closed stdout")
    Note over W,H: recorded as "hang" — manufactured by the watcher (iteration-2 debunk)
```

Every edge above is traceable to recorded events: the watcher kill lines
are in the committed scripts (`evidence/hunt-scripts/iteration-1/
hunt_watch.py`, `hunt_watch3.py`), the EOF tracebacks in the iteration-1
harness logs, and the absence of any fd-1 close in the committed strace
tails.

## Hypotheses (all unconfirmed — none was adopted)

| # | Hypothesis | For | Against | Status |
| --- | --- | --- | --- | --- |
| H1 | syscall storm (unbuffered 1-byte writes) is the root cause | gdb frames show per-token writes; io deltas confirm ~19 M writes per save | iteration-1's BufWriter "7/7 hang" seemed to refute it — but that series was EOF artifacts; strace shows the crawl is real and syscall-bound | unconfirmed as "the hang root", confirmed as the dominant crawl cost |
| H2 | degradation specific to the long-lived process | instrumented stores grow 7.3 → 349 ms within one process; isolated replay of the same state never hung | growth explains slower saves, not a distinct wedge mechanism | unconfirmed (mechanism = the same crawl under load) |
| H3 | quadratic state rewriting amplifies the crawl | state grows 2.4 → 18.8 MB across a suite while every store rewrites all of it; save durations grow monotonically | none observed; it is an amplifier, not a separate defect | unconfirmed as a root; measured as the amplifier |
| H4 | code layout / build timing of the binary | old vs fresh binaries both passed and both spun in different runs | idle-machine variant series (7 EOF) turned out to be artifacts; binary identity ruled out by iteration-2's md5 match | refuted as stated |

## Conclusions for fixes

1. **Buffer both directions of state persistence.** The write path
   serializes through an unbuffered `serde_json → NamedTempFile`
   (~19 M write syscalls per 19 MB save); the read path loads with
   one-byte reads (~19.37 M reads per load). Both need buffered I/O.
2. **Stop rewriting a growing state in full on every store.** Total
   written volume across a suite is quadratic in the number of operations
   (save durations grow 0.06 → 44 s under strace; 17–25 s native at
   18.8 MB). Incremental/append-only persistence or save throttling
   addresses the growth side.
3. **Diagnostics must not signal the examined process before the evidence
   is captured.** The EOF anomaly cost iteration 1 its conclusions and
   manufactured seven phantom hangs (process rule for watchdog design:
   `DEFAULT_TIMEOUT=180` + `Popen.kill()` remains the harness's natural
   enforcement, but post-mortem tooling must observe first).

## Fix status

- **Write side — PR #877 (open)**: `Server::store` (`write_atomic`)
  wraps serialization in a 64 KiB `BufWriter`, flushed before
  `sync_all`/`persist`. Measured (PR body, release-build micro-benchmark,
  `/proc/self/io` syscw/wchar deltas, six saves per cell): 4 MiB state
  1,254,002 → 65 write syscalls per save (~19,000× fewer) and 2129–2233 ms
  → 32 ms wall (~60–70× faster); 91 KiB state 34,202 → 2 syscalls;
  suite-level expectation ~450× fewer syscalls and 3.5 MB saves from
  750–1200 ms down to ~300 ms. The 867M syscw / 7.4 GiB per full suite
  run and the 8.5 bytes-per-write average quoted there come from this
  investigation's io-counter measurements. PR #877 explicitly states it
  is a performance improvement, not a hang fix.
- **Read side — landed in PR #877 (`90ce7b04`)**: `read_json`/`read_optional`
  (`lib.rs:2428/2432`) wrap the unbuffered `File` in a
  `BufReader::with_capacity(64 KiB)`; measured on the saved
  20,688,483-byte state — 20,688,488 one-byte reads → 321 (≈64,000×),
  load wall 18.2–21.1 s → 0.46–0.92 s; real daemon startup with the
  20.7 MB state: 25.02 s → 7.47 s.
- The quadratic rewrite (conclusion 2) and the post-crawl freeze question
  are untouched by any current PR.

## Timings

| Phase | Interval (UTC) | Duration | Basis |
| --- | --- | --- | --- |
| iter 1: repro on clean main | 12-03 19:09 – 19:38 | ~0.5 h | journal names + mtimes (approximate) |
| iter 1: hunt loops and diagnostics | 12-03 19:39 – 12-04 01:20 | ~5.7 h | journal names + mtimes |
| iter 1: state experiments, variant series | interleaved | — | file mtimes |
| iter 1 total | 12-03 19:09 – 12-04 ~03:40 | ≈ 8.5 h | executor-reported total, approximate |
| iter 2: rebuild | 12-04 06:22 – 06:40 | 17.9 min | measured (`runs.log`) |
| iter 2: strace captures a1, a2 | 12-04 06:45 – 07:08 | ~23 min | measured |
| iter 2: clean controls a3–a5 | 12-04 07:16 – 08:25 | ~69 min (1004 s + 985 s + ~1785 s) | measured |
| iter 2 total | 12-04 06:22 – 08:26 | ≈ 2.1 h | measured |
| report packaging | 12-04 08:36+ | — | this worktree |

Key per-run numbers: hung-window saves 0.06 → 44.0 s under strace (a1
journal skeleton); a3/a4/a5 suite durations 1004 / 985 / ~1785 s; slowest
single calls: 5.7 s commit_workspace recorded for the green runs
(a3-class), 11.7 s under a5's load-average-35 profile; final state
18.8 MB in all three.

## Error statistics

| Class | Count | Cause | Fix | Verbatim diagnostic |
| --- | --- | --- | --- | --- |
| E5 | 10 recorded harness deaths with EOFError (iteration 1: hunt attempts + the 7-run idle series + plain-loop attempt) | watchers/tracer signalled the server; it closed fd 1; blocked harness read got EOF | signal-free watchers (iteration 2 `watch_hang.py`); no recurrence | `EOFError: MCP server closed stdout` |
| E5 | 2 hang captures where SIGSEGV produced no core dump | core dumps disabled/unwritable for the spawned server process | evidence captured via `/proc`, strace, and gdb instead; a 565 KB test core proved the mechanism works | `no core file appeared` |
| E4 | 1 watcher bug found by the executing agent itself | a1 watcher misparsed the server's state-dir argument | fixed before a2 | `dir=--state-dir` in the a1 capture line |
| E1–E3 | 0 | — | no verifier, type-check, or build errors were involved | — |

## Auxiliary scripts

| Script | Purpose | Why stock tools were not enough | Where it lives |
| --- | --- | --- | --- |
| `hunt.sh`, `hunt-loop*.sh` (iter 1) | run the concurrency suite in a loop with a journal-quiet watcher | the harness alone does not detect or survive a wedged server | `evidence/hunt-scripts/iteration-1/`, committed |
| `hunt_watch*.py` 1–6 (iter 1) | journal-quiet detection, /proc sampling, gdb sample collection, state preservation | hang detection and evidence capture had to be external to the harness | committed |
| `gdb-server.sh`, `gdb-server2.sh` (iter 1) | batch-gdb wrappers producing interrupt-driven stack samples on SIGINT | the server has no built-in stack sampling; the MCP stdio channel had to stay clean | committed |
| `watch_spin.py`, `watch_quiet.py` (iter 1) | spin-state and journal-quiet observers | — | committed |
| `mcp_replay.py`, `repro_loop.py` (iter 1) | replay a single MCP call / the fixture loop against a preserved state dir | isolating "does the state alone reproduce the hang" needed a minimal client outside the harness | committed |
| `serialize_bench.rs` (iter 1) | A/B micro-benchmark: unbuffered `to_writer` vs `to_vec` + single `write_all` | quantifying the syscall cost needed a standalone bench over the real state bytes | committed |
| `hunt2.sh` (iter 2) | controlled-load hunt (spinners, optional parallel suite) with bounded attempts | the hang needs a reproducible load profile; attempts must stop cleanly | `evidence/hunt-scripts/iteration-2/`, committed |
| `strace-server.sh` (iter 2) | strace wrapper tracing the server from its first syscall, one log per instance | the write/read storms had to be excluded from tracing for feasibility (~240 µs per traced call) | committed |
| `watch_hang.py` (iter 2) | signal-free v3 watcher: quiet detection, 1–2 Hz io/fd/state observation, zombie-aware, natural-death observation | the iteration-1 watcher design manufactured EOFs; v3 must never signal | committed |
| `spin.py`, `ts-tee.py` (iter 2) | CPU load generators; epoch-timestamped harness tee | controlled load and timestamped harness output | committed |

## Assessment

- The "hang" is the server's own state-persistence crawl: unbuffered
  per-token writes plus a full state rewrite per operation on a state
  that grows throughout the suite. Nothing in the concurrency semantics
  of the verified programs is involved; the concurrency suite merely
  builds a large state and provides the load profile.
- The original defect report's evidence quality was poor through no fault
  of the reporter: the diagnostic tooling manufactured EOFs and no core
  dumps ever materialized. Iteration 2's rules (strace from process
  start, signal-free observation, io-counter deltas) produced a complete,
  self-consistent causal picture in ~2 hours.
- Machine-dependence is real but bounded: the same machine ran the suite
  green at load average 35 and hung under strace's 20–30× syscall tax —
  the hang threshold sits between the native and ptrace crawl rates.

## Improvements

Candidate improvements only — not accepted decisions.

- **Architectural candidate: replace the full state rewrite per store.**
  Save cost grows with total state size on every operation (measured
  monotonic growth 0.06 → 44 s under strace; quadratic total volume).
  Incremental or append-only persistence, or throttled/coalesced saves,
  would remove the amplifier that turns any slowdown into a
  suite-wedging crawl. Follow-up design belongs to the toolchain server
  work (RT-19 scope), not to this report.
- **Process rule: observe before signalling.** Watchdog/post-mortem
  tooling must capture evidence (io counters, fd tables, strace, stacks)
  before any signal is sent to the examined process; the EOF anomaly and
  the phantom "hang 7/7" series are the recorded cost of violating this.
- **Toolchain candidate: buffered I/O at both state boundaries** —
  write side landed as PR #877; read side landed in the same PR
  (`90ce7b04`).
- **Open question carried forward:** the ≥ 5 s post-crawl io freeze
  observed once in a2 after the tracer was SIGKILLed (possible genuine
  post-crawl deadlock vs tracer-kill artifact) — never reproduced in
  clean runs; needs a capture with a gracefully detached tracer.

## Regeneration

Everything under the volatile `tmp` directories below is **ephemeral and
may already be gone**; the committed `evidence/` copies are the durable
record. Commands as used during the investigation (worktree
`~/wt/LLMLang/issue-fix-concurrency-hang` @ `4b5cf8f9`):

```bash
# build the server from clean HEAD
cargo build --locked   # in draft/build/server; md5 bd7b38f8042216aa13678379c37adc53

# repro: concurrency suite under controlled CPU load (iteration-2 form)
python3 -B ~/tmp/conc-hang-2/spin.py 3000 &   # repeat for the chosen spinner count
python3 -B draft/build/server/tests/native_build_e2e.py \
  draft/build/server/target/debug/llmlang-server --suite concurrency

# strace from server start (wrapper replaces the binary on the harness command line;
# write/read deliberately untraced — ~19M calls each per 19MB state)
STRACE_TAG=a1- ~/tmp/conc-hang-2/strace-server.sh   # used as the harness server argument

# hang-window observation without signals (io deltas, fd tables, natural death)
python3 -B ~/tmp/conc-hang-2/watch_hang.py a1 <harness-pid> 2100 observe

# iteration-1 form: gdb stack sampling via SIGINT (manufactured EOFs — kept for provenance only)
~/tmp/conc-hang/gdb-server.sh                        # harness server argument
python3 ~/tmp/conc-hang/hunt_watch3.py

# isolated replay of a preserved state (never hung; 1.6–3.2 s per call)
python3 ~/tmp/conc-hang/mcp_replay.py --state-dir <preserved-state-dir>

# serialization A/B micro-benchmark over real state bytes
rustc ~/tmp/conc-hang/serialize_bench.rs -o /tmp/serialize_bench && /tmp/serialize_bench <state.json>
```

Volatile raw locations (not committed, may be deleted): `~/tmp/conc-hang/`
(iteration 1: hunt/harness logs, gdb samples, preserved state snapshots
`state-replay`, `state-commit`, `state-exploded`, `state-tmpl`,
`exploded-state.json`, server binaries), `~/tmp/conc-hang-2/` (iteration
2: strace logs, `ANALYSIS.md`, `runs.log`, `hunt2-output.log`,
`hang-a1/`, `hang-a2/`, watchers), and the hung-window timing journals in
the worktree's `draft/build/server/target/timings/` (copies committed in
`evidence/journals/`).

## References

- `evidence/` — trimmed durable copies (this directory; see inventory above).
- PR #875 — this reports branch (`issue-experiment-reports`).
- PR #876 — "Drop superseded package versions from draft/packages"; its
  "Known bug: native concurrency suite hangs" section is the defect's
  tracking record.
- PR #877 — "Buffer state.json writes in write_atomic" (write-side fix,
  open; measurements quoted above).
- Server base under test: `issue-fix-concurrency-hang` @
  `4b5cf8f96f9606e4e4f15ea5819915a67c33ddd7`.
