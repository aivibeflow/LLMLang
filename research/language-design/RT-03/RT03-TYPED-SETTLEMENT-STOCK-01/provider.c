#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <unistd.h>

static int events[32];
static size_t count;
static int observed_fd = -1;
static int ready;

static void record(int event) {
    if (count < sizeof events / sizeof events[0])
        events[count++] = event;
}

int settlement_acquire(int unused) {
    (void)unused;
    int pair[2];
    if (pipe(pair) != 0)
        return -1;
    close(pair[1]);
    observed_fd = pair[0];
    record(10);
    return observed_fd;
}

int settlement_alive(int fd) {
    if (fd != observed_fd || fd < 0)
        return -1;
    if (fcntl(fd, F_GETFD) >= 0)
        return 1;
    return errno == EBADF ? 0 : -1;
}

int settlement_event(int event) {
    record(event);
    if (event == 20)
        ready = 1;
    return 0;
}

int settlement_ready(int unused) {
    (void)unused;
    return ready;
}

int settlement_attempt(int fd, int retain, int borrowed) {
    if (settlement_alive(fd) != 1 || borrowed != 7)
        return -99;
    record(30 + borrowed);
    if (!retain && close(fd) != 0)
        return -98;
    int alive = settlement_alive(fd);
    if (alive != retain)
        return -97;
    record(40);
    record(alive ? 42 : 41);
    return -7;
}

int settlement_recover(int fd) {
    record(50);
    if (settlement_alive(fd) != 1 || close(fd) != 0 || settlement_alive(fd) != 0)
        return -96;
    record(51);
    return 0;
}

int settlement_dump(int unused) {
    (void)unused;
    for (size_t i = 0; i < count; ++i)
        printf("%s%d", i ? " " : "", events[i]);
    puts("");
    return 0;
}

int settlement_closed(int unused) {
    (void)unused;
    return settlement_alive(observed_fd) == 0;
}
