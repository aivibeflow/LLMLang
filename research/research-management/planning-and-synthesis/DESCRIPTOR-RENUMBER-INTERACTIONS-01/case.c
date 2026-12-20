#include "case.h"

static struct event events[14];
static int length;

static void record(int op, u32 slot, u32 target, int error, int count, int value) {
    events[length++] = (struct event){op, (int)slot, (int)target, error, count, value};
}

static void probe(u32 fd) {
    record(PROBE, fd, 0, input_probe(fd), -1, -1);
}

static void next_byte(u32 fd) {
    byte value = 0x7F;
    u32 count = 0;
    int error = input_read(fd, &value, &count);
    record(READ, fd, 0, error, error ? -1 : (int)count, count == 1 ? value : -1);
}

static void close_slot(u32 fd) {
    record(CLOSE, fd, 0, input_close(fd), -1, -1);
}

void perform(u32 mode, u32 from, u32 to, u32 vacant) {
    length = 0;
    probe(0);
    probe(1);
    if (vacant) close_slot(1);
    next_byte(0);

    record(TRANSFER, from, to, input_transfer(mode, from, to), -1, -1);

    probe(0);
    probe(1);
    next_byte(0);
    next_byte(1);
    close_slot(0);
    next_byte(1);
    close_slot(1);
    probe(0);
    probe(1);
}

int event_count(void) {
    return length;
}

const struct event *event_base(void) {
    return events;
}
