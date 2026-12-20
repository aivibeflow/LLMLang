#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>

int main(void)
{
    const int64_t inputs[] = {INT64_MIN, -1, 0, INT64_MAX};
    for (size_t i = 0; i < sizeof(inputs) / sizeof(inputs[0]); ++i) {
        printf("%" PRId64 " %" PRId64 "\n", inputs[i], CHOOSE(inputs[i]));
    }
    return 0;
}
