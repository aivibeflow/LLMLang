#define _GNU_SOURCE
#include <stdatomic.h>
#include <sys/syscall.h>
#include <unistd.h>

static _Thread_local int worker_tls;
static atomic_int completed;
static atomic_int drain_gate;

int handoff_worker_id(int unused) {
    (void)unused;
    return (int)syscall(SYS_gettid);
}

int handoff_tls_exchange(int value) {
    int previous = worker_tls;
    worker_tls = value;
    return previous;
}

int handoff_completed_add(int count) {
    return atomic_fetch_add_explicit(&completed, count, memory_order_seq_cst);
}

int handoff_drain_gate(int flags) {
    return atomic_fetch_or_explicit(&drain_gate, flags, memory_order_seq_cst);
}
