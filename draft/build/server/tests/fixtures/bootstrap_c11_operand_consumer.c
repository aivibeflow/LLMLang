#include <limits.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

extern bool bootstrap_scalar_step(const uint8_t *instruction, uint8_t *kinds,
                                  size_t count, uint8_t arity, bool guards,
                                  size_t *start, size_t *end, uint8_t *closer,
                                  size_t *index);
extern bool bootstrap_frame_span(const uint8_t *, size_t, int32_t, int32_t *);
extern bool bootstrap_capacity_i32(int32_t, int32_t, int32_t *);

static int validate_fixture(const uint8_t *frame, size_t length) {
    int32_t lower, upper, span;
    if (length > INT32_MAX ||
        !bootstrap_capacity_i32(9, (int32_t)length, &lower) ||
        !bootstrap_capacity_i32((int32_t)length, 1284, &upper) ||
        lower != 1 || upper != 1) {
        return 0;
    }
    bool guards = frame[2] == 'X';
    if (frame[0] != 'L' || frame[1] != 'S' || (frame[2] != '1' && !guards) ||
        frame[3] > 2) {
        return 0;
    }
    size_t count = (length - 4) / 5;
    if (!bootstrap_frame_span(frame, length, (int32_t)count, &span) || span != 1) {
        return 0;
    }
    uint8_t kinds[256] = {0};
    uint8_t closer = 0;
    size_t start = 0, end = 0, index = 0;
    while (index < count) {
        uint8_t old_kinds[256];
        memcpy(old_kinds, kinds, sizeof kinds);
        size_t old_start = start, old_end = end, old_index = index;
        uint8_t old_closer = closer;
        if (!bootstrap_scalar_step(frame + 4 + 5 * index, kinds, count,
                                   frame[3], guards, &start, &end, &closer, &index)) {
            if (memcmp(old_kinds, kinds, sizeof kinds) != 0 || start != old_start ||
                end != old_end || closer != old_closer || index != old_index) {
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
    while (scanf("%zu", &length) == 1) {
        if (length > sizeof frame) {
            return 2;
        }
        for (size_t i = 0; i < length; ++i) {
            unsigned int byte;
            if (scanf("%u", &byte) != 1 || byte > UINT8_MAX) {
                return 2;
            }
            frame[i] = (uint8_t)byte;
        }
        int valid = validate_fixture(frame, length);
        if (valid < 0) {
            return 3;
        }
        printf("%d\n", valid);
    }
    return ferror(stdin) || ferror(stdout);
}
