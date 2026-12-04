# Log — Concurrency-verification server hang: two-iteration investigation

All iteration timestamps below are UTC; the executing agents recorded some
times in local time (local = UTC+3). The e2e timing journals carry UTC
timestamps in their names (`...THHMMSSZ`), which anchor the rows marked
measured. Both iterations ran in the same worktree
(`~/wt/LLMLang/issue-fix-concurrency-hang`) on the same clean server HEAD
`4b5cf8f96f9606e4e4f15ea5819915a67c33ddd7` (iteration 2 rebuilt the server
from it and verified the binary md5 matched the iteration-1 pristine
binary: `bd7b38f8042216aa13678379c37adc53`).

## Phases

| Phase | Interval (UTC) | Duration | Basis |
| --- | --- | --- | --- |
| iter 1: repro on clean main | 2026-12-03 19:09 – 19:38 | ~0.5 h | journal names + file mtimes (approximate end) |
| iter 1: hunt loops and diagnostics | 2026-12-03 19:39 – 2026-12-04 01:20 | ~5.7 h | journal names + file mtimes |
| iter 1: state experiments and binary-variant series | 2026-12-03 21:17 – 2026-12-04 23:06 | interleaved with the row above | file mtimes |
| iter 1: stop (no root confirmed) | ~2026-12-04 03:40 | — | executor estimate; total iteration ≈ 8.5 h as reported by the executor |
| iter 2: setup (rebuild) | 2026-12-04 06:22 – 06:40 | 17.9 min | measured (`runs.log`) |
| iter 2: strace capture a1, a2 | 2026-12-04 06:45 – 07:08 | ~23 min | measured (`runs.log`) |
| iter 2: clean controls a3–a5 | 2026-12-04 07:16 – 08:25 | ~69 min | measured (`runs.log`) |
| iter 2: analysis and stop | 2026-12-04 08:26 | — | bounded stop per rule (`runs.log`) |
| report (this packaging) | 2026-12-04 08:36+ | — | this worktree |

## Event table

Iteration 1 (raw material in the volatile iteration-1 directory, see
report.md → Regeneration; trimmed copies in `evidence/`). Journal names are
UTC run starts. "EOF" rows are harness
deaths with `EOFError: MCP server closed stdout` (class E5); at the time
their cause was unknown.

