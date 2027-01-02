#define _GNU_SOURCE
#include <assert.h>
#include <stdatomic.h>
#include <stdio.h>
#include <sys/syscall.h>
#include <unistd.h>

static atomic_int gate;
static atomic_int index_next;
static atomic_int trace[16];
static atomic_int source_worker;
static atomic_int destination_worker;
static atomic_int from_balance;
static atomic_int to_balance;
static atomic_int owned;
static atomic_int attempts;
static atomic_int gate_from;
static atomic_int gate_to;
static atomic_int gate_owned;

static void record(int tag) {
    int index = atomic_fetch_add(&index_next, 1);
    assert(index >= 0 && index < 16);
    trace[index] = tag;
}

int fixture_event(int tag) {
    if (tag == 0)
        return atomic_load(&gate);
    if (tag == 98) {
        atomic_store(&gate, 0);
        atomic_store(&index_next, 0);
        from_balance = 10;
        to_balance = 3;
        owned = 0;
        attempts = 0;
        return 0;
    }
    if (tag == 99) {
        printf("{\"trace\":[");
        for (int i = 0; i < atomic_load(&index_next); ++i)
            printf("%s%d", i ? "," : "", trace[i]);
        printf("],\"moved\":%d,\"gate_balance\":[%d,%d],\"gate_owned\":%d,"
               "\"final_balance\":[%d,%d],\"outstanding\":%d,\"cleanup_attempts\":%d}\n",
               source_worker != destination_worker, gate_from, gate_to, gate_owned,
               from_balance, to_balance, owned, attempts);
        return 0;
    }

    record(tag);
    switch (tag) {
    case 1:
        source_worker = (int)syscall(SYS_gettid);
        assert(owned == 0);
        owned = 1;
        return 0;
    case 2:
        from_balance -= 2;
        return 0;
    case 3:
        destination_worker = (int)syscall(SYS_gettid);
        atomic_store(&gate, 1);
        return source_worker != destination_worker;
    case 4:
    case 5:
        gate_from = from_balance;
        gate_to = to_balance;
        gate_owned = owned;
        atomic_store(&gate, 2);
        return 0;
    case 6:
        to_balance += 2;
        return 0;
    case 7:
        assert(owned == 1);
        owned = 0;
        ++attempts;
        return -7;
    case 8:
        assert(owned == 0);
        return 0;
    case 9:
        assert(owned == 1);
        owned = 0;
        ++attempts;
        return 0;
    case 10:
    case 11:
        return 0;
    default:
        return -99;
    }
}
