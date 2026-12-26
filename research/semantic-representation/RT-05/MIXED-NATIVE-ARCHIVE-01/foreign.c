#include <stdint.h>

/* The fixture only calls this provider with inputs from zero through four. */
int32_t archived_shift(int32_t value) {
    return value + INCREMENT;
}
