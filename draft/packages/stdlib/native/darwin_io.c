/* Darwin SDK adapter for stdlib.io. Nonnegative values carry native success
 * results. Negative values carry one of these private portable status codes. */
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <stdint.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

enum io_failure {
    INVALID_INPUT = -1,
    INVALID_ACCESS = -2,
    NOT_FOUND = -3,
    ALREADY_EXISTS = -4,
    PERMISSION_DENIED = -5,
    NOT_REGULAR_FILE = -6,
    INTERRUPTED = -7,
    STORAGE_FULL = -8,
    UNSUPPORTED = -9,
    OTHER = -10,
};

static enum io_failure failure(int error) {
    switch (error) {
    case EPERM: case EACCES: case EROFS: return PERMISSION_DENIED;
    case EINTR: return INTERRUPTED;
    case ENOSPC: case EDQUOT: return STORAGE_FULL;
    case ENOSYS: case ENOTSUP: case EOPNOTSUPP: return UNSUPPORTED;
    default: return OTHER;
    }
}

intptr_t llmlang_darwin_open(const uint8_t *bytes, size_t length, int options) {
    char path[PATH_MAX];
    if (length == 0) return NOT_FOUND;
    if (length >= sizeof(path) || memchr(bytes, 0, length)) return INVALID_INPUT;
    memcpy(path, bytes, length);
    path[length] = '\0';

    /* Bits are defined by the stdlib publisher, not by Darwin. */
    const int access = options & 3;
    if (access == 3 || (options & ~63) || (access == 0 && options != 0))
        return INVALID_INPUT;
    int flags = O_CLOEXEC | O_NONBLOCK | O_NOCTTY;
    flags |= access == 0 ? O_RDONLY : access == 1 ? O_WRONLY : O_RDWR;
    if (options & 4) flags |= O_CREAT;
    if (options & 8) flags |= O_EXCL;
    if (options & 16) flags |= O_TRUNC;
    if (options & 32) flags |= O_APPEND;
    int fd = open(path, flags, 0666);
    struct stat metadata;
    if (fd < 0) {
        const int error = errno;
        switch (error) {
        case ENOENT: return NOT_FOUND;
        case EEXIST: return (flags & O_EXCL) ? ALREADY_EXISTS : OTHER;
        case EISDIR: return NOT_REGULAR_FILE;
        case ENAMETOOLONG: case EILSEQ: return INVALID_INPUT;
        case ENXIO: case ENODEV: case EOPNOTSUPP:
            if (stat(path, &metadata) == 0 && !S_ISREG(metadata.st_mode))
                return NOT_REGULAR_FILE;
            break;
        }
        return failure(error);
    }
    if (fstat(fd, &metadata) < 0) {
        const int error = errno;
        close(fd);
        return failure(error);
    }
    if (!S_ISREG(metadata.st_mode)) {
        close(fd);
        return NOT_REGULAR_FILE;
    }
    return fd;
}

intptr_t llmlang_darwin_stream(int fd) {
    if (fd < STDIN_FILENO || fd > STDERR_FILENO) return INVALID_ACCESS;
    const int copy = fcntl(fd, F_DUPFD_CLOEXEC, STDERR_FILENO + 1);
    if (copy < 0) return errno == EBADF ? INVALID_ACCESS : failure(errno);
    const int flags = fcntl(copy, F_GETFL);
    if (flags < 0) {
        const int error = errno;
        close(copy);
        return error == EBADF ? INVALID_ACCESS : failure(error);
    }
    const int mode = flags & O_ACCMODE;
    if (mode != O_RDWR && mode != (fd == STDIN_FILENO ? O_RDONLY : O_WRONLY)) {
        close(copy);
        return INVALID_ACCESS;
    }
    return copy;
}

intptr_t llmlang_darwin_read(int fd, uint8_t *dst, size_t len) {
    const ssize_t count = read(fd, dst, len > INT_MAX ? INT_MAX : len);
    return count < 0 ? failure(errno) : count;
}

intptr_t llmlang_darwin_write(int fd, const uint8_t *src, size_t len) {
    const ssize_t count = write(fd, src, len > INT_MAX ? INT_MAX : len);
    return count < 0 ? failure(errno) : count;
}

intptr_t llmlang_darwin_seek(int fd, int64_t offset, int origin) {
    const int origins[] = {SEEK_SET, SEEK_CUR, SEEK_END};
    if (origin < 0 || origin > 2) return INVALID_INPUT;
    const off_t position = lseek(fd, offset, origins[origin]);
    if (position >= 0) return position;
    const int error = errno;
    if (error == EINVAL || error == EOVERFLOW) return INVALID_INPUT;
    if (error == ESPIPE) return UNSUPPORTED;
    return failure(error);
}

intptr_t llmlang_darwin_close(int fd) {
    return close(fd) < 0 ? failure(errno) : 0;
}
