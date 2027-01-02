#include <sys/types.h>

ssize_t fixture_range(ssize_t n) {
    return n == 0 || n == 1 || n == 2;
}
