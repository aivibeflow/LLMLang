#define _GNU_SOURCE
#include <errno.h>
#include <inttypes.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <sys/ioctl.h>
#include <sys/mman.h>
#include <sys/socket.h>
#include <time.h>
#include <unistd.h>

enum { LIMIT = 5, HOLD = 3, PAGES = 3, SEGMENTS = 4, EVENTS = 6 };
struct interval {
    int phase, task, invocation, worker;
    int64_t start, end;
};
struct disposition {
    int flag, reserved, charged, queue;
};
struct sample {
    struct interval spans[SEGMENTS];
    struct disposition dispositions[EVENTS];
    int transport, copied, truncation, page, resident_before, resident_after, released;
    int read_calls, payload, reserved, charged;
};
static struct sample state;
static int pair[2], mode, task_key, invocation_key;

static int queue_size(void) {
    int result;
    return ioctl(pair[1], FIONREAD, &result) == 0 ? result : -1;
}

static int64_t thread_time(void) {
    struct timespec now;
    if (clock_gettime(CLOCK_THREAD_CPUTIME_ID, &now) != 0)
        return -1;
    return (int64_t)now.tv_sec * 1000000000 + now.tv_nsec;
}

static void observe(int index, int flag) {
    state.dispositions[index] = (struct disposition){flag, state.reserved, state.charged, queue_size()};
}

static struct interval begin_span(int phase) {
    return (struct interval){phase, task_key, invocation_key, gettid(), thread_time(), -1};
}

static void end_span(int index, struct interval span) {
    span.end = thread_time();
    state.spans[index] = span;
}

static void own_bracket(int index) {
    struct interval interval = begin_span(index);
    volatile unsigned accumulator = 1;
    for (unsigned i = 0; i < 24000; i++)
        accumulator = accumulator * 33u + i;
    end_span(index, interval);
}

static int residency(void *address, size_t length) {
    unsigned char pages[PAGES];
    if (mincore(address, length, pages) != 0)
        return -1;
    int resident = 0;
    for (int i = 0; i < PAGES; i++)
        resident += (pages[i] & 1);
    return resident;
}

