#define _POSIX_C_SOURCE 200809L
#include <assert.h>
#include <dlfcn.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

typedef uint32_t (*entry)(uint32_t, uint32_t, uint32_t, uint32_t);
typedef void (*prepare)(unsigned, unsigned);
typedef uint32_t (*snapshot)(void);

static uint64_t timestamp(void) {
    struct timespec now;
    assert(clock_gettime(CLOCK_MONOTONIC_RAW, &now) == 0);
    return (uint64_t)now.tv_sec * 1000000000 + (uint64_t)now.tv_nsec;
}

int main(int argc, char **argv) {
    assert(argc == 6);
    void *provider = dlopen(argv[1], RTLD_NOW | RTLD_GLOBAL);
    assert(provider);
    void *artifact = dlopen(argv[2], RTLD_NOW | RTLD_LOCAL);
    assert(artifact);
    entry invoke = (entry)dlsym(artifact, argv[3]);
    prepare setup = (prepare)dlsym(provider, "prepare_observer");
    snapshot state = (snapshot)dlsym(provider, "rt_snapshot");
    assert(invoke && setup && state);
    unsigned busy = (unsigned)atoi(argv[4]);
    unsigned repeats = (unsigned)atoi(argv[5]);
    assert(repeats <= 65535);
    setup(busy, 0);
    for (unsigned warm = 0; warm < 128; ++warm) {
        (void)invoke(0, 1, 7, 0);
    }
    setup(busy, 0);
    uint64_t result = 0;
    uint64_t started = timestamp();
    for (unsigned loop = 0; loop < repeats; ++loop) {
        result += invoke(0, 1, 7, 0);
    }
    uint64_t elapsed = timestamp() - started;
    printf("%llu %llu %u\n", (unsigned long long)elapsed, (unsigned long long)result, state());
    return 0;
}
