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

static void check_dup3(int (*replace)(int, int, int), int *own, int *other)
{
    char source_name[] = "dup3-source-XXXXXX";
    int source = mkstemp(source_name);
    assert(source >= 0 && unlink(source_name) == 0);
    assert(write(source, "ABC", 3) == 3 && lseek(source, 0, SEEK_SET) == 0);
    char target_name[] = "dup3-target-XXXXXX";
    int target = mkstemp(target_name);
    assert(target >= 0 && unlink(target_name) == 0);
    assert(write(target, "xyz", 3) == 3 && lseek(target, 1, SEEK_SET) == 1);
    int old_alias = dup(target);
    assert(old_alias >= 0);

    *own = 41;
    *other = 73;
    assert(replace(source, source, O_CLOEXEC) == -1 && *own == EINVAL && *other == 73);
    assert(replace(source, target, O_NONBLOCK) == -1 && *own == EINVAL && *other == 73);
    assert(replace(-1, target, 0) == -1 && *own == EBADF && *other == 73);
    char byte;
    assert(pread(target, &byte, 1, 0) == 1 && byte == 'x');
    assert(lseek(target, 0, SEEK_CUR) == 1 && lseek(source, 0, SEEK_CUR) == 0);
    assert(fcntl(target, F_GETFD) == 0 && fcntl(source, F_GETFD) == 0);

    *own = 41;
    *other = 73;
    assert(replace(source, target, O_CLOEXEC) == target && *own == 41 && *other == 73);
    assert(fcntl(target, F_GETFD) == FD_CLOEXEC && fcntl(source, F_GETFD) == 0);
    assert(read(source, &byte, 1) == 1 && byte == 'A');
    assert(read(target, &byte, 1) == 1 && byte == 'B');
    assert(read(old_alias, &byte, 1) == 1 && byte == 'y');

    *own = 41;
    *other = 73;
    assert(replace(source, target, 0) == target && *own == 41 && *other == 73);
    assert(fcntl(target, F_GETFD) == 0);
    assert(read(target, &byte, 1) == 1 && byte == 'C');
    assert(close(source) == 0 && close(target) == 0 && close(old_alias) == 0);
}

int main(void)
{
    int *adapter = llmlang_c_errno_location();
    int *host = &errno;
    assert(adapter != host);
    check_dup(llmlang_c_dup, adapter, host);
    check_dup(dup, host, adapter);
    check_dup3(llmlang_c_dup3, adapter, host);
    check_dup3(dup3, host, adapter);
    return 0;
}
