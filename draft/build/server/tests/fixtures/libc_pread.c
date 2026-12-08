#include <assert.h>
#include <errno.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static void check_pread(ssize_t (*read_at)(int, void *, size_t, off_t), int *own, int *other)
{
    char path[] = "pread-XXXXXX";
    int fd = mkstemp(path);
    assert(fd >= 0 && unlink(path) == 0);
    assert(write(fd, "ABC", 3) == 3);

    off_t offset = ((off_t)1 << 32) + 13;
    assert(pwrite(fd, "YZ", 2, offset) == 2);
    assert(lseek(fd, 2, SEEK_SET) == 2);
    int duplicate = dup(fd);
    assert(duplicate >= 0);

    *own = 41;
    *other = 73;
    char buffer[4] = {'?', '?', '?', '?'};
    assert(read_at(duplicate, buffer, sizeof buffer, offset) == 2);
    assert(memcmp(buffer, "YZ??", sizeof buffer) == 0 && *own == 41 && *other == 73);
    assert(read_at(duplicate, buffer, 1, 0) == 1);
    assert(memcmp(buffer, "AZ??", sizeof buffer) == 0 && *own == 41 && *other == 73);
    assert(read_at(duplicate, buffer, sizeof buffer, offset + 2) == 0);
    assert(memcmp(buffer, "AZ??", sizeof buffer) == 0 && *own == 41 && *other == 73);

    assert(read_at(duplicate, buffer, 1, -1) == -1 && *own == EINVAL && *other == 73);
    assert(read_at(-1, buffer, 1, 0) == -1 && *own == EBADF && *other == 73);
    assert(memcmp(buffer, "AZ??", sizeof buffer) == 0);
    assert(lseek(duplicate, 0, SEEK_CUR) == 2 && lseek(fd, 0, SEEK_CUR) == 2);
    assert(close(duplicate) == 0 && close(fd) == 0);

    int pipefd[2];
    assert(pipe(pipefd) == 0 && write(pipefd[1], "P", 1) == 1);
    *own = 41;
    *other = 73;
    assert(read_at(pipefd[0], buffer, 1, 0) == -1 && *own == ESPIPE && *other == 73);
    assert(read(pipefd[0], buffer, 1) == 1 && buffer[0] == 'P');
    assert(close(pipefd[0]) == 0 && close(pipefd[1]) == 0);
}

int main(void)
{
    int *adapter = llmlang_c_errno_location();
    int *host = &errno;
    assert(adapter != host);

    check_pread(llmlang_c_pread, adapter, host);
    check_pread(pread, host, adapter);
    return 0;
}
