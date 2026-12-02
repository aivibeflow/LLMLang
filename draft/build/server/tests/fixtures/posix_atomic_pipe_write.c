#include <assert.h>
#include <errno.h>
#include <fcntl.h>
#include <stddef.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static void check_atomic_write(ssize_t (*write_bytes)(int, const void *, size_t),
                               int *active_errno, int *other_errno)
{
    int pipe_ends[2];
    assert(pipe2(pipe_ends, O_NONBLOCK) == 0);
    assert(fpathconf(pipe_ends[1], _PC_PIPE_BUF) >= 2);
    const int capacity = fcntl(pipe_ends[1], F_GETPIPE_SZ);
    assert(capacity > 1);
    const size_t prefix_size = (size_t)capacity - 1;
    char *prefix = malloc(prefix_size);
    assert(prefix);
    memset(prefix, 'p', prefix_size);
    assert(write(pipe_ends[1], prefix, prefix_size) == (ssize_t)prefix_size);

    *active_errno = EDOM;
    *other_errno = ERANGE;
    assert(write_bytes(pipe_ends[1], "xy", 2) == -1);
    assert(*active_errno == EAGAIN && *other_errno == ERANGE);

    *active_errno = EDOM;
    assert(write_bytes(pipe_ends[1], "z", 1) == 1);
    assert(*active_errno == EDOM && *other_errno == ERANGE);
    assert(close(pipe_ends[1]) == 0);

    char buffer[4096];
    size_t read_size = 0;
    ssize_t count;
    while ((count = read(pipe_ends[0], buffer, sizeof buffer)) > 0) {
        assert(read_size + (size_t)count <= (size_t)capacity);
        for (ssize_t i = 0; i < count; ++i, ++read_size)
            assert(buffer[i] == (read_size < prefix_size ? 'p' : 'z'));
    }
    assert(count == 0 && read_size == (size_t)capacity);
    assert(close(pipe_ends[0]) == 0);
    free(prefix);
}

int main(void)
{
    int *host_errno = &errno;
    int *llmlang_errno = llmlang_c_errno_location();
    assert(host_errno != llmlang_errno);
    check_atomic_write(write, host_errno, llmlang_errno);
    check_atomic_write(llmlang_c_write, llmlang_errno, host_errno);
}
