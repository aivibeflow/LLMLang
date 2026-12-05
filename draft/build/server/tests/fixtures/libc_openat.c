#include <assert.h>
#include <errno.h>
#include <fcntl.h>
#include <stdlib.h>
#include <sys/stat.h>
#include <unistd.h>

static int host_openat(int dirfd, const char *path, int flags, mode_t mode)
{
    return openat(dirfd, path, flags, mode);
}

static void check_openat(int (*open_file)(int, const char *, int, mode_t), int *own, int *other)
{
    char directory[] = "openat-XXXXXX";
    assert(mkdtemp(directory) != NULL);
    int dirfd = open(directory, O_RDONLY | O_DIRECTORY | O_CLOEXEC);
    assert(dirfd >= 0);

    mode_t previous_mask = umask(0027);
    *own = 41;
    *other = 73;
    int file = open_file(dirfd, "created", O_CREAT | O_EXCL | O_RDWR | O_CLOEXEC, 0666);
    assert(file >= 0 && *own == 41 && *other == 73);
    umask(previous_mask);

    struct stat status;
    assert(fstatat(dirfd, "created", &status, 0) == 0);
    assert(S_ISREG(status.st_mode) && (status.st_mode & 0777) == 0640);
    assert(fcntl(file, F_GETFD) == FD_CLOEXEC);
    assert(write(file, "Q", 1) == 1 && close(file) == 0);

    *own = 41;
    *other = 73;
    file = open_file(dirfd, "created", O_RDONLY, 0);
    assert(file >= 0 && *own == 41 && *other == 73);
    char byte = 0;
    assert(read(file, &byte, 1) == 1 && byte == 'Q' && close(file) == 0);
    assert(open_file(dirfd, "created", O_CREAT | O_EXCL | O_RDWR, 0600) == -1);
    assert(*own == EEXIST && *other == 73);
    assert(open_file(dirfd, "missing", O_RDONLY, 0) == -1);
    assert(*own == ENOENT && *other == 73);
    assert(open_file(-1, "created", O_RDONLY, 0) == -1);
    assert(*own == EBADF && *other == 73);
    assert(open_file(dirfd, NULL, O_RDONLY, 0) == -1);
    assert(*own == EFAULT && *other == 73);

    assert(unlinkat(dirfd, "created", 0) == 0 && close(dirfd) == 0);
    assert(rmdir(directory) == 0);
}

int main(void)
{
    int *adapter = llmlang_c_errno_location();
    int *host = &errno;
    assert(adapter != host);
    check_openat(llmlang_c_openat, adapter, host);
    check_openat(host_openat, host, adapter);
    return 0;
}
