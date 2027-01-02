#define _GNU_SOURCE
#include <assert.h>
#include <dlfcn.h>
#include <errno.h>
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/mman.h>
#include <sys/ptrace.h>
#include <unistd.h>

/* The caller shim puts the first two arguments in the ordinary SysV argument registers. */
extern uint64_t monitored_call(const int64_t *values, uint64_t count, uint64_t unused, void *function);

int main(int argc, char **argv) {
    assert(argc >= 3);
    size_t count = (size_t)argc - 3;
    size_t page = (size_t)sysconf(_SC_PAGESIZE);
    assert(count + 2 <= page / sizeof(int64_t));
    uint8_t *pages = mmap(NULL, 3 * page, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    assert(pages != MAP_FAILED);
    assert(mprotect(pages + page, page, PROT_READ | PROT_WRITE) == 0);
    int64_t *backing = (int64_t *)(pages + 2 * page - (count + 2) * sizeof(int64_t));
    backing[0] = INT64_MAX;
    backing[count + 1] = INT64_MIN;
    int64_t *values = count == 0 ? (int64_t *)(pages + 2 * page) : backing + 1;
    for (size_t index = 0; index < count; ++index) {
        char *end = NULL;
        errno = 0;
        values[index] = strtoimax(argv[3 + index], &end, 10);
        assert(errno == 0 && end != argv[3 + index] && *end == '\0');
    }
    assert(mprotect(pages + page, page, PROT_READ) == 0);

    void *library = dlopen(argv[1], RTLD_LOCAL | RTLD_NOW);
    assert(library != NULL);
    void *function = dlsym(library, argv[2]);
    assert(function != NULL);
    assert(ptrace(PTRACE_TRACEME, 0, NULL, NULL) == 0);
    uint64_t result = monitored_call(values, count, 0, function);
    printf("%016" PRIx64 "\n", result);
    return 0;
}
