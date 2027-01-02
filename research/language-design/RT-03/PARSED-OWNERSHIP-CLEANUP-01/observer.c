#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

static atomic_int gate;

int32_t record_cleanup_case(int32_t operation) {
    switch (operation) {
    case 0:
        return atomic_load(&gate);
    case 1: {
        const char *mode = getenv("LLMLANG_CLEANUP_CASE");
        return mode != NULL ? mode[0] - '0' : -1;
    }
    case 2:
        atomic_store(&gate, 1);
        return 0;
    case 3:
        atomic_store(&gate, 2);
        return 0;
    case 4:
        return 0;
    case 5:
        return INT32_MAX;
    case 6:
        abort();
    default:
        printf("%d\n", operation);
        fflush(stdout);
        return 0;
    }
}
