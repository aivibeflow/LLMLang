// Test the maintained Linux v57 C header and actual exported symbols.
#define _GNU_SOURCE
#include <assert.h>
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <unistd.h>
#include "observer.h"

#define FAIL(call, code) do {              \
    LLMLANG_ERRNO = 0;                     \
    errno = EDOM;                          \
    assert((call) == -1);                  \
    assert(LLMLANG_ERRNO == (code));       \
    assert(errno == EDOM);                 \
} while (0)

int main(void) {
    int *slot = llmlang_c_errno_location();
    assert(slot && slot != &errno && *slot == 0);
    char byte = 'x';
    int pair[2] = {-1, -1};
    FAIL(llmlang_c_read(-1, &byte, 1), EBADF);
    FAIL(llmlang_c_write(-1, &byte, 1), EBADF);
    FAIL(llmlang_c_pread(-1, &byte, 1, 0), EBADF);
    FAIL(llmlang_c_pwrite(-1, &byte, 1, 0), EBADF);
    FAIL(llmlang_c_openat(-1, "relative", O_RDONLY, 0), EBADF);
    FAIL(llmlang_c_close(-1), EBADF);
    FAIL(llmlang_c_lseek(-1, 0, SEEK_SET), EBADF);
    FAIL(llmlang_c_ftruncate(-1, 0), EBADF);
    FAIL(llmlang_c_truncate("", 0), ENOENT);
    FAIL(llmlang_c_dup(-1), EBADF);
    FAIL(llmlang_c_dup3(-1, -1, 0), EINVAL);
    FAIL(llmlang_c_pipe2(pair, -1), EINVAL);
    assert(pair[0] == -1 && pair[1] == -1);
    FAIL(llmlang_c_fsync(-1), EBADF);
    FAIL(llmlang_c_fchmod(-1, 0600), EBADF);
    *slot = 43;
    assert(!llmlang_c_pipe2(pair, 0));
    assert(llmlang_c_write(pair[1], &byte, 1) == 1);
    byte = 0;
    assert(llmlang_c_read(pair[0], &byte, 1) == 1 && byte == 'x');
    assert(!llmlang_c_close(pair[0]) && !llmlang_c_close(pair[1]));
    assert(slot == llmlang_c_errno_location() && *slot == 43 && errno == EDOM);
}
