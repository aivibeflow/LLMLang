#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <inttypes.h>
#include <pthread.h>
#include <sched.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/resource.h>
#include <time.h>

enum { MAX_WORKERS = 8, BATCH = 4096, WARM = 4, ROUNDS = 64, TOUCH_STRIDE = 4096 };
static const size_t small_sizes[] = {16, 32, 64, 128, 256, 512};
static const size_t mixed_sizes[] = {64, 256, 1024, 4096, 8192, 16384};
enum { SIZE_COUNT = sizeof small_sizes / sizeof *small_sizes };

static unsigned workers;
static bool handoff;
static const size_t *sizes;
static pthread_barrier_t control, batch;
static unsigned char *objects[MAX_WORKERS][BATCH];

typedef struct {
    unsigned id;
    unsigned cpu;
    uint64_t live_payload_bytes;
    uint64_t alloc_touch_ns;
    uint64_t end_ns;
} Worker;

static void verify(bool ok, unsigned line) {
    if (!ok) {
        fprintf(stderr, "fixture assertion failed at line %u\n", line);
        abort();
    }
}

#define require(condition) verify((condition), __LINE__)

static void rendezvous(pthread_barrier_t *barrier) {
    int result = pthread_barrier_wait(barrier);
    require(result == 0 || result == PTHREAD_BARRIER_SERIAL_THREAD);
}

static uint64_t now_ns(void) {
    struct timespec now;
    require(clock_gettime(CLOCK_MONOTONIC, &now) == 0);
    return (uint64_t)now.tv_sec * UINT64_C(1000000000) + (uint64_t)now.tv_nsec;
}

static uint64_t read_kib(const char *path, const char *format) {
    FILE *status = fopen(path, "r");
    require(status != NULL);
    char line[256];
    uint64_t rss = 0;
    while (fgets(line, sizeof line, status)) {
        if (sscanf(line, format, &rss) == 1) {
            break;
        }
    }
    require(fclose(status) == 0 && rss > 0);
    return rss;
}

static uint64_t rss_kib(void) {
    return read_kib("/proc/self/smaps_rollup", "Rss: %" SCNu64 " kB");
}

static size_t size_for(unsigned owner, unsigned round, unsigned index) {
    return sizes[(index + round + owner) % SIZE_COUNT];
}

/* A producer touches a byte each stride and the trailing byte. The consumer
   knows the producer, round and index, so it can verify before freeing. */
static uint64_t allocate(unsigned owner, unsigned round) {
    uint64_t bytes = 0;
    for (unsigned index = 0; index < BATCH; ++index) {
        size_t size = size_for(owner, round, index);
        unsigned char *object = malloc(size);
        require(object != NULL);
        unsigned char pattern = (unsigned char)(owner + round + index);
        for (size_t offset = 0; offset < size - 1; offset += TOUCH_STRIDE) {
            object[offset] = pattern;
        }
        object[size - 1] = (unsigned char)(pattern ^ 0xa5);
        objects[owner][index] = object;
        bytes += size;
    }
    return bytes;
}

static void release(unsigned owner, unsigned round) {
    for (unsigned i = 0; i < BATCH; ++i) {
        unsigned index = (i * 17 + round) % BATCH;
        size_t size = size_for(owner, round, index);
        unsigned char *object = objects[owner][index];
        unsigned char pattern = (unsigned char)(owner + round + index);
        for (size_t offset = 0; offset < size - 1; offset += TOUCH_STRIDE) {
            require(object[offset] == pattern);
        }
        require(object[size - 1] == (unsigned char)(pattern ^ 0xa5));
        free(object);
    }
}

static void *work(void *context) {
    Worker *worker = context;
    unsigned id = worker->id;
    unsigned source = handoff ? (id + workers - 1) % workers : id;
    cpu_set_t pin;
    CPU_ZERO(&pin);
    CPU_SET(worker->cpu, &pin);
    require(pthread_setaffinity_np(pthread_self(), sizeof pin, &pin) == 0);

    worker->live_payload_bytes = allocate(id, 0);
    rendezvous(&control);  /* All objects are held for the live RSS sample. */
    rendezvous(&control);
    release(source, 0);
    rendezvous(&batch);    /* Release completes before slots can be overwritten. */
    for (unsigned round = 1; round <= WARM; ++round) {
        allocate(id, round);
        rendezvous(&batch);
        release(source, round);
        rendezvous(&batch);
    }

    rendezvous(&control);  /* All workers have warmed up. */
    rendezvous(&control);  /* Timed start. */
    uint64_t alloc_touch_ns = 0;
    for (unsigned round = WARM + 1; round <= WARM + ROUNDS; ++round) {
        uint64_t start = now_ns();
        allocate(id, round);
        alloc_touch_ns += now_ns() - start;
        rendezvous(&batch);
        release(source, round);
        rendezvous(&batch);
    }
    worker->end_ns = now_ns();
    worker->alloc_touch_ns = alloc_touch_ns;
    rendezvous(&control);  /* Publish timestamps and keep workers alive. */
    rendezvous(&control);  /* Exit after the post-free sample. */
    return NULL;
}

