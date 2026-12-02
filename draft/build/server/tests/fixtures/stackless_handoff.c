#define _GNU_SOURCE
#include <sys/syscall.h>
#include <unistd.h>

static _Thread_local int worker_tls;

int handoff_worker_id(int unused) {
    (void)unused;
    return (int)syscall(SYS_gettid);
}

int handoff_tls_exchange(int value) {
    int previous = worker_tls;
    worker_tls = value;
    return previous;
}
