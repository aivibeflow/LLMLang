#include "counted_host.h"

#include <errno.h>
#include <limits.h>
#include <stddef.h>
#include <string.h>
#include <unistd.h>

#if !defined(__linux__) || !defined(__x86_64__) || defined(__ILP32__)
#error "The prototype requires Linux x86-64 System V LP64"
#endif

_Static_assert(CHAR_BIT == 8 && sizeof(int) == sizeof(int32_t) &&
               sizeof(size_t) == sizeof(uint64_t) && SSIZE_MAX == INT64_MAX,
               "Unexpected host ABI");

#ifndef LLMLANG_BOOTSTRAP_HOST_NO_ENTRY
int main(int argc, char **argv)
{
    if (argc == 0)
        return llmlang_bootstrap_program(0, NULL);
    return llmlang_bootstrap_program((uint64_t)(argc - 1), argv + 1);
}
#endif

int64_t llmlang_bootstrap_arg_at(char *const *args, uint64_t count, uint64_t index,
                                const uint8_t **bytes)
{
    if (count >= (uint64_t)INT_MAX || index >= count ||
        args == NULL || bytes == NULL || args[index] == NULL)
        return -EINVAL;
    size_t length = strlen(args[index]);
    if (length > INT64_MAX)
        return -EOVERFLOW;
    *bytes = (const uint8_t *)args[index];
    return (int64_t)length;
}

static int64_t transfer_result(ssize_t result, int saved_errno)
{
    int64_t outcome = result < 0 ? -(int64_t)errno : (int64_t)result;
    errno = saved_errno;
    return outcome;
}

int64_t llmlang_bootstrap_read(uint8_t *bytes, uint64_t capacity)
{
    if (capacity > (uint64_t)SSIZE_MAX || (capacity != 0 && bytes == NULL))
        return -EINVAL;
    if (capacity == 0)
        return 0;
    int saved_errno = errno;
    return transfer_result(read(STDIN_FILENO, bytes, (size_t)capacity), saved_errno);
}

int64_t llmlang_bootstrap_write(int32_t stream, const uint8_t *bytes, uint64_t length)
{
    if ((stream != STDOUT_FILENO && stream != STDERR_FILENO) ||
        length > (uint64_t)SSIZE_MAX || (length != 0 && bytes == NULL))
        return -EINVAL;
    if (length == 0)
        return 0;
    int saved_errno = errno;
    return transfer_result(write(stream, bytes, (size_t)length), saved_errno);
}
