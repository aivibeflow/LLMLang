#define _GNU_SOURCE
#include <assert.h>
#include <dlfcn.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/ptrace.h>
#include <unistd.h>

#include "fixtures.h"

typedef int (*copy_fn)(uint8_t *, const uint8_t *, uint64_t);
extern int monitored_call(uint8_t *, const uint8_t *, uint64_t, copy_fn);

int main(int argc, char **argv) {
    assert(argc == 5 && atoi(argv[4]) == 1);
    size_t count = strtoull(argv[2], NULL, 0);
    size_t index = strtoull(argv[3], NULL, 0);
    assert(index < sizeof(fixtures) / sizeof(fixtures[0]));
    struct fixture fixture = fixtures[index];
    assert(count == fixture.count);
    uint8_t initial_source[32], initial_destination[32], expected[32];
    memcpy(initial_source, fixture.source, 32);
    memcpy(initial_destination, fixture.destination, 32);
    uint8_t *source = initial_source + fixture.source_start;
    uint8_t *base = fixture.shared ? initial_source : initial_destination;
    uint8_t *destination = base + fixture.destination_start;
    memcpy(expected, base, 32);
    memcpy(expected + fixture.destination_start, source, count);
    if (count == 0) {
        void *page = mmap(NULL, (size_t)sysconf(_SC_PAGESIZE), PROT_NONE,
                          MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
        assert(page != MAP_FAILED);
        source = destination = page;
    }

    void *module = dlopen(argv[1], RTLD_NOW | RTLD_LOCAL);
    assert(module != NULL);
    copy_fn candidate = (copy_fn)dlsym(module, "llmlang_c_probe");
    assert(candidate != NULL);
    assert(ptrace(PTRACE_TRACEME, 0, NULL, NULL) == 0);
    assert(monitored_call(destination, source, count, candidate) == 0);
    assert(memcmp(base, expected, 32) == 0);
    if (!fixture.shared)
        assert(memcmp(initial_source, fixture.source, 32) == 0);
    puts("copy verified");
    return 0;
}
