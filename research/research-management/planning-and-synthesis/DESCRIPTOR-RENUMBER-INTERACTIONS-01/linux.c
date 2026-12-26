#define _POSIX_C_SOURCE 200809L
#include "case.h"
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/stat.h>
#include <unistd.h>

int input_read(u32 fd, byte *buffer, u32 *actual) {
    ssize_t size = read((int)fd, buffer, 1);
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

int input_transfer(u32 mode, u32 from, u32 to) {
    if (dup2((int)from, (int)to) < 0) return errno;
    return mode == 1 && from != to ? input_close(from) : 0;
}

int main(int argc, char **argv) {
    if (argc != 6) return 80;
    struct stat left, right;
    if (fstat(0, &left) < 0 || fstat(1, &right) < 0) return 81;
    if (!S_ISREG(left.st_mode) || !S_ISREG(right.st_mode) || left.st_ino == right.st_ino) return 82;
    FILE *out = fdopen(atoi(argv[5]), "w");
    if (!out) return 83;
    perform((u32)strtoul(argv[1], 0, 10), (u32)strtoul(argv[2], 0, 10),
            (u32)strtoul(argv[3], 0, 10), (u32)strtoul(argv[4], 0, 10));
    fputs("{\"events\":[", out);
    for (int i = 0; i < event_count(); ++i) {
        const struct event *r = event_base() + i;
        fprintf(out, "%s[%d,%d,%d,%d,%d,%d]", i ? "," : "", r->op, r->slot, r->target,
                r->error, r->count, r->value);
    }
    fputs("]}\n", out);
    return fclose(out) == 0 ? 0 : 84;
}
