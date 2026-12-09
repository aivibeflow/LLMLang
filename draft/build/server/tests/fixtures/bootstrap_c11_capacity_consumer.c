#include <inttypes.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>

extern bool bootstrap_capacity_i32(int32_t length, int32_t capacity, int32_t *out);

int main(void) {
    int32_t length, capacity;
    while (scanf("%" SCNd32 " %" SCNd32, &length, &capacity) == 2) {
        int32_t result;
        if (!bootstrap_capacity_i32(length, capacity, &result)) {
            return 3;
        }
        printf("ok:%" PRId32 "\n", result);
    }
    return ferror(stdin) || ferror(stdout);
}