int main(int argc, char **argv) {
    require(argc >= 5 && argc <= 4 + MAX_WORKERS);
    require(strcmp(argv[1], "small") == 0 || strcmp(argv[1], "mixed") == 0);
    sizes = strcmp(argv[1], "small") == 0 ? small_sizes : mixed_sizes;
    require(strcmp(argv[2], "local") == 0 || strcmp(argv[2], "handoff") == 0);
    handoff = strcmp(argv[2], "handoff") == 0;
    workers = (unsigned)strtoul(argv[3], NULL, 10);
    require(workers == (unsigned)argc - 4 && (!handoff || workers > 1));

    Dl_info alloc, drop;
    require(dladdr((void *)malloc, &alloc) && dladdr((void *)free, &drop));
    require(alloc.dli_fbase == drop.dli_fbase);
    puts(alloc.dli_fname);
    int (*per_cpu_active)(void) = dlsym(RTLD_DEFAULT, "llmlang_tcmalloc_per_cpu_caches");
    uint64_t startup_rss = rss_kib();

    pthread_t handles[MAX_WORKERS];
    Worker states[MAX_WORKERS] = {0};
    require(pthread_barrier_init(&control, NULL, workers + 1) == 0);
    require(pthread_barrier_init(&batch, NULL, workers) == 0);
    for (unsigned id = 0; id < workers; ++id) {
        unsigned cpu = (unsigned)strtoul(argv[4 + id], NULL, 10);
        require(cpu < CPU_SETSIZE);
        states[id] = (Worker){.id = id, .cpu = cpu};
        require(pthread_create(&handles[id], NULL, work, &states[id]) == 0);
    }

    rendezvous(&control);
    uint64_t live_rss = rss_kib();
    rendezvous(&control);
    rendezvous(&control);
    int per_cpu = per_cpu_active ? per_cpu_active() : -1;

    struct rusage before, after;
    require(getrusage(RUSAGE_SELF, &before) == 0);
    uint64_t start = now_ns();
    rendezvous(&control);
    rendezvous(&control);
    require(getrusage(RUSAGE_SELF, &after) == 0);
    uint64_t end = start, alloc_touch_ns = 0, live_payload = 0;
    for (unsigned id = 0; id < workers; ++id) {
        if (states[id].end_ns > end) {
            end = states[id].end_ns;
        }
        alloc_touch_ns += states[id].alloc_touch_ns;
        live_payload += states[id].live_payload_bytes;
    }

    struct timespec pause = {.tv_nsec = 50000000};
    while (nanosleep(&pause, &pause) != 0) {
        require(errno == EINTR);
    }
    uint64_t held_threads_rss = rss_kib();
    rendezvous(&control);
    for (unsigned id = 0; id < workers; ++id) {
        require(pthread_join(handles[id], NULL) == 0);
    }
    uint64_t joined_rss = rss_kib();
    uint64_t peak_rss = read_kib("/proc/self/status", "VmHWM: %" SCNu64 " kB");
    require(pthread_barrier_destroy(&control) == 0);
    require(pthread_barrier_destroy(&batch) == 0);
    printf("{\"ops\":%u,\"elapsed_ns\":%" PRIu64 ",\"alloc_touch_ns\":%" PRIu64
           ",\"startup_rss_kib\":%" PRIu64 ",\"live_rss_kib\":%" PRIu64
           ",\"post_free_rss_kib\":%" PRIu64 ",\"after_join_rss_kib\":%" PRIu64
           ",\"peak_rss_kib\":%" PRIu64 ",\"live_payload_bytes\":%" PRIu64
           ",\"minor_faults\":%ld,\"major_faults\":%ld"
           ",\"per_cpu_caches\":%d}\n",
           workers * BATCH * ROUNDS, end - start, alloc_touch_ns, startup_rss, live_rss,
           held_threads_rss, joined_rss, peak_rss, live_payload,
           after.ru_minflt - before.ru_minflt, after.ru_majflt - before.ru_majflt, per_cpu);
}
