#include "abi.h"

struct events {
    uint32_t count;
    uint32_t first;
    uint32_t second;
};

static void record_event(void *context, uint32_t event, uint32_t value) {
    struct events *seen = context;
    if (seen->count == 0) seen->first = event + value;
    if (seen->count == 1) seen->second = event + value;
    seen->count += 1;
}

/* The exported consumer keeps the round trip and all callback writes observable. */
uint32_t run_transition(void) {
    struct events seen = {0, 0, 0};
    struct ledger next = transition((struct ledger){9, 12, 0}, 5, record_event, &seen);
    return next.generation == 10 && next.state == 17 && next.status == 0
        && seen.count == 2 && seen.first == 16 && seen.second == 40;
}
