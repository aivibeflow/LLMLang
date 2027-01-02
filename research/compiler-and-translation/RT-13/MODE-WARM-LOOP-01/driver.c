#define _POSIX_C_SOURCE 200809L
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <time.h>

enum { CASES = 4596, WARM = 500, TIMED = 1000 };
typedef uint32_t (*Entry)(uint32_t, uint32_t, uint32_t, void (*)(uint32_t), uint32_t *);

struct Case {
    uint32_t a, b, enabled, expected_status, expected_slot, expected_count;
    uint32_t expected[2];
};

struct Observation {
    uint32_t status, slot, count, events[2];
};

static struct Case cases[CASES];
static struct Observation result;

static void collect(uint32_t payload) {
    if (result.count < 2)
        result.events[result.count] = payload;
    ++result.count;
}

static void observe(Entry entry, const struct Case *test) {
    result = (struct Observation){.slot = 0xabad1234};
    result.status = entry(test->a, test->b, test->enabled, collect, &result.slot);
}

static uint64_t repeat(Entry entry, unsigned rounds) {
    uint64_t sum = 0;
    for (unsigned round = 0; round < rounds; ++round) {
        for (unsigned index = 0; index < CASES; ++index) {
            observe(entry, &cases[index]);
            sum += result.slot + (uint64_t)result.status * 3 + (uint64_t)result.count * 5;
            sum += (uint64_t)result.events[0] * 7 + (uint64_t)result.events[1] * 11;
        }
    }
    return sum;
}

static int check_oracle(Entry entry, const char *path) {
    FILE *stream = fopen(path, "r");
    if (!stream)
        return 1;
    for (unsigned index = 0; index < CASES; ++index) {
        struct Case *test = &cases[index];
        if (fscanf(stream, "%" SCNu32 " %" SCNu32 " %" SCNu32 " %" SCNu32
                   " %" SCNu32 " %" SCNu32 " %" SCNu32 " %" SCNu32,
                   &test->a, &test->b, &test->enabled, &test->expected_status,
                   &test->expected_slot, &test->expected_count,
                   &test->expected[0], &test->expected[1]) != 8) {
            fclose(stream);
            return 2;
        }
    }
    unsigned extra;
    int tail = fscanf(stream, "%u", &extra);
    fclose(stream);
    if (tail != EOF)
        return 2;

    unsigned differences = 0;
    for (unsigned index = 0; index < CASES; ++index) {
        const struct Case *test = &cases[index];
        observe(entry, test);
        differences += result.status != test->expected_status ||
            result.slot != test->expected_slot || result.count != test->expected_count ||
            result.events[0] != test->expected[0] || result.events[1] != test->expected[1];
    }
    if (differences) {
        printf("mismatch %u\n", differences);
        return 3;
    }
    return 0;
}

static uint64_t nanoseconds(struct timespec time) {
    return (uint64_t)time.tv_sec * UINT64_C(1000000000) + (uint64_t)time.tv_nsec;
}

int bench(Entry entry, const char *path) {
    int check = check_oracle(entry, path);
    if (check)
        return check;
    uint64_t warm = repeat(entry, WARM);
    struct timespec start, end;
    if (clock_gettime(CLOCK_MONOTONIC_RAW, &start))
        return 4;
    uint64_t timed = repeat(entry, TIMED);
    if (clock_gettime(CLOCK_MONOTONIC_RAW, &end))
        return 4;
    printf("warm %" PRIu64 " %" PRIu64 " %" PRIu64 "\n",
           nanoseconds(end) - nanoseconds(start), warm, timed);
    return 0;
}
