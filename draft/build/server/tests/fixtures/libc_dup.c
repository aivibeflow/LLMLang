#include <assert.h>
#include <errno.h>
#include <fcntl.h>
#include <stdlib.h>
#include <unistd.h>

static void check_dup(int (*duplicate)(int), int *own, int *other)
{
    char name[] = "dup-XXXXXX";
    int file = mkstemp(name);
    assert(file >= 0 && unlink(name) == 0);
    assert(write(file, "ABC", 3) == 3 && lseek(file, 0, SEEK_SET) == 0);
    assert(fcntl(file, F_SETFD, FD_CLOEXEC) == 0);
    int lowest = dup(file);
    assert(lowest >= 0 && close(lowest) == 0);

    *own = 41;
    *other = 73;
    int alias = duplicate(file);
    assert(alias == lowest && *own == 41 && *other == 73);
    assert(fcntl(file, F_GETFD) == FD_CLOEXEC && fcntl(alias, F_GETFD) == 0);
    char byte;
    assert(read(file, &byte, 1) == 1 && byte == 'A');
    assert(read(alias, &byte, 1) == 1 && byte == 'B');
    assert(close(file) == 0);
    assert(read(alias, &byte, 1) == 1 && byte == 'C');

    *own = 41;
    *other = 73;
    assert(duplicate(file) == -1 && *own == EBADF && *other == 73);
    assert(close(alias) == 0);
}

int main(void)
{
    int *adapter = llmlang_c_errno_location();
    int *host = &errno;
    assert(adapter != host);
    check_dup(llmlang_c_dup, adapter, host);
    check_dup(dup, host, adapter);
    return 0;
}