| # | Step | Start (UTC) | Outcome | Notes |
| --- | --- | --- | --- | --- |
| 1 | repro run 1, `--suite concurrency` under `timeout 900` | 12-03 19:09:13 (journal `...190913Z`) | no pass line in the saved log | `repro1.log` holds only the startup "Timing report" line; terminal state not preserved |
| 2 | repro run 2 | 12-03 19:22:57 (journal `...192257Z`) | passed | `repro2.log`: "Native MCP suite passed (concurrency)" |
| 3 | hunt attempt 1 (hunt.sh + hunt_watch.py) | 12-03 19:39:50 (journal `...193950Z`) | "hang" + EOF | watcher saw journal quiet 60 s; server pid 2723509 state R, cpu delta 984 ticks/10 s, threads 1, children 0; watcher sent SIGSEGV (`hunt_watch.py:83`); harness died with EOFError (`hunt-1.log`); journal tail: last completed `verify_workspace` 1,332,900,056 ns (1.33 s), `bounded memory model` passed |
| 4 | hunt attempt 2 | 12-03 19:47:21 (journal `...194721Z`) | EOF at server connect | EOFError during `initialize` (`hunt2.log`) |
| 5 | hunt attempt 3 | 12-03 19:52:01 (journal `...195201Z`) | passed | green |
| 6 | dense gdb loops, 8 attempts | 12-03 21:07 – 21:16 (journals `...210507Z`–`...211526Z`) | no hang detected | `dense-sample-loop.log`, `preserve-loop.log` |
| 7 | hang captures with gdb sampling | 12-03 21:18:07, 21:20:37 (journals `...211635Z`, `...211807Z`) | 2 spins captured | pids 2865920, 2870041; states preserved to `/tmp/hang-state-*`; samples taken before the SIGINT that killed the server (`preserve-loop2/3.log`) |
| 8 | plain gdb loops | 12-03 21:21 – 21:26 | spin captured, pid 2771801 | samples show `write(fd=4, nbytes=1)` inside the serde_json escape loop; BTreeMap clone/retain frames (`gdblog-XvqGwkKw.log`, `gdblog-2aLUZeNE.log`, `fixed-gdb-loop.log`) |
| 9 | instrumented-server runs | 12-03 21:27, 21:34 (journals `...212736Z`, `...203449Z`) | timing growth captured | store#1 7.3 ms → store#200 348.7 ms in one process; fresh-process store#1 5.4 ms; 18 `[slow-write]` lines: 4.68–5.73 MB saves, serialize 492–619 ms + sync 7–16 ms (`coredump-run.log`, `coredump-1.log`) |
| 10 | state preservation/experiments | 12-03 22:17 – 23:41 | state snapshots saved | `state-replay/state.json` 4,005,008 B; `state-commit/state.json` 4,014,309 B; `exploded-state.json` 20,688,483 B; `state-exploded/state.json` 21,106,441 B, 162 snapshots (final green state: 92), largest snapshot 1,002,654 B with ≈718 obligations and 359 verification runs (builtin publication) |
| 11 | focused replay tooling | 12-03 23:46 – 23:47 | scripts written | `repro_loop.py` (fixture replay), `serialize_bench.rs` (unbuffered vs to_vec+write_all A/B), `mcp_replay.py` (single-call replay against a preserved state) |
| 12 | dense gdb loop on the fixed binary | 12-03 23:51:49 | spin captured, pid 2841107 | temp file 2,572,978 B growing; sample 0 cpu delta 1171/10 s; sample 1 "server gone" — the SIGINT sampling killed the server mid-diagnosis (`fixed-loop1.log`) |
| 13 | isolated replay of the saved state | ~12-03 23:55 – 12-04 00:40 | calls returned, never hung | executor-reported 1.6–3.2 s per replayed call on the ~19 MB state; no saved raw log (session-reported, approximate) |
| 14 | idle-machine binary-variant series | 12-04 21:41 – 23:06 local equivalents (journals `...214312Z`, `...222714Z`, `...222859Z`, `...223127Z`, `...223510Z`, `...224718Z`, `...225048Z`, `...225253Z`) | 7 EOF, 3 green | green controls: old binary `...214312Z`, pristine-fresh `...223510Z`, pristine-control2 `...225253Z`; seven consecutive fixed/BufWriter-variant runs (fixed-idle ×2, bufonly ×3, instrumented, buf1m) all died with harness EOFError on an idle machine — read at the time as "hang 7/7", cause unexplained |

Iteration 2 (raw material in the volatile iteration-2 directory, see
report.md → Regeneration; times from `runs.log`, measured):

