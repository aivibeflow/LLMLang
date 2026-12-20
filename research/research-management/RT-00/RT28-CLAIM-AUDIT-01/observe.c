#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>

int source_update(int32_t value, int32_t factor, int32_t offset, int32_t *output);

int main(void) {
    int32_t value, factor, offset;
    while (scanf("%" SCNd32 " %" SCNd32 " %" SCNd32, &value, &factor, &offset) == 3) {
        int32_t output = INT32_C(123456789);
        const int tag = source_update(value, factor, offset, &output);
        if (printf("%d,%" PRId32 "\n", tag, output) < 0)
            return 2;
    }
    return !feof(stdin) || ferror(stdout);
}
