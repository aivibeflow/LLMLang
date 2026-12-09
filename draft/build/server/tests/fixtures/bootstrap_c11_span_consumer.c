#include <inttypes.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>

extern bool bootstrap_frame_span(const uint8_t *input, size_t length,
                                 int32_t count, int32_t *out);

int main(void) {
    uint8_t storage[1285];
    for (size_t i = 0; i < sizeof storage; ++i) {
        storage[i] = (uint8_t)i;
    }
    size_t length;
    int32_t count;
    while (scanf("%zu %" SCNd32, &length, &count) == 2) {
        if (length > sizeof storage) {
            return 2;
        }
        int32_t output = INT32_MIN;
        const uint8_t *input = length == 0 ? NULL : storage;
        if (bootstrap_frame_span(input, length, count, &output)) {
            printf("ok:%" PRId32 "\n", output);
        } else {
            if (output != INT32_MIN) {
                return 3;
            }
            puts("overflow");
        }
    }
    return ferror(stdin) || ferror(stdout);
}