| # | Step | Start (UTC) | Duration | Outcome | Notes |
| --- | --- | --- | --- | --- | --- |
| 15 | binary freshness check | 12-04 06:22:16 | — | FAILED | worktree md5 `6e749a8a` ≠ pristine `bd7b38f8` (leftover patched build) → rebuild pid 3114695 |
| 16 | rebuild from clean HEAD | 06:22:16 | to 06:40:08 (17.9 min) | done | md5 == pristine `bd7b38f8` confirmed afterwards |
| 17 | smoke: state-load read path | ~06:44 | 60 s window | read twin found | pristine server loads the 19.37 MB state (`state-tmpl` copy) with one byte per `read()`: 249,742 reads in 60 s under strace (~240 µs/traced read) → `read` removed from the strace filter |
| 18 | a1: strace from server start, 10 CPU spinners | 06:45:18 | hang captured 06:50:46 (~5.5 min) | hang window captured | journal quiet 61 s; server 3128126 R, cpu 9449 ticks, 1 thread; under-strace 6,466 syscw/s → native 212,993 syscw/s, 1.58 MB/s wchar after tracer detach; save skeleton 0.06 → 7.0 → 15.8 → 19.8 → 22.9 → 24.7 → 31.2 → 33.8 → 44.0 s, last `openat` never renamed; zero clone/fork in the main-server log; harness alive (no EOF); `mcp_client.DEFAULT_TIMEOUT = 180` identified as the natural death path |
| 19 | a1 analysis: EOF anomaly resolved | 06:51–06:57 | — | artifact identified | iteration-1's EOFError traces correlate with its own watchers signalling the spinning server: `hunt_watch.py:83` SIGSEGV, `hunt_watch3.py:94` SIGINT; dying server closes fd 1 → blocked harness read gets EOF; "server keeps spinning" was a mixed-up timeline |
| 20 | a2: strace + fdinfo sampling watcher | 06:57:08 | hang captured 07:07:57 (~10.8 min) | storm target identified | fd 4 = `state/.tmpXXXX`; fdinfo pos ~60 KB/s under strace; 6,778 syscw/s under strace vs 125,255 syscw/s and 0.92 MB/s native (≈32 % user + 14 % sys CPU); state dir: state.json 2,420,567 B |
| 21 | a2 post-crawl observation | 07:08–07:16 | freeze ≥ 5 s | open question | after the in-flight save completed at native speed (~8 s) io counters froze (syscw/wchar/utime static, fd 4 closed, fds 0–3 present, no response on fd 1, harness alive, "survived 280 s"); SIGSEGV for core dump produced no core (565 KB test core proved dumps work) — deadlock vs tracer-kill artifact unresolved |
| 22 | a3: clean run (no strace), 10 spinners | 07:16:25 | 1004 s | GREEN | final state.json 18.8 MB; slowest call 5.7 s (commit_workspace) |
| 23 | a4: clean, 6 spinners + parallel `--suite all` | 07:36:45 | 985 s | GREEN | 18.8 MB |
| 24 | a5: clean, 32 spinners + parallel `--suite all` | 07:56:03 | ~1785 s (~30 min) | GREEN | load avg 35; slowest call ~12 s (11.7 s); 18.8 MB |
| 25 | bounded stop | 08:26:12 | — | iteration complete | no clean-run hang reproduced on this machine; strace windows a1/a2 captured; artifacts ~30 MB |

## Milestones

- **Iteration 1.** Repro confirmed on clean `main`; hang signature fixed
  (100 % CPU, 1 thread, 0 children, last timing step `bounded memory
  model`); gdb SIGINT sampling captured the write-per-token serde_json
  frames, the BTreeMap clone/retain frames, and the `write(fd=4)` frames;
  hypotheses H1–H4 formulated; the EOF anomaly stayed unexplained and
  poisoned the BufWriter-variant series; **STOP without a fix**.
- **Iteration 2.** EOF anomaly **resolved** (investigation artifact — the
  iteration-1 watchers themselves signalled the server); write storm
  quantified (fd 4 = `state/.tmpXXXX`, ~1–11 bytes per write, save
  durations growing 0.06 → 44 s); read-side twin measured (249,742
  one-byte reads per 60 s on a 19.37 MB load); zero child spawns during
  the hang; clean runs green even at load average 35 → the hang needs a
  load profile that slows the crawl by one to two orders of magnitude;
  **bounded STOP**.

## Verbatim diagnostics

Class E5 (binary run time), iteration 1 — the harness death that anchored
the EOF anomaly, as printed in `hunt-1.log` (innermost frames; the full
traceback is in the volatile source log and in `evidence/hunt-scripts`
context):

```text
  File ".../server/mcp_client.py", line 61, in receive
    raise EOFError("MCP server closed stdout")
EOFError: MCP server closed stdout
```

