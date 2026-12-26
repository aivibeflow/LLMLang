#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdint.h>
#include <stdlib.h>
#include <sys/mman.h>
#include <sys/resource.h>
#include <unistd.h>

typedef int32_t (*copy_fn)(uint8_t *, const uint8_t *, uint64_t);

// These three guards make the expected physical source and destination boundaries
// adjacent to inaccessible pages. Both the input and output start as zero bytes.
int main(int argc, char **argv) {
    if (argc != 2) return 2;
    const struct rlimit core = {0, 0};
    if (setrlimit(RLIMIT_CORE, &core) != 0) return 3;
    long page = sysconf(_SC_PAGESIZE);
    if (page <= 0) return 4;
    uint8_t *src = mmap(NULL, (size_t)(3 * page), PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    uint8_t *dst = mmap(NULL, (size_t)(3 * page), PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (src == MAP_FAILED || dst == MAP_FAILED) return 5;
    if (mprotect(src + page, (size_t)page, PROT_READ) != 0 ||
        mprotect(dst + page, (size_t)page, PROT_READ | PROT_WRITE) != 0) return 6;
    void *library = dlopen(argv[1], RTLD_NOW);
    if (library == NULL) return 7;
    copy_fn copy = (copy_fn)dlsym(library, "llmlang_c_probe");
    if (copy == NULL) return 8;
    if (copy(NULL, NULL, 0) != 0) return 9;
    if (copy(dst + 2 * page - 1, src + 2 * page - 1, 1) != 0) return 10;
    if (copy(dst + page, src + page, (uint64_t)page) != 0) return 11;
    return 0;
}
