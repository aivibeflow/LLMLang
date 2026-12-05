#include <assert.h>
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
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

static void check_offsets(int original, int duplicate, int independent, int replacement)
{
    assert(lseek(original, 0, SEEK_CUR) == 3);
    assert(lseek(duplicate, 0, SEEK_CUR) == 3);
    assert(lseek(independent, 0, SEEK_CUR) == 1);
    assert(lseek(replacement, 0, SEEK_CUR) == 2);
}

static void check_resize_identity(int (*resize_path)(const char *, off_t),
                                  int (*resize_fd)(int, off_t), int *own, int *other)
{
    char name[] = "resize-original-XXXXXX";
    int original = mkstemp(name);
    assert(original >= 0 && write(original, "ABC", 3) == 3);
    int duplicate = dup(original);
    int independent = open(name, O_RDONLY);
    assert(duplicate >= 0 && independent >= 0);
    assert(lseek(duplicate, 2, SEEK_SET) == 2 && lseek(original, 0, SEEK_CUR) == 2);
    assert(lseek(original, 3, SEEK_SET) == 3);
    assert(lseek(independent, 1, SEEK_SET) == 1);

    char replacement_name[] = "resize-replacement-XXXXXX";
    int replacement = mkstemp(replacement_name);
    assert(replacement >= 0 && write(replacement, "XYZ", 3) == 3);
    assert(lseek(replacement, 2, SEEK_SET) == 2);
    assert(rename(replacement_name, name) == 0);

    *own = 41;
    *other = 73;
    assert(resize_path(name, 1) == 0 && *own == 41 && *other == 73);
    check_offsets(original, duplicate, independent, replacement);
    char bytes[4];
    assert(pread(original, bytes, sizeof bytes, 0) == 3 && memcmp(bytes, "ABC", 3) == 0);
    assert(pread(replacement, bytes, sizeof bytes, 0) == 1 && bytes[0] == 'X');

    *own = 41;
    *other = 73;
    assert(resize_fd(duplicate, 2) == 0 && *own == 41 && *other == 73);
    check_offsets(original, duplicate, independent, replacement);
    assert(pread(independent, bytes, sizeof bytes, 0) == 2 && memcmp(bytes, "AB", 2) == 0);
    assert(pread(replacement, bytes, sizeof bytes, 0) == 1 && bytes[0] == 'X');
    assert(unlink(name) == 0);
    assert(close(replacement) == 0 && close(independent) == 0);
    assert(close(duplicate) == 0 && close(original) == 0);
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
    check_resize_identity(llmlang_c_truncate, llmlang_c_ftruncate, adapter, host);
    check_resize_identity(truncate, ftruncate, host, adapter);
    return 0;
}
