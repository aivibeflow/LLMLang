#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

int32_t observe_cleanup_panic(int32_t operation)
{
    if (operation == 1) {
        const char *mode = getenv("LLMLANG_DROP_PANIC_MODE");
        if (mode == NULL || mode[0] < '0' || mode[0] > '3' || mode[1] != '\0')
            return -1;
        return mode[0] - '0';
    }
    if (operation == 2)
        return INT32_MAX;
    printf("%d\n", (int)operation);
    fflush(stdout);
    return operation;
}
