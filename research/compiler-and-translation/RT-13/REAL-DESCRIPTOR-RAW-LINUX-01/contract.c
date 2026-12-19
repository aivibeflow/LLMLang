/* Run the file descriptor workload with no libc and report raw return values. */

extern long raw_openat(long directory, const char *path, long flags, long mode);
extern long raw_write(long fd, const void *payload, long length);
extern long raw_close(long fd);
extern long raw_fcntl(long fd, long command, long argument);

enum {
    cwd_fd = -100,
    absent_fd = 42,
    read_only = 0,
    write_truncate = 1 | 01000,
    get_fd = 1,
    bad_fd = -9,
    write_event = 1,
    close_event = 2,
    probe_event = 3,
    event_slots = 3,
};

struct event {
    long call;
    long raw;
};

struct receipt {
    long result;
    long count;
    struct event events[event_slots];
};

_Static_assert(sizeof(struct receipt) == 64, "wire format needs eight signed 64-bit fields");

static long parse_length(const char *text) {
    int negative = *text == '-';
    if (negative) {
        ++text;
    }
    if (text[0] < '0' || text[0] > '9' || text[1] != '\0') {
        return -100;
    }
    long length = text[0] - '0';
    return negative ? -length : length;
}

static void record(struct receipt *out, long call, long raw) {
    out->events[out->count].call = call;
    out->events[out->count].raw = raw;
    ++out->count;
}

int exercise(long argc, char **argv) {
    if (argc != 6) {
        return 10;
    }
    long length = parse_length(argv[4]);
    if (length == -100) {
        return 11;
    }
    const int absent = argv[3][0] == 'a';
    const int skip_close = argv[5][0] == '1';
    long opened = raw_openat(cwd_fd, argv[1], argv[2][0] == 'r' ? read_only : write_truncate, 0);
    if (opened < 0) {
        return 12;
    }
    long fd = absent ? absent_fd : opened;
    if (absent && raw_fcntl(fd, get_fd, 0) != bad_fd) {
        return 13;
    }

    struct receipt out;
    out.result = 4;
    out.count = 0;
    /* Explicit stores keep receipt initialization independent of memset. */
    volatile struct event *zeroed = out.events;
    for (int index = 0; index < event_slots; ++index) {
        zeroed[index].call = 0;
        zeroed[index].raw = 0;
    }
    if (length >= 0 && length <= 3) {
        long written = raw_write(fd, "abc", length);
        record(&out, write_event, written);
        out.result = written != length;
        if (!skip_close) {
            long closed = raw_close(fd);
            record(&out, close_event, closed);
            out.result |= (closed < 0) << 1;
        }
    }
    long probe = raw_fcntl(fd, get_fd, 0);
    record(&out, probe_event, probe);
    if ((absent || probe >= 0) && raw_close(opened) != 0) {
        return 14;
    }
    return raw_write(1, &out, sizeof(out)) == sizeof(out) ? 0 : 15;
}
