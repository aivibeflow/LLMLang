#define _POSIX_C_SOURCE 200809L
#include "case.h"
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <sys/stat.h>
#include <unistd.h>

int input_read(u32 fd, byte *buffer, u32 count, u32 *actual) {
    ssize_t size = read((int)fd, buffer, count);
    if (size < 0) return errno;
    *actual = (u32)size;
    return 0;
}

int input_close(u32 fd) {
    return close((int)fd) < 0 ? errno : 0;
}

int input_probe(u32 fd) {
    return fcntl((int)fd, F_GETFD) < 0 ? errno : 0;
}

int main(void) {
    struct stat state;
    if (fstat(STDIN_FILENO, &state) < 0 || !S_ISFIFO(state.st_mode)) return 80;
    int result = perform();
    int host_after = input_probe(STDIN_FILENO);
    printf("{\"status\":%d,\"host_fifo_before\":true,\"host_after\":%d,\"events\":[", result, host_after);
    for (int i = 0; i < event_count(); ++i) {
        const struct event *item = event_base() + i;
        printf("%s[%d,%d,%d,%d]", i ? "," : "", item->operation, item->error, item->count, item->bytes);
    }
    puts("]}");
    return 0;
}
