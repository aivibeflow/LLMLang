#include <assert.h>
#include <errno.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static void check_fsync(int (*sync_file)(int), int *own, int *other)
{
    char path[] = "fsync-XXXXXX";
    int fd = mkstemp(path);
    assert(fd >= 0 && unlink(path) == 0);
    assert(write(fd, "ABC", 3) == 3 && lseek(fd, 1, SEEK_SET) == 1);
    int duplicate = dup(fd);
    assert(duplicate >= 0);

    *own = 41;
    *other = 73;
    assert(sync_file(duplicate) == 0 && *own == 41 && *other == 73);
    assert(lseek(duplicate, 0, SEEK_CUR) == 1 && lseek(fd, 0, SEEK_CUR) == 1);
    assert(close(fd) == 0);
    char buffer[2];
    assert(read(duplicate, buffer, sizeof buffer) == 2 && memcmp(buffer, "BC", 2) == 0);
    assert(close(duplicate) == 0);

    assert(sync_file(-1) == -1 && *own == EBADF && *other == 73);
    int pipefd[2];
    assert(pipe(pipefd) == 0 && write(pipefd[1], "P", 1) == 1);
    *own = 41;
    *other = 73;
    assert(sync_file(pipefd[1]) == -1 && *own == EINVAL && *other == 73);
    assert(read(pipefd[0], buffer, 1) == 1 && buffer[0] == 'P');
    assert(close(pipefd[0]) == 0 && close(pipefd[1]) == 0);
}

int main(void)
{
    int *adapter = llmlang_c_errno_location();
    int *host = &errno;
    assert(adapter != host);

    check_fsync(llmlang_c_fsync, adapter, host);
    check_fsync(fsync, host, adapter);
    return 0;
}
