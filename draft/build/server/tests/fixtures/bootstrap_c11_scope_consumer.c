#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

extern bool bootstrap_scope_tail(uint8_t *kinds, size_t length, size_t *start,
                                 size_t *end, uint8_t *closer, size_t *index,
                                 uint8_t kind);

int main(void) {
    size_t length, start, end, index;
    unsigned int closer, kind;
    while (scanf("%zu %zu %zu %u %zu %u", &length, &start, &end,
                 &closer, &index, &kind) == 6) {
        uint8_t kinds[256], original[256];
        for (size_t i = 0; i < sizeof kinds; ++i) {
            kinds[i] = (uint8_t)(i % 251 + 1);
        }
        memcpy(original, kinds, sizeof kinds);
        size_t previous_start = start, previous_end = end, previous_index = index;
        uint8_t block_closer = (uint8_t)closer;
        if (!bootstrap_scope_tail(kinds, length, &start, &end, &block_closer,
                                  &index, (uint8_t)kind)) {
            if (memcmp(kinds, original, sizeof kinds) != 0 || start != previous_start ||
                end != previous_end || index != previous_index || block_closer != closer) {
                return 3;
            }
            puts("refused");
            continue;
        }
        printf("%zu %zu %u %zu ", start, end, (unsigned int)block_closer, index);
        for (size_t i = 0; i < sizeof kinds; ++i) {
            printf("%02x", (unsigned int)kinds[i]);
        }
        putchar('\n');
    }
    return ferror(stdin) || ferror(stdout);
}
