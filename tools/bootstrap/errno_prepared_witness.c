// Private glibc observation. Deliberately no exported LLMLang operation.
#define _GNU_SOURCE
#include "observer.h"
#include <assert.h>
#include <dlfcn.h>
#include <errno.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>

// Count calls visible through this executable's malloc symbol only. Neither
// the loader nor the provider is required to route all allocation here.
extern void *__libc_malloc(size_t);
static _Thread_local volatile unsigned measuring, calls;
void *malloc(size_t size) {
    if (measuring) ++calls;
    return __libc_malloc(size);
}

static void *owner;
static int32_t *(*location)(void);
static int32_t *(*thread_slot)(void);
static int32_t *(*task_slot)(void);
static __typeof__(&llmlang_c_dup) duplicate;
static pthread_barrier_t ready, phase;
static uintptr_t slots[4];
static unsigned seen[4], first[4], repeated[4];

static void wait_at(pthread_barrier_t *barrier) {
    int rc = pthread_barrier_wait(barrier);
    assert(rc == 0 || rc == PTHREAD_BARRIER_SERIAL_THREAD);
}

static void *block(void) {
    void *p = NULL;
    assert(!dlinfo(owner, RTLD_DI_TLS_DATA, &p));
    return p;
}

// This test branch never touches the selector on missing or stale data.
// Only the same live worker can submit its own observations.
static bool observe_ready(void *expected, int32_t *slot, int32_t value) {
    if (!expected || !slot || block() != expected) return false;
    measuring = 1;
    bool ok = !task_slot() && thread_slot() == slot && location() == slot && *slot == value;
    measuring = 0;
    return ok;
}

static void *worker(void *arg) {
    int id = *(int *)arg;
    if (id < 2) wait_at(&ready);
    wait_at(&phase);
    void *before = block();  // No provider calls yet, even when linked.
    seen[id] = before != NULL;
    assert(!observe_ready(before, NULL, 0));
    assert(block() == before);

    // Unrestricted preparation can touch dynamic TLS. Record it separately.
    calls = 0;
    measuring = 1;
    int32_t *slot = location();
    measuring = 0;
    first[id] = calls;
    void *prepared = block();
    assert(prepared && (!before || prepared == before));
    assert(slot && !*slot && !task_slot() && thread_slot() == slot);
    slots[id] = (uintptr_t)slot;
    wait_at(&phase);
    for (int i = 0; i < 4; ++i) assert(i == id || slots[i] != slots[id]);
    *slot = 60 + id;

    // A missing block, wrong owner address or incorrect value cannot pass.
    int32_t other = *slot;
    calls = 0;
    assert(!observe_ready(NULL, slot, *slot));
    assert(!observe_ready(&other, slot, *slot));
    assert(!observe_ready(prepared, &other, *slot));
    assert(!observe_ready(prepared, slot, -1));
    for (int n = 0; n < 64; ++n)
        assert(observe_ready(prepared, slot, 60 + id));
    repeated[id] = calls;
    // The syscall is outside the measured interval. Its effects are unchanged.
    assert(duplicate(-1) == -1 && *slot == EBADF && block() == prepared);
    wait_at(&phase);
    return NULL;
}

int main(int argc, char **argv) {
    assert(argc == 3);
    measuring = 1;
    void *probe = malloc(13);
    measuring = 0;
    assert(probe && calls == 1);
    free(probe);
    pthread_t threads[4];
    int ids[] = {0, 1, 2, 3};
    assert(!pthread_barrier_init(&ready, NULL, 3));
    assert(!pthread_barrier_init(&phase, NULL, 5));
    for (int i = 0; i < 2; ++i)
        assert(!pthread_create(&threads[i], NULL, worker, &ids[i]));
    wait_at(&ready);
    void *adapter = dlopen(argv[1], RTLD_NOW | RTLD_LOCAL);
    assert(adapter);
    owner = dlopen(argv[2], RTLD_NOLOAD | RTLD_NOW);
    assert(owner);
#ifdef LLMLANG_ERRNO
    // Labeled libc has an actual public accessor. Measure through it,
    // including the wrapper, instead of the observer's private lookup.
    location = dlsym(adapter, "llmlang_c_errno_location");
#else
    location = dlsym(owner, "__llmlang_context_v1_errno_location");
#endif
    thread_slot = dlsym(owner, "__llmlang_context_v1_thread_errno_slot");
    task_slot = dlsym(owner, "__llmlang_context_v1_task_errno_slot");
    duplicate = dlsym(adapter, "llmlang_c_dup");
    assert(location && thread_slot && task_slot && duplicate);
    assert(dlsym(adapter, "__llmlang_context_v1_thread_errno_slot") == (void *)thread_slot);
    for (int i = 2; i < 4; ++i)
        assert(!pthread_create(&threads[i], NULL, worker, &ids[i]));
    wait_at(&phase);
    wait_at(&phase);
    wait_at(&phase);
    for (int i = 0; i < 4; ++i) {
        assert(!pthread_join(threads[i], NULL));
        printf("%u %u %u\n", seen[i], first[i], repeated[i]);
    }
    assert(!pthread_barrier_destroy(&phase) && !pthread_barrier_destroy(&ready));
    assert(!dlclose(owner));
    return dlclose(adapter);
}
