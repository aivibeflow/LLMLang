#include <errno.h>
#include <fcntl.h>
#include <stddef.h>
#include <sys/stat.h>
#include <unistd.h>

static int operation, failure, calls, close_failures;
static int closed_fd = -1;
static struct stat selected;

void script_io(int kind, const char *path, int error) {
    if (stat(path, &selected) < 0) _exit(70);
    operation = kind;
    failure = error;
    calls = 0;
    closed_fd = -1;
    close_failures = 0;
}

int script_close_failed(void) {
    return close_failures;
}

int script_calls(void) {
    operation = 0;
    return calls;
}

static int matches(int fd, int kind) {
    struct stat actual;
    return operation == kind && fstat(fd, &actual) == 0
        && actual.st_dev == selected.st_dev && actual.st_ino == selected.st_ino;
}

ssize_t __real_read(int fd, void *buffer, size_t count);
ssize_t __wrap_read(int fd, void *buffer, size_t count) {
    if (matches(fd, 1)) {
        int flags = fcntl(fd, F_GETFD);
        if (flags < 0 || !(flags & FD_CLOEXEC)) _exit(72);
        switch (++calls) {
            case 1: errno = EINTR; return -1;
            case 2: if (count > 2) count = 2; break;
            case 3:
                operation = 0;
                if (failure) { errno = failure; return -1; }
                break;
        }
    }
    return __real_read(fd, buffer, count);
}

ssize_t __real_write(int fd, const void *buffer, size_t count);
ssize_t __wrap_write(int fd, const void *buffer, size_t count) {
    if (matches(fd, 2)) {
        switch (++calls) {
            case 1: errno = EINTR; return -1;
            case 2: if (count > 2) count = 2; break;
            case 3:
                operation = 0;
                if (!failure) return 0;
                errno = failure;
                return -1;
        }
    }
    return __real_write(fd, buffer, count);
}

int __real_close(int fd);
int __wrap_close(int fd) {
    if (operation == 3 && fd == closed_fd) {
        ++calls;
        return __real_close(fd);
    }
    if (matches(fd, 4)) {
        ++calls;
        return __real_close(fd);
    }
    if (matches(fd, 3)) {
        closed_fd = fd;
        ++calls;
        // A Linux close error can arrive after the descriptor has been released.
        if (__real_close(fd) < 0) _exit(71);
        ++close_failures;
        errno = failure;
        return -1;
    }
    return __real_close(fd);
}


#ifdef LLMLANG_RAW_SYSCALL_TEST
#include <stdint.h>
#include <sys/syscall.h>

intptr_t script_raw_syscall(uintptr_t number, const uintptr_t args[6]) {
    intptr_t result;
    switch (number) {
        case SYS_read:
            result = __wrap_read((int)args[0], (void *)args[1], args[2]);
            break;
        case SYS_write:
            result = __wrap_write((int)args[0], (const void *)args[1], args[2]);
            break;
        case SYS_fstat:
            if (matches((int)args[0], 4)) {
                ++calls;
                return -failure;
            }
            result = syscall((long)number, args[0], args[1]);
            break;
        case SYS_close:
            result = __wrap_close((int)args[0]);
            break;
        default:
            result = syscall((long)number, args[0], args[1], args[2], args[3], args[4], args[5]);
            break;
    }
    return result == -1 ? -errno : result;
}
#endif
