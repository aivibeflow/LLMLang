#define _GNU_SOURCE
#include <errno.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/syscall.h>
#include <time.h>
#include <unistd.h>

static int enforced;
static int page_bytes;
static atomic_int held;
static long a_origin;
static long a_destination;

struct fixture_map {
    volatile unsigned char *area;
    size_t length;
    int pages;
    long owner_thread;
};

static struct fixture_map a_map;
static struct fixture_map b_map;

static long fixture_tid(void) {
    return syscall(SYS_gettid);
}

static long long cpu_ns(void) {
    struct timespec time;
    if (clock_gettime(CLOCK_THREAD_CPUTIME_ID, &time) != 0) abort();
    return 1000000000LL * time.tv_sec + time.tv_nsec;
}

static void measure(const char *event, int owner, long long start,
                    int pages, int resident, int rss, int pss, int size) {
    printf("[\"%s\",%d,%ld,%lld,%lld,%d,%d,%d,%d,%d,%d]\n", event, owner,
           fixture_tid(), start, start ? cpu_ns() : 0, pages, atomic_load(&held),
           resident, rss, pss, size);
    fflush(stdout);
}

static void setup_mapping(void) {
    const char *setting = getenv("LLMLANG_MAPPING_GUARD");
    if (!setting || (strcmp(setting, "0") && strcmp(setting, "1"))) abort();
    enforced = setting[0] == '1';
    page_bytes = sysconf(_SC_PAGESIZE);
    if (page_bytes != 4096) abort();
    measure("mapping_setup", 0, 0, enforced, 0, 0, 0, page_bytes);
}

/* Two inaccessible guard pages preserve the mapped observation boundary. */
static void mapping_sample(const char *event, int owner, const struct fixture_map *mapping,
                           long long start) {
    unsigned char resident_bits[3] = {0};
    void *accessible = (void *)(mapping->area + page_bytes);
    size_t bytes = (size_t) mapping->pages * page_bytes;
    if (mincore(accessible, bytes, resident_bits)) abort();
    int resident = 0;
    for (int index = 0; index < mapping->pages; ++index) resident += (resident_bits[index] & 1) != 0;

    FILE *smaps = fopen("/proc/self/smaps", "r");
    if (!smaps) abort();
    char line[256];
    unsigned long begin = 0, end = 0;
    int selected = 0, rss = -1, pss = -1, size = -1;
    while (fgets(line, sizeof line, smaps)) {
        if (sscanf(line, "%lx-%lx", &begin, &end) == 2) {
            if (selected) break;
            selected = begin == (uintptr_t) accessible && end == begin + bytes;
        } else if (selected) {
            if (sscanf(line, "Size: %d", &size) == 1) continue;
            if (sscanf(line, "Rss: %d", &rss) == 1) continue;
            if (sscanf(line, "Pss: %d", &pss) == 1) continue;
        }
    }
    if (fclose(smaps) || size != (int)(bytes / 1024) || rss < 0 || pss < 0) abort();
    measure(event, owner, start, mapping->pages, resident, rss, pss, size);
}

/* The fixture gates serialize provider admission while A remains mapped. */
static int reserve_mapping(struct fixture_map *mapping, int pages, int owner, int touched) {
    long long start = cpu_ns();
    int prior = atomic_load(&held);
    if (enforced && prior + pages > 4) {
        measure("mapping_cap_refused", owner, start, pages, 0, 0, 0, 0);
        return 0;
    }
    size_t total = (size_t)(pages + 2) * page_bytes;
    volatile unsigned char *area = mmap(NULL, total, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (area == MAP_FAILED) abort();
    volatile unsigned char *accessible = area + page_bytes;
    size_t bytes = (size_t) pages * page_bytes;
    if (mprotect((void *) accessible, bytes, PROT_READ | PROT_WRITE)
        || madvise((void *) accessible, bytes, MADV_NOHUGEPAGE)) abort();
    *mapping = (struct fixture_map){area, total, pages, fixture_tid()};
    if (atomic_fetch_add(&held, pages) != prior) abort();
    mapping_sample("mapping_reserved", owner, mapping, start);
    for (int index = 0; index < touched; ++index) accessible[index * page_bytes] = (unsigned char) owner;
    mapping_sample("mapping_touched", owner, mapping, start);
    return 1;
}

static void release_mapping(struct fixture_map *mapping, int owner) {
    long long start = cpu_ns();
    if (!mapping->area || mapping->owner_thread != fixture_tid()) abort();
    void *area = (void *) mapping->area;
    if (munmap(area, mapping->length)) abort();
    unsigned char in_core = 0;
    errno = 0;
    if (mincore(area, page_bytes, &in_core) != -1 || errno != ENOMEM) abort();
    int previous = atomic_fetch_sub(&held, mapping->pages);
    if (previous < mapping->pages) abort();
    measure("mapping_released", owner, start, mapping->pages, 0, 0, 0, 0);
    mapping->area = NULL;
}
