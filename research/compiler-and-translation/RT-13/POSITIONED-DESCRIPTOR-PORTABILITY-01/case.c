#include "case.h"

_Static_assert(sizeof(u32) == 4 && sizeof(struct observation) == 20, "scalar observation ABI");

static struct observation events[20];
static int used;

static void log_event(int op, int role, int error, int value, int payload) {
    events[used++] = (struct observation){op, role, error, value, payload};
}

static int pack(const byte *data, u32 len) {
    int result = 0;
    for (u32 i = 0; i < len; ++i) result |= (int)data[i] << (8 * i);
    return result;
}

static int seek(u32 fd, int role, int requested) {
    int at = -1;
    int error = fx_seek(fd, requested, &at);
    log_event(SEEK, role, error, at, requested);
    return error;
}

static int tell(u32 fd, int role) {
    int at = -1;
    int error = fx_tell(fd, &at);
    log_event(TELL, role, error, at, 0);
    return error;
}

static int next_byte(u32 fd, int role) {
    byte data = 0;
    u32 actual = 0;
    int error = fx_read(fd, &data, 1, &actual);
    log_event(READ, role, error, error ? -1 : (int)actual, error || !actual ? 0 : data);
    return error;
}

int perform(int read_only, int count, int offset, int mutation) {
    used = 0;
    if (count < 0 || count > 3 || offset < 0 || offset > 7) return 4;
    u32 a = 0, b = 0;
    int a_error = fx_open(!read_only, &a);
    log_event(OPEN, 0, a_error, !read_only, 0);
    if (a_error) return 7;
    int b_error = fx_open(0, &b);
    log_event(OPEN, 1, b_error, 0, 0);
    if (b_error) {
        log_event(CLOSE, 0, fx_close(a), 0, 0);
        return 7;
    }
    int status = seek(a, 0, 2) != 0;
    status |= seek(b, 1, 4) != 0;
    byte input[3];
    static const byte replacement[3] = {'X', 'Y', 'Z'};
    u32 actual = 0;
    int read_error;
    if (mutation == 1) {
        status |= seek(a, 0, offset) != 0;
        read_error = fx_read(a, input, (u32)count, &actual);
        log_event(READ, 0, read_error, read_error ? -1 : (int)actual, read_error ? 0 : pack(input, actual));
    } else {
        read_error = fx_pread(a, input, (u32)count, offset, &actual);
        log_event(PREAD, 0, read_error, read_error ? -1 : (int)actual, read_error ? 0 : pack(input, actual));
    }
    actual = 0;
    int write_error;
    if (mutation == 2) {
        status |= seek(a, 0, offset) != 0;
        write_error = fx_write(a, replacement, (u32)count, &actual);
        log_event(WRITE, 0, write_error, write_error ? -1 : (int)actual, pack(replacement, (u32)count));
    } else {
        write_error = fx_pwrite(a, replacement, (u32)count, offset, &actual);
        log_event(PWRITE, 0, write_error, write_error ? -1 : (int)actual, pack(replacement, (u32)count));
    }
    status |= read_error != 0;
    if (write_error) status |= 2;
    status |= tell(a, 0) != 0;
    status |= tell(b, 1) != 0;
    status |= next_byte(a, 0) != 0;
    status |= next_byte(b, 1) != 0;
    int close_b = fx_close(b);
    log_event(CLOSE, 1, close_b, 0, 0);
    int close_a = fx_close(a);
    log_event(CLOSE, 0, close_a, 0, 0);
    status |= close_a != 0 || close_b != 0;
    log_event(PROBE, 0, fx_probe(a), 0, 0);
    log_event(PROBE, 1, fx_probe(b), 0, 0);
    return status;
}

int event_count(void) {
    return used;
}

const struct observation *event_base(void) {
    return events;
}
