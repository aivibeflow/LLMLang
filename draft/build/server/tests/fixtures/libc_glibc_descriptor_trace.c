#include <assert.h>
#include <errno.h>
#include <fcntl.h>
#include <gnu/libc-version.h>
#include <inttypes.h>
#include <stdio.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

#ifdef USE_LLMLANG
#define OPEN_AT llmlang_c_openat
#define READ_AT llmlang_c_pread
#define CLOSE_FD llmlang_c_close
#else
#define OPEN_AT openat
#define READ_AT pread
#define CLOSE_FD close
#endif

_Static_assert(sizeof(off_t) == 8, "the differential requires 64-bit file offsets");

static int *error_slot(void)
{
#ifdef USE_LLMLANG
    return llmlang_c_errno_location();
#else
    return &errno;
#endif
}

static void seed_errno(void)
{
    errno = 73;
    *error_slot() = 41;
}

static int check_errno(int expected)
{
    int actual = *error_slot();
    assert(actual == expected);
#ifdef USE_LLMLANG
    assert(errno == 73);
#endif
    return actual;
}

int main(void)
{
    const off_t offset = INT64_C(1) << 33;
    assert(mkdir("original", 0700) == 0);
    int dir = open("original", O_RDONLY | O_DIRECTORY);
    assert(dir >= 0 && rename("original", "moved") == 0);
    assert(mkdir("original", 0700) == 0);
    int decoy = open("original/item", O_WRONLY | O_CREAT | O_EXCL, 0600);
    assert(decoy >= 0 && write(decoy, "X", 1) == 1 && close(decoy) == 0);

    mode_t old_mask = umask(0027);
    seed_errno();
    int fd = OPEN_AT(dir, "item", O_CREAT | O_EXCL | O_RDWR | O_CLOEXEC, 0666);
    assert(fd >= 0);
    int open_error = check_errno(41);
    umask(old_mask);

    struct stat opened;
    struct stat moved;
    struct stat replacement;
    assert(fstat(fd, &opened) == 0 && fstatat(dir, "item", &moved, 0) == 0);
    assert(stat("original/item", &replacement) == 0);
    assert(opened.st_dev == moved.st_dev && opened.st_ino == moved.st_ino);
    assert(opened.st_dev != replacement.st_dev || opened.st_ino != replacement.st_ino);
    assert((opened.st_mode & 0777) == 0640);
    int cloexec = fcntl(fd, F_GETFD);
    assert(cloexec == FD_CLOEXEC);
    printf("glibc %s\n", gnu_get_libc_version());
    printf("openat mode=%o cloexec=%d errno=%d\n", (unsigned)(opened.st_mode & 0777),
           cloexec, open_error);

    assert(pwrite(fd, "YZ", 2, offset) == 2 && lseek(fd, 1, SEEK_SET) == 1);
    assert(unlinkat(dir, "item", 0) == 0);
    seed_errno();
    int missing = OPEN_AT(dir, "item", O_RDONLY, 0);
    assert(missing == -1);
    printf("openat after unlink result=%d errno=%d\n", missing, check_errno(ENOENT));

    char buffer[] = "????";
    seed_errno();
    ssize_t count = READ_AT(fd, buffer, 4, offset);
    assert(count == 2 && memcmp(buffer, "YZ??", 4) == 0);
    int read_error = check_errno(41);
    off_t cursor = lseek(fd, 0, SEEK_CUR);
    assert(cursor == 1);
    printf("pread result=%zd bytes=%.4s cursor=%jd errno=%d\n", count, buffer,
           (intmax_t)cursor, read_error);
    seed_errno();
    count = READ_AT(fd, buffer, 4, offset + 2);
    assert(count == 0 && memcmp(buffer, "YZ??", 4) == 0);
    printf("pread at EOF result=%zd errno=%d\n", count, check_errno(41));

    seed_errno();
    int closed = CLOSE_FD(fd);
    assert(closed == 0);
    printf("close result=%d errno=%d\n", closed, check_errno(41));
    seed_errno();
    closed = CLOSE_FD(fd);
    assert(closed == -1);
    printf("second close result=%d errno=%d\n", closed, check_errno(EBADF));

    assert(close(dir) == 0 && unlink("original/item") == 0);
    assert(rmdir("original") == 0 && rmdir("moved") == 0);
    return 0;
}