Iteration-2 watcher capture lines (`hunt2-output.log`, verbatim):

```text
[1796367046.078] [watch-a1] journal quiet 61s; servers: 3128126(ppid=3128123,R,cpu=9449,thr=1,dir=--state-dir); harness_alive=True
[1796367046.078] [watch-a1] HUNG pid=3128126 dir=--state-dir state=R cpu=9449 threads=1
```

```text
[1796367775.455] [watch-a2] HUNG pid=3135951 dir=/tmp/tmp02e8d2m_/state state=t cpu=9994 threads=1
```

The `dir=--state-dir` artifact in a1 is a watcher state-dir parse bug,
fixed between a1 and a2 ("fixed state-dir parse" in `runs.log`).

Iteration-1 gdb stack sample, innermost frames (from `gdblog-XvqGwkKw.log`,
trimmed copy in `evidence/gdb-frames-excerpt.log`, verbatim):

```text
#0  0x00007ffff7d1c6a4 in __GI___libc_write (fd=4, buf=0x555555990cd7, nbytes=1) at ../sysdeps/unix/sysv/linux/write.c:26
...
#6  0x0000555555fc1311 in llmlang_server::{impl#9}::write<tempfile::file::NamedTempFile<std::fs::File>> (self=0x7fffffff6840, buffer=...) at ../../src/server/lib.rs:2503
...
#9  ... serde_json::ser::Formatter::begin_string<...> at .../serde_json-1.0.154/src/ser.rs:1741
#10 ... serde_json::ser::format_escaped_str<...> at .../serde_json-1.0.154/src/ser.rs:2074
```

## Commit sequence

| Commit | Time (UTC) | Meaning |
| --- | --- | --- |
| `0f9813d7771633da775cfb8aa52d6e09d940bf02` | 2026-12-04 (branch HEAD before packaging) | base of the packaging branch `issue-experiment-reports` (PR #875) |
| packaging commit `6735b14f21e2f6d56322552d12bf7b516ad3b6ae` | 2026-12-04 | the commit that adds this report directory ("Record the concurrency hang investigation across two iterations"); its hash is written by the follow-up hash-record commit below |
| hash-record commit | 2026-12-04 | one-line commit writing the packaging commit hash into these documents |

The investigation itself produced no commits: both iterations stopped
without a fix, per their stop rules. The write-side buffering fix lives in
the separate open PR #877, which is not part of this branch.

## Recording notes

- Iteration timestamps come from the e2e journal names (UTC run starts),
  the watcher output (`hunt2-output.log`, epoch seconds), `runs.log`
  (local time, converted), and file mtimes; rows sourced only from mtimes
  or executor memory are marked approximate.
- The following iteration-1 numbers are session-reported by the executing
  agent and are not backed by a surviving raw log: the 200–8000×
  long-lived-process slowdown range, the 0.08–0.36 s EOF latencies, and
  the 1.6–3.2 s isolated-replay durations. The 867M write syscalls /
  7.4 GiB per full suite run and the 8.5 bytes-per-write average are
  quoted from the PR #877 description (measurements made during this
  investigation, io-counter based).
- The `ANALYSIS.md` line "hunt-1 shows a single verify_workspace at
  1332 s" misreads the journal unit: `elapsed_ns=1332900056` is 1.33 s
  (the same journal unit makes a3's verify calls ≈ 1 s). The wall-clock
  gap the watcher observed around that call is real; the completed-call
  duration is 1.33 s.
- `observation-series.txt`, listed as an expected artifact in the
  packaging delegation, was not present under the volatile directories at
  packaging time; the observation series it described is preserved in
  `runs.log`, `hunt2-output.log`, and the `hang-*-evidence.txt` files.
- Timing journals of the hung windows (a1, a2) were copied into
  `evidence/journals/` from the volatile worktree build directory; they
  are the measured basis of the a1/a2 rows.
