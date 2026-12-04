#!/bin/bash
cd /home/iu.diachenko/wt/LLMLang/issue-fix-concurrency-hang
source ~/tmp/llmlang-daemon/tools.env
export PATH="$HOME/.cargo/bin:$PATH"
for attempt in 1 2 3 4; do
  echo "=== attempt $attempt $(date +%H:%M:%S) ===" >&2
  nohup timeout 1300 python3 -B draft/build/server/tests/native_build_e2e.py \
    ~/tmp/conc-hang/gdb-server.sh --suite concurrency \
    > ~/tmp/conc-hang/loop-$attempt.log 2>&1 &
  harness=$!
  python3 ~/tmp/conc-hang/hunt_watch3.py
  status=$?
  if [ "$status" -eq 0 ]; then
    echo "=== HANG SAMPLED (attempt $attempt) ===" >&2
    tail --pid="$harness" -f /dev/null
    echo "harness exited: $(tail -2 ~/tmp/conc-hang/loop-$attempt.log | head -1)" >&2
    exit 0
  fi
  echo "attempt $attempt: no hang (watcher exit $status)" >&2
  tail --pid="$harness" -f /dev/null
done
echo "=== no hang in 4 attempts ===" >&2
exit 1
