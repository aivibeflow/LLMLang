#include <unistd.h>

#ifndef PROFILE
#error PROFILE is required
#endif

#define STRINGIFY(inner) #inner
#define TEXT(value) STRINGIFY(value)

static const char linked_profile[] __attribute__((used, retain, section(".llmlang_provider_scope"))) =
    "provider-profile=" TEXT(PROFILE);

/* Transfer completion marks, settle the owned ends, then return the main outcome. */
int settle_pipe(int read_end, int write_end) {
#if PROFILE == 1
    if (write(write_end, "RC", 2) != 2) {
        return -1;
    }
#else
    if (write(write_end, "R", 1) != 1) {
        return -1;
    }
#if PROFILE != 2
    if (write(write_end, "C", 1) != 1) {
        return -1;
    }
#endif
#endif
#if PROFILE == 3
    (void)read_end;
#else
    if (close(read_end) != 0) {
        return -1;
    }
#endif
#if PROFILE != 4
    if (close(write_end) != 0) {
        return -1;
    }
#endif
    return 42;
}
