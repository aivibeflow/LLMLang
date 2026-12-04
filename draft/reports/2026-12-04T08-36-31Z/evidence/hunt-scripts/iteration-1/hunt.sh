#!/bin/bash
# Hunt the nondeterministic concurrency-verification hang.
# Runs the concurrency suite repeatedly; when the timing journal goes quiet
# for 60+ seconds, captures diagnostics and dumps core via SIGSEGV.
set -u
cd /home/iu.diachenko/wt/LLMLang/issue-fix-concurrency-hang
source ~/tmp/llmlang-daemon/tools.env
export PATH="$HOME/.cargo/bin:$PATH"
ulimit -c unlimited

for attempt in 1 2 3; do
  echo "=== attempt $attempt $(date +%H:%M:%S) ==="
  rm -f core core.*
  log=~/tmp/conc-hang/hunt-$attempt.log
  nohup timeout 1200 python3 -B draft/build/server/tests/native_build_e2e.py \
    draft/build/server/target/debug/llmlang-server --suite concurrency > "$log" 2>&1 &
  harness=$!
  echo "harness pid $harness"
  python3 ~/tmp/conc-hang/hunt_watch.py
  status=$?
  if [ "$status" -eq 0 ]; then
    echo "=== HANG CAPTURED (attempt $attempt) ==="
    journal=$(ls -t draft/build/server/target/timings/native-build-e2e-concurrency-*.jsonl | head -1)
    echo "journal: $journal"
    tail -8 "$journal"
    server_pid=$(pgrep -f "issue-fix-concurrency-hang/draft/build/server/target/debug/llmlang-server --state-dir /tmp/tmp" | head -1 || true)
    echo "state-dir of dead server: $(ls -td /tmp/tmp*/state 2>/dev/null | head -1)"
    break
  fi
  echo "attempt $attempt: no hang (watcher exit $status); waiting for harness to finish"
  tail --pid="$harness" -f /dev/null
  echo "harness finished: $(tail -1 "$log")"
  # clean orphaned state dirs from this attempt
  find /tmp -maxdepth 1 -name 'tmp*' -mmin -25 -type d -exec rm -rf {} + 2>/dev/null || true
done
echo "=== hunt done ==="
