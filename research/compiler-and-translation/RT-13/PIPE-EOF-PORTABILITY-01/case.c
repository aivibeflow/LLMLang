#include "case.h"

_Static_assert(sizeof(struct event) == 16, "scalar event ABI");
static struct event events[11];
static int used;

static void operation(int id, int error) {
    events[used++] = (struct event){id, error, -1, -1};
}

static void observe_read(int id, u32 fd, u32 count) {
    byte data[3] = {0xa5, 0xa5, 0xa5};
    u32 actual = 0x7fff;
    int error = input_read(fd, data, count, &actual);
    int packed = data[0] | (data[1] << 8) | (data[2] << 16);
    events[used++] = (struct event){id, error, (int)actual, packed};
}

int perform(void) {
    used = 0;
    operation(1, input_probe(0));
    observe_read(2, 0, 0);
    observe_read(3, 0x7fffffffU, 1);
    observe_read(4, 0, 3);
    observe_read(5, 0, 3);
    observe_read(6, 0, 3);
    observe_read(7, 0, 3);
    operation(8, input_close(0));
    operation(9, input_probe(0));
    observe_read(10, 0, 1);
    operation(11, input_close(0));
    return 0;
}

int event_count(void) {
    return used;
}

const struct event *event_base(void) {
    return events;
}
