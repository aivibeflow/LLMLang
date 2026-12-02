#include <assert.h>
#include <errno.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static void check_ftruncate(int (*resize)(int, off_t), int *own, int *other)
{
    char name[] = "truncate-XXXXXX";
    int file = mkstemp(name);
    assert(file >= 0 && unlink(name) == 0);
    assert(write(file, "ABC", 3) == 3);

    *own = 41;
    *other = 73;
    assert(resize(file, 2) == 0 && *own == 41 && *other == 73);
    assert(lseek(file, 0, SEEK_CUR) == 3);
    assert(resize(file, 5) == 0 && *own == 41 && *other == 73);
    assert(lseek(file, 0, SEEK_CUR) == 3);
    char bytes[6];
    assert(pread(file, bytes, sizeof bytes, 0) == 5);
    assert(memcmp(bytes, "AB\0\0\0", 5) == 0);

    // A narrowed 32-bit argument would turn this invalid length into zero.
    const off_t negative = -((off_t)1 << 33);
    assert(resize(file, negative) == -1 && *own == EINVAL && *other == 73);
    assert(resize(-1, 0) == -1 && *own == EBADF && *other == 73);
    assert(pread(file, bytes, sizeof bytes, 0) == 5);
    assert(close(file) == 0);
}

static void check_truncate(int (*resize)(const char *, off_t), int *own, int *other)
{
    char name[] = "truncate-path-XXXXXX";
    int file = mkstemp(name);
    assert(file >= 0 && write(file, "ABC", 3) == 3);

    *own = 41;
    *other = 73;
    assert(resize(name, 2) == 0 && *own == 41 && *other == 73);
    assert(lseek(file, 0, SEEK_CUR) == 3);
    assert(resize(name, 5) == 0 && *own == 41 && *other == 73);
    assert(lseek(file, 0, SEEK_CUR) == 3);

    const off_t negative = -((off_t)1 << 33);
    assert(resize(name, negative) == -1 && *own == EINVAL && *other == 73);
    assert(unlink(name) == 0);
    assert(resize(name, 0) == -1 && *own == ENOENT && *other == 73);
    char bytes[6];
    assert(pread(file, bytes, sizeof bytes, 0) == 5);
    assert(memcmp(bytes, "AB\0\0\0", 5) == 0);
    assert(close(file) == 0);
}

int main(void)
{
    int *adapter = llmlang_c_errno_location();
    int *host = &errno;
    assert(adapter != host);
    check_ftruncate(llmlang_c_ftruncate, adapter, host);
    check_ftruncate(ftruncate, host, adapter);
    check_truncate(llmlang_c_truncate, adapter, host);
    check_truncate(truncate, host, adapter);
    return 0;
}
