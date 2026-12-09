#include <inttypes.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>

extern bool bootstrap_read_i32(const uint8_t *input, size_t length,
                               int32_t offset, int32_t *out);

int main(void) {
    uint8_t storage[1285];
    for (size_t i = 0; i < sizeof storage; ++i) {
        storage[i] = (uint8_t)i;
    }
    size_t length;
    int32_t offset;
    while (scanf("%zu %" SCNd32, &length, &offset) == 2) {
        if (length > sizeof storage) {
            return 2;
        }
        int32_t output = INT32_MIN;
        const uint8_t *input = length == 0 ? NULL : storage;
        if (!bootstrap_read_i32(input, length, offset, &output)) {
            return 3;
        }
        printf("ok:%" PRId32 "\n", output);
    }
    return ferror(stdin) || ferror(stdout);
}
