#include <inttypes.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>

typedef int32_t (*Transform)(int32_t, int32_t);
extern int32_t llmlang_c_route(Transform, int32_t, int32_t);

static int32_t add(int32_t left, int32_t right) {
    return left + right;
}

static int32_t subtract(int32_t left, int32_t right) {
    return left - right;
}

int main(void) {
    Transform variants[] = {add, subtract, NULL};
    for (size_t i = 0; i < sizeof(variants) / sizeof(*variants); ++i) {
        printf("%" PRId32 "\n", llmlang_c_route(variants[i], 38, 5));
    }
}
