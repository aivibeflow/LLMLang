#!/usr/bin/env bash
set -euo pipefail
pid=$1
poly="$PWD/Isabelle/contrib/polyml-5.9.2-2/x86_64_32-linux/poly"
[[ $pid =~ ^[0-9]+$ ]]
args=$(ps -p "$pid" -o args=)
[[ $args = "$poly "* && $args = *'heaps/polyml-5.9.2_x86_64_32-linux/Refine'* ]]
printf 'epoch,heap_bytes,heap_free_after_last_full_gc_bytes,full_gc_count,partial_gc_count,gc_user_ms,non_gc_user_ms,gc_real_ms,non_gc_real_ms\n'
cat <<ML | "$poly" -q
fun n value = Int.toString value;
fun ms value = LargeInt.toString (Time.toMilliseconds value);
fun sample () =
  let
    val stats = PolyML.Statistics.getRemoteStats $pid
    val row = [LargeInt.toString (Time.toSeconds (Time.now ())),
      n (#sizeHeap stats), n (#sizeHeapFreeLastFullGC stats), n (#gcFullGCs stats),
      n (#gcPartialGCs stats), ms (#timeGCUser stats), ms (#timeNonGCUser stats),
      ms (#timeGCReal stats), ms (#timeNonGCReal stats)]
  in print (String.concatWith "," row ^ "\\n"); TextIO.flushOut TextIO.stdOut end;
val _ = sample ();
val _ = OS.Process.sleep (Time.fromSeconds 45);
val _ = sample ();
val _ = OS.Process.sleep (Time.fromSeconds 45);
val _ = sample ();
val _ = OS.Process.exit OS.Process.success;
ML
