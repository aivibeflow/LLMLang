/* Link-time observer for this client only. Always forward to libc unchanged. */
#define _GNU_SOURCE
#include <errno.h>
#include <stdatomic.h>
#include <unistd.h>
#include <sys/stat.h>
#include <stdlib.h>

static struct stat watched[2];
static _Atomic long counters[2][5];

void watch_pipes(int a, int b) {
    if (fstat(a, &watched[0]) || fstat(b, &watched[1])) abort();
}

long observation(int which, int field) {
    return atomic_load(&counters[which][field]);
}

ssize_t __real_read(int, void *, size_t);

ssize_t __wrap_read(int fd, void *buffer, size_t requested) {
    int original = errno;
    int slot = -1;
    struct stat entry;
    if (!fstat(fd, &entry)) {
        for (int i = 0; i < 2; i++)
            if (watched[i].st_ino == entry.st_ino && watched[i].st_dev == entry.st_dev) slot = i;
    }
    errno = original;
    if (slot < 0)
        return __real_read(fd, buffer, requested);
    atomic_store(&counters[slot][1], requested);
    atomic_store(&counters[slot][2], gettid());
    atomic_fetch_add(&counters[slot][0], 1);
    ssize_t actual = __real_read(fd, buffer, requested);
    int saved = errno;
    atomic_store(&counters[slot][4], actual);
    atomic_fetch_add(&counters[slot][3], 1);
    errno = saved;
    return actual;
}
