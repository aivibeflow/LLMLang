#include "case.h"

#define WASI(name) __attribute__((import_module("wasi_snapshot_preview1"), import_name(name)))

struct io { byte *base; u32 len; };

WASI("fd_read") extern int wasi_read(u32, const struct io *, u32, u32 *);
WASI("fd_close") extern int wasi_close(u32);
WASI("fd_fdstat_get") extern int wasi_stat(u32, void *);
WASI("fd_renumber") extern int wasi_renumber(u32, u32);

void _initialize(void) {}

int input_read(u32 fd, byte *buffer, u32 *actual) {
    struct io io = {buffer, 1};
    return wasi_read(fd, &io, 1, actual);
}

int input_close(u32 fd) {
    return wasi_close(fd);
}

int input_probe(u32 fd) {
    unsigned long long state[3];
    return wasi_stat(fd, state);
}

int input_transfer(u32 mode, u32 from, u32 to) {
    return mode == 1 ? wasi_renumber(from, to) : 28;
}
