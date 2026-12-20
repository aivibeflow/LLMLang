#include "case.h"

#define WASI(name) __attribute__((import_module("wasi_snapshot_preview1"), import_name(name)))

struct io { byte *base; u32 len; };

WASI("fd_read") extern int wasi_read(u32, const struct io *, u32, u32 *);
WASI("fd_close") extern int wasi_close(u32);
WASI("fd_fdstat_get") extern int wasi_stat(u32, void *);

void _initialize(void) {}

int input_read(u32 fd, byte *buffer, u32 count, u32 *actual) {
    struct io io = {buffer, count};
    return wasi_read(fd, &io, 1, actual);
}

int input_close(u32 fd) {
    return wasi_close(fd);
}

int input_probe(u32 fd) {
    unsigned long long fdstat[3];
    return wasi_stat(fd, fdstat);
}
