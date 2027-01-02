/* Read the fixed checked-add input stream and print the complete ABI observation. */
#include <stdint.h>
#include <stdio.h>
#include <inttypes.h>

extern uint32_t probe_0(uint32_t, uint32_t, uint32_t, void (*)(uint32_t), uint32_t *);

static uint32_t events[2];
static unsigned event_count;

static void observe(uint32_t value) {
    if (event_count < 2) {
        events[event_count] = value;
    }
    ++event_count;
}

int main(void) {
    uint32_t a, b, enabled;
    int count;
    while ((count = scanf("%" SCNu32 " %" SCNu32 " %" SCNu32, &a, &b, &enabled)) == 3) {
        uint32_t slot = UINT32_C(0xabad1234);
        event_count = 0;
        uint32_t status = probe_0(a, b, enabled, observe, &slot);
        if (event_count > 2) {
            fputs("unexpected callback count\n", stderr);
            return 2;
        }
        printf("%" PRIu32 " %" PRIu32, status, slot);
        for (unsigned i = 0; i < event_count; ++i) {
            printf(" %" PRIu32, events[i]);
        }
        puts("");
    }
    return count == EOF && !ferror(stdin) && !ferror(stdout) ? 0 : 3;
}
