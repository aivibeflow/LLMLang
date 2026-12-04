#!/bin/bash
# Run the LLMLang server under batch gdb with interrupt-driven stack sampling.
# The inferior inherits this script's stdin/stdout (the MCP channel).
# gdb console output is redirected to a per-instance log, so the MCP stream
# stays clean. Sending SIGINT to the inferior makes gdb stop it, print the
# next queued backtrace sample, and continue.
REAL=/home/iu.diachenko/wt/LLMLang/issue-fix-concurrency-hang/draft/build/server/target/debug/llmlang-server
LOG=$(mktemp /home/iu.diachenko/tmp/conc-hang/gdblog-XXXXXXXX.log)
ERR=$(mktemp /home/iu.diachenko/tmp/conc-hang/gdberr-XXXXXXXX.log)
exec gdb -q -batch \
  -ex "set pagination off" \
  -ex "set confirm off" \
  -ex "set logging file $LOG" \
  -ex "set logging overwrite on" \
  -ex "set logging redirect on" \
  -ex "set logging enabled on" \
  -ex "handle SIGINT stop nopass" \
  -ex "run" \
  -ex "printf \"\\n===SAMPLE-1===\\n\"" -ex "bt 60" \
  -ex "continue" \
  -ex "printf \"\\n===SAMPLE-2===\\n\"" -ex "bt 60" \
  -ex "continue" \
  -ex "printf \"\\n===SAMPLE-3===\\n\"" -ex "bt 60" \
  -ex "continue" \
  -ex "printf \"\\n===SAMPLE-4===\\n\"" -ex "bt 60" \
  -ex "kill" \
  --args "$REAL" "$@" \
  2>>"$ERR"
