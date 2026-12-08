#include <assert.h>
#include <errno.h>
#include <stdlib.h>
#include <sys/stat.h>
#include <unistd.h>

static void check_fchmod(int (*set_mode)(int, mode_t), int *own, int *other)
{
    char path[] = "fchmod-XXXXXX";
    int fd = mkstemp(path);
    assert(fd >= 0 && unlink(path) == 0);
    assert(lseek(fd, 3, SEEK_SET) == 3);

    mode_t saved_umask = umask(0777);
    *own = 41;
    *other = 73;
    assert(set_mode(fd, 0641) == 0 && *own == 41 && *other == 73);
    umask(saved_umask);

    struct stat result;
    assert(fstat(fd, &result) == 0);
    assert(S_ISREG(result.st_mode) && (result.st_mode & 07777) == 0641);
    assert(lseek(fd, 0, SEEK_CUR) == 3);
    assert(close(fd) == 0);

    *own = 41;
    *other = 73;
    assert(set_mode(fd, 0600) == -1 && *own == EBADF && *other == 73);
}

int main(void)
{
    int *adapter = llmlang_c_errno_location();
    int *host = &errno;
    assert(adapter != host);
    check_fchmod(llmlang_c_fchmod, adapter, host);
    check_fchmod(fchmod, host, adapter);
    return 0;
}
