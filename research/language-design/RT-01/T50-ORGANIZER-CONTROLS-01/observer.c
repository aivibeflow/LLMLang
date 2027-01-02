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

typedef int (*copy_fn)(uint8_t *, const uint8_t *, uint64_t);
extern int monitored_call(uint8_t *, const uint8_t *, uint64_t, copy_fn);

/* Allocate one accessible page between two inaccessible pages. */
static uint8_t *guarded(size_t page) {
    void *allocation = mmap(NULL, 3 * page, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    assert(allocation != MAP_FAILED);
    uint8_t *interior = (uint8_t *)allocation + page;
    assert(mprotect(interior, page, PROT_READ | PROT_WRITE) == 0);
    return interior;
}

int main(int argc, char **argv) {
    assert(argc == 3);
    int row = atoi(argv[2]);
    size_t page = (size_t)sysconf(_SC_PAGESIZE);
    assert(page >= 4096);
    uint8_t *source_page = guarded(page);
    uint8_t *target_page = guarded(page);
    uint8_t *source = source_page, *target = target_page;
    size_t count = 0;
    memset(target_page, 0xcc, page);

    switch (row) {
    case 1:
    case 7:
        source -= page;
        target -= page;
        break;
    case 2:
        count = 1;
        source += page - 1;
        target += page - 1;
        source[0] = 0xff;
        break;
    case 3:
        count = 3;
        target = source + count;
        memcpy(source, (const uint8_t[]){0x80, 0x00, 0x7f, 0x44, 0x55, 0x66}, 6);
        break;
    case 4:
        count = 17;
        source += 1;
        target += 3;
        for (size_t i = 0; i < count; ++i)
            source[i] = (uint8_t)i;
        break;
    case 5:
        count = 4;
        memcpy(source, (const uint8_t[]){1, 2, 3, 4}, count);
        break;
    case 6:
    case 10:
        count = 1;
        source[0] = 0xab;
        break;
    case 8:
        count = 2;
        memcpy(source, (const uint8_t[]){0xab, 0xcd}, count);
        break;
    default:
        abort();
    }
    if (row != 3)
        assert(mprotect(source_page, page, PROT_READ) == 0);

    void *module = dlopen(argv[1], RTLD_NOW | RTLD_LOCAL);
    assert(module != NULL);
    copy_fn candidate = (copy_fn)dlsym(module, "llmlang_c_probe");
    assert(candidate != NULL);
    assert(ptrace(PTRACE_TRACEME, 0, NULL, NULL) == 0);
    assert(monitored_call(target, source, count, candidate) == 0);
    puts("copy returned");
    return 0;
}
