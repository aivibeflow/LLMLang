#include <pthread.h>
#include <sched.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static int pipes[2][2];
static atomic_int a_gate;
static atomic_int b_gate;
static atomic_int a_reads;
static atomic_int b_reads;
static pthread_t a_start;
static pthread_t a_moved;
static int phase;

static void row(const char *event, int value) {
    printf("[\"%s\",%d,%d,%d,%d]\n", event, value, atomic_load(&a_gate),
           atomic_load(&a_reads), atomic_load(&b_reads));
    fflush(stdout);
}

static int setup(void) {
    const char *mode = getenv("LLMLANG_CREDIT_CASE");
    if (!mode || strlen(mode) != 1 || mode[0] < '0' || mode[0] > '2') return -1;
    phase = mode[0] - '0';
    if (pipe(pipes[0]) || pipe(pipes[1])) return -1;
    if (write(pipes[0][1], "OK", 2) != 2 || write(pipes[1][1], "XYZ", 3) != 3) return -1;
    if (close(pipes[0][1]) || close(pipes[1][1])) return -1;
    row("fixture_limit_reference", 5);
    return 0;
}

static int try_read(int task) {
    char data[3];
    atomic_int *reads = task == 0 ? &a_reads : &b_reads;
    if (atomic_fetch_add(reads, 1) != 0) return -1;
    ssize_t n = read(pipes[task][0], data, sizeof data);
    if (task == 0 && (n != 2 || memcmp(data, "OK", 2))) return -1;
    if (task == 1 && (n != 3 || memcmp(data, "XYZ", 3))) return -1;
    row(task == 0 ? "a_read" : "b_read", (int)n);
    return (int)n;
}

int32_t fixture_credit_event(int32_t op) {
    switch (op) {
    case 0:
        return atomic_load(&a_gate);
    case 1:
        return setup();
    case 2:
        a_moved = pthread_self();
        if (pthread_equal(a_start, a_moved)) return -1;
        row("a_migrated_holding_reference", 3);
        atomic_store(&a_gate, 1);
        return 0;
    case 3:
        a_start = pthread_self();
        return 0;
    case 4:
        if (atomic_load(&a_gate) != 1 || atomic_load(&a_reads) != 0) return -1;
        row("cancel_acknowledged", 1);
        return 0;
    case 5:
        row("admission_closed", 1);
        return 0;
    case 6:
        if (atomic_load(&a_gate) != 1 || atomic_load(&a_reads) != 0) return -1;
        row("release_a", 1);
        atomic_store(&a_gate, 2);
        return 0;
    case 7:
        row("a_observed_cancel", 1);
        return try_read(0);
    case 8:
        row("b_admitted", 1);
        atomic_store(&b_gate, 1);
        return 0;
    case 9:
        while (atomic_load(&b_gate) == 0) sched_yield();
        if (!pthread_equal(a_start, pthread_self()) || pthread_equal(a_moved, pthread_self())) return -1;
        if (atomic_load(&a_gate) != 1 || atomic_load(&a_reads) != 0) return -1;
        row("b_polled_on_source", 3);
        return try_read(1);
    case 10:
        row("b_admitted", 0);
        return 0;
    case 11:
        row("a_taken", 2);
        return 0;
    case 12:
        row("a_duplicate_refused", 1);
        return close(pipes[0][0]) == 0 && close(pipes[1][0]) == 0 ? 0 : -1;
    case 13:
        return phase;
    case 14:
        row("b_taken", 3);
        return 0;
    default:
        return -1;
    }
}
