#include <stdatomic.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <unistd.h>

enum { limit_bytes = 5, request_bytes = 3 };
static int channel[2];
static atomic_int gate;
static int held;
static int committed;
static int read_count;
static ssize_t result = -1;
static bool settled;

static void record(const char *event) {
    printf("[\"%s\",%d,%d,%d,%d]\n", event, held, committed,
           limit_bytes - held - committed, read_count);
}

static bool reserve(void) {
    if (request_bytes > limit_bytes - held - committed) return false;
    held += request_bytes;
    return true;
}

int32_t fixture_budget_settle(int32_t delivered) {
    if (settled) {
        record("refuse_duplicate");
        return 0;
    }
    if (result < 0 || delivered != result || delivered > held) {
        record("refuse_wrong_result");
        return 0;
    }
    committed += delivered;
    held -= request_bytes;
    settled = true;
    record("settle_a");
    return 1;
}

static int perform_read(void) {
    char bytes[request_bytes];
    ++read_count;
    result = read(channel[0], bytes, sizeof bytes);
    if (result != 2 || bytes[0] != 'O' || bytes[1] != 'K') return -1;
    record("read_result");
    return (int)result;
}

int32_t fixture_budget_event(int32_t operation) {
    switch (operation) {
    case 0:
        return atomic_load(&gate);
    case 1:
        if (pipe(channel) != 0 || write(channel[1], "OK", 2) != 2 || close(channel[1]) != 0)
            return -1;
        if (!reserve()) return -1;
        record("reserve_a");
        return 0;
    case 2:
        atomic_store(&gate, 1);
        return 0;
    case 3:
        if (reserve()) return -1;
        record("refuse_b");
        return 0;
    case 4:
        record("acknowledge_cancel");
        return 0;
    case 5:
        if (reserve()) return -1;
        record("refuse_b_after_ack");
        atomic_store(&gate, 2);
        return 0;
    case 6:
        return perform_read();
    case 10:
        if (!reserve()) return -1;
        record("reserve_b_after_settlement");
        held -= request_bytes;
        return close(channel[0]);
    default:
        return -1;
    }
}
