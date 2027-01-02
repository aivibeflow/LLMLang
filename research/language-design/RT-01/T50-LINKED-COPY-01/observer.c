#define _GNU_SOURCE
#include <assert.h>
#include <dlfcn.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/ptrace.h>
#include <unistd.h>

typedef int (*copy_fn)(uint8_t *, const uint8_t *, uint64_t);
extern int monitored_call(uint8_t *, const uint8_t *, uint64_t, copy_fn);

static void *guarded(size_t page) {
    void *allocation = mmap(NULL, 3 * page, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    assert(allocation != MAP_FAILED);
    assert(mprotect((uint8_t *)allocation + page, page, PROT_READ | PROT_WRITE) == 0);
    return allocation;
}

int main(int argc, char **argv) {
    assert(argc == 5);
    size_t count = strtoull(argv[2], NULL, 0);
    size_t place = strtoull(argv[3], NULL, 0);
    int trace = atoi(argv[4]);
    void *module = dlopen(argv[1], RTLD_NOW | RTLD_LOCAL);
    assert(module != NULL);
    copy_fn candidate = (copy_fn)dlsym(module, "llmlang_c_probe");
    assert(candidate != NULL);
    size_t page = (size_t)sysconf(_SC_PAGESIZE);
    assert(count <= page - 11 && place < 3);
    uint8_t *src = guarded(page);
    uint8_t *dst = guarded(page);
    memset(dst + page, 0xd3, page);
    size_t source_start = place == 0 ? 0 : place == 1 ? page - count : 3;
    size_t target_start = place == 0 ? 0 : place == 1 ? page - count : 7;
    if (count != 0) {
        for (size_t i = 0; i < count; ++i)
            src[page + source_start + i] = (uint8_t)(i * 43 + 7);
    }
    assert(mprotect(src + page, page, PROT_READ) == 0);
    uint8_t *target = count == 0 ? dst : dst + page + target_start;
    uint8_t *input = count == 0 ? src : src + page + source_start;
    if (trace) {
        assert(ptrace(PTRACE_TRACEME, 0, NULL, NULL) == 0);
        int status = monitored_call(target, input, count, candidate);
        assert(status == 0);
    } else {
        assert(candidate(target, input, count) == 0);
    }
    for (size_t i = 0; i < page; ++i) {
        int inside = count && target_start <= i && i - target_start < count;
        uint8_t expected = inside ? (uint8_t)((i - target_start) * 43 + 7) : 0xd3;
        assert(dst[page + i] == expected);
    }
    puts("copy verified");
    return 0;
}
