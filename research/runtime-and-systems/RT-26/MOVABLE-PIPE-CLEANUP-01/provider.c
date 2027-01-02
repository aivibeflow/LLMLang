#define _GNU_SOURCE
#include <poll.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/ioctl.h>
#include <time.h>
#include <unistd.h>
#include <fcntl.h>

struct Event {
    int code, tid, value;
    long long wall_ns, cpu_ns;
};

static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t changed = PTHREAD_COND_INITIALIZER;
static struct Event events[48];
static unsigned count;
static int handles[2];
static int registered, go, cleaning, release, closed;
static int mode;

static void require(int valid) {
    if (!valid) {
        fputs("Unexpected pipe witness state\n", stderr);
        _Exit(89);
    }
}

static long long ns(clockid_t clock) {
    struct timespec stamp;
    require(clock_gettime(clock, &stamp) == 0);
    return stamp.tv_sec * 1000000000LL + stamp.tv_nsec;
}

static void record(int code, int value) {
    require(count < sizeof(events) / sizeof(events[0]));
    events[count++] = (struct Event){code, gettid(), value,
        ns(CLOCK_MONOTONIC), ns(CLOCK_THREAD_CPUTIME_ID)};
}

static void until(const int *condition) {
    struct timespec limit;
    require(clock_gettime(CLOCK_REALTIME, &limit) == 0);
    limit.tv_sec += 4;
    while (!*condition) {
        require(pthread_cond_timedwait(&changed, &lock, &limit) == 0);
    }
}

static int pipe_state(void) {
    int queued;
    struct pollfd poller = {handles[0], POLLIN, 0};
    require(ioctl(handles[0], FIONREAD, &queued) == 0);
    require(poll(&poller, 1, 0) >= 0 && !(poller.revents & (POLLERR | POLLNVAL)));
    return 10 * queued + !!(poller.revents & POLLHUP);
}

static void finish(void) {
    require(closed == 1);
    char bytes[4];
    ssize_t length = read(handles[0], bytes, sizeof(bytes));
    require(length == (mode ? 0 : 2));
    require(!length || (bytes[0] == 'O' && bytes[1] == 'K'));
    require(read(handles[0], bytes + 2, 2) == 0);
    require(close(handles[0]) == 0);
    printf("{\"mode\":%d,\"pipe_payload\":\"%s\",\"eof\":true,\"events\":[",
           mode, length ? "OK" : "");
    for (unsigned i = 0; i < count; i++) {
        struct Event row = events[i];
        printf("%s[%d,%d,%d,%lld,%lld]", i ? "," : "", row.code, row.tid,
               row.value, row.wall_ns, row.cpu_ns);
    }
    puts("]}");
}

int movable_pipe_witness(int code, int value) {
    require(pthread_mutex_lock(&lock) == 0);
    int result = 0;
    switch (code) {
    case 0: {
        const char *selected = getenv("LLMLANG_PIPE_CASE");
        require(selected && (selected[0] == '0' || selected[0] == '1') && selected[1] == '\0');
        mode = selected[0] - '0';
        require(pipe2(handles, O_CLOEXEC | O_NONBLOCK) == 0);
        record(code, mode);
        result = mode;
        break;
    }
    case 11:
        require(!registered);
        result = handles[1];
        break;
    case 12:
        result = go;
        break;
    case 13:
        require(!mode && value == handles[1]);
        require(write(value, "OK", 2) == 2);
        record(code, 2);
        break;
    case 14:
        require(value == handles[1] && !cleaning);
        cleaning = 1;
        record(code, pipe_state());
        require(pthread_cond_broadcast(&changed) == 0);
        until(&release);
        require(close(value) == 0);
        closed++;
        record(35, pipe_state());
        break;
    case 15:
        registered = 1;
        record(code, value);
        require(pthread_cond_broadcast(&changed) == 0);
        break;
    case 20:
        until(&registered);
        result = pipe_state();
        record(code, result);
        break;
    case 23:
        require(!mode);
        go = 1;
        record(code, value);
        break;
    case 25:
        until(&cleaning);
        result = pipe_state();
        record(code, result);
        break;
    case 31:
        require(cleaning && !release);
        release = 1;
        record(code, value);
        require(pthread_cond_broadcast(&changed) == 0);
        break;
    case 34:
        record(code, pipe_state());
        finish();
        break;
    default:
        record(code, value);
        break;
    }
    require(pthread_mutex_unlock(&lock) == 0);
    return result;
}
