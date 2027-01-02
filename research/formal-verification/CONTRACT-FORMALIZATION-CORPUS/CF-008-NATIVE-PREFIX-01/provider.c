#include <stdint.h>

enum { CAPACITY = 5, TAPE = 16, READ = 1, WRITE = 2 };
enum { BAD_TAPE = -127 };
struct step {
    int64_t operation;
    int64_t result;
};
struct observed {
    int64_t operation;
    int64_t request;
    int64_t input;
    int64_t result;
};
static struct step tape[TAPE];
static struct observed trace[TAPE];
static uint8_t sink[CAPACITY];
static int64_t sink_length;
static int64_t cursor;
static int64_t length;
static int64_t bad;

static int64_t packed_sink(void) {
    int64_t result = 0;
    for (int64_t index = 0; index < sink_length; index++)
        result += (int64_t)sink[index] << (index * 8);
    return result;
}

/* Reset the foreign tape and seed the independently supplied accepted prefix. */
int64_t cf008_reset(int64_t bytes, int64_t accepted) {
    if (bytes < 0 || accepted < 0 || accepted > CAPACITY)
        return -1;
    cursor = 0;
    length = 0;
    bad = 0;
    sink_length = accepted;
    for (int64_t index = 0; index < accepted; index++)
        sink[index] = (uint8_t)(bytes >> (index * 8));
    return 0;
}

/* Install a deterministic foreign outcome before invoking the lowered wrapper. */
int64_t cf008_stage(int64_t operation, int64_t response) {
    if ((operation != READ && operation != WRITE) || length == TAPE)
        return -1;
    tape[length++] = (struct step){operation, response};
    return 0;
}

static int64_t observe(int64_t operation, int64_t input, int64_t request) {
    if (cursor >= length || tape[cursor].operation != operation || request < 1 || request > CAPACITY) {
        bad = 1;
        return BAD_TAPE;
    }
    const int64_t result = tape[cursor].result;
    trace[cursor++] = (struct observed){operation, request, input, result};
    return result;
}

/* The read adapter returns a length and exact byte payload in a scalar value. */
int64_t cf008_read(int64_t limit) {
    return observe(READ, 0, limit);
}

/* The write adapter appends precisely the accepted prefix to an independent buffer. */
int64_t cf008_write(int64_t input, int64_t request) {
    const int64_t result = observe(WRITE, input, request);
    if (result <= 0)
        return result;
    if (result > request || sink_length + result > CAPACITY) {
        bad = 1;
        return BAD_TAPE;
    }
    for (int64_t index = 0; index < result; index++)
        sink[sink_length++] = (uint8_t)(input >> (index * 8));
    return result;
}

/* Export exact foreign side effects and the complete ordered call record. */
int64_t cf008_sample(int64_t row, int64_t field) {
    if (row == -1) {
        switch (field) {
        case 0: return cursor;
        case 1: return sink_length;
        case 2: return packed_sink();
        case 3: return bad;
        default: return -1;
        }
    }
    if (row < 0 || row >= cursor)
        return -1;
    const struct observed item = trace[row];
    switch (field) {
    case 0: return item.operation;
    case 1: return item.request;
    case 2: return item.input;
    case 3: return item.result;
    default: return -1;
    }
}
