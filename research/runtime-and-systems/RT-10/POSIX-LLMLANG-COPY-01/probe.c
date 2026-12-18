#define _POSIX_C_SOURCE 200809L
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <unistd.h>

/* Use small, different transfer boundaries while keeping the file contract. */
static int copy_contents(int input, int output) {
    unsigned char buffer[4093];
    for (;;) {
        ssize_t count = read(input, buffer, sizeof buffer);
        if (count < 0 && errno == EINTR) continue;
        if (count < 0) return errno;
        if (count == 0) return 0;
        ssize_t sent = 0;
        while (sent < count) {
            ssize_t amount = write(output, buffer + sent, (size_t)(count - sent));
            if (amount < 0 && errno == EINTR) continue;
            if (amount < 0) return errno;
            if (amount == 0) return EIO;
            sent += amount;
        }
    }
}

static int copy_file(const char *source, const char *destination) {
    int input = openat(AT_FDCWD, source, O_RDONLY | O_CLOEXEC);
    if (input < 0) return errno;
    int output = openat(AT_FDCWD, destination, O_WRONLY | O_CREAT | O_EXCL | O_CLOEXEC, 0600);
    if (output < 0) {
        int failure = errno;
        close(input);
        return failure;
    }
    int failure = copy_contents(input, output);
    if (close(output) < 0 && failure == 0) failure = errno;
    if (close(input) < 0 && failure == 0) failure = errno;
    return failure;
}

int main(int argc, char **argv) {
    if (argc != 3) return 2;
    int failure = copy_file(argv[1], argv[2]);
    if (failure == 0) return 0;
    fprintf(stderr, "errno=%d\n", failure);
    return 1;
}
