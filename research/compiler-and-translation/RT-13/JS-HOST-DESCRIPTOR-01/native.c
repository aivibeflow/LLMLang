#define _POSIX_C_SOURCE 200809L
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>

enum { GRANT = 7, HANDLE = 31 };
static const char *fixture;
static int descriptor = -1;
static int active, read_only, ceiling, rows;

extern int transfer(long long requested, int grant, int skip_close);

static void comma(void) {
    if (rows++)
        putchar(',');
}

/* Admit only the runner's preassigned grant, with no guest path argument. */
int lease_acquire(int grant) {
    int result = -EACCES;
    if (grant == GRANT && descriptor < 0) {
        descriptor = open(fixture, read_only ? O_RDONLY : O_WRONLY);
        result = descriptor < 0 ? -errno : HANDLE;
        active = result == HANDLE;
    }
    comma();
    printf("[\"acquire\",%d,%d]", grant, result);
    return result;
}

/* Bound the delegated write and record the guest's exact bytes and OS result. */
int lease_write(int handle, const unsigned char *data, int length) {
    if (length < 0 || length > 3)
        return -EINVAL;
    int requested = length < ceiling ? length : ceiling;
    int result = -EBADF;
    if (handle == HANDLE && active) {
        ssize_t count = write(descriptor, data, (size_t)requested);
        result = count < 0 ? -errno : (int)count;
    }
    comma();
    printf("[\"write\",%d,%d,%d,\"", length, requested, result);
    for (int i = 0; i < length; i++)
        printf("%02x", (unsigned)data[i]);
    printf("\"]");
    return result;
}

/* Retire the issued handle using the existing OS descriptor. */
int lease_close(int handle) {
    int result = -EBADF;
    if (handle == HANDLE && active) {
        result = close(descriptor) == 0 ? 0 : -errno;
        if (result == 0)
            active = 0;
    }
    comma();
    printf("[\"close\",%d,%d]", handle, result);
    return result;
}

/* Read back actual descriptor visibility before harness-only cleanup. */
int main(int argc, char **argv) {
    if (argc != 7)
        return 2;
    fixture = argv[1];
    read_only = atoi(argv[4]);
    ceiling = atoi(argv[5]);
    printf("{\"events\":[");
    int status = transfer(strtoll(argv[3], NULL, 10), atoi(argv[2]), atoi(argv[6]));
    if (descriptor < 0) {
        printf("],\"status\":%d,\"probe\":null}\n", status);
    } else {
        int probe = fcntl(descriptor, F_GETFD) < 0 ? -errno : 0;
        printf("],\"status\":%d,\"probe\":%d}\n", status, probe);
        if (probe == 0 && close(descriptor) != 0)
            return 3;
    }
    return 0;
}
