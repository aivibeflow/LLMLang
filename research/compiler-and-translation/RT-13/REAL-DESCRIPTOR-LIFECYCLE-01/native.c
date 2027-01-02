/* Execute the normalized lifecycle through real libc descriptor calls. */
#include <assert.h>
#include <errno.h>
#include <fcntl.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static int perform(int fd, int length, bool skip_close) {
    static const char payload[] = "abc";
    if (length < 0 || length > 3) {
        return 4;
    }
    ssize_t written = write(fd, payload, (size_t)length);
    int write_error = written < 0 ? errno : 0;
    printf("{\"call\":\"write\",\"error\":%d,\"count\":%zd},", write_error, written);
    bool write_failed = written != length;
    if (skip_close) {
        return write_failed;
    }
    int closed = close(fd);
    int close_error = closed < 0 ? errno : 0;
    printf("{\"call\":\"close\",\"error\":%d},", close_error);
    return write_failed | ((closed < 0) << 1);
}

int main(int argc, char **argv) {
    assert(argc == 6);
    int fd = open(argv[1], strcmp(argv[2], "read") == 0 ? O_RDONLY : O_WRONLY | O_TRUNC);
    assert(fd >= 0);
    bool absent = strcmp(argv[3], "absent") == 0;
    int selected = absent ? 42 : fd;
    if (absent) {
        assert(fcntl(selected, F_GETFD) < 0 && errno == EBADF);
    }
    printf("{\"events\":[");
    int result = perform(selected, atoi(argv[4]), atoi(argv[5]) != 0);
    int liveness = fcntl(selected, F_GETFD);
    int probe_error = liveness < 0 ? errno : 0;
    printf("{\"call\":\"probe\",\"error\":%d}],\"result\":%d}\n", probe_error, result);
    if (absent || liveness >= 0) {
        assert(close(fd) == 0);
    }
    return 0;
}
