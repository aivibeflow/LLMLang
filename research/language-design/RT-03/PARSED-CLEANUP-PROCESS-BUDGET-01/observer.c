#include <stdatomic.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

static atomic_int gate;
static atomic_int explicit_case = -1;

int32_t record_cleanup_case(int32_t operation) {
    if (operation >= 300 && operation <= 307) {
        atomic_store(&explicit_case, operation - 300);
        return 0;
    }
    switch (operation) {
    case 0:
        return atomic_load(&gate);
    case 1: {
        int selected = atomic_load(&explicit_case);
        if (selected >= 0) { return selected; }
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
