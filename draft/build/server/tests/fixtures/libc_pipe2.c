#include <assert.h>
#include <errno.h>
#include <fcntl.h>
#include <sys/resource.h>
#include <unistd.h>

static void check_pipe2(int (*create_pipe)(int *, int), int *own, int *other)
{
    int pipefd[3] = {-1, -2, -3};
    *own = 41;
    *other = 73;
    assert(create_pipe(pipefd, 0) == 0 && *own == 41 && *other == 73);
    assert(pipefd[0] >= 0 && pipefd[1] >= 0 && pipefd[0] != pipefd[1] && pipefd[2] == -3);
    for (int end = 0; end < 2; ++end) {
        assert(fcntl(pipefd[end], F_GETFD) == 0);
        int status = fcntl(pipefd[end], F_GETFL);
        assert(status >= 0 && (status & O_NONBLOCK) == 0);
        assert(close(pipefd[end]) == 0);
    }

    *own = 41;
    *other = 73;
    assert(create_pipe(pipefd, O_CLOEXEC | O_NONBLOCK) == 0 && *own == 41 && *other == 73);
    assert(pipefd[0] >= 0 && pipefd[1] >= 0 && pipefd[0] != pipefd[1] && pipefd[2] == -3);
    for (int end = 0; end < 2; ++end) {
        assert(fcntl(pipefd[end], F_GETFD) == FD_CLOEXEC);
        int status = fcntl(pipefd[end], F_GETFL);
        assert(status >= 0 && (status & O_NONBLOCK) != 0);
    }

    char byte = '?';
    assert(read(pipefd[0], &byte, 1) == -1 && errno == EAGAIN && byte == '?');
    assert(write(pipefd[1], "P", 1) == 1);
    assert(read(pipefd[0], &byte, 1) == 1 && byte == 'P');
    assert(close(pipefd[1]) == 0);
    assert(read(pipefd[0], &byte, 1) == 0);
    int reader = pipefd[0];

    pipefd[0] = -1;
    pipefd[1] = -2;
    *own = 41;
    *other = 73;
    assert(create_pipe(pipefd, -1) == -1 && *own == EINVAL && *other == 73);
    assert(pipefd[0] == -1 && pipefd[1] == -2 && pipefd[2] == -3);

    struct rlimit saved;
    assert(getrlimit(RLIMIT_NOFILE, &saved) == 0);
    int next = dup(reader);
    assert(next >= 0 && close(next) == 0);
    struct rlimit limited = saved;
    // Exactly one descriptor is available, so failure must release any partial allocation.
    limited.rlim_cur = (rlim_t)next + 1;
    assert(setrlimit(RLIMIT_NOFILE, &limited) == 0);
    *own = 41;
    *other = 73;
    assert(create_pipe(pipefd, O_CLOEXEC) == -1 && *own == EMFILE && *other == 73);
    assert(pipefd[0] == -1 && pipefd[1] == -2 && pipefd[2] == -3);
    assert(dup(reader) == next && close(next) == 0);
    assert(setrlimit(RLIMIT_NOFILE, &saved) == 0);
    assert(close(reader) == 0);
}

int main(void)
{
    int *adapter = llmlang_c_errno_location();
    int *host = &errno;
    assert(adapter != host);

    check_pipe2(llmlang_c_pipe2, adapter, host);
    check_pipe2(pipe2, host, adapter);
    return 0;
}
