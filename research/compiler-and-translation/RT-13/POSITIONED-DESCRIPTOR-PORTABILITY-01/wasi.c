#include "case.h"

typedef unsigned long long u64;
typedef long long i64;

#define WASI(name) __attribute__((import_module("wasi_snapshot_preview1"), import_name(name)))

struct io { const byte *base; u32 len; };

WASI("path_open") extern int w_open(u32, u32, const char *, u32, u32, u64, u64, u32, u32 *);
WASI("fd_seek") extern int w_seek(u32, i64, u32, u64 *);
WASI("fd_tell") extern int w_tell(u32, u64 *);
WASI("fd_pread") extern int w_pread(u32, const struct io *, u32, u64, u32 *);
WASI("fd_pwrite") extern int w_pwrite(u32, const struct io *, u32, u64, u32 *);
WASI("fd_read") extern int w_read(u32, const struct io *, u32, u32 *);
WASI("fd_write") extern int w_write(u32, const struct io *, u32, u32 *);
WASI("fd_close") extern int w_close(u32);
WASI("fd_fdstat_get") extern int w_probe(u32, void *);

void _initialize(void) {}

int fx_open(int writable, u32 *descriptor) {
    static const char path[] = "payload.bin";
    const u64 rights = (1ULL << 1) | (1ULL << 2) | (1ULL << 5) | ((u64)writable << 6);
    return w_open(3, 0, path, sizeof path - 1, 0, rights, 0, 0, descriptor);
}

int fx_seek(u32 fd, int value, int *result) {
    u64 offset = 0;
    int error = w_seek(fd, (i64)value, 0, &offset);
    if (!error) *result = (int)offset;
    return error;
}

int fx_tell(u32 fd, int *result) {
    u64 offset = 0;
    int error = w_tell(fd, &offset);
    if (!error) *result = (int)offset;
    return error;
}

int fx_pread(u32 fd, byte *data, u32 len, int offset, u32 *actual) {
    struct io io = {data, len};
    return w_pread(fd, &io, 1, (u64)offset, actual);
}

int fx_pwrite(u32 fd, const byte *data, u32 len, int offset, u32 *actual) {
    struct io io = {data, len};
    return w_pwrite(fd, &io, 1, (u64)offset, actual);
}

int fx_read(u32 fd, byte *data, u32 len, u32 *actual) {
    struct io io = {data, len};
    return w_read(fd, &io, 1, actual);
}

int fx_write(u32 fd, const byte *data, u32 len, u32 *actual) {
    struct io io = {data, len};
    return w_write(fd, &io, 1, actual);
}

int fx_close(u32 fd) {
    return w_close(fd);
}

int fx_probe(u32 fd) {
    u64 descriptor_stat[3];
    return w_probe(fd, descriptor_stat);
}
