#define _POSIX_C_SOURCE 200809L
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <string.h>
#include <stdlib.h>
#include <unistd.h>

struct Event {
    int operation, value, live;
};

static struct Event events[24];
static unsigned count;
static int descriptors[3], source = -1, requested, budget, variant, peak, acquired;

static void require_at(int ok, int line) {
    if (!ok) {
        fprintf(stderr, "Unexpected descriptor observation at line %d for (%d,%d,%d) after %u events\n",
                line, requested, budget, variant, count);
        _Exit(91);
    }
}

#define require(ok) require_at((ok), __LINE__)

static int open_slot(int slot) {
    if (descriptors[slot] < 0) {
        return 0;
    }
    errno = 0;
    int flags = fcntl(descriptors[slot], F_GETFD);
    require(flags >= 0 || errno == EBADF);
    return flags >= 0;
}

static int live_count(void) {
    return open_slot(0) + open_slot(1) + open_slot(2);
}

static void record(int operation, int value) {
    require(count < sizeof(events) / sizeof(events[0]));
    events[count++] = (struct Event){operation, value, live_count()};
}

static int acquire(void) {
    int live = live_count();
    if (live >= budget) {
        record(11, -1);
        return -1;
    }
    require(acquired < 3);
    int slot = acquired++;
    descriptors[slot] = fcntl(source, F_DUPFD_CLOEXEC, 32);
    require(descriptors[slot] >= 32);
    live = live_count();
    if (live > peak) {
        peak = live;
    }
    record(11, slot);
    return slot;
}

static void release_slot(int slot) {
    require(slot >= 0 && slot < 3 && open_slot(slot));
    require(close(descriptors[slot]) == 0 && !open_slot(slot));
    record(13, slot);
}

static int result(int returned) {
    int live = live_count();
    record(4, returned);
    printf("{\"input\":[%d,%d,%d],\"peak\":%d,\"acquired\":%d,\"terminal\":%d,"
           "\"live\":%d,\"open_slots\":[%d,%d,%d],\"events\":[",
           requested, budget, variant, peak, acquired, returned, live,
           open_slot(0), open_slot(1), open_slot(2));
    for (unsigned index = 0; index < count; index++) {
        struct Event row = events[index];
        printf("%s[%d,%d,%d]", index ? "," : "", row.operation, row.value, row.live);
    }
    puts("]}");
    require(fflush(stdout) == 0);
    /* Isolate the intentional negative witness before starting the next process case. */
    for (int slot = 0; slot < acquired; slot++) {
        if (open_slot(slot)) {
            release_slot(slot);
        }
    }
    require(live_count() == 0 && close(source) == 0);
    source = -1;
    return live;
}

int budget_descriptor_control(int operation, int value) {
    switch (operation) {
    case 0:
        require(source == -1);
        requested = value / 16;
        budget = value / 4 % 4;
        variant = value % 4;
        source = open("/dev/null", O_RDONLY | O_CLOEXEC);
        require(source >= 0);
        count = 0;
        acquired = peak = 0;
        for (int slot = 0; slot < 3; slot++) {
            descriptors[slot] = -1;
        }
        record(0, budget);
        return 0;
    case 1:
        require(variant != 2);
        record(1, 1);
        return acquire();
    case 2:
        require(variant == 2);
        record(2, value);
        for (int index = 0; index < value; index++) {
            if (acquire() < 0) {
                break;
            }
        }
        return acquired;
    case 3:
        record(3, value);
        if (value == 3) {
            require(variant == 2);
            for (int slot = acquired - 1; slot >= 0; slot--) {
                release_slot(slot);
            }
        } else {
            release_slot(value);
        }
        return 0;
    case 4:
        return result(value);
    case 5:
        record(5, 7);
        return 0;
    case 8: {
        const char *digits = getenv("LLMLANG_BUDGET_CASE");
        require(digits && strlen(digits) == 3);
        require(digits[0] >= '0' && digits[0] <= '3' && digits[1] >= '0' &&
                digits[1] <= '3' && digits[2] >= '0' && digits[2] <= '2');
        return (digits[0] - '0') * 16 + (digits[1] - '0') * 4 + digits[2] - '0';
    }
    default:
        require(0);
        return -1;
    }
}
