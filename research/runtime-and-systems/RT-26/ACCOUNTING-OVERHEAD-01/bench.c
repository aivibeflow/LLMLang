#define _GNU_SOURCE
#include <arpa/inet.h>
#include <errno.h>
#include <fcntl.h>
#include <inttypes.h>
#include <linux/perf_event.h>
#include <pthread.h>
#include <sched.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/resource.h>
#include <sys/socket.h>
#include <sys/syscall.h>
#include <time.h>
#include <unistd.h>

enum { CPU, MEMORY, FILE_IO, NETWORK, SWITCHES, COUNTERS, COMBINED };
enum { OFF, METRICS, LIMITS };
enum { WRITE, TCP, FAULTS }; /* Resource-specific alternate operation. */

typedef struct {
    int resource, mode, size, rounds, workers, depth, variant;
    int cpus[64], input;
    pthread_mutex_t lock;
    pthread_barrier_t ready, done;
    uint64_t cap, held[8], spent[8], peak, live;
} Config;

typedef struct {
    uint64_t total, admit, settle;
    bool accepted;
} Sample;

typedef struct {
    Config *cfg;
    int index, tx, rx;
    uint64_t charge, checksum, timing_cpu, completed, first_ns, last_ns;
    uint64_t dispatch[2], combined_cpu, combined_faults;
    Sample *samples;
} Worker;

static void ensure(bool ok, const char *what) {
    if (!ok) {
        fprintf(stderr, "%s: %s\n", what, strerror(errno));
        exit(2);
    }
}

static uint64_t clock_ns(clockid_t clock) {
    struct timespec ts;
    ensure(clock_gettime(clock, &ts) == 0, "clock_gettime");
    return (uint64_t)ts.tv_sec * 1000000000 + (uint64_t)ts.tv_nsec;
}

static uint64_t faults(void) {
    struct rusage usage;
    ensure(getrusage(RUSAGE_THREAD, &usage) == 0, "getrusage");
    return (uint64_t)usage.ru_minflt;
}

static uint64_t upper(const Config *c) {
    if (c->resource == MEMORY || c->resource == FILE_IO || c->resource == NETWORK || c->resource == COMBINED)
        return (uint64_t)c->size;
    return 1;
}

static bool reserve(Config *c, uint64_t amount) {
    bool allowed = true;
    pthread_mutex_lock(&c->lock);
    for (int level = 0; level < c->depth; ++level) {
        if (c->spent[level] + c->held[level] + amount > c->cap)
            allowed = false;
    }
    if (allowed) {
        for (int level = 0; level < c->depth; ++level)
            c->held[level] += amount;
    }
    pthread_mutex_unlock(&c->lock);
    return allowed;
}

static bool threshold_allows(Config *c) {
    pthread_mutex_lock(&c->lock);
    bool allowed = c->spent[0] < c->cap;
    pthread_mutex_unlock(&c->lock);
    return allowed;
}

static void settle(Config *c, uint64_t maximum, uint64_t actual) {
    pthread_mutex_lock(&c->lock);
    for (int level = 0; level < c->depth; ++level) {
        ensure(c->held[level] >= maximum, "reservation accounted");
        c->held[level] -= maximum;
        c->spent[level] += actual;
        if (maximum)
            ensure(c->spent[level] + c->held[level] <= c->cap, "strict cap");
    }
    pthread_mutex_unlock(&c->lock);
}

static void register_live(Config *c, uint64_t amount, bool acquired) {
    pthread_mutex_lock(&c->lock);
    if (acquired) {
        c->live += amount;
        if (c->live > c->peak)
            c->peak = c->live;
        if (c->mode == LIMITS)
            ensure(c->live <= (uint64_t)c->workers * upper(c), "live byte limit");
    } else {
        ensure(c->live >= amount, "release live bytes");
        c->live -= amount;
    }
    pthread_mutex_unlock(&c->lock);
}

