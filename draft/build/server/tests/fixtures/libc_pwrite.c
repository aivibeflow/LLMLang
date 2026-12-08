#include <assert.h>
#include <errno.h>
#include <fcntl.h>
#include <signal.h>
#include <stdlib.h>
#include <string.h>
#include <sys/resource.h>
#include <unistd.h>

static void check_pwrite(ssize_t (*write_at)(int, const void *, size_t, off_t), int *own, int *other)
{
    char path[] = "pwrite-XXXXXX";
    int fd = mkstemp(path);
    assert(fd >= 0 && unlink(path) == 0);
    assert(write(fd, "ABC", 3) == 3);
    assert(lseek(fd, 2, SEEK_SET) == 2);
    int duplicate = dup(fd);
    assert(duplicate >= 0);

    off_t offset = ((off_t)1 << 32) + 13;
    char output[4] = {'?', '?', '?', '?'};
    *own = 41;
    *other = 73;
    assert(write_at(duplicate, "YZ", 2, offset) == 2 && *own == 41 && *other == 73);
    assert(write_at(duplicate, "", 0, offset + 4) == 0 && *own == 41 && *other == 73);
    assert(pread(fd, output, sizeof output, offset) == 2);
    assert(memcmp(output, "YZ??", sizeof output) == 0);
    assert(pread(fd, output, 3, 0) == 3 && memcmp(output, "ABC", 3) == 0);

    struct rlimit saved;
    assert(getrlimit(RLIMIT_FSIZE, &saved) == 0);
    struct rlimit limited = saved;
    limited.rlim_cur = (rlim_t)(offset + 3);
    assert(saved.rlim_cur >= limited.rlim_cur);
    struct sigaction ignore = {.sa_handler = SIG_IGN};
    struct sigaction previous;
    assert(sigemptyset(&ignore.sa_mask) == 0);
    assert(sigaction(SIGXFSZ, &ignore, &previous) == 0);
    assert(setrlimit(RLIMIT_FSIZE, &limited) == 0);
    *own = 41;
    *other = 73;
    assert(write_at(duplicate, "QR", 2, offset + 2) == 1 && *own == 41 && *other == 73);
    assert(write_at(duplicate, "R", 1, offset + 3) == -1 && *own == EFBIG && *other == 73);
    assert(setrlimit(RLIMIT_FSIZE, &saved) == 0);
    assert(sigaction(SIGXFSZ, &previous, NULL) == 0);
    assert(pread(fd, output, sizeof output, offset) == 3 && memcmp(output, "YZQ", 3) == 0);

    assert(write_at(duplicate, "X", 1, -1) == -1 && *own == EINVAL && *other == 73);
    assert(write_at(-1, "X", 1, 0) == -1 && *own == EBADF && *other == 73);
    assert(pread(fd, output, 3, 0) == 3 && memcmp(output, "ABC", 3) == 0);

    int flags = fcntl(fd, F_GETFL);
    assert(flags >= 0 && fcntl(fd, F_SETFL, flags | O_APPEND) == 0);
    *own = 41;
    *other = 73;
    assert(write_at(duplicate, "S", 1, 0) == 1 && *own == 41 && *other == 73);
    assert(pread(fd, output, sizeof output, offset) == 4 && memcmp(output, "YZQS", 4) == 0);
    assert(pread(fd, output, 3, 0) == 3 && memcmp(output, "ABC", 3) == 0);
    assert(lseek(duplicate, 0, SEEK_CUR) == 2 && lseek(fd, 0, SEEK_CUR) == 2);
    assert(close(duplicate) == 0 && close(fd) == 0);

    int pipefd[2];
    assert(pipe(pipefd) == 0 && write(pipefd[1], "P", 1) == 1);
    *own = 41;
    *other = 73;
    assert(write_at(pipefd[1], "X", 1, 0) == -1 && *own == ESPIPE && *other == 73);
    assert(close(pipefd[1]) == 0);
    assert(read(pipefd[0], output, sizeof output) == 1 && output[0] == 'P');
    assert(close(pipefd[0]) == 0);
}

int main(void)
{
    int *adapter = llmlang_c_errno_location();
    int *host = &errno;
    assert(adapter != host);

    check_pwrite(llmlang_c_pwrite, adapter, host);
    check_pwrite(pwrite, host, adapter);
    return 0;
}
