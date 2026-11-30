#define _POSIX_C_SOURCE 200809L
#include <assert.h>
#include <inttypes.h>
#include <pthread.h>
#include <stdbool.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

/* Fixed tree: root -> group -> nested leaf; root -> direct leaf. */
enum { ROOT, GROUP, NESTED, DIRECT, NODE_COUNT };
enum { MAX_WORKERS = 64, LANE_BITS = 16 };
static const unsigned limits[NODE_COUNT] = {5, 4, 4, 4};
static const unsigned paths[] = {0x7, 0x9};

typedef struct {
    bool packed;
    _Atomic uint64_t word;
    pthread_mutex_t mutex;
    uint64_t guarded;
} Ledger;

typedef struct {
    Ledger *ledger;
    pthread_barrier_t *start;
    unsigned id;
    unsigned attempts;
    bool spend;
    unsigned granted;
    unsigned charged[2];
    uint64_t retries;
    uint64_t end_ns;
} Worker;

static void require(int error) {
    if (error != 0) {
        fprintf(stderr, "pthread error: %s\n", strerror(error));
        exit(EXIT_FAILURE);
    }
}

static uint64_t now_ns(void) {
    struct timespec time;
    if (clock_gettime(CLOCK_MONOTONIC, &time) != 0) {
        perror("clock_gettime");
        exit(EXIT_FAILURE);
    }
    return (uint64_t)time.tv_sec * UINT64_C(1000000000) + (uint64_t)time.tv_nsec;
}

static unsigned charge(uint64_t word, unsigned node) {
    return (unsigned)((word >> (LANE_BITS * node)) & UINT16_MAX);
}

/* Positive deltas reserve, negative deltas return unused credit. The caller
   owns a valid reservation for every refund. Zero refunds need no update. */
static bool proposed(uint64_t old, unsigned path, int delta, uint64_t *next) {
    *next = old;
    for (unsigned node = 0; node < NODE_COUNT; ++node) {
        if (!(path & (1u << node))) {
            continue;
        }
        unsigned shift = LANE_BITS * node;
        int updated = (int)charge(old, node) + delta;
        if (updated < 0 || (unsigned)updated > limits[node]) {
            return false;
        }
        *next &= ~(UINT64_C(0xffff) << shift);
        *next |= (uint64_t)updated << shift;
    }
    return true;
}

static bool apply(Ledger *ledger, unsigned path, int delta, uint64_t *retries) {
    uint64_t next;
    if (ledger->packed) {
        uint64_t old = atomic_load(&ledger->word);
        while (proposed(old, path, delta, &next)) {
            if (atomic_compare_exchange_strong(&ledger->word, &old, next)) {
                return true;
            }
            ++*retries;
        }
        return false;
    }

    require(pthread_mutex_lock(&ledger->mutex));
    bool accepted = proposed(ledger->guarded, path, delta, &next);
    if (accepted) {
        ledger->guarded = next;
    }
    require(pthread_mutex_unlock(&ledger->mutex));
    return accepted;
}

static uint64_t snapshot(const Ledger *ledger) {
    /* Called exclusively before worker creation or after all joins. */
    return ledger->packed ? atomic_load(&ledger->word) : ledger->guarded;
}

static void await_start(pthread_barrier_t *barrier) {
    int result = pthread_barrier_wait(barrier);
    if (result != PTHREAD_BARRIER_SERIAL_THREAD) {
        require(result);
    }
}

static void *work(void *context) {
    Worker *output = context;
    Worker local = *output;
    Worker *worker = &local;
    await_start(worker->start);  /* Ready. */
    await_start(worker->start);  /* Start. */
    for (unsigned i = 0; i < worker->attempts; ++i) {
        unsigned leaf = (i + worker->id) % 2;
        unsigned amount = 1 + (i % 3 + worker->id) % 3;
        if (apply(worker->ledger, paths[leaf], (int)amount, &worker->retries)) {
            ++worker->granted;
            if (worker->spend) {
                worker->charged[leaf] += amount;
            } else {
                bool refunded = apply(worker->ledger, paths[leaf], -(int)amount,
                                      &worker->retries);
                assert(refunded);
            }
        }
    }
    worker->end_ns = now_ns();
    *output = local;
    return NULL;
}

static void run(Ledger *ledger, unsigned count, unsigned attempts, bool spend) {
    pthread_t threads[MAX_WORKERS];
    Worker workers[MAX_WORKERS];
    pthread_barrier_t barrier;
    require(pthread_barrier_init(&barrier, NULL, count + 1));
    for (unsigned id = 0; id < count; ++id) {
        workers[id] = (Worker){.ledger = ledger, .start = &barrier, .id = id,
                               .attempts = attempts, .spend = spend};
        require(pthread_create(&threads[id], NULL, work, &workers[id]));
    }
    await_start(&barrier);
    uint64_t start = now_ns();
    await_start(&barrier);
    uint64_t end = start;
    uint64_t granted = 0;
    uint64_t retries = 0;
    unsigned nested = 0, direct = 0;
    for (unsigned id = 0; id < count; ++id) {
        require(pthread_join(threads[id], NULL));
        if (workers[id].end_ns > end) {
            end = workers[id].end_ns;
        }
        granted += workers[id].granted;
        retries += workers[id].retries;
        nested += workers[id].charged[0];
        direct += workers[id].charged[1];
    }
    require(pthread_barrier_destroy(&barrier));
    uint64_t final = snapshot(ledger);
    assert(charge(final, ROOT) == nested + direct);
    assert(charge(final, GROUP) == nested);
    assert(charge(final, NESTED) == nested);
    assert(charge(final, DIRECT) == direct);
    for (unsigned node = 0; node < NODE_COUNT; ++node) {
        assert(charge(final, node) <= limits[node]);
    }
    if (spend) {
        assert(nested + direct == limits[ROOT]);
    }
    printf("{\"elapsed_ns\":%" PRIu64 ",\"granted\":%" PRIu64
           ",\"cas_failures\":%" PRIu64 ",\"root_charge\":%u"
           ",\"nested_charge\":%u,\"direct_charge\":%u}\n",
           end - start, granted, retries, nested + direct, nested, direct);
}

