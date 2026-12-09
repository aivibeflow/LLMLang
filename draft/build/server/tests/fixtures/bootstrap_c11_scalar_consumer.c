#include <inttypes.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>

extern bool bootstrap_scalar_i32(int32_t input, int32_t *out);

int main(void) {
    int32_t input;
    while (scanf("%" SCNd32, &input) == 1) {
        int32_t output = INT32_C(0x12345678);
        if (bootstrap_scalar_i32(input, &output)) {
            printf("ok:%" PRId32 "\n", output);
        } else {
            if (output != INT32_C(0x12345678)) {
                return 2;
            }
            puts("overflow");
        }
    }
    return ferror(stdin) || ferror(stdout);
}
