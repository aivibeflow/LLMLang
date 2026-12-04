#!/bin/bash
# Run the LLMLang server under batch gdb with dense interrupt sampling.
REAL=/home/iu.diachenko/wt/LLMLang/issue-fix-concurrency-hang/draft/build/server/target/debug/llmlang-server
LOG=$(mktemp /home/iu.diachenko/tmp/conc-hang/gdblog-XXXXXXXX.log)
ERR=$(mktemp /home/iu.diachenko/tmp/conc-hang/gdberr-XXXXXXXX.log)
CMDS=()
for i in $(seq 1 10); do
  CMDS+=(-ex "printf \"\n===S${i}===\n\"" -ex "bt 40" -ex "info registers rax rdx rcx rsi rdi" -ex "continue")
done
exec gdb -q -batch \
  -ex "set pagination off" \
  -ex "set confirm off" \
  -ex "set logging file $LOG" \
  -ex "set logging overwrite on" \
  -ex "set logging redirect on" \
  -ex "set logging enabled on" \
  -ex "handle SIGINT stop nopass" \
  -ex "run" \
  "${CMDS[@]}" \
  -ex "kill" \
  --args "$REAL" "$@" \
  2>>"$ERR"