static void check_partial_settlement(Ledger *ledger) {
    uint64_t retries = 0;
    assert(apply(ledger, paths[0], 4, &retries));
    assert(!apply(ledger, paths[1], 2, &retries));
    assert(!apply(ledger, paths[0], 1, &retries));
    assert(apply(ledger, paths[0], -3, &retries));  /* One unit stays spent. */
    assert(apply(ledger, paths[1], 4, &retries));
    assert(apply(ledger, paths[1], -4, &retries));  /* Cancel before use. */
    uint64_t final = snapshot(ledger);
    assert(charge(final, ROOT) == 1 && charge(final, GROUP) == 1);
    assert(charge(final, NESTED) == 1 && charge(final, DIRECT) == 0);
    puts("{\"admission\":[true,false,false,true],\"final_charges\":[1,1,1,0]}");
}

static void check_serial_orders(Ledger *ledger) {
    for (unsigned direct_first = 0; direct_first < 2; ++direct_first) {
        uint64_t retries = 0;
        assert(apply(ledger, paths[0], 2, &retries));
        if (direct_first) {
            assert(apply(ledger, paths[1], 1, &retries));
        }
        assert(!apply(ledger, paths[0], 3, &retries));
        if (!direct_first) {
            assert(apply(ledger, paths[1], 1, &retries));
        }
        assert(snapshot(ledger) == UINT64_C(0x0001000200020003));
        atomic_store(&ledger->word, 0);
        ledger->guarded = 0;
    }
    puts("{\"orders_checked\":2,\"nested_granted\":false,\"direct_granted\":true}");
}

static bool reserve_node(_Atomic unsigned *node, unsigned limit, unsigned amount) {
    unsigned old = atomic_load(node);
    while (amount <= limit - old) {
        if (atomic_compare_exchange_strong(node, &old, old + amount)) {
            return true;
        }
    }
    return false;
}

static void check_per_node(void) {
    _Atomic unsigned root = 2, group = 2;
    /* Schedule root-first admission A, then B, then the rest of A.
       Initial state: two units already spent by the nested leaf. */
    assert(reserve_node(&root, limits[ROOT], 3));
    unsigned provisional_root = atomic_load(&root);
    bool direct = reserve_node(&root, limits[ROOT], 1);
    bool nested = reserve_node(&group, limits[GROUP], 3);
    assert(!direct && !nested);
    atomic_fetch_sub(&root, 3);
    assert(atomic_load(&root) == 2 && atomic_load(&group) == 2);
    printf("{\"provisional_root\":%u,\"nested_granted\":false,"
           "\"direct_granted\":false,\"root_after_rollback\":%u}\n",
           provisional_root, atomic_load(&root));
}

int main(int argc, char **argv) {
    Ledger ledger = {0};
    atomic_init(&ledger.word, 0);
    if (argc == 2 && strcmp(argv[1], "capability") == 0) {
        printf("{\"uint64_lock_free\":%s}\n",
               atomic_is_lock_free(&ledger.word) ? "true" : "false");
        return 0;
    }
    if (argc == 2 && strcmp(argv[1], "per-node") == 0) {
        check_per_node();
        return 0;
    }
    if ((argc != 3 && argc != 5) ||
        (strcmp(argv[1], "mutex") != 0 && strcmp(argv[1], "packed") != 0)) {
        return EXIT_FAILURE;
    }
    ledger.packed = strcmp(argv[1], "packed") == 0;
    if (ledger.packed && !atomic_is_lock_free(&ledger.word)) {
        fputs("64-bit atomics are not lock-free on this target\n", stderr);
        return EXIT_FAILURE;
    }
    require(pthread_mutex_init(&ledger.mutex, NULL));
    if (argc == 3 && strcmp(argv[2], "partial") == 0) {
        check_partial_settlement(&ledger);
    } else if (argc == 3 && strcmp(argv[2], "serial-orders") == 0) {
        check_serial_orders(&ledger);
    } else if (argc == 5 && (strcmp(argv[2], "cycle") == 0 || strcmp(argv[2], "spend") == 0)) {
        unsigned count = (unsigned)strtoul(argv[3], NULL, 10);
        unsigned attempts = (unsigned)strtoul(argv[4], NULL, 10);
        if (!count || count > MAX_WORKERS || attempts < 6) {
            return EXIT_FAILURE;
        }
        run(&ledger, count, attempts, strcmp(argv[2], "spend") == 0);
    } else {
        return EXIT_FAILURE;
    }
    require(pthread_mutex_destroy(&ledger.mutex));
}
