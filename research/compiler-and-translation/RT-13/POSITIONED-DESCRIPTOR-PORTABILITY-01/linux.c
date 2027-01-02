#define _POSIX_C_SOURCE 200809L
#include "case.h"
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>

static const char *filename;

int fx_open(int writable, u32 *descriptor) {
    int fd = open(filename, writable ? O_RDWR : O_RDONLY);
    if (fd < 0) return errno;
    *descriptor = (u32)fd;
    return 0;
}

int fx_seek(u32 fd, int value, int *result) {
    off_t at = lseek((int)fd, value, SEEK_SET);
    if (at < 0) return errno;
    *result = (int)at;
    return 0;
}

int fx_tell(u32 fd, int *result) {
    off_t at = lseek((int)fd, 0, SEEK_CUR);
    if (at < 0) return errno;
    *result = (int)at;
    return 0;
}

static int transfer(ssize_t n, u32 *actual) {
    if (n < 0) return errno;
    *actual = (u32)n;
    return 0;
}

int fx_pread(u32 fd, byte *data, u32 len, int offset, u32 *actual) {
    return transfer(pread((int)fd, data, len, offset), actual);
}

int fx_pwrite(u32 fd, const byte *data, u32 len, int offset, u32 *actual) {
    return transfer(pwrite((int)fd, data, len, offset), actual);
}

int fx_read(u32 fd, byte *data, u32 len, u32 *actual) {
    return transfer(read((int)fd, data, len), actual);
}

int fx_write(u32 fd, const byte *data, u32 len, u32 *actual) {
    return transfer(write((int)fd, data, len), actual);
}

int fx_close(u32 fd) {
    return close((int)fd) < 0 ? errno : 0;
}

int fx_probe(u32 fd) {
    return fcntl((int)fd, F_GETFD) < 0 ? errno : 0;
}

int main(int argc, char **argv) {
    if (argc != 6) return 42;
    filename = argv[1];
    int outcome = perform(atoi(argv[2]), atoi(argv[3]), atoi(argv[4]), atoi(argv[5]));
    printf("{\"status\":%d,\"events\":[", outcome);
    for (int i = 0; i < event_count(); ++i) {
        const struct observation *e = event_base() + i;
        printf("%s[%d,%d,%d,%d,%d]", i ? "," : "", e->operation, e->role, e->error, e->value, e->payload);
    }
    puts("]}");
    return 0;
}
