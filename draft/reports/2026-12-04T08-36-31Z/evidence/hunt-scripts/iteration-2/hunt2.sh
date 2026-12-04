#!/bin/bash
# Iteration-2 hunt: e2e concurrency suite with the ORIGINAL (HEAD 4b5cf8f9)
# server under strace from process start, plus controlled CPU load.
set -u
cd /home/iu.diachenko/wt/LLMLang/issue-fix-concurrency-hang
source ~/tmp/llmlang-daemon/tools.env
export PATH="$HOME/.cargo/bin:$PATH"
ulimit -c unlimited
ART="$HOME/tmp/conc-hang-2"
SPINNERS="${SPINNERS:-10}"
ATTEMPTS="${ATTEMPTS:-3}"
START="${START:-1}"
MODE="${MODE:-clean}"
STAGE="${STAGE:-observe}"
if [ "$MODE" = "strace" ]; then SERVER_CMD="$ART/strace-server.sh"; else SERVER_CMD="draft/build/server/target/debug/llmlang-server"; fi
echo "$(date '+%F %T') hunt2 start: spinners=$SPINNERS attempts=$ATTEMPTS start=$START mode=$MODE stage=$STAGE" >> "$ART/runs.log"

for attempt in $(seq "$START" $((START + ATTEMPTS - 1))); do
  tag="a$attempt"
  echo "=== attempt $tag $(date '+%H:%M:%S') spinners=$SPINNERS ===" | tee -a "$ART/hunt2-output.log"
  echo "$(date '+%F %T') attempt $tag: starting (spinners=$SPINNERS)" >> "$ART/runs.log"
  rm -f core core.*
  find /tmp -maxdepth 1 -name 'tmp*' -user "$(id -u)" -mmin +45 -type d -exec rm -rf {} + 2>/dev/null || true

  # controlled load: spinners plus (LOAD_SUITE=1) a full parallel e2e suite
  # whose rustc bursts and own crawling server create the iteration-1-style
  # contention profile that slows the syscall crawl past the quiet threshold
  spin_pids=""
  for i in $(seq 1 "$SPINNERS"); do
    python3 -B "$ART/spin.py" 3000 &
    spin_pids="$spin_pids $!"
  done
  load_pid=""
  if [ "${LOAD_SUITE:-0}" = "1" ]; then
    nohup python3 -B draft/build/server/tests/native_build_e2e.py \
      draft/build/server/target/debug/llmlang-server --suite all \
      > "$ART/load-$tag.log" 2>&1 &
    load_pid=$!
    echo "load suite pid $load_pid" | tee -a "$ART/hunt2-output.log"
  fi

  # harness: output timestamped line-by-line; PYTHONUNBUFFERED so tracebacks
  # reach the tee immediately
  STRACE_TAG="$tag-" PYTHONUNBUFFERED=1 python3 -B draft/build/server/tests/native_build_e2e.py \
    "$SERVER_CMD" --suite concurrency \
    > >(python3 -B "$ART/ts-tee.py" > "$ART/hunt-$tag.log") 2>&1 &
  harness=$!
  echo "harness pid $harness (mode=$MODE)" | tee -a "$ART/hunt2-output.log"

  python3 -B "$ART/watch_hang.py" "$tag" "$harness" 2100 "$STAGE" >> "$ART/hunt2-output.log" 2>&1
  status=$?

  # stop load and any leftovers regardless of outcome
  kill -9 $spin_pids 2>/dev/null
  kill -9 "$harness" 2>/dev/null
  if [ -n "$load_pid" ]; then
    kill -9 "$load_pid" 2>/dev/null
    pkill -9 -f "^python3 -B draft/build/server/tests/native_build_e2e.py draft/build/server/target/debug/llmlang-server --suite all" 2>/dev/null
  fi
  pkill -9 -f '/usr/bin/strace -f -ttt' 2>/dev/null
  pkill -9 -f '^/home/iu.diachenko/wt/LLMLang/issue-fix-concurrency-hang/draft/build/server/target/debug/llmlang-server --state-dir /tmp/tmp' 2>/dev/null
  tail --pid="$harness" -f /dev/null >/dev/null 2>&1
  # Keep the hung attempt's /tmp state dir as evidence; only remove dirs that
  # are older than 45 minutes at the START of the next attempt (loop head).

  if [ "$status" -eq 0 ]; then
    echo "=== HANG CAPTURED ($tag) ===" | tee -a "$ART/hunt2-output.log"
    echo "$(date '+%F %T') attempt $tag: HANG CAPTURED" >> "$ART/runs.log"
    break
  fi
  echo "attempt $tag: watcher exit $status" | tee -a "$ART/hunt2-output.log"
  echo "$(date '+%F %T') attempt $tag: watcher exit $status" >> "$ART/runs.log"
done
echo "$(date '+%F %T') hunt2 done" >> "$ART/runs.log"
echo "=== hunt2 done ===" | tee -a "$ART/hunt2-output.log"
