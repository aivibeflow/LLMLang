#!/bin/bash
# Iteration-2 strace wrapper for llmlang-server.
# Replaces the server binary on the e2e harness command line; traces the
# server (and its whole child tree) from the very first syscall.
#
# Deliberately does NOT trace write() or read()/readv/pread64: the pristine
# server's state-save path emits ~19M one-byte write() syscalls and its state
# load path ~19M one-byte read() syscalls per 19MB state (measured in the
# smoke run: read(fd, "7", 1) = 1 x249742); tracing them would slow the suite
# beyond feasibility (~240us per traced read). The write storm is quantified
# live via /proc/<pid>/io syscw/wchar deltas in watch_hang.py instead.
#
# fd bookkeeping: close/close_range/dup*/fcntl/pipe* catch every way fd 1
# (the MCP stdout pipe) can be closed or replaced; execve/fork/clone catch
# child spawns; openat/rename/unlink show state-save file churn. -yy decodes
# fds to paths/pipe inodes.
#
# One log per spawned server instance: strace-<tag><wrapper-pid>.log
# (the wrapper pid becomes strace's pid after exec, so a server's strace log
# is strace-<tag><ppid-of-server>.log).
set -u
LOG="/home/iu.diachenko/tmp/conc-hang-2/strace-${STRACE_TAG:-x-}${$}.log"
exec /usr/bin/strace -f -ttt -s 96 -yy \
  -e trace=close,close_range,openat,open,openat2,execve,execveat,fork,vfork,clone,clone3,unlink,unlinkat,rename,renameat,renameat2,dup,dup2,dup3,fcntl,fcntl64,pipe,pipe2 \
  -o "$LOG" \
  /home/iu.diachenko/wt/LLMLang/issue-fix-concurrency-hang/draft/build/server/target/debug/llmlang-server "$@"