static void endpoints(Worker *w) {
    struct sockaddr_in address = {.sin_family = AF_INET, .sin_addr.s_addr = htonl(INADDR_LOOPBACK)};
    socklen_t length = sizeof(address);
    int kind = w->cfg->variant == TCP ? SOCK_STREAM : SOCK_DGRAM;
    int listener = socket(AF_INET, kind | SOCK_CLOEXEC, 0);
    ensure(listener >= 0, "socket listener");
    ensure(bind(listener, (struct sockaddr *)&address, length) == 0, "bind loopback");
    ensure(getsockname(listener, (struct sockaddr *)&address, &length) == 0, "getsockname");
    if (kind == SOCK_STREAM)
        ensure(listen(listener, 1) == 0, "listen");
    w->tx = socket(AF_INET, kind | SOCK_CLOEXEC, 0);
    ensure(w->tx >= 0, "socket sender");
    ensure(connect(w->tx, (struct sockaddr *)&address, length) == 0, "connect loopback");
    if (kind == SOCK_STREAM) {
        w->rx = accept4(listener, NULL, NULL, SOCK_CLOEXEC);
        ensure(w->rx >= 0, "accept");
        close(listener);
    } else {
        w->rx = listener;
    }
}

static uint64_t operation(Worker *w, unsigned char *buffer, int index) {
    Config *c = w->cfg;
    size_t size = (size_t)c->size;
    uint64_t result = upper(c);
    switch (c->resource) {
    case CPU: {
        uint64_t value = w->checksum + (uint64_t)index + 1;
        for (size_t i = 0; i < size; ++i)
            value = (value ^ (value >> 11)) * UINT64_C(11400714819323198549) + i;
        w->checksum = value;
        break;
    }
    case MEMORY: {
        unsigned char *owned = malloc(size);
        ensure(owned != NULL, "malloc");
        if (c->mode != OFF)
            register_live(c, size, true);
        memset(owned, 0x5a, size);
        __asm__ volatile ("" : : "r"(owned) : "memory");
        w->checksum += owned[(size_t)index % size];
        free(owned);
        if (c->mode != OFF)
            register_live(c, size, false);
        break;
    }
    case FILE_IO: {
        off_t offset = (off_t)w->index * (off_t)c->size * 2;
        if (c->variant == WRITE) {
            ensure(pwrite(c->input, buffer, size, offset) == (ssize_t)size, "pwrite");
            w->checksum += buffer[0];
        } else {
            ensure(pread(c->input, buffer, size, offset) == (ssize_t)size, "pread");
            w->checksum += buffer[(size_t)index % size];
        }
        break;
    }
    case NETWORK: {
        ensure(send(w->tx, buffer, size, MSG_NOSIGNAL) == (ssize_t)size, "send");
        int flags = c->variant == TCP ? MSG_WAITALL : 0;
        ensure(recv(w->rx, buffer, size, flags) == (ssize_t)size, "recv");
        w->checksum += buffer[(size_t)index % size];
        break;
    }
    case SWITCHES:
        /* Two synthetic continuations. This does not switch native stacks. */
        w->dispatch[(unsigned)index % 2]++;
        for (size_t i = 0; i < size; ++i)
            w->checksum = (w->checksum ^ i) * UINT64_C(6364136223846793005) + 1;
        break;
    case COMBINED: {
        uint64_t start_cpu = 0, start_faults = 0;
        if (c->mode != OFF) {
            start_cpu = clock_ns(CLOCK_THREAD_CPUTIME_ID);
            start_faults = faults();
        }
        unsigned char *owned = malloc(size);
        ensure(owned != NULL, "combined malloc");
        if (c->mode != OFF)
            register_live(c, size, true);
        off_t offset = (off_t)w->index * (off_t)c->size * 2;
        ensure(pread(c->input, owned, size, offset) == (ssize_t)size, "combined read");
        ensure(madvise(buffer, size, MADV_DONTNEED) == 0, "combined madvise");
        uint64_t value = owned[0];
        for (size_t i = 0; i < 512; ++i)
            value = (value ^ (value >> 11)) * UINT64_C(11400714819323198549) + i;
        memcpy(buffer, owned, size);
        ensure(send(w->tx, buffer, size, MSG_NOSIGNAL) == (ssize_t)size, "combined send");
        ensure(recv(w->rx, buffer, size, 0) == (ssize_t)size, "combined recv");
        w->checksum += value + buffer[(size_t)index % size];
        free(owned);
        if (c->mode != OFF) {
            register_live(c, size, false);
            w->combined_faults += faults() - start_faults;
            w->combined_cpu += clock_ns(CLOCK_THREAD_CPUTIME_ID) - start_cpu;
        }
        w->dispatch[(unsigned)index % 2]++;
        break;
    }
    case COUNTERS:
        ensure(madvise(buffer, size, MADV_DONTNEED) == 0, "madvise");
        for (size_t i = 0; i < size; i += 4096)
            ((volatile unsigned char *)buffer)[i] = 0x5a;
        w->checksum += buffer[0];
        break;
    default:
        ensure(false, "resource");
    }
    return result;
}