/* Execute only the live matching offload and return its delivered byte receipt. */
int metrics_delegate(int task, int invocation) {
    if (task != task_key || invocation != invocation_key) {
        observe(0, -11);
        errno = 0;
        return -11;
    }
    if (state.reserved != HOLD || state.read_calls != 0) {
        observe(5, -12);
        errno = 0;
        return -12;
    }
    struct interval interval = begin_span(2);
    const size_t length = (size_t)state.page * PAGES;
    void *address = mmap(NULL, length, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (address == MAP_FAILED)
        return -20;
    if (madvise(address, length, MADV_NOHUGEPAGE) != 0) {
        munmap(address, length);
        return -21;
    }
    state.resident_before = residency(address, length);
    ((volatile unsigned char *)address)[state.page] = 7;
    state.resident_after = residency(address, length);
    unsigned char data[HOLD] = {0};
    struct iovec iov = {data, sizeof data};
    struct msghdr message = {.msg_iov = &iov, .msg_iovlen = 1};
    state.read_calls++;
    const ssize_t result = recvmsg(pair[1], &message, MSG_TRUNC);
    if (result >= 0) {
        state.transport = (int)result;
        state.copied = result < HOLD ? (int)result : HOLD;
        state.truncation = (message.msg_flags & MSG_TRUNC) != 0;
        for (int i = 0; i < state.copied; i++)
            state.payload |= (int)data[i] << (8 * i);
    }
    state.released = munmap(address, length) == 0;
    end_span(2, interval);
    observe(1, 1);
    if (result < 0 || !state.released)
        return -22;
    errno = 0;
    return invocation * 16 + state.copied;
}

static int setup(int profile) {
    if (profile != 2 && profile != 7 && profile != 12)
        return -30;
    memset(&state, 0, sizeof state);
    mode = profile == 12 ? 2 : profile;
    task_key = profile * 100 + 7;
    invocation_key = profile * 100 + 17;
    state.page = (int)sysconf(_SC_PAGESIZE);
    if (state.page <= 0 || socketpair(AF_UNIX, SOCK_DGRAM | SOCK_CLOEXEC, 0, pair) != 0)
        return -31;
    if (send(pair[0], "ABCDEFG", (size_t)mode, 0) != mode)
        return -32;
    state.reserved = HOLD;
    return 0;
}

static int print_sample(void) {
    int64_t own = 0, delegate = 0;
    for (int i = 0; i < SEGMENTS; i++) {
        int64_t delta = state.spans[i].end - state.spans[i].start;
        if (state.spans[i].phase == 2)
            delegate += delta;
        else
            own += delta;
    }
    printf("{\"profile\":%d,\"task\":%d,\"invocation\":%d,\"limit\":%d", mode, task_key, invocation_key, LIMIT);
    printf(",\"page_size\":%d,\"virtual_bytes\":%d,\"resident_before_pages\":%d,\"resident_after_pages\":%d,"
           "\"mapping_released\":%d,\"transport_dequeued\":%d,\"logical_copied\":%d,\"truncated\":%d,"
           "\"payload_word\":%d,\"read_calls\":%d",
           state.page, state.page * PAGES, state.resident_before, state.resident_after, state.released,
           state.transport, state.copied, state.truncation, state.payload, state.read_calls);
    printf(",\"own_cpu_ns\":%" PRId64 ",\"delegate_cpu_ns\":%" PRId64 ",\"total_cpu_ns\":%" PRId64
           ",\"spans\":[", own, delegate, own + delegate);
    for (int i = 0; i < SEGMENTS; i++) {
        const struct interval span = state.spans[i];
        printf("%s[%d,%d,%d,%d,%" PRId64 ",%" PRId64 "]", i ? "," : "",
               span.phase, span.task, span.invocation, span.worker, span.start, span.end);
    }
    printf("],\"settlement\":[");
    for (int i = 0; i < EVENTS; i++) {
        const struct disposition item = state.dispositions[i];
        printf("%s[%d,%d,%d,%d]", i ? "," : "", item.flag, item.reserved, item.charged, item.queue);
    }
    puts("]}");
    close(pair[0]);
    close(pair[1]);
    return 0;
}

/* Check that the dynamic scope refused offload without consuming the queued datagram. */
static int print_scope_control(void) {
    const int queued = queue_size();
    int initial_worker = state.spans[0].worker;
    int destination_worker = state.spans[1].worker;
    printf("{\"scope_control\":true,\"task\":%d,\"invocation\":%d,\"reserved\":%d,\"charged\":%d,"
           "\"read_calls\":%d,\"queued\":%d,\"workers\":[%d,%d]}\n",
           task_key, invocation_key, state.reserved, state.charged, state.read_calls,
           queued, initial_worker, destination_worker);
    close(pair[0]);
    close(pair[1]);
    return 0;
}

/* Drive scalar fixtures, measure own work, and settle only the exact terminal receipt. */
int metrics_event(int type, int task, int value) {
    if (type == 0)
        return setup(value);
    if (task != task_key)
        return -39;
    if (type == 1 || type == 2 || type == 4) {
        if (value != invocation_key)
            return -38;
        own_bracket(type == 4 ? 3 : type - 1);
        return 0;
    }
    if (type == 5) {
        if (state.reserved == 0) {
            observe(4, -15);
            return -15;
        }
        if (value != invocation_key * 16 + state.copied || state.read_calls != 1) {
            observe(2, -13);
            return -13;
        }
        state.reserved = 0;
        state.charged += state.copied;
        observe(3, 0);
        return state.charged;
    }
    if (type == 9)
        return print_sample();
    if (type == 8)
        return print_scope_control();
    return -40;
}
