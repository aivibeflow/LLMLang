#define _GNU_SOURCE
#include <assert.h>
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/syscall.h>
#include <unistd.h>

#if !defined(__linux__) || !defined(__x86_64__) || !defined(__LP64__)
#error "Linux x86-64 LP64 required"
#endif

enum { OUTPUT_BYTES = 144, MODE_OFFSET = 24 };
struct output {
    uint64_t before;
    _Alignas(8) unsigned char bytes[OUTPUT_BYTES];
    uint64_t after;
};

_Static_assert(SYS_stat == 4, "native stat number");
_Static_assert(PATH_MAX == 4096, "Linux path argument extent");
_Static_assert(offsetof(struct output, bytes) == 8, "leading guard adjacency");
_Static_assert(offsetof(struct output, after) == 8 + OUTPUT_BYTES, "trailing guard adjacency");

static void check_error(const char *path, int result, struct output *output)
{
    errno = 0;
    assert(syscall(SYS_stat, path, output->bytes) == -1);
    assert(errno == result);
    assert(output->before == 17 && output->after == 19);
}

int main(void)
{
    char directory[] = "stat-review-XXXXXX";
    assert(mkdtemp(directory) != NULL);
    int previous = open(".", O_RDONLY | O_DIRECTORY | O_CLOEXEC);
    assert(previous >= 0);
    assert(chdir(directory) == 0);
    int file = open("target", O_WRONLY | O_CREAT | O_EXCL, 0600);
    assert(file >= 0 && close(file) == 0);
    assert(symlink("target", "link") == 0);

    struct output output = {.before = 17, .after = 19};
    struct stat expected;
    assert(stat("target", &expected) == 0);
    const char path_with_suffix[] = "link\0ignored";
    assert(syscall(SYS_stat, path_with_suffix, output.bytes) == 0);
    uint32_t mode;
    memcpy(&mode, output.bytes + MODE_OFFSET, sizeof(mode));
    assert(mode == (uint32_t)expected.st_mode && (mode & S_IFMT) == S_IFREG);
    assert(output.before == 17 && output.after == 19);

    check_error("", ENOENT, &output);
    char overlong[PATH_MAX + 1];
    memset(overlong, 'x', PATH_MAX);
    overlong[PATH_MAX] = '\0';
    check_error(overlong, ENAMETOOLONG, &output);

    assert(unlink("link") == 0 && unlink("target") == 0);
    assert(fchdir(previous) == 0 && close(previous) == 0);
    assert(rmdir(directory) == 0);
    puts("relative symlink with NUL suffix, empty path and PATH_MAX bound passed");
}
