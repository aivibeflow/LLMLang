#define _POSIX_C_SOURCE 200809L
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <time.h>

struct Case {
    uint32_t left, right, enabled, status, slot, count, first, second;
};

static uint32_t count;
static uint32_t events[2];

extern uint32_t probe_0(uint32_t, uint32_t, uint32_t, void (*)(uint32_t), uint32_t *);

static void emit(uint32_t value) {
    if (count < 2) {
        events[count] = value;
    }
    ++count;
}

static uint64_t now(void) {
    struct timespec time;
    if (clock_gettime(CLOCK_MONOTONIC, &time) != 0) {
        exit(2);
    }
    return (uint64_t)time.tv_sec * UINT64_C(1000000000) + time.tv_nsec;
}

int main(int argc, char **argv) {
    if (argc != 2) {
        return 1;
    }
    FILE *input = fopen(argv[1], "r");
    if (!input) {
        return 2;
    }
    size_t length = 0;
    if (fscanf(input, "%zu", &length) != 1 || length > 10000) {
        fclose(input);
        return 3;
    }
    struct Case *cases = calloc(length, sizeof(*cases));
    if (!cases) {
        fclose(input);
        return 4;
    }
    for (size_t i = 0; i < length; ++i) {
        struct Case *current = &cases[i];
        if (fscanf(input, "%" SCNu32 " %" SCNu32 " %" SCNu32 " %" SCNu32 " %" SCNu32
                          " %" SCNu32 " %" SCNu32 " %" SCNu32,
                   &current->left, &current->right, &current->enabled, &current->status,
                   &current->slot, &current->count, &current->first, &current->second) != 8) {
            free(cases);
            fclose(input);
            return 5;
        }
    }
    fclose(input);
    uint64_t before = now();
    const unsigned repeats = 8;
    for (unsigned repetition = 0; repetition < repeats; ++repetition) {
        for (size_t i = 0; i < length; ++i) {
            struct Case current = cases[i];
            uint32_t slot = UINT32_C(0xabad1234);
            count = 0;
            uint32_t status = probe_0(current.left, current.right, current.enabled, emit, &slot);
            if (status != current.status || slot != current.slot || count != current.count ||
                (count >= 1 && events[0] != current.first) ||
                (count >= 2 && events[1] != current.second)) {
                fprintf(stderr, "oracle disagreement at input %zu\n", i);
                free(cases);
                return 6;
            }
        }
    }
    uint64_t elapsed = now() - before;
    free(cases);
    printf("{\"checked\":%zu,\"check_wall_ns\":%" PRIu64 "}\n", length * repeats, elapsed);
    return 0;
}
