#include <limits.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

extern bool bootstrap_scalar_step(const uint8_t *instruction, uint8_t *kinds,
                                  bool *mutable, size_t count, uint8_t arity,
                                  uint8_t profile, uint8_t callee_arity,
                                  size_t *start, size_t *end,
                                  uint8_t *closer, size_t *index, bool *saw_exit);
extern bool bootstrap_frame_span(const uint8_t *, size_t, int32_t, int32_t *);
extern bool bootstrap_capacity_i32(int32_t, int32_t, int32_t *);

extern bool bootstrap_frame_validate(const uint8_t *, size_t, uint8_t);

/* Compare the generated entry and separately inspect rejected step state. */
static int validate_fixture(const uint8_t *frame, size_t length, uint8_t callee_arity) {
    int32_t lower, upper, span;
    if (length > INT32_MAX ||
        !bootstrap_capacity_i32(9, (int32_t)length, &lower) ||
        !bootstrap_capacity_i32((int32_t)length, 1284, &upper) ||
        lower != 1 || upper != 1) {
        return 0;
    }
    uint8_t profile;
    switch (frame[2]) {
    case '1': profile = 0; break;
    case 'X': profile = 1; break;
    case 'L': profile = 2; break;
    case 'B': profile = 3; break;
    case 'W': profile = 4; break;
    case 'R': profile = 5; break;
    default: return 0;
    }
    if (frame[0] != 'L' || frame[1] != 'S' || frame[3] > 2 || (profile == 5 && frame[3] != 2)) {
        return 0;
    }
    size_t count = (length - 4) / 5;
    if (!bootstrap_frame_span(frame, length, (int32_t)count, &span) || span != 1) {
        return 0;
    }
    uint8_t kinds[256] = {0};
    bool mutable[256] = {false};
    bool saw_exit = false;
    uint8_t closer = 0;
    size_t start = 0, end = 0, index = 0;
    while (index < count) {
        uint8_t old_kinds[256];
        bool old_mutable[256], old_exit = saw_exit;
        memcpy(old_kinds, kinds, sizeof kinds);
        memcpy(old_mutable, mutable, sizeof mutable);
        size_t old_start = start, old_end = end, old_index = index;
        uint8_t old_closer = closer;
        if (!bootstrap_scalar_step(frame + 4 + 5 * index, kinds, mutable, count,
                                   frame[3], profile, callee_arity, &start, &end, &closer, &index, &saw_exit)) {
            if (memcmp(old_kinds, kinds, sizeof kinds) != 0 ||
                memcmp(old_mutable, mutable, sizeof mutable) != 0 || saw_exit != old_exit ||
                start != old_start || end != old_end || closer != old_closer || index != old_index) {
                return -1;
            }
            return 0;
        }
    }
    return kinds[count - 1] == 'i';
}

int main(void) {
    uint8_t frame[1285];
    size_t length;
    unsigned int callee;
    while (scanf("%zu %u", &length, &callee) == 2) {
        if (length > sizeof frame || callee > UINT8_MAX) {
            return 2;
        }
        for (size_t i = 0; i < length; ++i) {
            unsigned int byte;
            if (scanf("%u", &byte) != 1 || byte > UINT8_MAX) {
                return 2;
            }
            frame[i] = (uint8_t)byte;
        }
        bool valid = bootstrap_frame_validate(frame, length, (uint8_t)callee);
        if (validate_fixture(frame, length, (uint8_t)callee) != (int)valid) {
            return 3;
        }
        printf("%d\n", valid);
    }
    return ferror(stdin) || ferror(stdout);
}
