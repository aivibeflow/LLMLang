#include <assert.h>
#include <errno.h>
#include <stdlib.h>
#include <unistd.h>

static void check_seek(off_t (*seek)(int, off_t, int), int *own, int *other)
{
    char name[] = "seek-XXXXXX";
    int file = mkstemp(name);
    int pipe_ends[2];
    assert(file >= 0);
    assert(unlink(name) == 0);
    assert(write(file, "ABC", 3) == 3);
    assert(pipe(pipe_ends) == 0);

    *own = 41;
    *other = 73;
    const off_t large = ((off_t)1 << 33) + 17;
    assert(seek(file, large, SEEK_SET) == large);
    assert(seek(file, -1, SEEK_END) == 2);
    assert(*own == 41 && *other == 73);
    char byte = 0;
    assert(read(file, &byte, 1) == 1 && byte == 'C');
    assert(seek(file, 0, SEEK_CUR) == 3);
    assert(*own == 41 && *other == 73);

    assert(seek(file, -1, SEEK_SET) == -1 && *own == EINVAL && *other == 73);
    assert(seek(file, 0, SEEK_CUR) == 3 && *own == EINVAL && *other == 73);
    assert(seek(-1, 0, SEEK_CUR) == -1 && *own == EBADF && *other == 73);
    assert(seek(pipe_ends[0], 0, SEEK_CUR) == -1 && *own == ESPIPE && *other == 73);

    assert(close(pipe_ends[1]) == 0 && close(pipe_ends[0]) == 0 && close(file) == 0);
}

int main(void)
{
    int *adapter = llmlang_c_errno_location();
    int *host = &errno;
    assert(adapter != host);
    check_seek(llmlang_c_lseek, adapter, host);
    check_seek(lseek, host, adapter);
    return 0;
}