static void *worker(void *arg) {
    Worker *w = arg;
    Config *c = w->cfg;
    cpu_set_t cpus;
    CPU_ZERO(&cpus);
    CPU_SET(c->cpus[w->index], &cpus);
    ensure(pthread_setaffinity_np(pthread_self(), sizeof(cpus), &cpus) == 0, "worker affinity");
    size_t buffer_size = (size_t)c->size < 4096 ? 4096 : (size_t)c->size;
    unsigned char *buffer = mmap(NULL, buffer_size, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    ensure(buffer != MAP_FAILED, "buffer");
    memset(buffer, 0x5a, buffer_size);
    if (c->resource == NETWORK || c->resource == COMBINED)
        endpoints(w);

    for (int i = 0; i < 16; ++i)
        operation(w, buffer, i);
    w->checksum = 0;
    w->dispatch[0] = w->dispatch[1] = 0;
    w->combined_cpu = w->combined_faults = 0;

    pthread_barrier_wait(&c->ready);
    w->first_ns = clock_ns(CLOCK_MONOTONIC_RAW);
    uint64_t start_cpu = clock_ns(CLOCK_THREAD_CPUTIME_ID);
    bool measured = c->resource == CPU || c->resource == COUNTERS;
    for (int i = 0; i < c->rounds; ++i) {
        Sample *s = &w->samples[i];
        uint64_t begin = clock_ns(CLOCK_MONOTONIC_RAW);
        uint64_t limit_amount = measured ? 0 : upper(c);
        s->accepted = c->mode != LIMITS || (measured ? threshold_allows(c) : reserve(c, limit_amount));
        uint64_t admitted = clock_ns(CLOCK_MONOTONIC_RAW);
        s->admit = admitted - begin;
        if (s->accepted) {
            uint64_t before = 0, actual;
            if (c->mode != OFF && measured)
                before = c->resource == CPU ? clock_ns(CLOCK_THREAD_CPUTIME_ID) : faults();
            actual = operation(w, buffer, i);
            if (c->mode != OFF && measured)
                actual = (c->resource == CPU ? clock_ns(CLOCK_THREAD_CPUTIME_ID) : faults()) - before;
            uint64_t finish_work = clock_ns(CLOCK_MONOTONIC_RAW);
            if (c->mode != OFF)
                w->charge += actual;
            if (c->mode == LIMITS)
                settle(c, limit_amount, actual);
            uint64_t end = clock_ns(CLOCK_MONOTONIC_RAW);
            s->settle = end - finish_work;
            s->total = end - begin;
            ++w->completed;
        } else {
            s->total = s->admit;
        }
    }
    w->timing_cpu = clock_ns(CLOCK_THREAD_CPUTIME_ID) - start_cpu;
    w->last_ns = clock_ns(CLOCK_MONOTONIC_RAW);
    pthread_barrier_wait(&c->done);

    if (c->resource == NETWORK || c->resource == COMBINED) {
        close(w->rx);
        close(w->tx);
    }
    munmap(buffer, buffer_size);
    return NULL;
}

static void capabilities(void) {
    const int types[] = {PERF_TYPE_HARDWARE, PERF_TYPE_HARDWARE, PERF_TYPE_HARDWARE,
                         PERF_TYPE_HARDWARE, PERF_TYPE_SOFTWARE, PERF_TYPE_SOFTWARE};
    const int ids[] = {PERF_COUNT_HW_CPU_CYCLES, PERF_COUNT_HW_INSTRUCTIONS,
                      PERF_COUNT_HW_CACHE_MISSES, PERF_COUNT_HW_BRANCH_MISSES,
                      PERF_COUNT_SW_PAGE_FAULTS, PERF_COUNT_SW_CONTEXT_SWITCHES};
    const char *names[] = {"cycles", "instructions", "cache_misses", "branch_misses",
                           "page_faults", "context_switches"};
    for (size_t i = 0; i < sizeof(ids) / sizeof(*ids); ++i) {
        struct perf_event_attr attr = {.size = sizeof(attr), .type = (__u32)types[i],
            .config = (__u64)ids[i], .exclude_kernel = 1, .exclude_hv = 1};
        int fd = (int)syscall(SYS_perf_event_open, &attr, 0, -1, -1, PERF_FLAG_FD_CLOEXEC);
        printf("%s %d\n", names[i], fd < 0 ? errno : 0);
        if (fd >= 0)
            close(fd);
    }
}

int main(int argc, char **argv) {
    if (argc == 2 && strcmp(argv[1], "probe") == 0) {
        capabilities();
        return 0;
    }
    ensure(argc == 10, "args: resource mode size rounds workers depth variant cap path");
    Config c = {.resource = atoi(argv[1]), .mode = atoi(argv[2]), .size = atoi(argv[3]),
                .rounds = atoi(argv[4]), .workers = atoi(argv[5]), .depth = atoi(argv[6]),
                .variant = atoi(argv[7]), .input = -1,
                .cap = strtoull(argv[8], NULL, 10), .lock = PTHREAD_MUTEX_INITIALIZER};
    ensure(c.workers >= 1 && c.workers <= 64 && c.depth >= 1 && c.depth <= 8, "shape");
    cpu_set_t available;
    ensure(sched_getaffinity(0, sizeof(available), &available) == 0, "affinity");
    int found = 0;
    for (int cpu = 0; cpu < CPU_SETSIZE && found < c.workers; ++cpu)
        if (CPU_ISSET(cpu, &available))
            c.cpus[found++] = cpu;
    ensure(found == c.workers, "worker count");

    if (c.resource == FILE_IO || c.resource == COMBINED) {
        c.input = open(argv[9], O_RDWR | O_CLOEXEC);
        ensure(c.input >= 0, "open benchmark file");
    }
    ensure(pthread_barrier_init(&c.ready, NULL, (unsigned)c.workers + 1) == 0, "ready barrier");
    ensure(pthread_barrier_init(&c.done, NULL, (unsigned)c.workers + 1) == 0, "done barrier");
    Worker workers[64] = {0};
    pthread_t threads[64];
    for (int i = 0; i < c.workers; ++i) {
        workers[i].cfg = &c;
        workers[i].index = i;
        workers[i].samples = calloc((size_t)c.rounds, sizeof(Sample));
        ensure(workers[i].samples != NULL, "samples");
        ensure(pthread_create(&threads[i], NULL, worker, &workers[i]) == 0, "pthread_create");
    }
    pthread_barrier_wait(&c.ready);
    pthread_barrier_wait(&c.done);
    uint64_t first_ns = UINT64_MAX, last_ns = 0;
    uint64_t cpu = 0, charges = 0, completed = 0, checksum = 0, combined_cpu = 0, combined_faults = 0;
    for (int i = 0; i < c.workers; ++i) {
        Worker *w = &workers[i];
        pthread_join(threads[i], NULL);
        if (w->first_ns < first_ns)
            first_ns = w->first_ns;
        if (w->last_ns > last_ns)
            last_ns = w->last_ns;
        cpu += w->timing_cpu;
        charges += w->charge;
        completed += w->completed;
        checksum += w->checksum;
        combined_cpu += w->combined_cpu;
        combined_faults += w->combined_faults;
        if (c.resource == SWITCHES || c.resource == COMBINED)
            ensure(w->dispatch[0] + w->dispatch[1] == w->completed, "dispatch count");
        for (int j = 0; j < c.rounds; ++j) {
            Sample *s = &w->samples[j];
            printf("%d,%" PRIu64 ",%" PRIu64 ",%" PRIu64 "\n", s->accepted, s->total, s->admit, s->settle);
        }
        free(w->samples);
    }
    ensure(c.live == 0, "live occupancy settles");
    for (int level = 0; level < c.depth; ++level) {
        ensure(c.held[level] == 0, "holds settle");
        if (c.mode == LIMITS)
            ensure(c.spent[level] == charges, "ledger matches charges");
    }
    if (c.mode != OFF && c.resource != CPU && c.resource != COUNTERS)
        ensure(charges == completed * upper(&c), "known progress");
    if (c.resource != CPU && c.resource != SWITCHES && c.resource != COMBINED)
        ensure(checksum == completed * 0x5a, "useful output");
    printf("result,%" PRIu64 ",%" PRIu64 ",%" PRIu64 ",%" PRIu64 ",%" PRIu64 ",%" PRIu64 ",%" PRIu64 ",%" PRIu64 "\n",
           last_ns - first_ns, cpu, charges, completed, c.peak, checksum, combined_cpu, combined_faults);
    if (c.input >= 0)
        close(c.input);
    pthread_barrier_destroy(&c.ready);
    pthread_barrier_destroy(&c.done);
    return 0;
}
