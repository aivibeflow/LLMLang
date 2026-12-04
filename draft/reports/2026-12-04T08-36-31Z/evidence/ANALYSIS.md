# Iteration 2: concurrency-hang investigation — findings summary

Date: 2026-12-04. Worktree: `~/wt/LLMLang/issue-fix-concurrency-hang` @ 4b5cf8f9.
Server binary: rebuilt from clean HEAD, md5 `bd7b38f8042216aa13678379c37adc53`
(bit-identical to iteration-1 originals `server-OLD-unbuffered` / `server-PRISTINE-fresh`).
All artifacts in `~/tmp/conc-hang-2/` (strace logs, watchers, run logs, hung-state copies).

## Captures

| run | mode | result |
| --- | --- | --- |
| a1 | strace from server start, 10 CPU spinners | "hang" captured at 5 min; strace log = full syscall picture of the crawl |
| a2 | strace + fixed watcher (fdinfo sampling) | hang captured; write-storm fd target + post-crawl freeze observed |
| a3 | clean (no strace), 10 spinners | suite GREEN, 1004 s, final state.json 18.8 MB |
| a4 | clean, 6 spinners + parallel `--suite all` load | suite GREEN, 985 s, final state.json 18.8 MB |
| a5 | clean, 32 spinners + parallel `--suite all` | suite GREEN, ~30 min (load avg 35), slowest call 11.7 s, final state.json 18.8 MB |

## What the "hang" is (strace evidence, a1/a2)

1. **The terminal activity is the state.json full-rewrite crawl.** a1's strace log
   records 59 completed atomic saves; durations grow monotonically with state size:
   `0.06 s -> 7.0 s -> 15.8 s -> 19.8 s -> 22.9 s -> 24.7 s -> 31.2 s -> 33.8 s -> 44.0 s`
   at a 2.4 MB state under strace; the last save is in-flight (openat'd, never renamed)
   when observation ends. Save pattern per cycle:
   `openat(state/.tmpXXXX, O_RDWR|O_CREAT|O_EXCL) -> [untraced write storm] -> renameat(.tmp -> state.json|pending.json) -> fcntl(F_GETFD) -> close(fd)`.
2. **The write storm target is fd 4 = `state/.tmpXXXX`** (a2 fdinfo pos sampling:
   pos grows ~60 KB/s under strace, ~1 MB/s native; syscw grows in lockstep).
   Average write size ~7–11 bytes: the serde_json serializer calls
   `write_all` per token to an unbuffered NamedTempFile (iteration-1 gdb stacks
   show `serde_json::ser::Formatter::end_string` -> `write(fd=4, nbytes=1)`).
3. **Crawl economics** (a2): under strace 6.8k syscw/s (ptrace stop per syscall
   ≈ 150–240 µs => ~20–30× slowdown); after detaching the tracer 125k syscw/s,
   0.92 MB/s wchar, ~32 % user + 14 % sys CPU. A 2.4 MB save ≈ 2–4 s native;
   an 18.8 MB save ≈ 17–25 s. Native crawl is syscall-bound (syscr frozen during
   the storm; read_bytes = 0 — everything page-cached).
4. **The read-side twin exists too** (smoke run): loading a 19.37 MB state.json
   proceeds as `read(fd, "7", 1) = 1` — 249,742 one-byte reads in 60 s under
   strace; a full load ≈ 19.37 M reads. (The main a2 server used an ~8 KB
   buffered read path instead: rchar 158 MB / syscr 19.3k.)
5. **Zero children during the hang** (main server): 1 execve (its own), 0
   clone/fork in the main-server strace log across the whole run. The only
   spawns in the suite are rustc compiler children of the *import* server
   instances (threads-import / atomic-publication-import), all successful,
   with correct stdio dup2 — never near the hang window.
6. **fd 1 (MCP stdout) is never closed or replaced by the server**: no
   `close(1)`, no `dup2(*,1)`, no exit in any strace log; every live fd
   snapshot shows `fd 1 -> pipe:[...]`. The dup2(0/1/2) events in the logs
   belong to rustc children setting up their own stdio.

## The "EOF anomaly" is an investigation artifact (debunked)

- Iteration-1's EOFError("MCP server closed stdout") traces correlate with
  their watchers killing the spinning server: `hunt_watch.py:83` sends
  **SIGSEGV**, `hunt_watch3.py:94` sends **SIGINT** to the hung server during
  diagnostics. The dying server closes fd 1; the harness, blocked in
  `StdioTransport.receive`, immediately gets EOF and dies with the EOFError
  traceback. "Server keeps spinning" mixed up the timeline: spin observations
  (cpu_ticks deltas) predate the signal; after it the server is dead.
- My a1/a2 runs (no signals sent by the watcher) show the harness staying
  alive and waiting: `DEFAULT_TIMEOUT = 180` in `mcp_client.py` (deadline
  enforced via `selector.select` in `_wait`) is the natural death path:
  TimeoutError -> Popen finally -> `stdin.close()`, `wait(5)`, `kill()`.
  In an unwrapped run that SIGKILL lands on the server itself; with the
  strace wrapper it kills the tracer and the server survives as an orphan.
- The "0.08–0.36 s after hung call start" EOF timing from iteration 1 is not
  reproducible without sending a signal to the server; no fd-1-close event
  exists in strace.

## Post-crawl terminal state (a2, needs confirmation)

In a2, after the tracer was detached and the in-flight save completed at
native speed (~8 s), the server's io counters froze completely for 5+ s:
syscw/wchar/utime all static, fd 4 closed, fds 0–3 present, process alive,
no response written to fd 1, harness still blocked. This is either (a) a
genuine post-crawl deadlock (work finished, response never sent / internal
wait), or (b) an artifact of SIGKILLing the tracer. Clean runs a3/a4 never
reached a terminal hang on this machine (green), so the question stayed open;
a5 (max load) was the last bounded attempt.

## Machine-dependence of the original hang

Green full-suite runs on this machine finish in ~16–17 min with the same
final 18.8 MB state.json that iteration-1's hung runs had. Slowest single
call: 5.7 s (commit_workspace). The original "hang" therefore requires the
crawl to be slowed well below this machine's rate (iteration 1 measured
200–8000× in-process degradation under their load; hunt-1 shows a single
verify_workspace at 1332 s). Under sufficient contention the crawl's
per-call gaps exceed any observer timeout — the process is not deadlocked,
it is crawling at glacial speed (1-byte-token write syscalls + serde CPU),
which matches the R-state/100 % CPU/1-thread/0-children signature sampled
mid-crawl by iteration 1.

## Actionable fix directions (for the parent task)

The pathology is deterministic and local, not a race:
1. State saves serialize the full state through an unbuffered
   `serde_json -> NamedTempFile` writer: one `write_all` (~1–11 bytes) per
   JSON token (gdb: `Formatter::end_string` -> `write(4, 1)`). Wrapping the
   temp file in `std::io::BufWriter` (flush before rename) removes ~19 M
   syscalls per save — iteration-1's write_atomic experiments already pointed
   here (and the read path needs the same buffering where 1-byte reads occur).
2. The state is fully rewritten on every store while growing linearly across
   the suite (2.4 MB mid-run -> 18.8 MB final): quadratic total write volume.
   Incremental/append-only persistence or save throttling addresses the
   growth side.
3. Watchdog design: `DEFAULT_TIMEOUT=180` + `Popen.kill()` makes the harness
   SIGKILL the server 5 s after its client timeout; any post-mortem tooling
   must not signal the server before capturing evidence (iteration-1's
   SIGSEGV/SIGINT diagnostics manufactured the EOFError red herring).
