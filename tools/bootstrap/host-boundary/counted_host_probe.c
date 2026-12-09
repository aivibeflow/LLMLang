#include "counted_host.h"

#include <assert.h>
#include <errno.h>
#include <stddef.h>
#include <string.h>
#include <unistd.h>

int32_t llmlang_bootstrap_program(uint64_t count, char *const *args)
{
    static const uint8_t diagnostic[] = {0x00, 0xff, '\n'};
    uint8_t storage[18];
    memset(storage, 0xa5, sizeof storage);
    const uint8_t *argument = storage;
    errno = EDOM;

    assert(llmlang_bootstrap_arg_at(args, count, count, &argument) == -EINVAL);
    assert(argument == storage);
    assert(llmlang_bootstrap_arg_at(args, UINT64_MAX, 0, &argument) == -EINVAL);
    assert(argument == storage);
    if (count == 0)
        return 47;

    assert(count == 2);
    assert(llmlang_bootstrap_arg_at(args, count, 0, &argument) == 0);
    assert(argument != NULL);
    assert(llmlang_bootstrap_arg_at(args, count, 1, &argument) == 4);
    if (memcmp(argument, "fail", 4) == 0) {
        assert(close(STDIN_FILENO) == 0);
        errno = EDOM;
        assert(llmlang_bootstrap_read(storage, 1) == -EBADF);
        assert(storage[0] == 0xa5 && errno == EDOM);
        return 48;
    }
    assert(memcmp(argument, "\xff" "arg", 4) == 0);

    assert(llmlang_bootstrap_read(NULL, 0) == 0);
    assert(llmlang_bootstrap_read(NULL, 1) == -EINVAL);
    assert(llmlang_bootstrap_read(storage, UINT64_MAX) == -EINVAL);
    assert(llmlang_bootstrap_write(STDOUT_FILENO, NULL, 0) == 0);
    assert(llmlang_bootstrap_write(STDOUT_FILENO, NULL, 1) == -EINVAL);
    assert(llmlang_bootstrap_write(STDOUT_FILENO, storage, UINT64_MAX) == -EINVAL);
    assert(llmlang_bootstrap_write(STDIN_FILENO, storage, 1) == -EINVAL);
    assert(errno == EDOM);

    assert(llmlang_bootstrap_read(storage + 1, 16) == 4);
    assert(llmlang_bootstrap_read(storage + 5, 12) == 0);
    for (size_t i = 5; i < sizeof storage; ++i)
        assert(storage[i] == 0xa5);
    assert(storage[0] == 0xa5 && errno == EDOM);

    int64_t written = llmlang_bootstrap_write(STDOUT_FILENO, storage + 1, 4);
    assert(errno == EDOM);
    if (written == -ENOSPC)
        return 49;
    assert(written == 4);
    assert(llmlang_bootstrap_write(STDERR_FILENO, diagnostic, sizeof diagnostic) ==
           sizeof diagnostic);
    return 37;
}
