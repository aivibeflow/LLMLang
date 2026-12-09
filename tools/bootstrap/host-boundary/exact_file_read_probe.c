/* Test-only Linux x86-64 boundary for the v24 exact file read. */
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <stdint.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

#if !defined(__linux__) || !defined(__x86_64__) || defined(__ILP32__)
#error "The probe requires Linux x86-64 System V LP64"
#endif
_Static_assert(CHAR_BIT == 8 && SSIZE_MAX == INT64_MAX, "Unexpected host ABI");

static ssize_t read_retry(int fd, void *bytes, size_t length)
{
    ssize_t count;
    do {
        count = read(fd, bytes, length);
    } while (count < 0 && errno == EINTR);
    return count;
}

static int64_t read_regular(int fd, uint8_t *output, size_t length)
{
    struct stat metadata;
    if (fstat(fd, &metadata) < 0)
        return -errno;
    if (!S_ISREG(metadata.st_mode))
        return -EINVAL;

    size_t used = 0;
    while (used < length) {
        ssize_t count = read_retry(fd, output + used, length - used);
        if (count < 0)
            return -errno;
        if (count == 0)
            return -EMSGSIZE;
        used += (size_t)count;
    }

    uint8_t extra;
    ssize_t count = read_retry(fd, &extra, 1);
    if (count < 0)
        return -errno;
    return count == 0 ? (int64_t)used : -EMSGSIZE;
}

/* path borrows path_length bytes. output is private caller scratch with
 * length writable bytes. Only a nonnegative return publishes that many
 * bytes. On refusal the scratch contents are unspecified. */
int64_t llmlang_bootstrap_read_exact_file(const uint8_t *path, uint64_t path_length,
                                         uint8_t *output, uint64_t length)
{
    char name[PATH_MAX];
    if (path == NULL || length > (uint64_t)SSIZE_MAX || (output == NULL && length != 0))
        return -EINVAL;
    if (path_length >= sizeof(name))
        return -ENAMETOOLONG;
    if (memchr(path, '\0', (size_t)path_length) != NULL)
        return -EINVAL;
    memcpy(name, path, (size_t)path_length);
    name[path_length] = '\0';

    int saved_errno = errno;
    int fd;
    do {
        fd = open(name, O_RDONLY | O_NONBLOCK | O_NOFOLLOW | O_CLOEXEC);
    } while (fd < 0 && errno == EINTR);
    int64_t result = -errno;
    if (fd >= 0) {
        result = read_regular(fd, output, (size_t)length);
        /* Drop the acquired descriptor once, matching the Rust file drop. */
        (void)close(fd);
    }
    errno = saved_errno;
    return result;
}
